use serde::{Deserialize, Serialize};
use std::path::PathBuf;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
pub enum PlaybackMode {
    #[default]
    PlayStop,
    PlayRestart,
    PlayPause,
    Hold,
    OneShot,
}

impl PlaybackMode {
    pub const ALL: [PlaybackMode; 5] = [
        PlaybackMode::PlayStop,
        PlaybackMode::PlayRestart,
        PlaybackMode::PlayPause,
        PlaybackMode::Hold,
        PlaybackMode::OneShot,
    ];

    #[allow(dead_code)]
    pub fn label(&self) -> &'static str {
        match self {
            PlaybackMode::PlayStop => "PLAY-STOP (Tape)",
            PlaybackMode::PlayRestart => "RETRIGGER (Restart)",
            PlaybackMode::PlayPause => "PLAY-PAUSE",
            PlaybackMode::Hold => "HOLD (Push)",
            PlaybackMode::OneShot => "ONE-SHOT (Overlap)",
        }
    }

    #[allow(dead_code)]
    pub fn short_label(&self) -> &'static str {
        match self {
            PlaybackMode::PlayStop => "PLAY-STOP",
            PlaybackMode::PlayRestart => "RETRIG",
            PlaybackMode::PlayPause => "PAUSE",
            PlaybackMode::Hold => "HOLD",
            PlaybackMode::OneShot => "OVERLAP",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
pub enum LoopMode {
    #[default]
    Off,
    Infinite,
    Count(u32),
}

impl LoopMode {
    #[allow(dead_code)]
    pub fn label(&self) -> String {
        match self {
            LoopMode::Off => "OFF".to_string(),
            LoopMode::Infinite => "LOOP ∞".to_string(),
            LoopMode::Count(n) => format!("LOOP ×{}", n),
        }
    }
}

/// Action triggered automatically when a non-looping Pad finishes naturally.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
pub enum PadNextAction {
    #[default]
    None,
    PlayPad { page: usize, slot: usize },
    PlayPlaylist(usize),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, Default)]
pub enum OutputRouting {
    #[default]
    Main,
    Monitor,
    Both,
    Aux1,
    Aux2,
}

impl OutputRouting {
    pub const ALL: [OutputRouting; 5] = [
        OutputRouting::Main,
        OutputRouting::Monitor,
        OutputRouting::Both,
        OutputRouting::Aux1,
        OutputRouting::Aux2,
    ];

    #[allow(dead_code)]
    pub fn label(&self) -> &'static str {
        match self {
            OutputRouting::Main => "Main (Aire)",
            OutputRouting::Monitor => "Monitor (Cue)",
            OutputRouting::Both => "Main + Monitor",
            OutputRouting::Aux1 => "Aux 1",
            OutputRouting::Aux2 => "Aux 2",
        }
    }

    #[allow(dead_code)]
    pub fn short_label(&self) -> &'static str {
        match self {
            OutputRouting::Main => "MAIN",
            OutputRouting::Monitor => "CUE",
            OutputRouting::Both => "M+C",
            OutputRouting::Aux1 => "AUX1",
            OutputRouting::Aux2 => "AUX2",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum MidiBindingKind {
    Note(u8),
    ControlChange(u8),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, Default)]
pub enum MidiChannelMode {
    #[default]
    Omni,
    Channel(u8),
}

impl MidiChannelMode {
    #[allow(dead_code)]
    pub fn label(&self) -> String {
        match self {
            MidiChannelMode::Omni => "Omni (Todos)".to_string(),
            MidiChannelMode::Channel(c) => format!("Canal {}", c + 1),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct MidiBinding {
    pub channel: u8,
    pub kind: MidiBindingKind,
}

impl MidiBinding {
    pub fn display(&self) -> String {
        match self.kind {
            MidiBindingKind::Note(n) => format!("CH{} Note {}", self.channel + 1, n),
            MidiBindingKind::ControlChange(cc) => format!("CH{} CC {}", self.channel + 1, cc),
        }
    }

    pub fn matches(&self, incoming: MidiBinding, mode: MidiChannelMode) -> bool {
        if self.kind != incoming.kind {
            return false;
        }
        match mode {
            MidiChannelMode::Omni => true,
            MidiChannelMode::Channel(ch) => incoming.channel == ch,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct HotkeyBinding {
    pub ctrl: bool,
    pub alt: bool,
    pub shift: bool,
    pub key: String,
}

impl HotkeyBinding {
    pub fn display(&self) -> String {
        let mut parts = Vec::new();
        if self.ctrl {
            parts.push("Ctrl");
        }
        if self.alt {
            parts.push("Alt");
        }
        if self.shift {
            parts.push("Shift");
        }
        parts.push(self.key.as_str());
        parts.join("+")
    }
}

pub const PAD_PALETTE: [[u8; 3]; 10] = [
    [59, 130, 246],  // Studio Blue
    [16, 185, 129],  // Emerald
    [245, 158, 11],  // Amber
    [239, 68, 68],   // Crimson
    [168, 85, 247],  // Violet
    [6, 182, 212],   // Cyan
    [236, 72, 153],  // Rose
    [132, 204, 22],  // Lime
    [249, 115, 22],  // Orange
    [100, 116, 139], // Slate
];

fn default_true() -> bool {
    true
}

fn default_one() -> f32 {
    1.0
}

fn default_channel_gains() -> [f32; 8] {
    [0.0; 8]
}

fn default_monitoring_channels() -> [bool; 8] {
    [true, true, false, false, false, false, false, false]
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PadConfig {
    pub id: String,
    pub audio_path: Option<PathBuf>,
    pub name: String,
    pub sub_name: String,
    pub color: [u8; 3],
    pub start_ms: f64,
    pub end_ms: Option<f64>,
    /// Non-destructive entry point: starts playback here on first pass, while Loop still wraps to `start_ms`!
    #[serde(default)]
    pub start_position_ms: f64,
    pub gain_db: f32,
    pub gain_l_db: f32,
    pub gain_r_db: f32,
    #[serde(default = "default_channel_gains")]
    pub channel_gains_db: [f32; 8],
    /// Musical pitch transposition ratio (changes pitch WITHOUT changing playback speed!).
    pub pitch_ratio: f32,
    /// Independent playback speed/tempo ratio (1.0 = normal speed).
    #[serde(default = "default_one")]
    pub speed_ratio: f32,
    pub fade_in_ms: f32,
    pub fade_out_ms: f32,
    pub attack_ms: f32,
    pub release_ms: f32,
    pub playback_mode: PlaybackMode,
    pub loop_mode: LoopMode,
    pub routing: OutputRouting,
    /// Optional direct Windows output device name override for this specific track.
    #[serde(default)]
    pub output_device: Option<String>,
    /// Output stereo channel pair offset (0 = Ch 1-2, 1 = Ch 3-4, 2 = Ch 5-6, 3 = Ch 7-8).
    #[serde(default)]
    pub output_channel_pair: u8,
    /// Send a copy to the Monitor/Cue bus when triggered.
    #[serde(default)]
    pub monitoring_enabled: bool,
    /// Which of the 8 monitoring channels (001..008) are enabled.
    #[serde(default = "default_monitoring_channels")]
    pub monitoring_channels: [bool; 8],
    pub midi: Option<MidiBinding>,
    #[serde(default = "default_true")]
    pub midi_enabled: bool,
    #[serde(default)]
    pub midi_channel_mode: MidiChannelMode,
    #[serde(default)]
    pub midi_need_armed: bool,
    #[serde(default)]
    pub armed: bool,
    /// SOLO MODE: stops all other non-SOLO-SAFE pads when triggered.
    #[serde(default)]
    pub solo_mode: bool,
    /// SOLO SAFE: never stopped by another pad's SOLO MODE.
    #[serde(default)]
    pub solo_safe: bool,
    /// PLAYLIST PLAY: triggers Playlist Play (on pad end or start depending on `playlist_play_on_end`).
    #[serde(default)]
    pub timeline_play: bool,
    /// Which playlist to start (`0` = Playlist 1, `1` = Playlist 2).
    #[serde(default)]
    pub playlist_play_target: u8,
    /// When true (default), triggers Playlist Play when this pad finishes naturally; when false, on pad start.
    #[serde(default = "default_true")]
    pub playlist_play_on_end: bool,
    /// PLAYLIST STOP: stops active Playlists (with Release) when this pad starts.
    #[serde(default)]
    pub timeline_stop: bool,
    /// Next pad or playlist to trigger automatically when this pad finishes naturally (only when Loop is OFF).
    #[serde(default)]
    pub next_on_end: PadNextAction,
    /// Optional Streamer.bot Action name/ID to trigger when this pad starts.
    #[serde(default)]
    pub sb_action_on_start: Option<String>,
    /// Optional Streamer.bot Action name/ID to trigger when this pad finishes naturally.
    #[serde(default)]
    pub sb_action_on_end: Option<String>,
    /// BIG DISPLAY: render pad title in large bold font.
    #[serde(default)]
    pub big_display: bool,
    /// Custom title font size in px (0.0 = auto default 18px, or 24px with BIG DISPLAY).
    #[serde(default)]
    pub font_size: f32,
    /// Optional reference image displayed inside the pad card.
    #[serde(default)]
    pub image_path: Option<PathBuf>,
    /// Scheduled wall-clock timer enabled for this pad.
    #[serde(default)]
    pub timer_enabled: bool,
    /// Start time of day in seconds since midnight (0..86399).
    #[serde(default)]
    pub timer_start_secs: Option<u32>,
    /// Optional end/stop time of day in seconds since midnight (0..86399).
    #[serde(default)]
    pub timer_end_secs: Option<u32>,
    /// When true, triggering via timer stops any active pads & playlists using their own Release.
    #[serde(default = "default_true")]
    pub timer_stop_others: bool,
    /// Playlist Control: stop playlist when this sound ends.
    #[serde(default)]
    pub playlist_stop_at_end: bool,
    /// Playlist Control: loop playlist from start of block when this sound ends.
    #[serde(default)]
    pub playlist_loop_at_end: bool,
    /// Playlist Control: cross-fade into next sound `release_ms` before end.
    #[serde(default)]
    pub playlist_crossfade_next: bool,
    pub hotkey: Option<HotkeyBinding>,
}

impl PadConfig {
    pub fn empty(id: impl Into<String>, palette_idx: usize) -> Self {
        Self {
            id: id.into(),
            audio_path: None,
            name: String::new(),
            sub_name: String::new(),
            color: PAD_PALETTE[palette_idx % PAD_PALETTE.len()],
            start_ms: 0.0,
            end_ms: None,
            start_position_ms: 0.0,
            gain_db: 0.0,
            gain_l_db: 0.0,
            gain_r_db: 0.0,
            channel_gains_db: [0.0; 8],
            pitch_ratio: 1.0,
            speed_ratio: 1.0,
            fade_in_ms: 0.0,
            fade_out_ms: 0.0,
            attack_ms: 1.0,
            release_ms: 50.0,
            playback_mode: PlaybackMode::PlayStop,
            loop_mode: LoopMode::Off,
            routing: OutputRouting::Main,
            output_device: None,
            output_channel_pair: 0,
            monitoring_enabled: false,
            monitoring_channels: default_monitoring_channels(),
            midi: None,
            midi_enabled: true,
            midi_channel_mode: MidiChannelMode::Omni,
            midi_need_armed: false,
            armed: false,
            solo_mode: false,
            solo_safe: false,
            timeline_play: false,
            playlist_play_target: 0,
            playlist_play_on_end: true,
            timeline_stop: false,
            next_on_end: PadNextAction::None,
            sb_action_on_start: None,
            sb_action_on_end: None,
            big_display: false,
            font_size: 0.0,
            image_path: None,
            timer_enabled: false,
            timer_start_secs: None,
            timer_end_secs: None,
            timer_stop_others: true,
            playlist_stop_at_end: false,
            playlist_loop_at_end: false,
            playlist_crossfade_next: false,
            hotkey: None,
        }
    }

    pub fn effective_gain_l_db(&self) -> f32 {
        let ch_idx = ((self.output_channel_pair as usize) * 2).min(6);
        self.gain_l_db + self.channel_gains_db[ch_idx]
    }

    pub fn effective_gain_r_db(&self) -> f32 {
        let ch_idx = ((self.output_channel_pair as usize) * 2 + 1).min(7);
        self.gain_r_db + self.channel_gains_db[ch_idx]
    }

    pub fn routing_badge(&self) -> String {
        if let Some(dev) = &self.output_device {
            let short: String = dev.chars().take(10).collect();
            if self.output_channel_pair > 0 {
                let c1 = self.output_channel_pair * 2 + 1;
                format!("{} {}-{}", short, c1, c1 + 1)
            } else {
                short
            }
        } else if self.output_channel_pair > 0 {
            let c1 = self.output_channel_pair * 2 + 1;
            format!("{} {}-{}", self.routing.short_label(), c1, c1 + 1)
        } else {
            self.routing.short_label().to_string()
        }
    }

    pub fn is_empty(&self) -> bool {
        self.audio_path.is_none()
    }

    pub fn clear(&mut self) {
        self.audio_path = None;
        self.name.clear();
        self.sub_name.clear();
        self.start_ms = 0.0;
        self.end_ms = None;
        self.start_position_ms = 0.0;
        self.gain_db = 0.0;
        self.gain_l_db = 0.0;
        self.gain_r_db = 0.0;
        self.pitch_ratio = 1.0;
        self.speed_ratio = 1.0;
        self.fade_in_ms = 0.0;
        self.fade_out_ms = 0.0;
        self.attack_ms = 1.0;
        self.release_ms = 50.0;
        self.playback_mode = PlaybackMode::PlayStop;
        self.loop_mode = LoopMode::Off;
        self.image_path = None;
        self.timer_enabled = false;
        self.timer_start_secs = None;
        self.timer_end_secs = None;
        self.next_on_end = PadNextAction::None;
        self.sb_action_on_start = None;
        self.sb_action_on_end = None;
    }

    pub fn assign_file(&mut self, path: PathBuf) {
        let filename = path
            .file_name()
            .and_then(|s| s.to_str())
            .unwrap_or("Audio")
            .to_string();
        self.audio_path = Some(path);
        self.name = filename;
        self.start_ms = 0.0;
        self.end_ms = None;
        self.start_position_ms = 0.0;
        self.gain_db = 0.0;
        self.gain_l_db = 0.0;
        self.gain_r_db = 0.0;
        self.pitch_ratio = 1.0;
        self.speed_ratio = 1.0;
        self.fade_in_ms = 0.0;
        self.fade_out_ms = 0.0;
    }

    pub fn display_title(&self) -> String {
        if !self.name.is_empty() {
            self.name.clone()
        } else if let Some(p) = &self.audio_path {
            p.file_name()
                .and_then(|s| s.to_str())
                .unwrap_or("Sin nombre")
                .to_string()
        } else {
            String::new()
        }
    }

    /// Trimmed audio duration in ms before pitch scaling.
    pub fn trimmed_duration_ms(&self, clip_duration_ms: f64) -> f64 {
        let end = self.end_ms.unwrap_or(clip_duration_ms).min(clip_duration_ms);
        (end - self.start_ms).max(0.0)
    }

    /// Actual playback duration in ms taking `speed_ratio` into account (pitch does NOT alter speed).
    pub fn real_duration_ms(&self, clip_duration_ms: f64) -> f64 {
        let ratio = self.speed_ratio.clamp(0.25, 4.0) as f64;
        self.trimmed_duration_ms(clip_duration_ms) / ratio
    }

    /// Sets speed_ratio so the trimmed region plays in `target_duration_ms` without changing pitch.
    pub fn set_speed_by_duration(&mut self, target_duration_ms: f64, clip_duration_ms: f64) {
        let trimmed = self.trimmed_duration_ms(clip_duration_ms);
        if trimmed > 1.0 && target_duration_ms > 1.0 {
            self.speed_ratio = (trimmed / target_duration_ms).clamp(0.25, 4.0) as f32;
        }
    }

    pub fn effective_font_size(&self) -> f32 {
        if self.font_size >= 10.0 {
            self.font_size.clamp(10.0, 42.0)
        } else if self.big_display {
            24.0
        } else {
            18.0
        }
    }

    pub fn semitones(&self) -> f32 {
        ratio_to_semitones(self.pitch_ratio)
    }

    pub fn set_semitones(&mut self, semitones: f32) {
        self.pitch_ratio = semitones_to_ratio(semitones).clamp(0.25, 4.0);
    }
}

pub fn db_to_linear(db: f32) -> f32 {
    if db <= -96.0 {
        0.0
    } else {
        10.0_f32.powf(db / 20.0)
    }
}

pub fn linear_to_db(linear: f32) -> f32 {
    if linear <= 1e-6 {
        -96.0
    } else {
        20.0 * linear.log10()
    }
}

pub fn semitones_to_ratio(semitones: f32) -> f32 {
    2.0_f32.powf(semitones / 12.0)
}

pub fn ratio_to_semitones(ratio: f32) -> f32 {
    if ratio <= 0.0 {
        0.0
    } else {
        12.0 * ratio.log2()
    }
}

pub fn format_time_ms(ms: f64) -> String {
    let clamped = ms.max(0.0);
    let total_ms = clamped.round() as u64;
    let millis = total_ms % 1000;
    let total_secs = total_ms / 1000;
    let secs = total_secs % 60;
    let total_mins = total_secs / 60;
    let mins = total_mins % 60;
    let hours = total_mins / 60;
    format!("{:02}:{:02}:{:02}.{:03}", hours, mins, secs, millis)
}

pub fn format_time_short(ms: f64) -> String {
    let clamped = ms.max(0.0);
    let total_tenths = (clamped / 100.0).round() as u64;
    let tenths = total_tenths % 10;
    let total_secs = total_tenths / 10;
    let secs = total_secs % 60;
    let mins = total_secs / 60;
    format!("{:02}:{:02}.{}", mins, secs, tenths)
}

pub fn format_clock_hms(total_secs: u32) -> String {
    let clamped = total_secs % 86_400;
    let h = clamped / 3600;
    let m = (clamped % 3600) / 60;
    let s = clamped % 60;
    format!("{:02}:{:02}:{:02}", h, m, s)
}

pub fn format_clock_hm(total_secs: u32) -> String {
    let clamped = total_secs % 86_400;
    let h = clamped / 3600;
    let m = (clamped % 3600) / 60;
    format!("{:02}:{:02}", h, m)
}

/// Parses `HH:MM` or `HH:MM:SS` into seconds since midnight (`0..86399`).
pub fn parse_clock_hms(text: &str) -> Option<u32> {
    let trimmed = text.trim();
    if trimmed.is_empty() {
        return None;
    }
    let parts: Vec<&str> = trimmed.split(':').collect();
    match parts.len() {
        2 => {
            let h: u32 = parts[0].parse().ok()?;
            let m: u32 = parts[1].parse().ok()?;
            if h < 24 && m < 60 {
                Some(h * 3600 + m * 60)
            } else {
                None
            }
        }
        3 => {
            let h: u32 = parts[0].parse().ok()?;
            let m: u32 = parts[1].parse().ok()?;
            let s: u32 = parts[2].parse().ok()?;
            if h < 24 && m < 60 && s < 60 {
                Some(h * 3600 + m * 60 + s)
            } else {
                None
            }
        }
        _ => None,
    }
}

pub fn parse_time_ms(text: &str) -> Option<f64> {
    let trimmed = text.trim();
    if trimmed.is_empty() {
        return None;
    }
    let parts: Vec<&str> = trimmed.split(':').collect();
    match parts.len() {
        1 => parts[0].parse::<f64>().ok().map(|s| s * 1000.0),
        2 => {
            let mins: f64 = parts[0].parse().ok()?;
            let secs: f64 = parts[1].parse().ok()?;
            Some((mins * 60.0 + secs) * 1000.0)
        }
        3 => {
            let hours: f64 = parts[0].parse().ok()?;
            let mins: f64 = parts[1].parse().ok()?;
            let secs: f64 = parts[2].parse().ok()?;
            Some((hours * 3600.0 + mins * 60.0 + secs) * 1000.0)
        }
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_db_conversions() {
        assert!((db_to_linear(0.0) - 1.0).abs() < 1e-5);
        assert!((db_to_linear(-6.0206) - 0.5).abs() < 1e-3);
        assert!((linear_to_db(1.0) - 0.0).abs() < 1e-5);
        assert_eq!(db_to_linear(-100.0), 0.0);
    }

    #[test]
    fn test_pitch_and_duration() {
        assert!((semitones_to_ratio(12.0) - 2.0).abs() < 1e-5);
        assert!((ratio_to_semitones(0.5) - (-12.0)).abs() < 1e-5);

        let mut pad = PadConfig::empty("test", 0);
        pad.start_ms = 1000.0;
        pad.end_ms = Some(11000.0); // 10s trimmed
        pad.set_speed_by_duration(5000.0, 20000.0);
        assert!((pad.speed_ratio - 2.0).abs() < 1e-4);
        assert!((pad.real_duration_ms(20000.0) - 5000.0).abs() < 1e-2);
        // Pitch shift alone keeps duration intact
        pad.speed_ratio = 1.0;
        pad.set_semitones(5.0);
        assert!((pad.real_duration_ms(20000.0) - 10000.0).abs() < 1e-2);
    }

    #[test]
    fn test_time_format_and_parse() {
        let formatted = format_time_ms(110_285.0);
        assert_eq!(formatted, "00:01:50.285");
        let parsed = parse_time_ms(&formatted).unwrap();
        assert!((parsed - 110_285.0).abs() < 1e-3);
        assert!((parse_time_ms("01:30.5").unwrap() - 90_500.0).abs() < 1e-3);
    }

    #[test]
    fn test_sound_properties_midi_and_channel_gains() {
        let b = MidiBinding {
            channel: 2,
            kind: MidiBindingKind::Note(60),
        };
        let incoming_other_ch = MidiBinding {
            channel: 5,
            kind: MidiBindingKind::Note(60),
        };
        assert!(b.matches(incoming_other_ch, MidiChannelMode::Omni));
        assert!(!b.matches(incoming_other_ch, MidiChannelMode::Channel(2)));
        assert!(b.matches(b, MidiChannelMode::Channel(2)));

        let mut pad = PadConfig::empty("ch", 0);
        pad.output_channel_pair = 1; // Ch 3-4
        pad.channel_gains_db[2] = -3.0;
        pad.channel_gains_db[3] = 2.0;
        assert!((pad.effective_gain_l_db() - (-3.0)).abs() < 1e-5);
        assert!((pad.effective_gain_r_db() - 2.0).abs() < 1e-5);
    }

    #[test]
    fn test_clock_hms_format_and_parse() {
        assert_eq!(parse_clock_hms("14:30"), Some(14 * 3600 + 30 * 60));
        assert_eq!(parse_clock_hms("09:05:12"), Some(9 * 3600 + 5 * 60 + 12));
        assert_eq!(format_clock_hms(9 * 3600 + 5 * 60 + 12), "09:05:12");
        assert_eq!(parse_clock_hms("25:00"), None);
        assert_eq!(parse_clock_hms("12:60:00"), None);
    }

    #[test]
    fn test_pad_next_action_serde_and_clear() {
        let mut pad = PadConfig::empty("chain", 0);
        assert_eq!(pad.next_on_end, PadNextAction::None);

        pad.next_on_end = PadNextAction::PlayPad { page: 1, slot: 4 };
        let json = serde_json::to_string(&pad).unwrap();
        let restored: PadConfig = serde_json::from_str(&json).unwrap();
        assert_eq!(
            restored.next_on_end,
            PadNextAction::PlayPad { page: 1, slot: 4 }
        );

        pad.next_on_end = PadNextAction::PlayPlaylist(1);
        let json2 = serde_json::to_string(&pad).unwrap();
        let restored2: PadConfig = serde_json::from_str(&json2).unwrap();
        assert_eq!(restored2.next_on_end, PadNextAction::PlayPlaylist(1));

        pad.clear();
        assert_eq!(pad.next_on_end, PadNextAction::None);
    }
}
