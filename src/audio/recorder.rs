use crate::audio::mixer::BusSharedMeters;
use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};
use crossbeam_channel::Sender;
use hound::{SampleFormat, WavSpec, WavWriter};
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};

pub struct InputRecorder {
    _stream: Option<cpal::Stream>,
    pub device_name: Option<String>,
    pub sample_rate: u32,
    pub meters: Arc<BusSharedMeters>,
    monitor_enabled: Arc<AtomicBool>,
    recording: Arc<AtomicBool>,
    rec_buffer: Arc<Mutex<Vec<(f32, f32)>>>,
}

impl InputRecorder {
    pub fn new() -> Self {
        Self {
            _stream: None,
            device_name: None,
            sample_rate: 48_000,
            meters: Arc::new(BusSharedMeters::new()),
            monitor_enabled: Arc::new(AtomicBool::new(false)),
            recording: Arc::new(AtomicBool::new(false)),
            rec_buffer: Arc::new(Mutex::new(Vec::new())),
        }
    }

    pub fn set_monitor_enabled(&self, enabled: bool) {
        self.monitor_enabled.store(enabled, Ordering::Relaxed);
    }

    pub fn is_recording(&self) -> bool {
        self.recording.load(Ordering::Relaxed)
    }

    pub fn start_recording(&self) {
        if let Ok(mut buf) = self.rec_buffer.lock() {
            buf.clear();
        }
        self.recording.store(true, Ordering::Relaxed);
    }

    pub fn stop_and_save(&self, dest_path: PathBuf) -> Result<PathBuf, String> {
        self.recording.store(false, Ordering::Relaxed);
        let samples = {
            let mut buf = self
                .rec_buffer
                .lock()
                .map_err(|_| "Error leyendo buffer de grabación".to_string())?;
            std::mem::take(&mut *buf)
        };
        if samples.is_empty() {
            return Err("No se capturó audio de entrada".to_string());
        }
        if let Some(parent) = dest_path.parent() {
            std::fs::create_dir_all(parent)
                .map_err(|e| format!("No se pudo crear carpeta de grabaciones: {}", e))?;
        }
        let spec = WavSpec {
            channels: 2,
            sample_rate: self.sample_rate,
            bits_per_sample: 32,
            sample_format: SampleFormat::Float,
        };
        let mut writer = WavWriter::create(&dest_path, spec)
            .map_err(|e| format!("Error creando WAV: {}", e))?;
        for (l, r) in samples {
            writer
                .write_sample(l)
                .map_err(|e| format!("Error escribiendo muestra: {}", e))?;
            writer
                .write_sample(r)
                .map_err(|e| format!("Error escribiendo muestra: {}", e))?;
        }
        writer
            .finalize()
            .map_err(|e| format!("Error cerrando WAV: {}", e))?;
        Ok(dest_path)
    }

    pub fn open(
        &mut self,
        preferred_name: Option<&str>,
        monitor_tx: Option<Sender<(f32, f32)>>,
    ) -> Result<(), String> {
        self._stream = None;
        self.device_name = None;

        let Some(name) = preferred_name else {
            return Ok(());
        };
        let host = cpal::default_host();
        let device = host
            .input_devices()
            .map_err(|e| format!("Error listando entradas: {}", e))?
            .find(|d| d.name().ok().as_deref() == Some(name))
            .ok_or_else(|| format!("Entrada '{}' no encontrada", name))?;

        let config = device
            .default_input_config()
            .map_err(|e| format!("Sin configuración de entrada: {}", e))?;
        let channels = config.channels() as usize;
        let sample_rate = config.sample_rate().0;
        let meters = self.meters.clone();
        let mon_flag = self.monitor_enabled.clone();
        let rec_flag = self.recording.clone();
        let rec_buf = self.rec_buffer.clone();

        let process = move |samples: &[f32]| {
            let ch = channels.max(1);
            let mut pl = 0.0_f32;
            let mut pr = 0.0_f32;
            let do_mon = mon_flag.load(Ordering::Relaxed);
            let do_rec = rec_flag.load(Ordering::Relaxed);
            let mut local_rec = if do_rec {
                Vec::with_capacity(samples.len() / ch)
            } else {
                Vec::new()
            };

            for frame in samples.chunks_exact(ch) {
                let l = frame[0];
                let r = if ch > 1 { frame[1] } else { frame[0] };
                pl = pl.max(l.abs());
                pr = pr.max(r.abs());
                if do_mon {
                    if let Some(tx) = &monitor_tx {
                        let _ = tx.try_send((l, r));
                    }
                }
                if do_rec {
                    local_rec.push((l, r));
                }
            }
            if do_rec && !local_rec.is_empty() {
                if let Ok(mut guard) = rec_buf.try_lock() {
                    guard.extend_from_slice(&local_rec);
                }
            }
            let (old_l, old_r) = meters.load();
            let nl = pl.max(old_l * 0.8);
            let nr = pr.max(old_r * 0.8);
            meters.store(
                if nl < 1e-5 { 0.0 } else { nl },
                if nr < 1e-5 { 0.0 } else { nr },
            );
        };

        let err_fn = |err| log::error!("Input stream error: {}", err);
        let stream = match config.sample_format() {
            cpal::SampleFormat::F32 => device.build_input_stream(
                &config.into(),
                move |data: &[f32], _| process(data),
                err_fn,
                None,
            ),
            cpal::SampleFormat::I16 => device.build_input_stream(
                &config.into(),
                move |data: &[i16], _| {
                    let conv: Vec<f32> = data.iter().map(|&s| s as f32 / 32768.0).collect();
                    process(&conv);
                },
                err_fn,
                None,
            ),
            cpal::SampleFormat::U16 => device.build_input_stream(
                &config.into(),
                move |data: &[u16], _| {
                    let conv: Vec<f32> =
                        data.iter().map(|&s| (s as f32 / 32768.0) - 1.0).collect();
                    process(&conv);
                },
                err_fn,
                None,
            ),
            fmt => return Err(format!("Formato de entrada no soportado: {:?}", fmt)),
        }
        .map_err(|e| format!("Error abriendo entrada: {}", e))?;

        stream
            .play()
            .map_err(|e| format!("Error iniciando entrada: {}", e))?;
        self._stream = Some(stream);
        self.device_name = Some(name.to_string());
        self.sample_rate = sample_rate;
        Ok(())
    }
}
