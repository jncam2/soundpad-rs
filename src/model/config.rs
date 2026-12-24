use directories::ProjectDirs;
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::fs;
use std::path::PathBuf;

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
    pub show_time_caption: bool,
    pub show_meter_caption: bool,
    pub global_hotkeys_enabled: bool,
    /// Last known screen position `[x, y]` for each native popup window.
    #[serde(default)]
    pub popup_positions: HashMap<String, [f32; 2]>,
    /// Resizable split ratio (0.22..0.78) between Playlist 1 and Playlist 2.
    #[serde(default = "default_split_ratio")]
    pub playlist_split_ratio: f32,
}

fn default_split_ratio() -> f32 {
    0.5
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
            show_time_caption: true,
            show_meter_caption: true,
            global_hotkeys_enabled: true,
            popup_positions: HashMap::new(),
            playlist_split_ratio: 0.5,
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
