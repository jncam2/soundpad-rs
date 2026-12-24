use crate::audio::decoder::DecodedClip;
use crate::model::pad::{db_to_linear, LoopMode};
use crossbeam_channel::{Receiver, Sender};
use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::Arc;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum BusId {
    Main,
    Monitor,
    Aux1,
    Aux2,
}

impl BusId {
    pub const ALL: [BusId; 4] = [BusId::Main, BusId::Monitor, BusId::Aux1, BusId::Aux2];

    pub fn label(&self) -> &'static str {
        match self {
            BusId::Main => "Main (Aire)",
            BusId::Monitor => "Monitor (Cue)",
            BusId::Aux1 => "Aux 1",
            BusId::Aux2 => "Aux 2",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum VoiceGroup {
    Pad,
    Playlist(usize),
    Preview,
}

#[derive(Debug, Clone)]
pub struct VoiceStartParams {
    pub voice_key: String,
    pub group: VoiceGroup,
    pub clip: Arc<DecodedClip>,
    pub start_ms: f64,
    pub end_ms: Option<f64>,
    pub gain_db: f32,
    pub gain_l_db: f32,
    pub gain_r_db: f32,
    pub pitch_ratio: f32,
    pub speed_ratio: f32,
    pub fade_in_ms: f32,
    pub fade_out_ms: f32,
    pub attack_ms: f32,
    pub release_ms: f32,
    pub loop_mode: LoopMode,
    pub channel_pair: u8,
    pub solo_safe: bool,
    pub allow_overlap: bool,
    pub report_telemetry: bool,
}

#[derive(Debug, Clone)]
pub enum MixerCommand {
    StartVoice(VoiceStartParams),
    TogglePause {
        voice_key: String,
    },
    StopVoice {
        voice_key: String,
        fade_ms: Option<f32>,
    },
    StopGroup {
        group: VoiceGroup,
        fade_ms: Option<f32>,
    },
    StopNonSoloSafe {
        except_voice_key: String,
    },
    UpdateParams {
        voice_key: String,
        gain_db: f32,
        gain_l_db: f32,
        gain_r_db: f32,
        pitch_ratio: f32,
        speed_ratio: f32,
        loop_mode: LoopMode,
    },
    SetBusVolume(f32),
}

#[derive(Debug, Clone)]
pub struct VoiceTelemetry {
    pub voice_key: String,
    pub group: VoiceGroup,
    pub position_ms: f64,
    pub start_ms: f64,
    pub end_ms: f64,
    pub real_remaining_ms: f64,
    pub peak_l: f32,
    pub peak_r: f32,
    pub paused: bool,
    pub stopping: bool,
}

#[derive(Debug, Clone)]
pub enum TelemetryEvent {
    Snapshot {
        bus: BusId,
        voices: Vec<VoiceTelemetry>,
    },
    VoiceFinished {
        voice_key: String,
        group: VoiceGroup,
        natural_end: bool,
    },
}

pub struct BusSharedMeters {
    peak_l_bits: AtomicU32,
    peak_r_bits: AtomicU32,
}

impl BusSharedMeters {
    pub fn new() -> Self {
        Self {
            peak_l_bits: AtomicU32::new(0),
            peak_r_bits: AtomicU32::new(0),
        }
    }

    pub fn store(&self, l: f32, r: f32) {
        self.peak_l_bits.store(l.to_bits(), Ordering::Relaxed);
        self.peak_r_bits.store(r.to_bits(), Ordering::Relaxed);
    }

    pub fn load(&self) -> (f32, f32) {
        (
            f32::from_bits(self.peak_l_bits.load(Ordering::Relaxed)),
            f32::from_bits(self.peak_r_bits.load(Ordering::Relaxed)),
        )
    }
}

struct ActiveVoice {
    voice_key: String,
    group: VoiceGroup,
    clip: Arc<DecodedClip>,
    pos_frames: f64,
    start_frame: f64,
    end_frame: f64,
    gain_l: f32,
    gain_r: f32,
    pitch_ratio: f32,
    speed_ratio: f32,
    /// Dual-window Hann overlap-add grain state for true pitch shift without changing speed.
    grain_len_out: f64,
    grain_phi_a: f64,
    grain_phi_b: f64,
    grain_anchor_a: f64,
    grain_anchor_b: f64,
    fade_in_frames: f64,
    fade_out_frames: f64,
    attack_frames: f64,
    release_frames: f64,
    loop_mode: LoopMode,
    channel_pair: u8,
    solo_safe: bool,
    loops_completed: u32,
    elapsed_output_frames: f64,
    paused: bool,
    stopping: bool,
    stop_progress: f64,
    stop_fade_frames: f64,
    stop_start_env: f32,
    last_env: f32,
    peak_l: f32,
    peak_r: f32,
    report_telemetry: bool,
}

impl ActiveVoice {
    fn from_params(p: VoiceStartParams, bus_sr: f64) -> Self {
        let clip_sr = p.clip.sample_rate.max(1) as f64;
        let max_frame = p.clip.frame_count().saturating_sub(1) as f64;
        let start_frame = ((p.start_ms / 1000.0) * clip_sr).clamp(0.0, max_frame);
        let end_frame = p
            .end_ms
            .map(|ms| ((ms / 1000.0) * clip_sr).clamp(start_frame + 1.0, max_frame + 1.0))
            .unwrap_or(max_frame + 1.0);

        let gain_l = db_to_linear(p.gain_db + p.gain_l_db);
        let gain_r = db_to_linear(p.gain_db + p.gain_r_db);

        Self {
            voice_key: p.voice_key,
            group: p.group,
            clip: p.clip,
            pos_frames: start_frame,
            start_frame,
            end_frame,
            gain_l,
            gain_r,
            pitch_ratio: p.pitch_ratio.clamp(0.5, 2.0),
            speed_ratio: p.speed_ratio.clamp(0.25, 4.0),
            grain_len_out: (0.042 * bus_sr).max(256.0),
            grain_phi_a: 0.0,
            grain_phi_b: 0.5,
            grain_anchor_a: start_frame,
            grain_anchor_b: start_frame,
            fade_in_frames: (p.fade_in_ms.max(0.0) as f64 / 1000.0) * clip_sr,
            fade_out_frames: (p.fade_out_ms.max(0.0) as f64 / 1000.0) * clip_sr,
            attack_frames: ((p.attack_ms.max(0.5) as f64 / 1000.0) * bus_sr).max(1.0),
            release_frames: ((p.release_ms.max(1.0) as f64 / 1000.0) * bus_sr).max(1.0),
            loop_mode: p.loop_mode,
            channel_pair: p.channel_pair,
            solo_safe: p.solo_safe,
            loops_completed: 0,
            elapsed_output_frames: 0.0,
            paused: false,
            stopping: false,
            stop_progress: 0.0,
            stop_fade_frames: ((p.release_ms.max(1.0) as f64 / 1000.0) * bus_sr).max(1.0),
            stop_start_env: 1.0,
            last_env: 0.0,
            peak_l: 0.0,
            peak_r: 0.0,
            report_telemetry: p.report_telemetry,
        }
    }

    fn begin_stop(&mut self, fade_ms: Option<f32>, bus_sr: f64) {
        if self.stopping {
            return;
        }
        self.stopping = true;
        self.paused = false;
        self.stop_progress = 0.0;
        self.stop_start_env = self.last_env.max(0.001);
        self.stop_fade_frames = match fade_ms {
            Some(ms) => ((ms.max(1.0) as f64 / 1000.0) * bus_sr).max(1.0),
            None => self.release_frames,
        };
    }

    fn will_loop_again(&self) -> bool {
        match self.loop_mode {
            LoopMode::Off => false,
            LoopMode::Infinite => true,
            LoopMode::Count(n) => (self.loops_completed + 1) < n,
        }
    }
}

pub struct BusMixer {
    bus: BusId,
    bus_sr: f64,
    volume: f32,
    voices: Vec<ActiveVoice>,
    cmd_rx: Receiver<MixerCommand>,
    telemetry_tx: Sender<TelemetryEvent>,
    meters: Arc<BusSharedMeters>,
    frames_since_telemetry: usize,
    telemetry_interval_frames: usize,
    input_rx: Option<Receiver<(f32, f32)>>,
}

impl BusMixer {
    pub fn new(
        bus: BusId,
        bus_sr: u32,
        initial_volume: f32,
        cmd_rx: Receiver<MixerCommand>,
        telemetry_tx: Sender<TelemetryEvent>,
        meters: Arc<BusSharedMeters>,
        input_rx: Option<Receiver<(f32, f32)>>,
    ) -> Self {
        let sr = bus_sr.max(8_000) as f64;
        Self {
            bus,
            bus_sr: sr,
            volume: initial_volume.clamp(0.0, 2.0),
            voices: Vec::with_capacity(32),
            cmd_rx,
            telemetry_tx,
            meters,
            frames_since_telemetry: 0,
            telemetry_interval_frames: (sr / 45.0) as usize, // ~45 Hz smooth UI updates
            input_rx,
        }
    }

    pub fn process_interleaved(&mut self, out: &mut [f32], channels: usize) {
        self.drain_commands();

        let ch = channels.max(1);
        let frames = out.len() / ch;
        let mut bus_peak_l = 0.0_f32;
        let mut bus_peak_r = 0.0_f32;
        let mut finished: Vec<(String, VoiceGroup, bool)> = Vec::new();

        for f in 0..frames {
            let mut ch_sums = [0.0_f32; 8];

            // Optional live input passthrough into Ch 1-2
            if let Some(rx) = &self.input_rx {
                if let Ok((il, ir)) = rx.try_recv() {
                    ch_sums[0] += il;
                    ch_sums[1] += ir;
                }
            }

            let mut idx = 0;
            while idx < self.voices.len() {
                let v = &mut self.voices[idx];
                if v.paused {
                    v.peak_l = flush_denormal(v.peak_l * 0.96);
                    v.peak_r = flush_denormal(v.peak_r * 0.96);
                    idx += 1;
                    continue;
                }

                let clip_frames = v.clip.frame_count();
                if clip_frames == 0 || v.pos_frames >= v.end_frame {
                    if !v.stopping && v.will_loop_again() {
                        v.loops_completed += 1;
                        v.pos_frames = v.start_frame;
                        v.grain_anchor_a = v.start_frame;
                        v.grain_anchor_b = v.start_frame;
                    } else {
                        let natural = !v.stopping;
                        let removed = self.voices.swap_remove(idx);
                        if removed.report_telemetry {
                            finished.push((removed.voice_key, removed.group, natural));
                        }
                        continue;
                    }
                }

                // True sample playback + Dual-Window Hann Overlap-Add Pitch Shift (preserves speed!)
                let base_step = (v.clip.sample_rate as f64 / self.bus_sr) * (v.speed_ratio as f64);
                let (s_l, s_r) = if (v.pitch_ratio - 1.0).abs() < 1e-4 {
                    read_interpolated(&v.clip, v.pos_frames, clip_frames)
                } else {
                    let pitch_step = base_step * (v.pitch_ratio as f64);
                    let pos_a = (v.grain_anchor_a + v.grain_phi_a * v.grain_len_out * pitch_step)
                        .clamp(v.start_frame, (v.end_frame - 1.0).max(v.start_frame));
                    let pos_b = (v.grain_anchor_b + v.grain_phi_b * v.grain_len_out * pitch_step)
                        .clamp(v.start_frame, (v.end_frame - 1.0).max(v.start_frame));

                    let (la, ra) = read_interpolated(&v.clip, pos_a, clip_frames);
                    let (lb, rb) = read_interpolated(&v.clip, pos_b, clip_frames);

                    // Raised-cosine Hann windows shifted by 0.5 -> w_a + w_b == 1.0 identically!
                    let w_a = 0.5 * (1.0 - (std::f64::consts::TAU * v.grain_phi_a).cos()) as f32;
                    let w_b = 1.0 - w_a;

                    let d_phi = 1.0 / v.grain_len_out;
                    v.grain_phi_a += d_phi;
                    if v.grain_phi_a >= 1.0 {
                        v.grain_phi_a -= 1.0;
                        v.grain_anchor_a = v.pos_frames;
                    }
                    v.grain_phi_b += d_phi;
                    if v.grain_phi_b >= 1.0 {
                        v.grain_phi_b -= 1.0;
                        v.grain_anchor_b = v.pos_frames;
                    }

                    (la * w_a + lb * w_b, ra * w_a + rb * w_b)
                };

                // Envelope computation: Attack + Fade In + Fade Out + Stop Release
                let mut env = 1.0_f32;
                if v.elapsed_output_frames < v.attack_frames {
                    env *= (v.elapsed_output_frames / v.attack_frames) as f32;
                }

                let rel_pos = (v.pos_frames - v.start_frame).max(0.0);
                if v.fade_in_frames > 1.0 && v.loops_completed == 0 && rel_pos < v.fade_in_frames {
                    env *= (rel_pos / v.fade_in_frames) as f32;
                }

                let rem_pos = (v.end_frame - v.pos_frames).max(0.0);
                if v.fade_out_frames > 1.0 && !v.will_loop_again() && rem_pos < v.fade_out_frames {
                    env *= (rem_pos / v.fade_out_frames) as f32;
                }

                if v.stopping {
                    let t = (v.stop_progress / v.stop_fade_frames).clamp(0.0, 1.0) as f32;
                    env = v.stop_start_env * (1.0 - t);
                    v.stop_progress += 1.0;
                    if v.stop_progress >= v.stop_fade_frames {
                        let removed = self.voices.swap_remove(idx);
                        if removed.report_telemetry {
                            finished.push((removed.voice_key, removed.group, false));
                        }
                        continue;
                    }
                } else {
                    v.last_env = env;
                }

                let out_l = s_l * v.gain_l * env;
                let out_r = s_r * v.gain_r * env;

                // Route to requested stereo channel pair when device supports >2 channels
                let target_l = if ((v.channel_pair as usize) * 2 + 1) < ch && ((v.channel_pair as usize) * 2 + 1) < 8 {
                    (v.channel_pair as usize) * 2
                } else {
                    0
                };
                ch_sums[target_l] += out_l;
                ch_sums[target_l + 1] += out_r;

                let al = out_l.abs();
                let ar = out_r.abs();
                if al > v.peak_l {
                    v.peak_l = al;
                }
                if ar > v.peak_r {
                    v.peak_r = ar;
                }

                v.pos_frames += base_step;
                v.elapsed_output_frames += 1.0;
                idx += 1;
            }

            // Master bus volume + gentle soft clip safety limiter across all channels
            let base = f * ch;
            if ch == 1 {
                let mono = soft_limit((ch_sums[0] + ch_sums[1]) * 0.5 * self.volume);
                out[base] = mono;
                bus_peak_l = bus_peak_l.max(mono.abs());
                bus_peak_r = bus_peak_r.max(mono.abs());
            } else {
                for c in 0..ch {
                    let sample = if c < 8 {
                        soft_limit(ch_sums[c] * self.volume)
                    } else {
                        0.0
                    };
                    out[base + c] = sample;
                    if c % 2 == 0 {
                        bus_peak_l = bus_peak_l.max(sample.abs());
                    } else {
                        bus_peak_r = bus_peak_r.max(sample.abs());
                    }
                }
            }
        }

        // Smooth decay on bus meters with denormal flush-to-zero (prevents x86 subnormal slowdown!)
        let (prev_l, prev_r) = self.meters.load();
        let decay = 0.85_f32.powf((frames as f32 / 512.0).clamp(0.25, 4.0));
        self.meters.store(
            flush_denormal(bus_peak_l.max(prev_l * decay)),
            flush_denormal(bus_peak_r.max(prev_r * decay)),
        );

        for (voice_key, group, natural_end) in finished {
            let _ = self.telemetry_tx.try_send(TelemetryEvent::VoiceFinished {
                voice_key,
                group,
                natural_end,
            });
        }

        self.frames_since_telemetry += frames;
        if self.frames_since_telemetry >= self.telemetry_interval_frames {
            self.frames_since_telemetry = 0;
            if !self.voices.is_empty() {
                let mut snapshot = Vec::with_capacity(self.voices.len());
                for v in &mut self.voices {
                    if v.report_telemetry {
                        let clip_sr = v.clip.sample_rate.max(1) as f64;
                        let pos_ms = (v.pos_frames / clip_sr) * 1000.0;
                        let start_ms = (v.start_frame / clip_sr) * 1000.0;
                        let end_ms = (v.end_frame / clip_sr) * 1000.0;
                        let real_rem = ((end_ms - pos_ms).max(0.0)) / (v.speed_ratio as f64);
                        snapshot.push(VoiceTelemetry {
                            voice_key: v.voice_key.clone(),
                            group: v.group,
                            position_ms: pos_ms,
                            start_ms,
                            end_ms,
                            real_remaining_ms: real_rem,
                            peak_l: v.peak_l,
                            peak_r: v.peak_r,
                            paused: v.paused,
                            stopping: v.stopping,
                        });
                    }
                    v.peak_l = flush_denormal(v.peak_l * 0.65);
                    v.peak_r = flush_denormal(v.peak_r * 0.65);
                }
                let _ = self.telemetry_tx.try_send(TelemetryEvent::Snapshot {
                    bus: self.bus,
                    voices: snapshot,
                });
            }
        }
    }

    fn drain_commands(&mut self) {
        while let Ok(cmd) = self.cmd_rx.try_recv() {
            match cmd {
                MixerCommand::StartVoice(params) => {
                    if !params.allow_overlap {
                        // Gracefully stop any existing instance of the same voice key
                        for v in &mut self.voices {
                            if v.voice_key == params.voice_key {
                                v.begin_stop(Some(10.0), self.bus_sr);
                            }
                        }
                    }
                    self.voices
                        .push(ActiveVoice::from_params(params, self.bus_sr));
                }
                MixerCommand::TogglePause { voice_key } => {
                    for v in &mut self.voices {
                        if v.voice_key == voice_key && !v.stopping {
                            v.paused = !v.paused;
                        }
                    }
                }
                MixerCommand::StopVoice { voice_key, fade_ms } => {
                    for v in &mut self.voices {
                        if v.voice_key == voice_key {
                            v.begin_stop(fade_ms, self.bus_sr);
                        }
                    }
                }
                MixerCommand::StopGroup { group, fade_ms } => {
                    for v in &mut self.voices {
                        if v.group == group {
                            // `None` activates each voice's own individual Release time!
                            v.begin_stop(fade_ms, self.bus_sr);
                        }
                    }
                }
                MixerCommand::StopNonSoloSafe { except_voice_key } => {
                    for v in &mut self.voices {
                        if v.group == VoiceGroup::Pad
                            && !v.solo_safe
                            && v.voice_key != except_voice_key
                        {
                            // Activate each stopping sound's own Release time!
                            v.begin_stop(None, self.bus_sr);
                        }
                    }
                }
                MixerCommand::UpdateParams {
                    voice_key,
                    gain_db,
                    gain_l_db,
                    gain_r_db,
                    pitch_ratio,
                    speed_ratio,
                    loop_mode,
                } => {
                    let gl = db_to_linear(gain_db + gain_l_db);
                    let gr = db_to_linear(gain_db + gain_r_db);
                    for v in &mut self.voices {
                        if v.voice_key == voice_key {
                            v.gain_l = gl;
                            v.gain_r = gr;
                            v.pitch_ratio = pitch_ratio.clamp(0.5, 2.0);
                            v.speed_ratio = speed_ratio.clamp(0.25, 4.0);
                            v.loop_mode = loop_mode;
                        }
                    }
                }
                MixerCommand::SetBusVolume(vol) => {
                    self.volume = vol.clamp(0.0, 2.0);
                }
            }
        }
    }
}

#[inline]
fn read_interpolated(clip: &DecodedClip, pos_frames: f64, clip_frames: usize) -> (f32, f32) {
    let i0 = (pos_frames as usize).min(clip_frames - 1);
    let i1 = (i0 + 1).min(clip_frames - 1);
    let frac = (pos_frames - i0 as f64) as f32;
    let l = clip.samples_l[i0] * (1.0 - frac) + clip.samples_l[i1] * frac;
    let r = clip.samples_r[i0] * (1.0 - frac) + clip.samples_r[i1] * frac;
    (l, r)
}

#[inline]
fn flush_denormal(x: f32) -> f32 {
    if x.abs() < 1e-5 {
        0.0
    } else {
        x
    }
}

#[inline]
fn soft_limit(x: f32) -> f32 {
    if x.abs() <= 0.95 {
        x
    } else {
        x.signum() * (0.95 + 0.05 * ((x.abs() - 0.95) * 20.0).tanh())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::audio::decoder::build_clip;
    use crossbeam_channel::unbounded;

    #[test]
    fn test_mixer_plays_and_fades_cleanly() {
        let (cmd_tx, cmd_rx) = unbounded();
        let (tel_tx, _tel_rx) = unbounded();
        let meters = Arc::new(BusSharedMeters::new());
        let mut mixer = BusMixer::new(BusId::Main, 48000, 1.0, cmd_rx, tel_tx, meters, None);

        let clip = Arc::new(build_clip(
            48000,
            vec![0.5; 4800],
            vec![0.5; 4800],
        ));

        cmd_tx
            .send(MixerCommand::StartVoice(VoiceStartParams {
                voice_key: "p0".into(),
                group: VoiceGroup::Pad,
                clip,
                start_ms: 0.0,
                end_ms: None,
                gain_db: 0.0,
                gain_l_db: 0.0,
                gain_r_db: 0.0,
                pitch_ratio: 1.0,
                speed_ratio: 1.0,
                fade_in_ms: 0.0,
                fade_out_ms: 0.0,
                attack_ms: 1.0,
                release_ms: 10.0,
                loop_mode: LoopMode::Off,
                channel_pair: 0,
                solo_safe: false,
                allow_overlap: false,
                report_telemetry: true,
            }))
            .unwrap();

        let mut buf = vec![0.0_f32; 512 * 2];
        mixer.process_interleaved(&mut buf, 2);
        // After attack (~48 frames), amplitude should approach 0.5
        assert!((buf[200 * 2] - 0.5).abs() < 0.02);
    }

    #[test]
    fn test_solo_mode_uses_stopping_voice_release() {
        let (cmd_tx, cmd_rx) = unbounded();
        let (tel_tx, _tel_rx) = unbounded();
        let meters = Arc::new(BusSharedMeters::new());
        let mut mixer = BusMixer::new(BusId::Main, 48000, 1.0, cmd_rx, tel_tx, meters, None);

        let clip = Arc::new(build_clip(
            48000,
            vec![0.8; 48000],
            vec![0.8; 48000],
        ));

        // Voice A: release_ms = 500ms (24000 frames), not solo_safe
        cmd_tx
            .send(MixerCommand::StartVoice(VoiceStartParams {
                voice_key: "a".into(),
                group: VoiceGroup::Pad,
                clip: clip.clone(),
                start_ms: 0.0,
                end_ms: None,
                gain_db: 0.0,
                gain_l_db: 0.0,
                gain_r_db: 0.0,
                pitch_ratio: 1.0,
                speed_ratio: 1.0,
                fade_in_ms: 0.0,
                fade_out_ms: 0.0,
                attack_ms: 1.0,
                release_ms: 500.0,
                loop_mode: LoopMode::Off,
                channel_pair: 0,
                solo_safe: false,
                allow_overlap: false,
                report_telemetry: true,
            }))
            .unwrap();

        // Voice B: solo_safe = true
        cmd_tx
            .send(MixerCommand::StartVoice(VoiceStartParams {
                voice_key: "b".into(),
                group: VoiceGroup::Pad,
                clip,
                start_ms: 0.0,
                end_ms: None,
                gain_db: 0.0,
                gain_l_db: 0.0,
                gain_r_db: 0.0,
                pitch_ratio: 1.0,
                speed_ratio: 1.0,
                fade_in_ms: 0.0,
                fade_out_ms: 0.0,
                attack_ms: 1.0,
                release_ms: 50.0,
                loop_mode: LoopMode::Off,
                channel_pair: 0,
                solo_safe: true,
                allow_overlap: false,
                report_telemetry: true,
            }))
            .unwrap();

        let mut buf = vec![0.0_f32; 256 * 2];
        mixer.process_interleaved(&mut buf, 2);

        // Trigger SOLO from voice "c"
        cmd_tx
            .send(MixerCommand::StopNonSoloSafe {
                except_voice_key: "c".into(),
            })
            .unwrap();
        mixer.process_interleaved(&mut buf, 2);

        let va = mixer.voices.iter().find(|v| v.voice_key == "a").unwrap();
        let vb = mixer.voices.iter().find(|v| v.voice_key == "b").unwrap();
        assert!(va.stopping);
        assert!((va.stop_fade_frames - 24000.0).abs() < 1.0); // Uses voice A's 500ms release!
        assert!(!vb.stopping); // SOLO SAFE untouched!
    }

    #[test]
    fn test_true_pitch_shift_preserves_speed_and_shifts_frequency() {
        let sr = 48_000usize;
        let len = sr; // 1.0 second clip of 440 Hz sine
        let sine: Vec<f32> = (0..len)
            .map(|i| (std::f32::consts::TAU * 440.0 * (i as f32) / (sr as f32)).sin() * 0.6)
            .collect();
        let clip = Arc::new(build_clip(sr as u32, sine.clone(), sine));

        let (cmd_tx, cmd_rx) = unbounded();
        let (tel_tx, _tel_rx) = unbounded();
        let meters = Arc::new(BusSharedMeters::new());
        let mut mixer = BusMixer::new(BusId::Main, sr as u32, 1.0, cmd_rx, tel_tx, meters, None);

        // Shift +12 semitones (2.0x frequency = ~880 Hz), speed_ratio = 1.0 (still 1.0s duration!)
        cmd_tx
            .send(MixerCommand::StartVoice(VoiceStartParams {
                voice_key: "pitch".into(),
                group: VoiceGroup::Pad,
                clip,
                start_ms: 0.0,
                end_ms: None,
                gain_db: 0.0,
                gain_l_db: 0.0,
                gain_r_db: 0.0,
                pitch_ratio: 2.0,
                speed_ratio: 1.0,
                fade_in_ms: 0.0,
                fade_out_ms: 0.0,
                attack_ms: 1.0,
                release_ms: 10.0,
                loop_mode: LoopMode::Off,
                channel_pair: 0,
                solo_safe: false,
                allow_overlap: false,
                report_telemetry: true,
            }))
            .unwrap();

        let mut buf = vec![0.0_f32; (sr / 2) * 2]; // 0.5 seconds
        mixer.process_interleaved(&mut buf, 2);

        // Voice must STILL be playing at 0.5s (speed preserved = 1.0s duration!)
        assert_eq!(mixer.voices.len(), 1);
        assert!((mixer.voices[0].pos_frames - (sr as f64 * 0.5)).abs() < 4.0);

        // Count positive zero crossings in steady region (0.1s..0.4s = 0.3s) -> ~880 Hz => ~264 cycles
        let start = (sr as f32 * 0.1) as usize;
        let end = (sr as f32 * 0.4) as usize;
        let mut crossings = 0usize;
        for f in start..end {
            if buf[(f - 1) * 2] <= 0.0 && buf[f * 2] > 0.0 {
                crossings += 1;
            }
        }
        let est_hz = crossings as f32 / 0.3;
        assert!(est_hz > 800.0 && est_hz < 960.0, "expected ~880Hz, got {}", est_hz);
    }
}
