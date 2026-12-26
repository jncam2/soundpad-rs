use crate::audio::decoder::DecodedClip;
use crate::audio::mixer::{
    BusId, BusMixer, BusSharedMeters, MixerCommand, TelemetryEvent, VoiceGroup, VoiceStartParams,
    VoiceTelemetry,
};
use crate::audio::recorder::InputRecorder;
use crate::model::config::AudioDeviceConfig;
use crate::model::pad::{OutputRouting, PadConfig, PlaybackMode};
use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};
use crossbeam_channel::{bounded, unbounded, Receiver, Sender};
use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::Arc;

struct OutputBusHandle {
    _stream: cpal::Stream,
    device_name: String,
    sample_rate: u32,
    cmd_tx: Sender<MixerCommand>,
    meters: Arc<BusSharedMeters>,
}

pub struct AudioEngine {
    buses: HashMap<BusId, OutputBusHandle>,
    /// On-demand dedicated streams opened for tracks that select a specific Windows output device.
    custom_buses: HashMap<String, OutputBusHandle>,
    telemetry_tx: Sender<TelemetryEvent>,
    telemetry_rx: Receiver<TelemetryEvent>,
    pub active_voices: HashMap<String, VoiceTelemetry>,
    pub available_outputs: Vec<String>,
    pub available_inputs: Vec<String>,
    pub recorder: InputRecorder,
    pub last_error: Option<String>,
}

impl AudioEngine {
    pub fn new(cfg: &AudioDeviceConfig) -> Self {
        // Bounded telemetry channel prevents backlog spikes if UI pauses/minimizes!
        let (telemetry_tx, telemetry_rx) = bounded(96);
        let mut engine = Self {
            buses: HashMap::new(),
            custom_buses: HashMap::new(),
            telemetry_tx,
            telemetry_rx,
            active_voices: HashMap::new(),
            available_outputs: Vec::new(),
            available_inputs: Vec::new(),
            recorder: InputRecorder::new(),
            last_error: None,
        };
        engine.refresh_devices();
        engine.apply_config(cfg);
        engine
    }

    pub fn refresh_devices(&mut self) {
        let host = cpal::default_host();
        self.available_outputs = host
            .output_devices()
            .map(|devs| devs.filter_map(|d| d.name().ok()).collect())
            .unwrap_or_default();
        self.available_inputs = host
            .input_devices()
            .map(|devs| devs.filter_map(|d| d.name().ok()).collect())
            .unwrap_or_default();
    }

    pub fn apply_config(&mut self, cfg: &AudioDeviceConfig) {
        self.buses.clear();
        self.custom_buses.clear();
        self.active_voices.clear();
        self.last_error = None;

        // Input monitor channel -> routed into Monitor bus (or Main if no Monitor bus)
        let (mon_in_tx, mon_in_rx) = bounded::<(f32, f32)>(4096);
        let has_distinct_monitor = cfg.monitor_output.is_some()
            && cfg.monitor_output != cfg.main_output;

        let main_in_rx = if has_distinct_monitor {
            None
        } else {
            Some(mon_in_rx.clone())
        };
        let monitor_in_rx = if has_distinct_monitor {
            Some(mon_in_rx)
        } else {
            None
        };

        // 1. Main Output (falls back to system default output)
        match self.open_output_bus(
            BusId::Main,
            cfg.main_output.as_deref(),
            true,
            cfg.master_volume,
            main_in_rx,
        ) {
            Ok(Some(h)) => {
                self.buses.insert(BusId::Main, h);
            }
            Ok(None) => {}
            Err(e) => self.last_error = Some(e),
        }

        // 2. Monitor Output (only open second stream if distinct from Main)
        if has_distinct_monitor {
            match self.open_output_bus(
                BusId::Monitor,
                cfg.monitor_output.as_deref(),
                false,
                cfg.monitor_volume,
                monitor_in_rx,
            ) {
                Ok(Some(h)) => {
                    self.buses.insert(BusId::Monitor, h);
                }
                Ok(None) => {}
                Err(e) => self.last_error = Some(e),
            }
        }

        // 3. Aux 1 & Aux 2 optional independent outputs
        if let Some(name) = cfg.aux1_output.as_deref() {
            if let Ok(Some(h)) =
                self.open_output_bus(BusId::Aux1, Some(name), false, cfg.aux1_volume, None)
            {
                self.buses.insert(BusId::Aux1, h);
            }
        }
        if let Some(name) = cfg.aux2_output.as_deref() {
            if let Ok(Some(h)) =
                self.open_output_bus(BusId::Aux2, Some(name), false, cfg.aux2_volume, None)
            {
                self.buses.insert(BusId::Aux2, h);
            }
        }

        // 4. Optional Input device
        self.recorder
            .set_monitor_enabled(cfg.input_monitor_enabled);
        if let Err(e) = self
            .recorder
            .open(cfg.input_device.as_deref(), Some(mon_in_tx))
        {
            self.last_error = Some(e);
        }
    }

    fn open_output_bus(
        &self,
        bus: BusId,
        preferred_name: Option<&str>,
        fallback_default: bool,
        initial_volume: f32,
        input_rx: Option<Receiver<(f32, f32)>>,
    ) -> Result<Option<OutputBusHandle>, String> {
        let host = cpal::default_host();
        let device = if let Some(name) = preferred_name {
            host.output_devices()
                .ok()
                .and_then(|mut devs| devs.find(|d| d.name().ok().as_deref() == Some(name)))
                .or_else(|| {
                    if fallback_default {
                        host.default_output_device()
                    } else {
                        None
                    }
                })
        } else if fallback_default {
            host.default_output_device()
        } else {
            None
        };

        let Some(device) = device else {
            return if fallback_default {
                Err("No se encontró dispositivo de salida de audio".to_string())
            } else {
                Ok(None)
            };
        };

        let device_name = device.name().unwrap_or_else(|_| "Default Output".into());
        let config = device
            .default_output_config()
            .map_err(|e| format!("Error config salida '{}': {}", device_name, e))?;
        let sample_rate = config.sample_rate().0;
        let channels = config.channels() as usize;

        let (cmd_tx, cmd_rx) = unbounded();
        let meters = Arc::new(BusSharedMeters::new());
        let mut mixer = BusMixer::new(
            bus,
            sample_rate,
            initial_volume,
            cmd_rx,
            self.telemetry_tx.clone(),
            meters.clone(),
            input_rx,
        );

        let err_fn = move |err| log::error!("Audio output stream {:?} error: {}", bus, err);

        let stream = match config.sample_format() {
            cpal::SampleFormat::F32 => device.build_output_stream(
                &config.into(),
                move |data: &mut [f32], _| {
                    let _ = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
                        mixer.process_interleaved(data, channels);
                    }));
                },
                err_fn,
                None,
            ),
            cpal::SampleFormat::I16 => device.build_output_stream(
                &config.into(),
                move |data: &mut [i16], _| {
                    let mut tmp = vec![0.0_f32; data.len()];
                    let _ = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
                        mixer.process_interleaved(&mut tmp, channels);
                    }));
                    for (dst, &src) in data.iter_mut().zip(tmp.iter()) {
                        *dst = (src.clamp(-1.0, 1.0) * 32767.0) as i16;
                    }
                },
                err_fn,
                None,
            ),
            cpal::SampleFormat::U16 => device.build_output_stream(
                &config.into(),
                move |data: &mut [u16], _| {
                    let mut tmp = vec![0.0_f32; data.len()];
                    let _ = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
                        mixer.process_interleaved(&mut tmp, channels);
                    }));
                    for (dst, &src) in data.iter_mut().zip(tmp.iter()) {
                        *dst = ((src.clamp(-1.0, 1.0) * 0.5 + 0.5) * 65535.0) as u16;
                    }
                },
                err_fn,
                None,
            ),
            fmt => return Err(format!("Formato de salida no soportado: {:?}", fmt)),
        }
        .map_err(|e| format!("Error creando stream '{}': {}", device_name, e))?;

        stream
            .play()
            .map_err(|e| format!("Error iniciando stream '{}': {}", device_name, e))?;

        Ok(Some(OutputBusHandle {
            _stream: stream,
            device_name,
            sample_rate,
            cmd_tx,
            meters,
        }))
    }

    pub fn is_running(&self) -> bool {
        !self.buses.is_empty()
    }

    pub fn main_sample_rate(&self) -> u32 {
        self.buses
            .get(&BusId::Main)
            .map(|b| b.sample_rate)
            .unwrap_or(48_000)
    }

    pub fn bus_device_name(&self, bus: BusId) -> Option<&str> {
        self.buses.get(&bus).map(|b| b.device_name.as_str())
    }

    pub fn bus_meters(&self, bus: BusId) -> (f32, f32) {
        self.buses
            .get(&bus)
            .map(|b| b.meters.load())
            .unwrap_or((0.0, 0.0))
    }

    pub fn set_bus_volume(&self, bus: BusId, volume: f32) {
        if let Some(h) = self.buses.get(&bus) {
            let _ = h.cmd_tx.send(MixerCommand::SetBusVolume(volume));
        }
    }

    fn resolve_target_buses(&self, routing: OutputRouting) -> Vec<BusId> {
        let mut out = Vec::new();
        match routing {
            OutputRouting::Main => {
                if self.buses.contains_key(&BusId::Main) {
                    out.push(BusId::Main);
                }
            }
            OutputRouting::Monitor => {
                if self.buses.contains_key(&BusId::Monitor) {
                    out.push(BusId::Monitor);
                } else if self.buses.contains_key(&BusId::Main) {
                    out.push(BusId::Main);
                }
            }
            OutputRouting::Both => {
                if self.buses.contains_key(&BusId::Main) {
                    out.push(BusId::Main);
                }
                if self.buses.contains_key(&BusId::Monitor) {
                    out.push(BusId::Monitor);
                }
            }
            OutputRouting::Aux1 => {
                if self.buses.contains_key(&BusId::Aux1) {
                    out.push(BusId::Aux1);
                } else if self.buses.contains_key(&BusId::Main) {
                    out.push(BusId::Main);
                }
            }
            OutputRouting::Aux2 => {
                if self.buses.contains_key(&BusId::Aux2) {
                    out.push(BusId::Aux2);
                } else if self.buses.contains_key(&BusId::Main) {
                    out.push(BusId::Main);
                }
            }
        }
        out
    }

    fn ensure_custom_device_tx(&mut self, device_name: &str) -> Option<Sender<MixerCommand>> {
        // Reuse an already-open named bus if it points to the same physical/virtual device
        for h in self.buses.values() {
            if h.device_name == device_name {
                return Some(h.cmd_tx.clone());
            }
        }
        if let Some(h) = self.custom_buses.get(device_name) {
            return Some(h.cmd_tx.clone());
        }
        match self.open_output_bus(BusId::Aux2, Some(device_name), false, 1.0, None) {
            Ok(Some(h)) => {
                let tx = h.cmd_tx.clone();
                self.custom_buses.insert(device_name.to_string(), h);
                Some(tx)
            }
            Ok(None) => None,
            Err(e) => {
                self.last_error = Some(e);
                None
            }
        }
    }

    fn all_cmd_senders(&self) -> Vec<Sender<MixerCommand>> {
        let mut out: Vec<Sender<MixerCommand>> =
            self.buses.values().map(|b| b.cmd_tx.clone()).collect();
        out.extend(self.custom_buses.values().map(|b| b.cmd_tx.clone()));
        out
    }

    /// Triggers a pad/track and returns `true` if a new voice was started (not paused/stopped).
    #[allow(clippy::too_many_arguments)]
    pub fn trigger_pad(
        &mut self,
        voice_key: &str,
        group: VoiceGroup,
        pad: &PadConfig,
        clip: Arc<DecodedClip>,
        extra_gain_db: f32,
        override_routing: Option<OutputRouting>,
        override_device: Option<&str>,
        override_channel_pair: Option<u8>,
        fade_in_override_ms: Option<f32>,
    ) -> bool {
        let is_active = self.active_voices.contains_key(voice_key);
        let is_stopping = self
            .active_voices
            .get(voice_key)
            .map(|v| v.stopping)
            .unwrap_or(false);

        match pad.playback_mode {
            PlaybackMode::PlayStop if is_active && !is_stopping => {
                self.stop_voice(voice_key, Some(pad.release_ms));
                return false;
            }
            PlaybackMode::PlayPause if is_active && !is_stopping => {
                for tx in self.all_cmd_senders() {
                    let _ = tx.send(MixerCommand::TogglePause {
                        voice_key: voice_key.to_string(),
                    });
                }
                return false;
            }
            _ => {}
        }

        // Resolve target command senders (Master Playlist override_device > pad.output_device > Bus routing)
        let mut senders: Vec<Sender<MixerCommand>> = Vec::new();
        let mut used_monitor = false;

        let chosen_dev = override_device.or(if override_routing.is_none() {
            pad.output_device.as_deref()
        } else {
            None
        });

        if let Some(dev_name) = chosen_dev {
            if let Some(tx) = self.ensure_custom_device_tx(dev_name) {
                senders.push(tx);
                if self.buses.get(&BusId::Monitor).map(|b| b.device_name.as_str())
                    == Some(dev_name)
                {
                    used_monitor = true;
                }
            }
        }

        if senders.is_empty() {
            let routing = override_routing.unwrap_or(pad.routing);
            for bus_id in self.resolve_target_buses(routing) {
                if bus_id == BusId::Monitor {
                    used_monitor = true;
                }
                if let Some(bus) = self.buses.get(&bus_id) {
                    senders.push(bus.cmd_tx.clone());
                }
            }
        }

        // If Monitoring is enabled on this pad, also send a copy to Monitor/Cue bus
        if pad.monitoring_enabled && !used_monitor {
            if let Some(mon_bus) = self.buses.get(&BusId::Monitor) {
                senders.push(mon_bus.cmd_tx.clone());
            }
        }

        let allow_overlap = pad.playback_mode == PlaybackMode::OneShot;
        let eff_l = pad.effective_gain_l_db();
        let eff_r = pad.effective_gain_r_db();
        let ch_pair = override_channel_pair.unwrap_or(pad.output_channel_pair);
        // If clip is a Hybrid Streaming head-only clip, spawn ONE shared wait-free TailStream!
        let tail = clip.spawn_tail_stream();

        for (i, tx) in senders.into_iter().enumerate() {
            let _ = tx.send(MixerCommand::StartVoice(VoiceStartParams {
                voice_key: voice_key.to_string(),
                group,
                clip: clip.clone(),
                tail: tail.clone(),
                start_ms: pad.start_ms,
                end_ms: pad.end_ms,
                start_position_ms: pad.start_position_ms,
                gain_db: pad.gain_db + extra_gain_db,
                gain_l_db: eff_l,
                gain_r_db: eff_r,
                pitch_ratio: pad.pitch_ratio,
                speed_ratio: pad.speed_ratio,
                fade_in_ms: fade_in_override_ms.unwrap_or(pad.fade_in_ms),
                fade_out_ms: pad.fade_out_ms,
                attack_ms: pad.attack_ms,
                release_ms: pad.release_ms,
                loop_mode: pad.loop_mode,
                channel_pair: ch_pair,
                solo_safe: pad.solo_safe,
                allow_overlap,
                report_telemetry: i == 0,
            }));
        }
        true
    }

    pub fn preview_clip(
        &mut self,
        voice_key: &str,
        pad: &PadConfig,
        clip: Arc<DecodedClip>,
        start_ms_override: Option<f64>,
        routing: OutputRouting,
    ) {
        let targets = self.resolve_target_buses(routing);
        let eff_l = pad.effective_gain_l_db();
        let eff_r = pad.effective_gain_r_db();
        let entry_pos = start_ms_override.unwrap_or(pad.start_position_ms.max(pad.start_ms));
        let tail = clip.spawn_tail_stream();
        for (i, bus_id) in targets.into_iter().enumerate() {
            if let Some(bus) = self.buses.get(&bus_id) {
                let _ = bus.cmd_tx.send(MixerCommand::StartVoice(VoiceStartParams {
                    voice_key: voice_key.to_string(),
                    group: VoiceGroup::Preview,
                    clip: clip.clone(),
                    tail: tail.clone(),
                    start_ms: pad.start_ms,
                    end_ms: pad.end_ms,
                    start_position_ms: entry_pos,
                    gain_db: pad.gain_db,
                    gain_l_db: eff_l,
                    gain_r_db: eff_r,
                    pitch_ratio: pad.pitch_ratio,
                    speed_ratio: pad.speed_ratio,
                    fade_in_ms: pad.fade_in_ms,
                    fade_out_ms: pad.fade_out_ms,
                    attack_ms: pad.attack_ms,
                    release_ms: pad.release_ms,
                    loop_mode: pad.loop_mode,
                    channel_pair: pad.output_channel_pair,
                    solo_safe: true,
                    allow_overlap: false,
                    report_telemetry: i == 0,
                }));
            }
        }
    }

    pub fn stop_voice(&self, voice_key: &str, fade_ms: Option<f32>) {
        for tx in self.all_cmd_senders() {
            let _ = tx.send(MixerCommand::StopVoice {
                voice_key: voice_key.to_string(),
                fade_ms,
            });
        }
    }

    pub fn stop_group(&self, group: VoiceGroup, fade_ms: Option<f32>) {
        for tx in self.all_cmd_senders() {
            let _ = tx.send(MixerCommand::StopGroup { group, fade_ms });
        }
    }

    pub fn stop_non_solo_safe(&self, except_voice_key: &str) {
        for tx in self.all_cmd_senders() {
            let _ = tx.send(MixerCommand::StopNonSoloSafe {
                except_voice_key: except_voice_key.to_string(),
            });
        }
    }

    pub fn stop_all_pads_except(&self, except_voice_key: &str) {
        for tx in self.all_cmd_senders() {
            let _ = tx.send(MixerCommand::StopAllPadsExcept {
                except_voice_key: except_voice_key.to_string(),
            });
        }
    }

    /// Atomically swaps two voice keys across all audio buses & active telemetry (fixes moving a playing pad!).
    pub fn swap_voice_keys(&mut self, key_a: &str, key_b: &str) {
        for tx in self.all_cmd_senders() {
            let _ = tx.send(MixerCommand::SwapVoiceKeys {
                key_a: key_a.to_string(),
                key_b: key_b.to_string(),
            });
        }
        let va = self.active_voices.remove(key_a);
        let vb = self.active_voices.remove(key_b);
        if let Some(mut v) = va {
            v.voice_key = key_b.to_string();
            self.active_voices.insert(key_b.to_string(), v);
        }
        if let Some(mut v) = vb {
            v.voice_key = key_a.to_string();
            self.active_voices.insert(key_a.to_string(), v);
        }
    }

    pub fn update_live_params(&self, voice_key: &str, pad: &PadConfig) {
        let eff_l = pad.effective_gain_l_db();
        let eff_r = pad.effective_gain_r_db();
        for tx in self.all_cmd_senders() {
            let _ = tx.send(MixerCommand::UpdateParams {
                voice_key: voice_key.to_string(),
                gain_db: pad.gain_db,
                gain_l_db: eff_l,
                gain_r_db: eff_r,
                pitch_ratio: pad.pitch_ratio,
                speed_ratio: pad.speed_ratio,
                loop_mode: pad.loop_mode,
            });
        }
    }

    pub fn save_recording(&self, dest: PathBuf) -> Result<PathBuf, String> {
        self.recorder.stop_and_save(dest)
    }

    /// Drains audio telemetry and returns `(voice_key, group, natural_end)` events for finished voices.
    pub fn poll_telemetry(&mut self) -> Vec<(String, VoiceGroup, bool)> {
        let mut finished = Vec::new();
        let mut bus_snapshots: HashMap<BusId, Vec<VoiceTelemetry>> = HashMap::new();
        let mut finished_keys: Vec<String> = Vec::new();

        while let Ok(ev) = self.telemetry_rx.try_recv() {
            match ev {
                TelemetryEvent::Snapshot { bus, voices } => {
                    bus_snapshots.insert(bus, voices);
                }
                TelemetryEvent::VoiceFinished {
                    voice_key,
                    group,
                    natural_end,
                } => {
                    finished_keys.push(voice_key.clone());
                    finished.push((voice_key, group, natural_end));
                }
            }
        }

        if !bus_snapshots.is_empty() {
            for (_bus, list) in bus_snapshots {
                for vt in list {
                    self.active_voices.insert(vt.voice_key.clone(), vt);
                }
            }
        }
        // Always apply VoiceFinished AFTER snapshots so no stale snapshot resurrects a finished voice!
        for k in finished_keys {
            self.active_voices.remove(&k);
        }

        finished
    }

    pub fn playing_count(&self) -> usize {
        self.active_voices
            .values()
            .filter(|v| !v.paused && v.group != VoiceGroup::Preview)
            .count()
    }
}
