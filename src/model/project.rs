use crate::model::pad::{HotkeyBinding, MidiBinding, MidiChannelMode, OutputRouting, PadConfig};
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::fs;
use std::path::{Path, PathBuf};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PadPage {
    pub name: String,
    pub pads: Vec<PadConfig>,
}

impl PadPage {
    pub fn new(name: impl Into<String>, page_idx: usize, count: usize) -> Self {
        let name = name.into();
        let pads = (0..count)
            .map(|i| PadConfig::empty(format!("p{}_slot{}", page_idx, i), i))
            .collect();
        Self { name, pads }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
pub enum PlaylistMode {
    #[default]
    Sequential,
    StopAfterEach,
    LoopAll,
}

impl PlaylistMode {
    pub const ALL: [PlaylistMode; 3] = [
        PlaylistMode::Sequential,
        PlaylistMode::StopAfterEach,
        PlaylistMode::LoopAll,
    ];

    #[allow(dead_code)]
    pub fn label(&self) -> &'static str {
        match self {
            PlaylistMode::Sequential => "Secuencial",
            PlaylistMode::StopAfterEach => "Pausar al terminar",
            PlaylistMode::LoopAll => "Loop Lista",
        }
    }
}

fn default_crossfade_ms() -> f32 {
    2500.0
}

fn default_attack_ms() -> f32 {
    1.0
}

fn default_release_ms() -> f32 {
    50.0
}

fn default_true() -> bool {
    true
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Playlist {
    pub name: String,
    pub items: Vec<PadConfig>,
    pub mode: PlaylistMode,
    pub routing: OutputRouting,
    /// Master direct Windows output device for the entire Playlist (`None` = use `routing` bus).
    #[serde(default)]
    pub output_device: Option<String>,
    /// Master output stereo channel pair (0 = Ch 1-2, 1 = Ch 3-4, 2 = Ch 5-6, 3 = Ch 7-8).
    #[serde(default)]
    pub output_channel_pair: u8,
    pub volume_db: f32,
    #[serde(default = "default_attack_ms")]
    pub attack_ms: f32,
    #[serde(default = "default_release_ms")]
    pub release_ms: f32,
    #[serde(default)]
    pub crossfade_enabled: bool,
    #[serde(default = "default_crossfade_ms")]
    pub crossfade_ms: f32,
    /// When true, starting a track in this playlist stops active non-SOLO-SAFE pads with their Release.
    #[serde(default)]
    pub stop_pads_on_play: bool,
    /// When true, advances through tracks in random non-repeating order ("Aleatorio" / "Shuffle").
    #[serde(default)]
    pub shuffle: bool,
    /// Master MIDI trigger for Play/Pause of this Playlist.
    #[serde(default)]
    pub midi: Option<MidiBinding>,
    #[serde(default = "default_true")]
    pub midi_enabled: bool,
    #[serde(default)]
    pub midi_channel_mode: MidiChannelMode,
}

impl Playlist {
    pub fn new(name: impl Into<String>) -> Self {
        Self {
            name: name.into(),
            items: Vec::new(),
            mode: PlaylistMode::Sequential,
            routing: OutputRouting::Main,
            output_device: None,
            output_channel_pair: 0,
            volume_db: 0.0,
            attack_ms: default_attack_ms(),
            release_ms: default_release_ms(),
            crossfade_enabled: false,
            crossfade_ms: default_crossfade_ms(),
            stop_pads_on_play: false,
            shuffle: false,
            midi: None,
            midi_enabled: true,
            midi_channel_mode: MidiChannelMode::Omni,
        }
    }

    pub fn push_file(&mut self, prefix: &str, path: PathBuf) {
        let idx = self.items.len();
        let mut item = PadConfig::empty(format!("{}_{}", prefix, idx), idx);
        item.routing = self.routing;
        item.assign_file(path);
        self.items.push(item);
    }
}

pub fn generate_project_id() -> String {
    use std::time::{SystemTime, UNIX_EPOCH};
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_nanos())
        .unwrap_or(0);
    format!("proj_{:x}", nanos)
}

pub fn sanitize_filename(name: &str) -> String {
    let cleaned: String = name
        .trim()
        .chars()
        .map(|c| match c {
            '<' | '>' | ':' | '"' | '/' | '\\' | '|' | '?' | '*' => '_',
            _ => c,
        })
        .collect();
    let trimmed = cleaned.trim().trim_matches('.');
    if trimmed.is_empty() {
        "Proyecto".to_string()
    } else {
        trimmed.to_string()
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Project {
    #[serde(default = "generate_project_id")]
    pub project_id: String,
    pub name: String,
    pub version: u32,
    pub grid_cols: usize,
    pub grid_rows: usize,
    pub pages: Vec<PadPage>,
    pub playlists: [Playlist; 2],
    pub stop_all_fade_ms: f32,
    pub stop_all_hotkey: Option<HotkeyBinding>,
    pub stop_playlists_hotkey: Option<HotkeyBinding>,
}

impl Project {
    pub fn new(name: impl Into<String>) -> Self {
        let cols = 4;
        let rows = 4;
        let count = cols * rows;
        let pages = vec![
            PadPage::new("Page A", 0, count),
            PadPage::new("Page B", 1, count),
            PadPage::new("Page C", 2, count),
            PadPage::new("Page D", 3, count),
        ];
        Self {
            project_id: generate_project_id(),
            name: name.into(),
            version: 1,
            grid_cols: cols,
            grid_rows: rows,
            pages,
            playlists: [Playlist::new("Playlist 1"), Playlist::new("Playlist 2")],
            stop_all_fade_ms: 150.0,
            stop_all_hotkey: None,
            stop_playlists_hotkey: None,
        }
    }

    pub fn add_page(&mut self) {
        let idx = self.pages.len();
        let letter = if idx < 26 {
            ((b'A' + idx as u8) as char).to_string()
        } else {
            format!("{}", idx + 1)
        };
        let count = self.grid_cols * self.grid_rows;
        self.pages
            .push(PadPage::new(format!("Page {}", letter), idx, count));
    }

    pub fn save_to_file(&self, path: &Path) -> Result<(), String> {
        if let Some(parent) = path.parent() {
            fs::create_dir_all(parent).map_err(|e| format!("Error creando carpeta: {}", e))?;
        }
        let json = serde_json::to_string_pretty(self)
            .map_err(|e| format!("Error serializando proyecto: {}", e))?;
        fs::write(path, json).map_err(|e| format!("Error escribiendo archivo: {}", e))
    }

    pub fn load_from_file(path: &Path) -> Result<Self, String> {
        let text =
            fs::read_to_string(path).map_err(|e| format!("Error leyendo proyecto: {}", e))?;
        let mut proj: Project =
            serde_json::from_str(&text).map_err(|e| format!("Proyecto inválido: {}", e))?;
        if proj.pages.is_empty() {
            proj.add_page();
        }
        Ok(proj)
    }

    /// Resolve a pad's audio path relative to the project's base directory when needed.
    pub fn resolve_path(project_path: Option<&Path>, raw: &Path) -> PathBuf {
        if raw.is_absolute() {
            raw.to_path_buf()
        } else if let Some(base) = project_path.and_then(|p| p.parent()) {
            base.join(raw)
        } else {
            raw.to_path_buf()
        }
    }

    /// Export a self-contained portable project folder with all audio files copied into `audio/`.
    pub fn export_portable_bundle(
        &self,
        current_project_path: Option<&Path>,
        dest_dir: &Path,
    ) -> Result<(PathBuf, usize), String> {
        let audio_dir = dest_dir.join("audio");
        fs::create_dir_all(&audio_dir)
            .map_err(|e| format!("Error creando carpeta de exportación: {}", e))?;

        let mut bundled = self.clone();
        let mut copied_map: HashMap<PathBuf, PathBuf> = HashMap::new();
        let mut copied_count = 0usize;

        let mut process_pad = |pad: &mut PadConfig| -> Result<(), String> {
            let Some(raw) = pad.audio_path.clone() else {
                return Ok(());
            };
            let resolved = Self::resolve_path(current_project_path, &raw);
            if !resolved.exists() {
                return Ok(());
            }
            let canonical = fs::canonicalize(&resolved).unwrap_or(resolved.clone());
            if let Some(rel) = copied_map.get(&canonical) {
                pad.audio_path = Some(rel.clone());
                return Ok(());
            }

            let base_name = resolved
                .file_name()
                .and_then(|s| s.to_str())
                .unwrap_or("audio.wav");
            let mut candidate = audio_dir.join(base_name);
            let mut suffix = 1usize;
            while candidate.exists() {
                let stem = resolved
                    .file_stem()
                    .and_then(|s| s.to_str())
                    .unwrap_or("audio");
                let ext = resolved.extension().and_then(|s| s.to_str()).unwrap_or("");
                let name = if ext.is_empty() {
                    format!("{}_{}", stem, suffix)
                } else {
                    format!("{}_{}.{}", stem, suffix, ext)
                };
                candidate = audio_dir.join(name);
                suffix += 1;
            }

            fs::copy(&resolved, &candidate)
                .map_err(|e| format!("Error copiando {:?}: {}", resolved, e))?;
            let rel_path = PathBuf::from("audio").join(
                candidate
                    .file_name()
                    .unwrap_or_default(),
            );
            copied_map.insert(canonical, rel_path.clone());
            pad.audio_path = Some(rel_path);
            copied_count += 1;

            // Also bundle optional reference image if present
            if let Some(img_raw) = pad.image_path.clone() {
                let img_resolved = Self::resolve_path(current_project_path, &img_raw);
                if img_resolved.exists() {
                    let img_dir = dest_dir.join("images");
                    let _ = fs::create_dir_all(&img_dir);
                    if let Some(fname) = img_resolved.file_name() {
                        let dst_img = img_dir.join(fname);
                        if fs::copy(&img_resolved, &dst_img).is_ok() {
                            pad.image_path = Some(PathBuf::from("images").join(fname));
                        }
                    }
                }
            }
            Ok(())
        };

        for page in &mut bundled.pages {
            for pad in &mut page.pads {
                process_pad(pad)?;
            }
        }
        for pl in &mut bundled.playlists {
            for item in &mut pl.items {
                process_pad(item)?;
            }
        }

        let safe_name = sanitize_filename(&bundled.name);
        let file_name = format!("{}.json", safe_name);
        let out_file = dest_dir.join(file_name);
        bundled.save_to_file(&out_file)?;
        Ok((out_file, copied_count))
    }

    pub fn collect_all_audio_paths(&self, project_path: Option<&Path>) -> Vec<PathBuf> {
        let mut out = Vec::new();
        for page in &self.pages {
            for pad in &page.pads {
                if let Some(p) = &pad.audio_path {
                    out.push(Self::resolve_path(project_path, p));
                }
            }
        }
        for pl in &self.playlists {
            for item in &pl.items {
                if let Some(p) = &item.audio_path {
                    out.push(Self::resolve_path(project_path, p));
                }
            }
        }
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_project_save_load_and_bundle() {
        let tmp = std::env::temp_dir().join("soundpad_rs_test_proj");
        let _ = fs::remove_dir_all(&tmp);
        fs::create_dir_all(&tmp).unwrap();

        let dummy_audio = tmp.join("sample.wav");
        fs::write(&dummy_audio, b"RIFF0000WAVE").unwrap();

        let mut proj = Project::new("Show Live");
        proj.pages[0].pads[0].assign_file(dummy_audio.clone());
        proj.playlists[0].push_file("pl0", dummy_audio.clone());

        let proj_file = tmp.join("show.json");
        proj.save_to_file(&proj_file).unwrap();

        let loaded = Project::load_from_file(&proj_file).unwrap();
        assert_eq!(loaded.name, "Show Live");
        assert!(!loaded.project_id.is_empty());
        assert_eq!(loaded.pages.len(), 4);
        assert_eq!(loaded.playlists[0].items.len(), 1);

        let bundle_dir = tmp.join("portable");
        let (bundled_file, count) = loaded
            .export_portable_bundle(Some(&proj_file), &bundle_dir)
            .unwrap();
        assert_eq!(count, 1); // deduplicated!
        assert!(bundled_file.exists());
        assert_eq!(
            bundled_file.file_name().and_then(|s| s.to_str()),
            Some("Show Live.json")
        );
        assert!(bundle_dir.join("audio").join("sample.wav").exists());

        let bundled_proj = Project::load_from_file(&bundled_file).unwrap();
        assert_eq!(
            bundled_proj.pages[0].pads[0].audio_path.as_deref(),
            Some(Path::new("audio/sample.wav"))
        );
        assert!(!bundled_proj.playlists[0].shuffle);

        let _ = fs::remove_dir_all(&tmp);
    }
}
