use crate::model::pad::linear_to_db;
use crossbeam_channel::{unbounded, Receiver, Sender};
use std::collections::{HashMap, HashSet};
use std::fs::File;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};
use std::sync::{Arc, OnceLock};
use std::thread;
use std::time::Instant;
use symphonia::core::audio::SampleBuffer;
use symphonia::core::codecs::DecoderOptions;
use symphonia::core::errors::Error as SymphoniaError;
use symphonia::core::formats::FormatOptions;
use symphonia::core::io::MediaSourceStream;
use symphonia::core::meta::MetadataOptions;
use symphonia::core::probe::Hint;

const WAVEFORM_BUCKETS: usize = 4096;
/// Hybrid mode preloads 4.0 seconds of PCM in RAM (~0.75 MB stereo 48 kHz i16) for 0 ms trigger latency!
const HYBRID_HEAD_SECS: usize = 4;
/// Streaming chunk size (~1.36 s stereo i16 = 256 KB per chunk).
const STREAM_CHUNK_FRAMES: usize = 65_536;

#[derive(Debug)]
struct PcmChunk {
    l: Vec<i16>,
    r: Vec<i16>,
}

/// Lock-free / wait-free on-demand streaming tail for long tracks in Experimental Hybrid mode.
/// Real-time audio thread reads via `OnceLock::get()` (single Acquire atomic load, zero locks!).
/// Automatically stops decoding and frees ALL decoded tail chunks the moment the voice stops!
#[derive(Debug)]
pub struct TailStream {
    head_frames: usize,
    total_frames: usize,
    chunks: Vec<OnceLock<PcmChunk>>,
    cancelled: AtomicBool,
    finished: AtomicBool,
}

impl TailStream {
    pub fn spawn(path: PathBuf, head_frames: usize, total_frames: usize) -> Arc<Self> {
        let tail_frames = total_frames.saturating_sub(head_frames);
        let num_chunks = (tail_frames + STREAM_CHUNK_FRAMES - 1) / STREAM_CHUNK_FRAMES;
        let mut chunks = Vec::with_capacity(num_chunks);
        for _ in 0..num_chunks {
            chunks.push(OnceLock::new());
        }
        let stream = Arc::new(Self {
            head_frames,
            total_frames,
            chunks,
            cancelled: AtomicBool::new(false),
            finished: AtomicBool::new(num_chunks == 0),
        });

        if num_chunks > 0 {
            let worker_stream = stream.clone();
            thread::spawn(move || {
                stream_file_into_chunks(&path, &worker_stream);
                worker_stream.finished.store(true, Ordering::Release);
            });
        }
        stream
    }

    /// Wait-free sample lookup for `frame_idx >= head_frames`.
    /// Returns `None` only if the background stream hasn't decoded this chunk yet.
    #[inline(always)]
    pub fn get_sample(&self, frame_idx: usize) -> Option<(f32, f32)> {
        if frame_idx < self.head_frames || frame_idx >= self.total_frames {
            return Some((0.0, 0.0));
        }
        let rel = frame_idx - self.head_frames;
        let chunk_idx = rel / STREAM_CHUNK_FRAMES;
        let offset = rel % STREAM_CHUNK_FRAMES;
        let Some(slot) = self.chunks.get(chunk_idx) else {
            return Some((0.0, 0.0));
        };
        if let Some(chunk) = slot.get() {
            let l = chunk.l.get(offset).copied().unwrap_or(0) as f32 * (1.0 / 32768.0);
            let r = chunk.r.get(offset).copied().unwrap_or(0) as f32 * (1.0 / 32768.0);
            Some((l, r))
        } else if self.finished.load(Ordering::Acquire) {
            Some((0.0, 0.0))
        } else {
            None
        }
    }
}

impl Drop for TailStream {
    fn drop(&mut self) {
        self.cancelled.store(true, Ordering::Relaxed);
    }
}

fn stream_file_into_chunks(path: &Path, stream: &TailStream) {
    let Ok(file) = File::open(path) else {
        return;
    };
    let mss = MediaSourceStream::new(Box::new(file), Default::default());
    let mut hint = Hint::new();
    if let Some(ext) = path.extension().and_then(|e| e.to_str()) {
        hint.with_extension(ext);
    }
    let Ok(probed) = symphonia::default::get_probe().format(
        &hint,
        mss,
        &FormatOptions::default(),
        &MetadataOptions::default(),
    ) else {
        return;
    };
    let mut format = probed.format;
    let Some(track) = format
        .tracks()
        .iter()
        .find(|t| t.codec_params.codec != symphonia::core::codecs::CODEC_TYPE_NULL)
    else {
        return;
    };
    let track_id = track.id;
    let Ok(mut decoder) = symphonia::default::get_codecs()
        .make(&track.codec_params, &DecoderOptions::default())
    else {
        return;
    };

    let mut sample_buf: Option<SampleBuffer<f32>> = None;
    let mut frame_cursor: usize = 0;
    let mut chunk_idx: usize = 0;
    let mut cur_l: Vec<i16> = Vec::with_capacity(STREAM_CHUNK_FRAMES);
    let mut cur_r: Vec<i16> = Vec::with_capacity(STREAM_CHUNK_FRAMES);

    loop {
        if stream.cancelled.load(Ordering::Relaxed) || chunk_idx >= stream.chunks.len() {
            break;
        }
        let packet = match format.next_packet() {
            Ok(p) => p,
            Err(SymphoniaError::IoError(err))
                if err.kind() == std::io::ErrorKind::UnexpectedEof =>
            {
                break;
            }
            Err(SymphoniaError::ResetRequired) => {
                decoder.reset();
                continue;
            }
            Err(_) => break,
        };
        if packet.track_id() != track_id {
            continue;
        }
        match decoder.decode(&packet) {
            Ok(audio_buf) => {
                let spec = *audio_buf.spec();
                let channels = spec.channels.count().max(1);
                let buf = sample_buf.get_or_insert_with(|| {
                    SampleBuffer::<f32>::new(audio_buf.capacity() as u64, spec)
                });
                if buf.capacity() < audio_buf.frames() * channels {
                    *buf = SampleBuffer::<f32>::new(audio_buf.capacity() as u64, spec);
                }
                buf.copy_interleaved_ref(audio_buf);
                let data = buf.samples();

                if channels == 1 {
                    for &s in data {
                        if frame_cursor >= stream.head_frames {
                            let q = (s.clamp(-1.0, 1.0) * 32767.0).round() as i16;
                            cur_l.push(q);
                            cur_r.push(q);
                            if cur_l.len() >= STREAM_CHUNK_FRAMES {
                                if let Some(slot) = stream.chunks.get(chunk_idx) {
                                    let _ = slot.set(PcmChunk {
                                        l: std::mem::replace(
                                            &mut cur_l,
                                            Vec::with_capacity(STREAM_CHUNK_FRAMES),
                                        ),
                                        r: std::mem::replace(
                                            &mut cur_r,
                                            Vec::with_capacity(STREAM_CHUNK_FRAMES),
                                        ),
                                    });
                                }
                                chunk_idx += 1;
                                if chunk_idx >= stream.chunks.len()
                                    || stream.cancelled.load(Ordering::Relaxed)
                                {
                                    return;
                                }
                            }
                        }
                        frame_cursor += 1;
                    }
                } else {
                    for frame in data.chunks_exact(channels) {
                        if frame_cursor >= stream.head_frames {
                            cur_l.push((frame[0].clamp(-1.0, 1.0) * 32767.0).round() as i16);
                            cur_r.push((frame[1].clamp(-1.0, 1.0) * 32767.0).round() as i16);
                            if cur_l.len() >= STREAM_CHUNK_FRAMES {
                                if let Some(slot) = stream.chunks.get(chunk_idx) {
                                    let _ = slot.set(PcmChunk {
                                        l: std::mem::replace(
                                            &mut cur_l,
                                            Vec::with_capacity(STREAM_CHUNK_FRAMES),
                                        ),
                                        r: std::mem::replace(
                                            &mut cur_r,
                                            Vec::with_capacity(STREAM_CHUNK_FRAMES),
                                        ),
                                    });
                                }
                                chunk_idx += 1;
                                if chunk_idx >= stream.chunks.len()
                                    || stream.cancelled.load(Ordering::Relaxed)
                                {
                                    return;
                                }
                            }
                        }
                        frame_cursor += 1;
                    }
                }
            }
            Err(SymphoniaError::DecodeError(_)) => continue,
            Err(_) => break,
        }
    }

    if !cur_l.is_empty() && !stream.cancelled.load(Ordering::Relaxed) {
        if let Some(slot) = stream.chunks.get(chunk_idx) {
            let _ = slot.set(PcmChunk { l: cur_l, r: cur_r });
        }
    }
}

#[derive(Debug)]
pub struct DecodedClip {
    pub sample_rate: u32,
    /// Full PCM (Standard / short clips) OR 4.0s preloaded head buffer (Hybrid Streaming long clips).
    pub samples_l: Vec<i16>,
    pub samples_r: Vec<i16>,
    /// True full track length in frames (equals `samples_l.len()` when `is_hybrid_head == false`).
    pub total_frames: usize,
    /// True when only the first ~4s head buffer is stored in RAM and the tail streams from disk on play.
    pub is_hybrid_head: bool,
    pub source_path: Option<PathBuf>,
    pub duration_ms: f64,
    pub peak_l_db: f32,
    pub peak_r_db: f32,
    pub rms_l_db: f32,
    pub rms_r_db: f32,
    pub waveform_l: Vec<(f32, f32)>,
    pub waveform_r: Vec<(f32, f32)>,
    pub memory_bytes: usize,
}

impl DecodedClip {
    pub fn frame_count(&self) -> usize {
        self.total_frames
    }

    pub fn is_full_pcm(&self) -> bool {
        !self.is_hybrid_head && self.samples_l.len() >= self.total_frames
    }

    pub fn spawn_tail_stream(&self) -> Option<Arc<TailStream>> {
        if !self.is_hybrid_head {
            return None;
        }
        let path = self.source_path.clone()?;
        Some(TailStream::spawn(
            path,
            self.samples_l.len(),
            self.total_frames,
        ))
    }

    #[inline(always)]
    pub fn sample_l(&self, idx: usize) -> f32 {
        self.samples_l.get(idx).copied().unwrap_or(0) as f32 * (1.0 / 32768.0)
    }

    #[inline(always)]
    pub fn sample_r(&self, idx: usize) -> f32 {
        self.samples_r.get(idx).copied().unwrap_or(0) as f32 * (1.0 / 32768.0)
    }

    pub fn normalize_gain_db(&self, target_peak_db: f32) -> f32 {
        let max_peak = self.peak_l_db.max(self.peak_r_db);
        if max_peak <= -90.0 {
            0.0
        } else {
            (target_peak_db - max_peak).clamp(-24.0, 24.0)
        }
    }
}

/// Lightweight streaming waveform accumulator that never keeps full PCM in RAM for long tracks.
struct StreamingWaveAccum {
    /// Stores `(min, max)` per block of `block_frames` samples, doubling `block_frames` when capacity exceeds `4096`.
    bins_l: Vec<(f32, f32)>,
    bins_r: Vec<(f32, f32)>,
    block_frames: usize,
    cur_count: usize,
    cur_min_l: f32,
    cur_max_l: f32,
    cur_min_r: f32,
    cur_max_r: f32,
}

impl StreamingWaveAccum {
    fn new() -> Self {
        Self {
            bins_l: Vec::with_capacity(8192),
            bins_r: Vec::with_capacity(8192),
            block_frames: 64,
            cur_count: 0,
            cur_min_l: 1.0,
            cur_max_l: -1.0,
            cur_min_r: 1.0,
            cur_max_r: -1.0,
        }
    }

    #[inline(always)]
    fn push(&mut self, l: f32, r: f32) {
        if l < self.cur_min_l {
            self.cur_min_l = l;
        }
        if l > self.cur_max_l {
            self.cur_max_l = l;
        }
        if r < self.cur_min_r {
            self.cur_min_r = r;
        }
        if r > self.cur_max_r {
            self.cur_max_r = r;
        }
        self.cur_count += 1;
        if self.cur_count >= self.block_frames {
            self.bins_l.push((self.cur_min_l, self.cur_max_l));
            self.bins_r.push((self.cur_min_r, self.cur_max_r));
            self.cur_count = 0;
            self.cur_min_l = 1.0;
            self.cur_max_l = -1.0;
            self.cur_min_r = 1.0;
            self.cur_max_r = -1.0;
            if self.bins_l.len() >= 8192 {
                self.compact();
            }
        }
    }

    fn compact(&mut self) {
        let pairs = self.bins_l.len() / 2;
        for i in 0..pairs {
            let (a0, a1) = self.bins_l[i * 2];
            let (b0, b1) = self.bins_l[i * 2 + 1];
            self.bins_l[i] = (a0.min(b0), a1.max(b1));
            let (c0, c1) = self.bins_r[i * 2];
            let (d0, d1) = self.bins_r[i * 2 + 1];
            self.bins_r[i] = (c0.min(d0), c1.max(d1));
        }
        self.bins_l.truncate(pairs);
        self.bins_r.truncate(pairs);
        self.block_frames *= 2;
    }

    fn finalize(mut self, target_buckets: usize) -> (Vec<(f32, f32)>, Vec<(f32, f32)>) {
        if self.cur_count > 0 {
            self.bins_l.push((self.cur_min_l, self.cur_max_l));
            self.bins_r.push((self.cur_min_r, self.cur_max_r));
        }
        if self.bins_l.is_empty() {
            return (Vec::new(), Vec::new());
        }
        let n = self.bins_l.len();
        if n <= target_buckets {
            return (self.bins_l, self.bins_r);
        }
        let mut out_l = Vec::with_capacity(target_buckets);
        let mut out_r = Vec::with_capacity(target_buckets);
        let step = n as f64 / target_buckets as f64;
        for i in 0..target_buckets {
            let s = (i as f64 * step) as usize;
            let e = (((i + 1) as f64 * step) as usize).max(s + 1).min(n);
            let mut min_l = 1.0_f32;
            let mut max_l = -1.0_f32;
            let mut min_r = 1.0_f32;
            let mut max_r = -1.0_f32;
            for j in s..e {
                min_l = min_l.min(self.bins_l[j].0);
                max_l = max_l.max(self.bins_l[j].1);
                min_r = min_r.min(self.bins_r[j].0);
                max_r = max_r.max(self.bins_r[j].1);
            }
            out_l.push((min_l, max_l));
            out_r.push((min_r, max_r));
        }
        (out_l, out_r)
    }
}

pub fn decode_audio_file_with_mode(
    path: &Path,
    hybrid_threshold_secs: Option<u32>,
) -> Result<Arc<DecodedClip>, String> {
    let file = File::open(path).map_err(|e| format!("No se pudo abrir {:?}: {}", path, e))?;
    let mss = MediaSourceStream::new(Box::new(file), Default::default());

    let mut hint = Hint::new();
    if let Some(ext) = path.extension().and_then(|e| e.to_str()) {
        hint.with_extension(ext);
    }

    let probed = symphonia::default::get_probe()
        .format(
            &hint,
            mss,
            &FormatOptions::default(),
            &MetadataOptions::default(),
        )
        .map_err(|e| format!("Formato no soportado ({:?}): {}", path, e))?;

    let mut format = probed.format;
    let track = format
        .tracks()
        .iter()
        .find(|t| t.codec_params.codec != symphonia::core::codecs::CODEC_TYPE_NULL)
        .ok_or_else(|| "No se encontró pista de audio".to_string())?;

    let track_id = track.id;
    let sample_rate = track.codec_params.sample_rate.unwrap_or(48_000).max(8_000);
    let mut decoder = symphonia::default::get_codecs()
        .make(&track.codec_params, &DecoderOptions::default())
        .map_err(|e| format!("Error inicializando decodificador: {}", e))?;

    let hybrid_thresh_frames = hybrid_threshold_secs
        .map(|s| (s.max(5) as usize) * (sample_rate as usize));
    let head_cap_frames = HYBRID_HEAD_SECS * (sample_rate as usize);

    let mut pcm_l: Vec<i16> = Vec::new();
    let mut pcm_r: Vec<i16> = Vec::new();
    let mut is_hybrid_head = false;
    let mut total_frames: usize = 0;
    let mut peak_l = 0.0_f32;
    let mut peak_r = 0.0_f32;
    let mut sum_sq_l = 0.0_f64;
    let mut sum_sq_r = 0.0_f64;
    let mut wave = StreamingWaveAccum::new();
    let mut sample_buf: Option<SampleBuffer<f32>> = None;

    loop {
        let packet = match format.next_packet() {
            Ok(p) => p,
            Err(SymphoniaError::IoError(err))
                if err.kind() == std::io::ErrorKind::UnexpectedEof =>
            {
                break;
            }
            Err(SymphoniaError::ResetRequired) => {
                decoder.reset();
                continue;
            }
            Err(_) => break,
        };

        if packet.track_id() != track_id {
            continue;
        }

        match decoder.decode(&packet) {
            Ok(audio_buf) => {
                let spec = *audio_buf.spec();
                let channels = spec.channels.count().max(1);
                let buf = sample_buf.get_or_insert_with(|| {
                    SampleBuffer::<f32>::new(audio_buf.capacity() as u64, spec)
                });
                if buf.capacity() < audio_buf.frames() * channels {
                    *buf = SampleBuffer::<f32>::new(audio_buf.capacity() as u64, spec);
                }
                buf.copy_interleaved_ref(audio_buf);
                let data = buf.samples();

                let mut push_frame = |l: f32, r: f32| {
                    let al = l.abs();
                    let ar = r.abs();
                    if al > peak_l {
                        peak_l = al;
                    }
                    if ar > peak_r {
                        peak_r = ar;
                    }
                    sum_sq_l += (l as f64) * (l as f64);
                    sum_sq_r += (r as f64) * (r as f64);
                    wave.push(l, r);

                    if !is_hybrid_head {
                        pcm_l.push((l.clamp(-1.0, 1.0) * 32767.0).round() as i16);
                        pcm_r.push((r.clamp(-1.0, 1.0) * 32767.0).round() as i16);
                        if let Some(thresh) = hybrid_thresh_frames {
                            if pcm_l.len() > thresh {
                                // Track exceeds Hybrid threshold -> drop tail PCM and keep ONLY 4.0s head buffer!
                                is_hybrid_head = true;
                                pcm_l.truncate(head_cap_frames);
                                pcm_r.truncate(head_cap_frames);
                                pcm_l.shrink_to_fit();
                                pcm_r.shrink_to_fit();
                            }
                        }
                    }
                    total_frames += 1;
                };

                if channels == 1 {
                    for &s in data {
                        push_frame(s, s);
                    }
                } else {
                    for frame in data.chunks_exact(channels) {
                        push_frame(frame[0], frame[1]);
                    }
                }
            }
            Err(SymphoniaError::DecodeError(_)) => continue,
            Err(_) => break,
        }
    }

    if total_frames == 0 {
        return Err("El archivo no contiene muestras de audio válidas".to_string());
    }

    let duration_ms = (total_frames as f64 / sample_rate as f64) * 1000.0;
    let rms_l = (sum_sq_l / total_frames as f64).sqrt() as f32;
    let rms_r = (sum_sq_r / total_frames as f64).sqrt() as f32;
    let (waveform_l, waveform_r) = wave.finalize(WAVEFORM_BUCKETS);

    let memory_bytes = (pcm_l.len() + pcm_r.len()) * std::mem::size_of::<i16>()
        + (waveform_l.len() + waveform_r.len()) * std::mem::size_of::<(f32, f32)>();

    Ok(Arc::new(DecodedClip {
        sample_rate,
        samples_l: pcm_l,
        samples_r: pcm_r,
        total_frames,
        is_hybrid_head,
        source_path: Some(path.to_path_buf()),
        duration_ms,
        peak_l_db: linear_to_db(peak_l),
        peak_r_db: linear_to_db(peak_r),
        rms_l_db: linear_to_db(rms_l),
        rms_r_db: linear_to_db(rms_r),
        waveform_l,
        waveform_r,
        memory_bytes,
    }))
}

#[allow(dead_code)]
pub fn decode_audio_file(path: &Path) -> Result<Arc<DecodedClip>, String> {
    decode_audio_file_with_mode(path, None)
}

#[cfg(test)]
pub fn build_clip(sample_rate: u32, samples_l: Vec<f32>, samples_r: Vec<f32>) -> DecodedClip {
    let frames = samples_l.len().min(samples_r.len());
    let duration_ms = (frames as f64 / sample_rate.max(1) as f64) * 1000.0;

    let (peak_l, sum_sq_l) = compute_stats(&samples_l[..frames]);
    let (peak_r, sum_sq_r) = compute_stats(&samples_r[..frames]);

    let rms_l = if frames > 0 {
        (sum_sq_l / frames as f64).sqrt() as f32
    } else {
        0.0
    };
    let rms_r = if frames > 0 {
        (sum_sq_r / frames as f64).sqrt() as f32
    } else {
        0.0
    };

    let waveform_l = compute_waveform(&samples_l[..frames], WAVEFORM_BUCKETS);
    let waveform_r = compute_waveform(&samples_r[..frames], WAVEFORM_BUCKETS);

    let pcm_l: Vec<i16> = samples_l[..frames]
        .iter()
        .map(|&s| (s.clamp(-1.0, 1.0) * 32767.0).round() as i16)
        .collect();
    let pcm_r: Vec<i16> = samples_r[..frames]
        .iter()
        .map(|&s| (s.clamp(-1.0, 1.0) * 32767.0).round() as i16)
        .collect();

    let memory_bytes = (pcm_l.len() + pcm_r.len()) * std::mem::size_of::<i16>()
        + (waveform_l.len() + waveform_r.len()) * std::mem::size_of::<(f32, f32)>();

    DecodedClip {
        sample_rate,
        samples_l: pcm_l,
        samples_r: pcm_r,
        total_frames: frames,
        is_hybrid_head: false,
        source_path: None,
        duration_ms,
        peak_l_db: linear_to_db(peak_l),
        peak_r_db: linear_to_db(peak_r),
        rms_l_db: linear_to_db(rms_l),
        rms_r_db: linear_to_db(rms_r),
        waveform_l,
        waveform_r,
        memory_bytes,
    }
}

#[cfg(test)]
fn compute_stats(samples: &[f32]) -> (f32, f64) {
    let mut peak = 0.0_f32;
    let mut sum_sq = 0.0_f64;
    for &s in samples {
        let a = s.abs();
        if a > peak {
            peak = a;
        }
        sum_sq += (s as f64) * (s as f64);
    }
    (peak, sum_sq)
}

#[cfg(test)]
fn compute_waveform(samples: &[f32], buckets: usize) -> Vec<(f32, f32)> {
    if samples.is_empty() {
        return Vec::new();
    }
    let count = buckets.min(samples.len()).max(1);
    let step = samples.len() as f64 / count as f64;
    let mut out = Vec::with_capacity(count);
    for i in 0..count {
        let start = (i as f64 * step) as usize;
        let end = (((i + 1) as f64 * step) as usize)
            .max(start + 1)
            .min(samples.len());
        let mut min_v = 1.0_f32;
        let mut max_v = -1.0_f32;
        for &s in &samples[start..end] {
            if s < min_v {
                min_v = s;
            }
            if s > max_v {
                max_v = s;
            }
        }
        out.push((min_v, max_v));
    }
    out
}

#[derive(Debug, Clone)]
pub enum ClipState {
    Loading,
    Ready(Arc<DecodedClip>),
    Error(String),
}

pub struct ClipCache {
    entries: HashMap<PathBuf, ClipState>,
    last_used: HashMap<PathBuf, Instant>,
    /// Lightweight header-only duration cache (`path -> duration_ms`, ~8 bytes/track, 0 MB audio RAM!).
    durations: HashMap<PathBuf, f64>,
    duration_pending: HashSet<PathBuf>,
    dur_req_tx: Sender<PathBuf>,
    dur_res_rx: Receiver<(PathBuf, Option<f64>)>,
    /// Shared atomic hybrid threshold in seconds (`0` = Standard full PCM, `>0` = Hybrid head+streaming).
    hybrid_threshold_secs: Arc<AtomicU32>,
    req_tx: Sender<PathBuf>,
    res_rx: Receiver<(PathBuf, Result<Arc<DecodedClip>, String>)>,
}

impl ClipCache {
    pub fn new(initial_hybrid_secs: Option<u32>) -> Self {
        let (req_tx, req_rx) = unbounded::<PathBuf>();
        let (res_tx, res_rx) = unbounded::<(PathBuf, Result<Arc<DecodedClip>, String>)>();
        let (dur_req_tx, dur_req_rx) = unbounded::<PathBuf>();
        let (dur_res_tx, dur_res_rx) = unbounded::<(PathBuf, Option<f64>)>();
        let hybrid_threshold_secs = Arc::new(AtomicU32::new(initial_hybrid_secs.unwrap_or(0)));

        for _ in 0..2 {
            let rx = req_rx.clone();
            let tx = res_tx.clone();
            let hyb = hybrid_threshold_secs.clone();
            thread::spawn(move || {
                while let Ok(path) = rx.recv() {
                    let secs = hyb.load(Ordering::Relaxed);
                    let mode = if secs > 0 { Some(secs) } else { None };
                    let result = decode_audio_file_with_mode(&path, mode);
                    let _ = tx.send((path, result));
                }
            });
        }

        // Dedicated ultra-lightweight header-only duration prober thread (0 MB audio RAM!)
        thread::spawn(move || {
            while let Ok(path) = dur_req_rx.recv() {
                let dur = probe_audio_duration_ms(&path);
                let _ = dur_res_tx.send((path, dur));
            }
        });

        Self {
            entries: HashMap::new(),
            last_used: HashMap::new(),
            durations: HashMap::new(),
            duration_pending: HashSet::new(),
            dur_req_tx,
            dur_res_rx,
            hybrid_threshold_secs,
            req_tx,
            res_rx,
        }
    }

    /// Requests a header-only duration probe (uses ~0 KB RAM, never decodes full audio).
    pub fn request_duration(&mut self, path: &Path) {
        if self.durations.contains_key(path) || self.duration_pending.contains(path) {
            return;
        }
        if let Some(ClipState::Ready(c)) = self.entries.get(path) {
            self.durations.insert(path.to_path_buf(), c.duration_ms);
            return;
        }
        let pb = path.to_path_buf();
        self.duration_pending.insert(pb.clone());
        let _ = self.dur_req_tx.send(pb);
    }

    /// Returns cached duration in ms (from either decoded clip or header-only metadata probe).
    pub fn get_duration_ms(&self, path: &Path) -> Option<f64> {
        if let Some(ClipState::Ready(c)) = self.entries.get(path) {
            return Some(c.duration_ms);
        }
        self.durations.get(path).copied()
    }

    pub fn has_pending_durations(&self) -> bool {
        !self.duration_pending.is_empty()
    }

    /// Removes a specific clip from PCM cache (keeps its lightweight 8-byte duration metadata!).
    pub fn evict_path(&mut self, path: &Path) {
        self.entries.remove(path);
        self.last_used.remove(path);
    }

    pub fn set_hybrid_threshold(&mut self, secs: Option<u32>) {
        self.hybrid_threshold_secs
            .store(secs.unwrap_or(0), Ordering::Relaxed);
    }

    pub fn touch(&mut self, path: &Path) {
        self.last_used.insert(path.to_path_buf(), Instant::now());
    }

    pub fn request(&mut self, path: &Path) {
        if !self.entries.contains_key(path) {
            let pb = path.to_path_buf();
            self.entries.insert(pb.clone(), ClipState::Loading);
            self.last_used.insert(pb.clone(), Instant::now());
            let _ = self.req_tx.send(pb);
        }
    }

    pub fn poll(&mut self) -> Vec<PathBuf> {
        let mut newly_ready = Vec::new();
        while let Ok((path, res)) = self.res_rx.try_recv() {
            match res {
                Ok(clip) => {
                    self.durations.insert(path.clone(), clip.duration_ms);
                    self.duration_pending.remove(&path);
                    self.entries.insert(path.clone(), ClipState::Ready(clip));
                    self.last_used.insert(path.clone(), Instant::now());
                    newly_ready.push(path);
                }
                Err(e) => {
                    self.entries.insert(path, ClipState::Error(e));
                }
            }
        }
        while let Ok((path, dur)) = self.dur_res_rx.try_recv() {
            self.duration_pending.remove(&path);
            if let Some(ms) = dur {
                self.durations.insert(path, ms);
            }
        }
        newly_ready
    }

    pub fn get(&self, path: &Path) -> Option<&ClipState> {
        self.entries.get(path)
    }

    pub fn get_ready(&self, path: &Path) -> Option<Arc<DecodedClip>> {
        match self.entries.get(path) {
            Some(ClipState::Ready(c)) => Some(c.clone()),
            _ => None,
        }
    }

    pub fn total_memory_bytes(&self) -> usize {
        self.entries
            .values()
            .filter_map(|s| match s {
                ClipState::Ready(c) => Some(c.memory_bytes),
                _ => None,
            })
            .sum()
    }

    /// Returns `(total_ready_clips, full_pcm_count, hybrid_head_count)`.
    pub fn stats(&self) -> (usize, usize, usize) {
        let mut full = 0usize;
        let mut hybrid = 0usize;
        for st in self.entries.values() {
            if let ClipState::Ready(c) = st {
                if c.is_hybrid_head {
                    hybrid += 1;
                } else {
                    full += 1;
                }
            }
        }
        (full + hybrid, full, hybrid)
    }

    pub fn prune_unused(&mut self, active_paths: &[PathBuf]) {
        self.entries
            .retain(|k, _| active_paths.iter().any(|p| p == k));
        self.last_used
            .retain(|k, _| active_paths.iter().any(|p| p == k));
    }

    /// Experimental LRU Cache Cleanup: evicts unpinned Ready clips oldest-first until under `budget_bytes`.
    pub fn evict_lru(&mut self, pinned: &HashSet<PathBuf>, budget_bytes: usize) -> usize {
        let mut cur_bytes = self.total_memory_bytes();
        if cur_bytes <= budget_bytes {
            return 0;
        }
        let mut candidates: Vec<(PathBuf, Instant, usize)> = self
            .entries
            .iter()
            .filter_map(|(k, st)| {
                if pinned.contains(k) {
                    return None;
                }
                if let ClipState::Ready(c) = st {
                    let ts = self.last_used.get(k).copied().unwrap_or_else(Instant::now);
                    Some((k.clone(), ts, c.memory_bytes))
                } else {
                    None
                }
            })
            .collect();
        // Oldest accessed first
        candidates.sort_by_key(|(_, ts, _)| *ts);

        let mut evicted = 0usize;
        for (path, _, bytes) in candidates {
            if cur_bytes <= budget_bytes {
                break;
            }
            self.entries.remove(&path);
            self.last_used.remove(&path);
            cur_bytes = cur_bytes.saturating_sub(bytes);
            evicted += 1;
        }
        evicted
    }

    /// Immediately frees all unpinned clips (used by "Free Unused Cache" button & mode switches).
    pub fn clear_unpinned(&mut self, pinned: &HashSet<PathBuf>) -> usize {
        let before = self.entries.len();
        self.entries.retain(|k, _| pinned.contains(k));
        self.last_used.retain(|k, _| pinned.contains(k));
        before.saturating_sub(self.entries.len())
    }

    /// Clears ALL cached entries (active voices remain unaffected because they own `Arc<DecodedClip>`).
    pub fn clear_all(&mut self) {
        self.entries.clear();
        self.last_used.clear();
    }
}

/// Fast header-only audio duration probe using Symphonia (decodes ZERO PCM -> 0 MB RAM!).
pub fn probe_audio_duration_ms(path: &Path) -> Option<f64> {
    let file = File::open(path).ok()?;
    let mss = MediaSourceStream::new(Box::new(file), Default::default());
    let mut hint = Hint::new();
    if let Some(ext) = path.extension().and_then(|e| e.to_str()) {
        hint.with_extension(ext);
    }
    let probed = symphonia::default::get_probe()
        .format(
            &hint,
            mss,
            &FormatOptions::default(),
            &MetadataOptions::default(),
        )
        .ok()?;
    let mut format = probed.format;
    let track = format
        .tracks()
        .iter()
        .find(|t| t.codec_params.codec != symphonia::core::codecs::CODEC_TYPE_NULL)?;

    let sr = track.codec_params.sample_rate? as f64;
    if sr <= 0.0 {
        return None;
    }
    if let Some(n_frames) = track.codec_params.n_frames {
        if n_frames > 0 {
            return Some((n_frames as f64 / sr) * 1000.0);
        }
    }
    // Lightweight fallback for headerless VBR MP3/OGG: sum packet durations without decoding PCM!
    let track_id = track.id;
    let tb = track.codec_params.time_base;
    let mut total_ts: u64 = 0;
    loop {
        match format.next_packet() {
            Ok(pkt) => {
                if pkt.track_id() == track_id {
                    total_ts = total_ts.saturating_add(pkt.dur());
                }
            }
            Err(_) => break,
        }
    }
    if total_ts > 0 {
        if let Some(tb) = tb {
            let t = tb.calc_time(total_ts);
            return Some((t.seconds as f64 + t.frac) * 1000.0);
        }
        return Some((total_ts as f64 / sr) * 1000.0);
    }
    None
}

pub fn is_supported_audio_file(path: &Path) -> bool {
    let Some(ext) = path.extension().and_then(|s| s.to_str()) else {
        return false;
    };
    matches!(
        ext.to_ascii_lowercase().as_str(),
        "wav" | "mp3" | "flac" | "ogg" | "m4a" | "aac" | "aif" | "aiff" | "opus"
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_clip_stats_and_normalize() {
        let samples = vec![0.5_f32; 1000];
        let clip = build_clip(48000, samples.clone(), samples);
        assert!((clip.peak_l_db - (-6.0206)).abs() < 0.05);
        assert!((clip.rms_l_db - (-6.0206)).abs() < 0.05);
        let norm = clip.normalize_gain_db(-0.5);
        assert!((norm - 5.5206).abs() < 0.05);
    }

    #[test]
    fn test_hybrid_head_and_tail_streaming() {
        // Generate a 7-second 8kHz stereo WAV in temp dir and test Hybrid threshold = 5s
        let tmp = std::env::temp_dir().join("soundpad_rs_test_hybrid.wav");
        let spec = hound::WavSpec {
            channels: 2,
            sample_rate: 8000,
            bits_per_sample: 16,
            sample_format: hound::SampleFormat::Int,
        };
        let mut writer = hound::WavWriter::create(&tmp, spec).unwrap();
        let total_frames = 8000 * 7; // 7 seconds
        for i in 0..total_frames {
            let val = if i < 8000 * 4 { 10000i16 } else { 20000i16 };
            writer.write_sample(val).unwrap();
            writer.write_sample(-val).unwrap();
        }
        writer.finalize().unwrap();

        let clip = decode_audio_file_with_mode(&tmp, Some(5)).unwrap();
        assert!(clip.is_hybrid_head);
        assert_eq!(clip.total_frames, total_frames);
        assert_eq!(clip.samples_l.len(), 8000 * HYBRID_HEAD_SECS);
        assert!(!clip.waveform_l.is_empty());

        // Head sample is immediately available in RAM
        assert!((clip.sample_l(100) - (10000.0 / 32768.0)).abs() < 0.01);

        // Spawn wait-free TailStream and read frame at 5.5s (44,000)
        let tail = clip.spawn_tail_stream().unwrap();
        let mut sample = None;
        for _ in 0..200 {
            if let Some(s) = tail.get_sample(44_000) {
                sample = Some(s);
                break;
            }
            thread::sleep(std::time::Duration::from_millis(5));
        }
        let (l, r) = sample.expect("tail stream should decode chunk promptly");
        assert!((l - (20000.0 / 32768.0)).abs() < 0.01);
        assert!((r - (-20000.0 / 32768.0)).abs() < 0.01);

        let _ = std::fs::remove_file(&tmp);
    }

    #[test]
    fn test_lru_cache_eviction_respects_pinned() {
        let mut cache = ClipCache::new(None);
        let p1 = PathBuf::from("a.wav");
        let p2 = PathBuf::from("b.wav");
        let p3 = PathBuf::from("c.wav");
        let c = Arc::new(build_clip(8000, vec![0.1; 10_000], vec![0.1; 10_000]));
        let one_size = c.memory_bytes;
        cache.entries.insert(p1.clone(), ClipState::Ready(c.clone()));
        cache.last_used.insert(p1.clone(), Instant::now() - std::time::Duration::from_secs(30));
        cache.entries.insert(p2.clone(), ClipState::Ready(c.clone()));
        cache.last_used.insert(p2.clone(), Instant::now() - std::time::Duration::from_secs(10));
        cache.entries.insert(p3.clone(), ClipState::Ready(c));
        cache.last_used.insert(p3.clone(), Instant::now());

        let mut pinned = HashSet::new();
        pinned.insert(p1.clone()); // p1 is oldest, but pinned!

        // Budget allows only 2 clips -> p2 (oldest unpinned) should be evicted, p1 & p3 remain!
        let evicted = cache.evict_lru(&pinned, one_size * 2 + 100);
        assert_eq!(evicted, 1);
        assert!(cache.get_ready(&p1).is_some());
        assert!(cache.get_ready(&p2).is_none());
        assert!(cache.get_ready(&p3).is_some());
    }

    #[test]
    fn test_header_only_duration_probe_zero_ram() {
        let tmp = std::env::temp_dir().join("soundpad_rs_test_probe.wav");
        let spec = hound::WavSpec {
            channels: 2,
            sample_rate: 48000,
            bits_per_sample: 16,
            sample_format: hound::SampleFormat::Int,
        };
        let mut writer = hound::WavWriter::create(&tmp, spec).unwrap();
        for _ in 0..(48000 * 3) {
            writer.write_sample(0i16).unwrap();
            writer.write_sample(0i16).unwrap();
        }
        writer.finalize().unwrap();

        let dur = probe_audio_duration_ms(&tmp).expect("should probe duration");
        assert!((dur - 3000.0).abs() < 5.0);
        let _ = std::fs::remove_file(&tmp);
    }
}
