use crate::model::pad::linear_to_db;
use crossbeam_channel::{unbounded, Receiver, Sender};
use std::collections::HashMap;
use std::fs::File;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::thread;
use symphonia::core::audio::SampleBuffer;
use symphonia::core::codecs::DecoderOptions;
use symphonia::core::errors::Error as SymphoniaError;
use symphonia::core::formats::FormatOptions;
use symphonia::core::io::MediaSourceStream;
use symphonia::core::meta::MetadataOptions;
use symphonia::core::probe::Hint;

const WAVEFORM_BUCKETS: usize = 2048;

#[derive(Debug)]
pub struct DecodedClip {
    pub sample_rate: u32,
    pub samples_l: Vec<f32>,
    pub samples_r: Vec<f32>,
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
        self.samples_l.len()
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

pub fn decode_audio_file(path: &Path) -> Result<Arc<DecodedClip>, String> {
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
    let sample_rate = track.codec_params.sample_rate.unwrap_or(48_000);
    let mut decoder = symphonia::default::get_codecs()
        .make(&track.codec_params, &DecoderOptions::default())
        .map_err(|e| format!("Error inicializando decodificador: {}", e))?;

    let mut samples_l: Vec<f32> = Vec::new();
    let mut samples_r: Vec<f32> = Vec::new();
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

                if channels == 1 {
                    samples_l.extend_from_slice(data);
                    samples_r.extend_from_slice(data);
                } else {
                    for frame in data.chunks_exact(channels) {
                        samples_l.push(frame[0]);
                        samples_r.push(frame[1]);
                    }
                }
            }
            Err(SymphoniaError::DecodeError(_)) => continue,
            Err(_) => break,
        }
    }

    if samples_l.is_empty() {
        return Err("El archivo no contiene muestras de audio válidas".to_string());
    }

    Ok(Arc::new(build_clip(
        sample_rate,
        samples_l,
        samples_r,
    )))
}

pub fn build_clip(
    sample_rate: u32,
    samples_l: Vec<f32>,
    samples_r: Vec<f32>,
) -> DecodedClip {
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

    let memory_bytes = (samples_l.len() + samples_r.len()) * std::mem::size_of::<f32>()
        + (waveform_l.len() + waveform_r.len()) * std::mem::size_of::<(f32, f32)>();

    DecodedClip {
        sample_rate,
        samples_l,
        samples_r,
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
    req_tx: Sender<PathBuf>,
    res_rx: Receiver<(PathBuf, Result<Arc<DecodedClip>, String>)>,
}

impl ClipCache {
    pub fn new() -> Self {
        let (req_tx, req_rx) = unbounded::<PathBuf>();
        let (res_tx, res_rx) = unbounded::<(PathBuf, Result<Arc<DecodedClip>, String>)>();

        // 2 background worker threads for fast parallel audio decoding
        for _ in 0..2 {
            let rx = req_rx.clone();
            let tx = res_tx.clone();
            thread::spawn(move || {
                while let Ok(path) = rx.recv() {
                    let result = decode_audio_file(&path);
                    let _ = tx.send((path, result));
                }
            });
        }

        Self {
            entries: HashMap::new(),
            req_tx,
            res_rx,
        }
    }

    pub fn request(&mut self, path: &Path) {
        if !self.entries.contains_key(path) {
            let pb = path.to_path_buf();
            self.entries.insert(pb.clone(), ClipState::Loading);
            let _ = self.req_tx.send(pb);
        }
    }

    pub fn poll(&mut self) -> Vec<PathBuf> {
        let mut newly_ready = Vec::new();
        while let Ok((path, res)) = self.res_rx.try_recv() {
            match res {
                Ok(clip) => {
                    self.entries.insert(path.clone(), ClipState::Ready(clip));
                    newly_ready.push(path);
                }
                Err(e) => {
                    self.entries.insert(path, ClipState::Error(e));
                }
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

    pub fn prune_unused(&mut self, active_paths: &[PathBuf]) {
        self.entries
            .retain(|k, _| active_paths.iter().any(|p| p == k));
    }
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
}
