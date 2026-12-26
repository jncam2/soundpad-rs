use crate::model::config::Language;
use crate::model::pad::{MidiChannelMode, OutputRouting, PlaybackMode};
use crate::model::project::PlaylistMode;

/// Concise bilingual translator (`Es` = Español, `En` = English).
#[inline]
pub fn tr(lang: Language, es: &'static str, en: &'static str) -> &'static str {
    match lang {
        Language::Es => es,
        Language::En => en,
    }
}

pub fn playback_mode_label(lang: Language, m: PlaybackMode) -> &'static str {
    match (lang, m) {
        (Language::Es, PlaybackMode::PlayStop) => "REPRODUCIR-DETENER (Cinta)",
        (Language::Es, PlaybackMode::PlayRestart) => "REDISPARAR (Reiniciar)",
        (Language::Es, PlaybackMode::PlayPause) => "REPRODUCIR-PAUSA",
        (Language::Es, PlaybackMode::Hold) => "MANTENER (Pulsar)",
        (Language::Es, PlaybackMode::OneShot) => "SOLAPAR (One-Shot)",
        (Language::En, PlaybackMode::PlayStop) => "PLAY-STOP (Tape)",
        (Language::En, PlaybackMode::PlayRestart) => "RETRIGGER (Restart)",
        (Language::En, PlaybackMode::PlayPause) => "PLAY-PAUSE",
        (Language::En, PlaybackMode::Hold) => "HOLD (Push)",
        (Language::En, PlaybackMode::OneShot) => "ONE-SHOT (Overlap)",
    }
}

pub fn playback_mode_short(lang: Language, m: PlaybackMode) -> &'static str {
    match (lang, m) {
        (Language::Es, PlaybackMode::PlayStop) => "PLAY-STOP",
        (Language::Es, PlaybackMode::PlayRestart) => "REINIC",
        (Language::Es, PlaybackMode::PlayPause) => "PAUSA",
        (Language::Es, PlaybackMode::Hold) => "PULSAR",
        (Language::Es, PlaybackMode::OneShot) => "SOLAPAR",
        (Language::En, PlaybackMode::PlayStop) => "PLAY-STOP",
        (Language::En, PlaybackMode::PlayRestart) => "RETRIG",
        (Language::En, PlaybackMode::PlayPause) => "PAUSE",
        (Language::En, PlaybackMode::Hold) => "HOLD",
        (Language::En, PlaybackMode::OneShot) => "OVERLAP",
    }
}

pub fn output_routing_label(lang: Language, r: OutputRouting) -> &'static str {
    match (lang, r) {
        (Language::Es, OutputRouting::Main) => "Principal (Aire)",
        (Language::Es, OutputRouting::Monitor) => "Monitor (Cue)",
        (Language::Es, OutputRouting::Both) => "Principal + Monitor",
        (Language::Es, OutputRouting::Aux1) => "Auxiliar 1",
        (Language::Es, OutputRouting::Aux2) => "Auxiliar 2",
        (Language::En, OutputRouting::Main) => "Main (On Air)",
        (Language::En, OutputRouting::Monitor) => "Monitor (Cue)",
        (Language::En, OutputRouting::Both) => "Main + Monitor",
        (Language::En, OutputRouting::Aux1) => "Aux 1",
        (Language::En, OutputRouting::Aux2) => "Aux 2",
    }
}

pub fn playlist_mode_label(lang: Language, m: PlaylistMode) -> &'static str {
    match (lang, m) {
        (Language::Es, PlaylistMode::Sequential) => "Secuencial",
        (Language::Es, PlaylistMode::StopAfterEach) => "Pausar al terminar",
        (Language::Es, PlaylistMode::LoopAll) => "Repetir Lista",
        (Language::En, PlaylistMode::Sequential) => "Sequential",
        (Language::En, PlaylistMode::StopAfterEach) => "Stop After Each",
        (Language::En, PlaylistMode::LoopAll) => "Loop All",
    }
}

pub fn midi_channel_label(lang: Language, m: MidiChannelMode) -> String {
    match (lang, m) {
        (Language::Es, MidiChannelMode::Omni) => "Omni (Todos)".to_string(),
        (Language::Es, MidiChannelMode::Channel(c)) => format!("Canal {}", c + 1),
        (Language::En, MidiChannelMode::Omni) => "Omni (All)".to_string(),
        (Language::En, MidiChannelMode::Channel(c)) => format!("Channel {}", c + 1),
    }
}
