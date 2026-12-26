use crate::model::project::Project;
use directories::ProjectDirs;
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::fs;
use std::path::PathBuf;
use std::sync::{Mutex, OnceLock};

/// Emergency crash-recovery autosave envelope (preserves original project path so Save / Save As work cleanly!).
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AutosaveRecovery {
    pub original_path: Option<PathBuf>,
    pub saved_at: String,
    pub project: Project,
}

static EMERGENCY_SNAPSHOT: OnceLock<Mutex<Option<AutosaveRecovery>>> = OnceLock::new();

pub fn update_emergency_snapshot(original_path: Option<PathBuf>, project: &Project) {
    let env = AutosaveRecovery {
        original_path,
        saved_at: chrono::Local::now().format("%Y-%m-%d %H:%M:%S").to_string(),
        project: project.clone(),
    };
    let cell = EMERGENCY_SNAPSHOT.get_or_init(|| Mutex::new(None));
    if let Ok(mut guard) = cell.lock() {
        *guard = Some(env);
    }
}

pub fn clear_emergency_snapshot() {
    let cell = EMERGENCY_SNAPSHOT.get_or_init(|| Mutex::new(None));
    if let Ok(mut guard) = cell.lock() {
        *guard = None;
    }
    if let Some(p) = AppConfig::autosave_path() {
        let _ = fs::remove_file(p);
    }
}

/// Flushes the latest in-memory project snapshot to `autosave_recovery.json` (called periodically AND from the panic hook!).
pub fn flush_emergency_autosave() {
    let Some(path) = AppConfig::autosave_path() else {
        return;
    };
    let cell = EMERGENCY_SNAPSHOT.get_or_init(|| Mutex::new(None));
    let snapshot = cell.lock().ok().and_then(|g| g.clone());
    if let Some(env) = snapshot {
        if let Some(parent) = path.parent() {
            let _ = fs::create_dir_all(parent);
        }
        if let Ok(json) = serde_json::to_string_pretty(&env) {
            let _ = fs::write(path, json);
        }
    }
}

pub fn load_emergency_autosave() -> Option<AutosaveRecovery> {
    let path = AppConfig::autosave_path()?;
    let text = fs::read_to_string(path).ok()?;
    serde_json::from_str(&text).ok()
}

pub fn write_crash_log(info: &str) {
    if let Some(cfg_path) = AppConfig::config_path() {
        if let Some(dir) = cfg_path.parent() {
            let _ = fs::create_dir_all(dir);
            let stamp = chrono::Local::now().format("%Y-%m-%d %H:%M:%S");
            let entry = format!("[{}] SoundPad RS v{} crash:\n{}\n\n", stamp, env!("CARGO_PKG_VERSION"), info);
            let _ = fs::write(dir.join("crash_log.txt"), entry);
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct StreamerBotConfig {
    pub ws_enabled: bool,
    pub ws_host: String,
    pub ws_port: u16,
    pub ws_password: String,
    pub http_api_enabled: bool,
    pub http_api_port: u16,
}

impl Default for StreamerBotConfig {
    fn default() -> Self {
        Self {
            ws_enabled: false,
            ws_host: "127.0.0.1".to_string(),
            ws_port: 8080,
            ws_password: String::new(),
            http_api_enabled: false,
            http_api_port: 8787,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
pub enum Language {
    #[default]
    Es,
    En,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
pub enum RamMode {
    /// Standard: keeps decoded clips in RAM for the session (zero disk reads during playback).
    #[default]
    Standard,
    /// Experimental: Automatic LRU cache eviction when RAM exceeds `ram_budget_mb`.
    AutoCacheCleanup,
    /// Experimental: Hybrid Streaming — short clips 100% in RAM, long clips preload 4s head (~0.75 MB) for 0ms trigger + stream tail from disk and free on stop.
    HybridStreaming,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AudioDeviceConfig {
    pub main_output: Option<String>,
    pub monitor_output: Option<String>,
    pub aux1_output: Option<String>,
    pub aux2_output: Option<String>,
    pub input_device: Option<String>,
    pub input_monitor_enabled: bool,
    pub master_volume: f32,
    pub monitor_volume: f32,
    pub aux1_volume: f32,
    pub aux2_volume: f32,
}

impl Default for AudioDeviceConfig {
    fn default() -> Self {
        Self {
            main_output: None,
            monitor_output: None,
            aux1_output: None,
            aux2_output: None,
            input_device: None,
            input_monitor_enabled: false,
            master_volume: 1.0,
            monitor_volume: 1.0,
            aux1_volume: 1.0,
            aux2_volume: 1.0,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AppConfig {
    pub pinned_folders: Vec<PathBuf>,
    pub recent_projects: Vec<PathBuf>,
    pub last_project: Option<PathBuf>,
    pub audio: AudioDeviceConfig,
    pub midi_input_port: Option<String>,
    pub sidebar_open: bool,
    /// Toggleable right-side Playlist panel inside the SoundPad view.
    #[serde(default = "default_true_cfg")]
    pub right_playlist_open: bool,
    /// Which playlist (`0` = Playlist 1, `1` = Playlist 2) is displayed in the right-side panel.
    #[serde(default)]
    pub right_playlist_idx: usize,
    pub show_time_caption: bool,
    pub show_meter_caption: bool,
    pub global_hotkeys_enabled: bool,
    /// Last known screen position `[x, y]` for each native popup window.
    #[serde(default)]
    pub popup_positions: HashMap<String, [f32; 2]>,
    /// Resizable split ratio (0.22..0.78) between Playlist 1 and Playlist 2.
    #[serde(default = "default_split_ratio")]
    pub playlist_split_ratio: f32,
    /// User-chosen UI language (`Es` = Español, `En` = English).
    #[serde(default)]
    pub language: Language,
    /// Persisted width of the left Folder sidebar in Playlists view.
    #[serde(default = "default_sidebar_width")]
    pub sidebar_width: f32,
    /// Persisted width of the right Playlist panel in SoundPad view.
    #[serde(default = "default_right_playlist_width")]
    pub right_playlist_width: f32,
    /// Experimental RAM management strategy (`Standard`, `AutoCacheCleanup`, `HybridStreaming`).
    #[serde(default)]
    pub ram_mode: RamMode,
    /// Target RAM cache budget in MB when `ram_mode == RamMode::AutoCacheCleanup`.
    #[serde(default = "default_ram_budget_mb")]
    pub ram_budget_mb: u32,
    /// Clips longer than this duration (seconds) use Hybrid Head+Streaming in `HybridStreaming` mode.
    #[serde(default = "default_hybrid_threshold_secs")]
    pub hybrid_threshold_secs: u32,
    /// Bidirectional Streamer.bot integration (WebSocket client + Local HTTP API server).
    #[serde(default)]
    pub streamerbot: StreamerBotConfig,
}

fn default_split_ratio() -> f32 {
    0.5
}

fn default_sidebar_width() -> f32 {
    255.0
}

fn default_right_playlist_width() -> f32 {
    320.0
}

fn default_ram_budget_mb() -> u32 {
    200
}

fn default_hybrid_threshold_secs() -> u32 {
    30
}

fn default_true_cfg() -> bool {
    true
}

impl Default for AppConfig {
    fn default() -> Self {
        Self {
            pinned_folders: Vec::new(),
            recent_projects: Vec::new(),
            last_project: None,
            audio: AudioDeviceConfig::default(),
            midi_input_port: None,
            sidebar_open: true,
            right_playlist_open: true,
            right_playlist_idx: 0,
            show_time_caption: true,
            show_meter_caption: true,
            global_hotkeys_enabled: true,
            popup_positions: HashMap::new(),
            playlist_split_ratio: 0.5,
            language: Language::Es,
            sidebar_width: default_sidebar_width(),
            right_playlist_width: default_right_playlist_width(),
            ram_mode: RamMode::Standard,
            ram_budget_mb: default_ram_budget_mb(),
            hybrid_threshold_secs: default_hybrid_threshold_secs(),
            streamerbot: StreamerBotConfig::default(),
        }
    }
}

impl AppConfig {
    pub fn portable_root() -> Option<PathBuf> {
        let exe = std::env::current_exe().ok()?;
        let dir = exe.parent()?;
        if dir.join("portable.flag").exists() || dir.join("soundpad-portable.txt").exists() {
            Some(dir.to_path_buf())
        } else {
            None
        }
    }

    pub fn is_portable() -> bool {
        Self::portable_root().is_some()
    }

    pub fn config_path() -> Option<PathBuf> {
        if let Some(root) = Self::portable_root() {
            return Some(root.join("config.json"));
        }
        ProjectDirs::from("com", "soundpad-rs", "soundpad-rs")
            .map(|d| d.config_dir().join("config.json"))
    }

    pub fn autosave_path() -> Option<PathBuf> {
        Self::config_path().and_then(|p| p.parent().map(|d| d.join("autosave_recovery.json")))
    }

    pub fn default_projects_dir() -> PathBuf {
        if let Some(root) = Self::portable_root() {
            return root.join("projects");
        }
        ProjectDirs::from("com", "soundpad-rs", "soundpad-rs")
            .map(|d| d.data_local_dir().join("projects"))
            .unwrap_or_else(|| PathBuf::from("projects"))
    }

    pub fn load() -> Self {
        let Some(path) = Self::config_path() else {
            return Self::default();
        };
        match fs::read_to_string(&path) {
            Ok(text) => serde_json::from_str(&text).unwrap_or_default(),
            Err(_) => Self::default(),
        }
    }

    pub fn save(&self) {
        let Some(path) = Self::config_path() else {
            return;
        };
        if let Some(parent) = path.parent() {
            let _ = fs::create_dir_all(parent);
        }
        if let Ok(json) = serde_json::to_string_pretty(self) {
            let _ = fs::write(path, json);
        }
    }

    pub fn add_recent_project(&mut self, path: PathBuf) {
        self.recent_projects.retain(|p| p != &path);
        self.recent_projects.insert(0, path.clone());
        self.recent_projects.truncate(12);
        self.last_project = Some(path);
        self.save();
    }

    pub fn pin_folder(&mut self, folder: PathBuf) {
        if !self.pinned_folders.contains(&folder) {
            self.pinned_folders.push(folder);
            self.save();
        }
    }

    pub fn unpin_folder(&mut self, folder: &PathBuf) {
        self.pinned_folders.retain(|p| p != folder);
        self.save();
    }
}
