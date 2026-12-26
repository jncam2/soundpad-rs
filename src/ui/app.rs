use crate::audio::decoder::{is_supported_audio_file, ClipCache};
use crate::audio::engine::AudioEngine;
use crate::audio::mixer::VoiceGroup;
use crate::control::hotkeys::{HotkeyAction, HotkeyController};
use crate::control::media_keys::{MediaKeyEvent, MediaKeysPoller};
use crate::control::midi::MidiController;
use crate::control::streamerbot::{RemoteApiCommand, StreamerBotController};
use crate::model::config::{
    clear_emergency_snapshot, flush_emergency_autosave, load_emergency_autosave,
    update_emergency_snapshot, AppConfig, AutosaveRecovery, Language, RamMode,
};
use crate::model::pad::{
    db_to_linear, format_clock_hms, LoopMode, OutputRouting, PadConfig, PadNextAction,
    PlaybackMode,
};
use crate::model::project::{generate_project_id, sanitize_filename, PlaylistMode, Project};
use crate::ui::i18n::tr;
use chrono::{Datelike, Timelike};
use crate::ui::pad_editor::{show_pad_editor_modal, EditorTab, PadEditorState};
use crate::ui::playlists_view::{
    show_bottom_dock, show_playlist_props_modal, show_playlists_full_view,
    show_soundpad_right_playlist_panel,
};
use crate::ui::settings_modal::show_settings_modal;
use crate::ui::sidebar_folders::{scan_directory_audio, show_folder_sidebar};
use crate::ui::sound_properties::{show_sound_properties_modal, SoundPropertiesState};
use crate::ui::soundpad_grid::show_soundpad_view;
use crate::ui::theme;
use crate::ui::top_bar::show_top_bar;
use egui::{Color32, CornerRadius, RichText};
use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MainView {
    SoundPad,
    Playlists,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PlaylistDisplayMode {
    Both,
    Only1,
    Only2,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum SettingsTab {
    #[default]
    Audio,
    ControlUi,
    Integrations,
    Advanced,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EditTool {
    None,
    Edit,
    Copy(Option<(usize, usize)>),
    Move(Option<(usize, usize)>),
    Delete,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EditorTarget {
    Pad { page: usize, slot: usize },
    PlaylistItem { playlist: usize, index: usize },
}

/// Asynchronous folder-to-playlist import job with smooth live percentage progress bar.
pub struct FolderImportJob {
    pub playlist_idx: usize,
    pub folder_name: String,
    pub discovered: Vec<PathBuf>,
    pub total: usize,
    pub added: usize,
    pub scanning_rx: Option<crossbeam_channel::Receiver<Vec<PathBuf>>>,
}

impl FolderImportJob {
    pub fn progress_fraction(&self) -> f32 {
        if self.scanning_rx.is_some() {
            0.05
        } else if self.total == 0 {
            1.0
        } else {
            (self.added as f32 / self.total as f32).clamp(0.0, 1.0)
        }
    }
}

pub struct SoundPadApp {
    pub config: AppConfig,
    pub project: Project,
    pub project_path: Option<PathBuf>,
    pub project_dirty: bool,
    pub audio: AudioEngine,
    pub clips: ClipCache,
    pub midi: MidiController,
    pub hotkeys: HotkeyController,
    pub media_keys: MediaKeysPoller,
    pub streamerbot: StreamerBotController,
    /// Pending emergency crash-recovery snapshot detected at startup (if previous session crashed).
    pub recovery_prompt: Option<AutosaveRecovery>,
    pub last_autosave: Instant,

    pub main_view: MainView,
    pub playlist_display: PlaylistDisplayMode,
    pub edit_tool: EditTool,
    pub live_lock: bool,
    pub current_page: usize,

    pub playlist_cursors: [usize; 2],
    pub playlist_playing: [Option<usize>; 2],
    /// Multi-selected track indices per playlist (`Shift+Click` range / `Ctrl+Click` toggle).
    pub playlist_selected: [HashSet<usize>; 2],
    pub playlist_select_anchor: [Option<usize>; 2],
    /// Spotify-style on-demand pending playlist track `(track_idx, resolved_path, crossfade_ms)` waiting for async decode.
    pub pending_playlist_play: [Option<(usize, PathBuf, Option<f32>)>; 2],
    /// Tracks the previous playlist track path so it can be freed from RAM once playback moves on.
    pub playlist_last_played_path: [Option<PathBuf>; 2],
    /// Alternates voice keys (`pl_0_a` / `pl_0_b`) so real cross-fade overlaps smoothly.
    pub playlist_voice_slot: [bool; 2],
    pub playlist_xfade_fired: [bool; 2],
    /// Non-repeating Shuffle ("Aleatorio") history & pre-rolled next track per playlist.
    pub playlist_shuffle_history: [Vec<usize>; 2],
    pub playlist_shuffle_next: [Option<usize>; 2],
    pub rng_state: u64,
    /// Multi-step Undo history (`(description, project_snapshot)`), up to 30 steps.
    pub undo_stack: Vec<(String, Project)>,
    /// Active background folder import job (shows percentage progress bar).
    pub folder_import: Option<FolderImportJob>,
    /// Periodic timestamp for Experimental LRU RAM cache cleanup.
    pub last_lru_cleanup: Instant,
    /// Active 300ms track swap animation `(idx_a, idx_b, start_time)` per playlist.
    pub playlist_swap_anim: [Option<(usize, usize, Instant)>; 2],
    /// Active 300ms 2D swap animation `(page, slot_a, slot_b, start_time)` for Pad Move tool.
    pub pad_swap_anim: Option<(usize, usize, usize, Instant)>,
    pub right_playlist_width: f32,
    pub playlist_midi_learning: Option<usize>,
    /// Daily clock scheduler deduplication state so each scheduled pad triggers once per day.
    pub timer_day_ordinal: u32,
    pub timer_fired_starts: HashSet<(usize, usize, u32)>,
    pub timer_fired_ends: HashSet<(usize, usize, u32)>,

    pub browser_current_dir: Option<PathBuf>,
    pub browser_entries: Vec<PathBuf>,
    pub browser_search: String,
    pub dragged_file: Option<PathBuf>,
    pub sidebar_preview_path: Option<PathBuf>,
    pub cue_preview_pad: Option<(usize, usize)>,
    pub pending_sidebar_preview: Option<PathBuf>,
    /// Deferred chained pad `(page, slot, resolved_path)` waiting for async decode to finish.
    pub pending_next_pad: Option<(usize, usize, PathBuf)>,

    pub pad_editor: Option<PadEditorState>,
    pub sound_properties: Option<SoundPropertiesState>,
    pub playlist_props_modal: Option<usize>,
    pub settings_open: bool,
    pub settings_tab: SettingsTab,
    pub new_project_name_input: Option<String>,
    pub rename_project_input: Option<String>,
    pub page_rename_modal: Option<(usize, String)>,
    /// Tracks popups that already received their initial OS position (prevents drag jitter!).
    pub popup_open_set: HashSet<String>,
    pub pad_textures: HashMap<PathBuf, egui::TextureHandle>,
    pub is_fullscreen: bool,
    pub view_fade_start: Option<Instant>,
    pub toast: Option<(String, Instant)>,
}

impl SoundPadApp {
    pub fn new(cc: &eframe::CreationContext<'_>) -> Self {
        theme::apply_studio_theme(&cc.egui_ctx);

        let mut config = AppConfig::load();
        // Always reopen the last used project (falling back to the most recent valid project!)
        let mut loaded_pair = config
            .last_project
            .as_ref()
            .and_then(|p| Project::load_from_file(p).ok().map(|proj| (proj, Some(p.clone()))));
        if loaded_pair.is_none() {
            for recent in &config.recent_projects {
                if let Ok(proj) = Project::load_from_file(recent) {
                    loaded_pair = Some((proj, Some(recent.clone())));
                    break;
                }
            }
        }
        let (project, project_path) = match loaded_pair {
            Some((proj, Some(p))) => {
                if config.last_project.as_ref() != Some(&p) {
                    config.last_project = Some(p.clone());
                    config.save();
                }
                (proj, Some(p))
            }
            _ => {
                // First ever launch: create initial project & persist it as `.json` so it always reopens!
                let proj = Project::new("Proyecto Principal");
                let dir = AppConfig::default_projects_dir();
                let _ = std::fs::create_dir_all(&dir);
                let init_path = dir.join("Proyecto Principal.json");
                let saved_path = if proj.save_to_file(&init_path).is_ok() {
                    config.add_recent_project(init_path.clone());
                    Some(init_path)
                } else {
                    None
                };
                (proj, saved_path)
            }
        };

        let audio = AudioEngine::new(&config.audio);
        let initial_hybrid = match config.ram_mode {
            RamMode::HybridStreaming => Some(config.hybrid_threshold_secs.max(5)),
            _ => None,
        };
        let mut clips = ClipCache::new(initial_hybrid);
        // Smart RAM-saving preload: SoundPad Page A stays 0ms-ready in RAM;
        // Playlists ONLY probe lightweight header durations (0 MB audio RAM!) and decode on-demand like Spotify!
        if let Some(first_page) = project.pages.first() {
            for pad in &first_page.pads {
                if let Some(raw) = &pad.audio_path {
                    clips.request(&Project::resolve_path(project_path.as_deref(), raw));
                }
            }
        }
        for pl in &project.playlists {
            for item in &pl.items {
                if let Some(raw) = &item.audio_path {
                    clips.request_duration(&Project::resolve_path(project_path.as_deref(), raw));
                }
            }
        }
        // Always preload any pad with a scheduled Clock Timer or chained as a next-pad target for 0ms firing!
        for page in &project.pages {
            for pad in &page.pads {
                if pad.timer_enabled {
                    if let Some(raw) = &pad.audio_path {
                        clips.request(&Project::resolve_path(project_path.as_deref(), raw));
                    }
                }
                if pad.loop_mode == LoopMode::Off {
                    if let PadNextAction::PlayPad { page: np, slot: ns } = pad.next_on_end {
                        if let Some(target_raw) = project
                            .pages
                            .get(np)
                            .and_then(|pg| pg.pads.get(ns))
                            .and_then(|tp| tp.audio_path.as_ref())
                        {
                            clips.request(&Project::resolve_path(
                                project_path.as_deref(),
                                target_raw,
                            ));
                        }
                    }
                }
            }
        }

        let midi = MidiController::new(config.midi_input_port.as_deref());
        let mut hotkeys = HotkeyController::new();
        hotkeys.rebuild_from_project(&project, config.global_hotkeys_enabled);
        let media_keys = MediaKeysPoller::new();
        let streamerbot = StreamerBotController::new(&config.streamerbot);
        // Check for an uncleaned crash-recovery autosave from a previous session!
        let recovery_prompt = load_emergency_autosave();
        update_emergency_snapshot(project_path.clone(), &project);

        let browser_current_dir = config.pinned_folders.first().cloned();
        let browser_entries = browser_current_dir
            .as_deref()
            .map(scan_directory_audio)
            .unwrap_or_default();

        let init_right_pl_w = config.right_playlist_width.clamp(250.0, 520.0);
        let seed = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_nanos() as u64)
            .unwrap_or(0x9E37_79B9_7F4A_7C15)
            | 1;

        Self {
            config,
            project,
            project_path,
            project_dirty: false,
            audio,
            clips,
            midi,
            hotkeys,
            media_keys,
            streamerbot,
            recovery_prompt,
            last_autosave: Instant::now(),
            main_view: MainView::SoundPad,
            playlist_display: PlaylistDisplayMode::Both,
            edit_tool: EditTool::None,
            live_lock: false,
            current_page: 0,
            playlist_cursors: [0, 0],
            playlist_playing: [None, None],
            playlist_selected: [HashSet::new(), HashSet::new()],
            playlist_select_anchor: [None, None],
            pending_playlist_play: [None, None],
            playlist_last_played_path: [None, None],
            playlist_voice_slot: [false, false],
            playlist_xfade_fired: [false, false],
            playlist_shuffle_history: [Vec::new(), Vec::new()],
            playlist_shuffle_next: [None, None],
            rng_state: seed,
            undo_stack: Vec::new(),
            folder_import: None,
            last_lru_cleanup: Instant::now(),
            playlist_swap_anim: [None, None],
            pad_swap_anim: None,
            right_playlist_width: init_right_pl_w,
            playlist_midi_learning: None,
            timer_day_ordinal: chrono::Local::now().ordinal(),
            timer_fired_starts: HashSet::new(),
            timer_fired_ends: HashSet::new(),
            browser_current_dir,
            browser_entries,
            browser_search: String::new(),
            dragged_file: None,
            sidebar_preview_path: None,
            cue_preview_pad: None,
            pending_sidebar_preview: None,
            pending_next_pad: None,
            pad_editor: None,
            sound_properties: None,
            playlist_props_modal: None,
            settings_open: false,
            settings_tab: SettingsTab::Audio,
            new_project_name_input: None,
            rename_project_input: None,
            page_rename_modal: None,
            popup_open_set: HashSet::new(),
            pad_textures: HashMap::new(),
            is_fullscreen: false,
            view_fade_start: None,
            toast: None,
        }
    }

    pub fn ensure_pad_texture(&mut self, ctx: &egui::Context, path: &Path) {
        if self.pad_textures.contains_key(path) {
            return;
        }
        if let Ok(bytes) = std::fs::read(path) {
            if let Ok(img) = image::load_from_memory(&bytes) {
                let thumb = img.thumbnail(640, 480).to_rgba8();
                let size = [thumb.width() as usize, thumb.height() as usize];
                let color_img = egui::ColorImage::from_rgba_unmultiplied(size, thumb.as_raw());
                let tex = ctx.load_texture(
                    path.to_string_lossy().to_string(),
                    color_img,
                    egui::TextureOptions::LINEAR,
                );
                self.pad_textures.insert(path.to_path_buf(), tex);
            }
        }
    }

    pub fn trigger_view_fade(&mut self) {
        self.view_fade_start = Some(Instant::now());
    }

    pub fn switch_main_view(&mut self, view: MainView) {
        if self.main_view != view {
            self.main_view = view;
            self.trigger_view_fade();
        }
    }

    /// Returns `Some(pos)` ONLY on the very first frame a popup opens (eliminates OS drag jitter!).
    pub fn take_initial_popup_pos(
        &mut self,
        ctx: &egui::Context,
        key: &str,
        size: [f32; 2],
    ) -> Option<egui::Pos2> {
        if self.popup_open_set.insert(key.to_string()) {
            let saved = self.config.popup_positions.get(key).copied();
            Some(theme::compute_safe_popup_pos(ctx, saved, size))
        } else {
            None
        }
    }

    pub fn mark_popup_closed(&mut self, key: &str) {
        self.popup_open_set.remove(key);
    }

    pub fn remember_popup_pos(&mut self, key: &str, pos: [f32; 2]) {
        self.config.popup_positions.insert(key.to_string(), pos);
    }

    pub fn preload_current_page_clips(&mut self) {
        if let Some(pg) = self.project.pages.get(self.current_page) {
            for pad in &pg.pads {
                if let Some(raw) = &pad.audio_path {
                    self.clips
                        .request(&Project::resolve_path(self.project_path.as_deref(), raw));
                }
            }
        }
    }

    pub fn pick_image_for_pad(&mut self, page: usize, slot: usize) {
        if let Some(file) = rfd::FileDialog::new()
            .add_filter("Imágenes", &["png", "jpg", "jpeg", "webp"])
            .pick_file()
        {
            if let Some(pad) = self
                .project
                .pages
                .get_mut(page)
                .and_then(|p| p.pads.get_mut(slot))
            {
                pad.image_path = Some(file);
                self.project_dirty = true;
                self.show_toast("Imagen de referencia asignada al pad");
            }
        }
    }

    pub fn pad_voice_key(page: usize, slot: usize) -> String {
        format!("pad_{}_{}", page, slot)
    }

    pub fn playlist_voice_key(&self, pl_idx: usize) -> String {
        let suffix = if self.playlist_voice_slot[pl_idx] {
            "b"
        } else {
            "a"
        };
        format!("pl_{}_{}", pl_idx, suffix)
    }

    pub fn active_playlist_telemetry(
        &self,
        pl_idx: usize,
    ) -> Option<crate::audio::mixer::VoiceTelemetry> {
        let key = self.playlist_voice_key(pl_idx);
        self.audio.active_voices.get(&key).cloned()
    }

    pub fn lang(&self) -> Language {
        self.config.language
    }

    /// Collects all clip paths that MUST remain in RAM right now (playing voices, visible page, upcoming playlist tracks, timers, chained targets, open editor).
    pub fn collect_pinned_clip_paths(&self) -> HashSet<PathBuf> {
        let mut pinned = HashSet::new();
        // 1. Current visible page pads
        if let Some(pg) = self.project.pages.get(self.current_page) {
            for pad in &pg.pads {
                if let Some(raw) = &pad.audio_path {
                    pinned.insert(Project::resolve_path(self.project_path.as_deref(), raw));
                }
            }
        }
        // 2. Currently playing / paused pads across all pages + timers + chained targets
        for (p_idx, pg) in self.project.pages.iter().enumerate() {
            for (s_idx, pad) in pg.pads.iter().enumerate() {
                let key = Self::pad_voice_key(p_idx, s_idx);
                if self.audio.active_voices.contains_key(&key) || pad.timer_enabled {
                    if let Some(raw) = &pad.audio_path {
                        pinned.insert(Project::resolve_path(self.project_path.as_deref(), raw));
                    }
                }
                if pad.loop_mode == LoopMode::Off {
                    if let PadNextAction::PlayPad { page: np, slot: ns } = pad.next_on_end {
                        if let Some(raw) = self
                            .project
                            .pages
                            .get(np)
                            .and_then(|p| p.pads.get(ns))
                            .and_then(|tp| tp.audio_path.as_ref())
                        {
                            pinned.insert(Project::resolve_path(self.project_path.as_deref(), raw));
                        }
                    }
                }
            }
        }
        // 3. Only actively playing playlist track + its single immediate next track are pinned!
        for pl_idx in 0..2 {
            let pl = &self.project.playlists[pl_idx];
            let len = pl.items.len();
            if len == 0 {
                continue;
            }
            if let Some(active_i) = self.playlist_playing[pl_idx] {
                if let Some(raw) = pl.items.get(active_i).and_then(|i| i.audio_path.as_ref()) {
                    pinned.insert(Project::resolve_path(self.project_path.as_deref(), raw));
                }
                let next_i = self.playlist_shuffle_next[pl_idx].unwrap_or((active_i + 1) % len);
                if let Some(raw) = pl.items.get(next_i).and_then(|i| i.audio_path.as_ref()) {
                    pinned.insert(Project::resolve_path(self.project_path.as_deref(), raw));
                }
            }
            if let Some((_, p, _)) = &self.pending_playlist_play[pl_idx] {
                pinned.insert(p.clone());
            }
        }
        // 4. Open waveform editor / preview
        if let Some(ed) = &self.pad_editor {
            if let Some(raw) = &ed.pad.audio_path {
                pinned.insert(Project::resolve_path(self.project_path.as_deref(), raw));
            }
        }
        if let Some(p) = &self.sidebar_preview_path {
            pinned.insert(p.clone());
        }
        pinned
    }

    /// Applies an Experimental RAM Mode change live (zero interruption to currently playing voices!).
    pub fn apply_ram_mode_change(&mut self) {
        let hybrid_secs = match self.config.ram_mode {
            RamMode::HybridStreaming => Some(self.config.hybrid_threshold_secs.max(5)),
            _ => None,
        };
        self.clips.set_hybrid_threshold(hybrid_secs);
        self.config.save();

        match self.config.ram_mode {
            RamMode::Standard => {
                // Reload any hybrid-head clips as full PCM cleanly
                self.clips.clear_all();
                self.preload_project_clips();
            }
            RamMode::AutoCacheCleanup => {
                // If coming from Hybrid, reload as full PCM first, then enforce LRU budget
                let (_, _, hyb_cnt) = self.clips.stats();
                if hyb_cnt > 0 {
                    self.clips.clear_all();
                    self.preload_project_clips();
                } else {
                    let pinned = self.collect_pinned_clip_paths();
                    let budget = (self.config.ram_budget_mb.max(64) as usize) * 1024 * 1024;
                    self.clips.evict_lru(&pinned, budget);
                }
            }
            RamMode::HybridStreaming => {
                // Re-scan active clips in Hybrid mode (long tracks immediately drop from ~46 MB to ~0.75 MB!)
                self.clips.clear_all();
                self.preload_project_clips();
            }
        }
    }

    pub fn free_unused_ram_cache(&mut self) {
        let before_mb = self.clips.total_memory_bytes() as f64 / (1024.0 * 1024.0);
        let pinned = self.collect_pinned_clip_paths();
        let freed_count = self.clips.clear_unpinned(&pinned);
        let after_mb = self.clips.total_memory_bytes() as f64 / (1024.0 * 1024.0);
        let saved = (before_mb - after_mb).max(0.0);
        let lang = self.lang();
        if freed_count > 0 {
            self.show_toast(format!(
                "{}: {} clips ({:.0} MB)",
                tr(lang, "Caché liberada", "Cache freed"),
                freed_count,
                saved
            ));
        } else {
            self.show_toast(tr(
                lang,
                "Todos los clips en caché están activos o en la página actual",
                "All cached clips are currently active or on the visible page",
            ));
        }
    }

    /// Push a project snapshot to the Undo history before any mutating pad/playlist action.
    pub fn push_undo(&mut self, label: impl Into<String>) {
        if self.undo_stack.len() >= 30 {
            self.undo_stack.remove(0);
        }
        self.undo_stack.push((label.into(), self.project.clone()));
        update_emergency_snapshot(self.project_path.clone(), &self.project);
    }

    pub fn undo(&mut self) {
        let lang = self.lang();
        let Some((label, prev_project)) = self.undo_stack.pop() else {
            self.show_toast(tr(lang, "No hay acciones para deshacer", "Nothing to undo"));
            return;
        };
        self.project = prev_project;
        if self.project.pages.is_empty() {
            self.project.add_page();
        }
        self.current_page = self
            .current_page
            .min(self.project.pages.len().saturating_sub(1));
        for pl_i in 0..2 {
            let len = self.project.playlists[pl_i].items.len();
            if len == 0 {
                self.playlist_cursors[pl_i] = 0;
                self.playlist_playing[pl_i] = None;
            } else {
                self.playlist_cursors[pl_i] = self.playlist_cursors[pl_i].min(len - 1);
                if let Some(p) = self.playlist_playing[pl_i] {
                    if p >= len {
                        self.playlist_playing[pl_i] = None;
                    }
                }
            }
            self.playlist_shuffle_next[pl_i] = None;
        }
        self.project_dirty = true;
        self.preload_current_page_clips();
        self.hotkeys
            .rebuild_from_project(&self.project, self.config.global_hotkeys_enabled);
        self.show_toast(format!(
            "{}: {}",
            tr(lang, "Deshecho", "Undone"),
            label
        ));
    }

    fn next_rand_usize(&mut self, bound: usize) -> usize {
        if bound <= 1 {
            return 0;
        }
        let mut x = self.rng_state;
        x ^= x << 13;
        x ^= x >> 7;
        x ^= x << 17;
        if x == 0 {
            x = 0x9E37_79B9_7F4A_7C15;
        }
        self.rng_state = x;
        (x as usize) % bound
    }

    pub fn start_folder_import(&mut self, pl_idx: usize, folder: PathBuf) {
        if pl_idx >= 2 || !folder.exists() {
            return;
        }
        let folder_name = folder
            .file_name()
            .and_then(|s| s.to_str())
            .unwrap_or("Carpeta")
            .to_string();
        self.push_undo(format!(
            "{} '{}'",
            tr(self.lang(), "Importar carpeta", "Import folder"),
            folder_name
        ));
        let (tx, rx) = crossbeam_channel::bounded(1);
        std::thread::spawn(move || {
            let mut found = Vec::new();
            collect_audio_files_recursive(&folder, &mut found);
            let _ = tx.send(found);
        });
        self.folder_import = Some(FolderImportJob {
            playlist_idx: pl_idx,
            folder_name,
            discovered: Vec::new(),
            total: 0,
            added: 0,
            scanning_rx: Some(rx),
        });
    }

    pub fn duplicate_page(&mut self, idx: usize) {
        if let Some(pg) = self.project.pages.get(idx).cloned() {
            self.push_undo(tr(self.lang(), "Duplicar página", "Duplicate page"));
            let mut copy = pg;
            copy.name = format!(
                "{} ({})",
                copy.name,
                tr(self.lang(), "Copia", "Copy")
            );
            let insert_at = (idx + 1).min(self.project.pages.len());
            self.project.pages.insert(insert_at, copy);
            self.current_page = insert_at;
            self.project_dirty = true;
            self.hotkeys
                .rebuild_from_project(&self.project, self.config.global_hotkeys_enabled);
            self.show_toast(tr(self.lang(), "Página duplicada", "Page duplicated"));
        }
    }

    pub fn delete_page(&mut self, idx: usize) {
        if self.project.pages.len() <= 1 || idx >= self.project.pages.len() {
            return;
        }
        self.push_undo(tr(self.lang(), "Eliminar página", "Delete page"));
        self.stop_all_pads();
        self.project.pages.remove(idx);
        // Keep chained PadNextAction::PlayPad references valid after removing a page
        for pg in &mut self.project.pages {
            for pad in &mut pg.pads {
                if let PadNextAction::PlayPad { page, slot } = pad.next_on_end {
                    if page == idx {
                        pad.next_on_end = PadNextAction::None;
                    } else if page > idx {
                        pad.next_on_end = PadNextAction::PlayPad {
                            page: page - 1,
                            slot,
                        };
                    }
                }
            }
        }
        if self.current_page >= self.project.pages.len() {
            self.current_page = self.project.pages.len() - 1;
        }
        self.project_dirty = true;
        self.hotkeys
            .rebuild_from_project(&self.project, self.config.global_hotkeys_enabled);
        self.show_toast(tr(self.lang(), "Página eliminada", "Page deleted"));
    }

    pub fn show_toast(&mut self, msg: impl Into<String>) {
        self.toast = Some((msg.into(), Instant::now()));
    }

    pub fn refresh_browser_entries(&mut self) {
        self.browser_entries = self
            .browser_current_dir
            .as_deref()
            .map(scan_directory_audio)
            .unwrap_or_default();
    }

    pub fn preload_project_clips(&mut self) {
        let all_paths = self
            .project
            .collect_all_audio_paths(self.project_path.as_deref());
        self.clips.prune_unused(&all_paths);
        // Smart RAM-saving preload: SoundPad gets priority in RAM; Playlists ONLY probe 0-RAM header durations!
        self.preload_current_page_clips();
        for pl in &self.project.playlists {
            for item in &pl.items {
                if let Some(raw) = &item.audio_path {
                    self.clips
                        .request_duration(&Project::resolve_path(self.project_path.as_deref(), raw));
                }
            }
        }
        for page in &self.project.pages {
            for pad in &page.pads {
                if pad.timer_enabled {
                    if let Some(raw) = &pad.audio_path {
                        self.clips
                            .request(&Project::resolve_path(self.project_path.as_deref(), raw));
                    }
                }
                if pad.loop_mode == LoopMode::Off {
                    if let PadNextAction::PlayPad { page: np, slot: ns } = pad.next_on_end {
                        if let Some(target_raw) = self
                            .project
                            .pages
                            .get(np)
                            .and_then(|pg| pg.pads.get(ns))
                            .and_then(|tp| tp.audio_path.as_ref())
                        {
                            self.clips.request(&Project::resolve_path(
                                self.project_path.as_deref(),
                                target_raw,
                            ));
                        }
                    }
                }
            }
        }
        self.timer_fired_starts.clear();
        self.timer_fired_ends.clear();
    }

    pub fn create_new_project(&mut self, name: String) {
        // Auto-save current project if dirty before switching
        if self.project_dirty {
            if let Some(cur_path) = self.project_path.clone() {
                let _ = self.project.save_to_file(&cur_path);
            }
        }
        self.stop_all_pads();
        self.stop_all_playlists();
        self.project = Project::new(name.clone());

        // Immediately persist as a clean `.json` in default projects dir so it is always remembered!
        let dir = AppConfig::default_projects_dir();
        let _ = std::fs::create_dir_all(&dir);
        let safe = sanitize_filename(&name);
        let mut candidate = dir.join(format!("{}.json", safe));
        let mut n = 2usize;
        while candidate.exists() {
            candidate = dir.join(format!("{} ({}).json", safe, n));
            n += 1;
        }
        if self.project.save_to_file(&candidate).is_ok() {
            self.project_path = Some(candidate.clone());
            self.project_dirty = false;
            self.config.add_recent_project(candidate);
        } else {
            self.project_path = None;
            self.project_dirty = true;
        }

        self.current_page = 0;
        self.playlist_cursors = [0, 0];
        self.playlist_playing = [None, None];
        self.playlist_shuffle_history = [Vec::new(), Vec::new()];
        self.playlist_shuffle_next = [None, None];
        self.undo_stack.clear();
        self.hotkeys
            .rebuild_from_project(&self.project, self.config.global_hotkeys_enabled);
        self.show_toast(format!(
            "{} '{}'",
            tr(self.lang(), "Proyecto creado:", "Project created:"),
            name
        ));
    }

    pub fn open_project_dialog(&mut self) {
        let default_dir = self
            .project_path
            .as_deref()
            .and_then(|p| p.parent())
            .map(|p| p.to_path_buf())
            .unwrap_or_else(AppConfig::default_projects_dir);
        let mut dlg = rfd::FileDialog::new().add_filter("Proyecto SoundPad (.json)", &["json"]);
        if default_dir.exists() {
            dlg = dlg.set_directory(&default_dir);
        }
        if let Some(path) = dlg.pick_file() {
            self.load_project_from_path(path);
        }
    }

    pub fn load_project_from_path(&mut self, path: PathBuf) {
        match Project::load_from_file(&path) {
            Ok(proj) => {
                if self.project_dirty {
                    if let Some(cur_path) = self.project_path.clone() {
                        let _ = self.project.save_to_file(&cur_path);
                    }
                }
                self.stop_all_pads();
                self.stop_all_playlists();
                let name = proj.name.clone();
                self.project = proj;
                self.project_path = Some(path.clone());
                self.project_dirty = false;
                self.current_page = 0;
                self.playlist_cursors = [0, 0];
                self.playlist_playing = [None, None];
                self.playlist_shuffle_history = [Vec::new(), Vec::new()];
                self.playlist_shuffle_next = [None, None];
                self.undo_stack.clear();
                self.config.add_recent_project(path);
                self.preload_project_clips();
                self.hotkeys
                    .rebuild_from_project(&self.project, self.config.global_hotkeys_enabled);
                self.show_toast(format!(
                    "{} '{}'",
                    tr(self.lang(), "Proyecto abierto:", "Project opened:"),
                    name
                ));
            }
            Err(e) => self.show_toast(format!("Error: {}", e)),
        }
    }

    pub fn save_project(&mut self, save_as: bool) {
        let target = if !save_as && self.project_path.is_some() {
            self.project_path.clone()
        } else {
            let default_dir = self
                .project_path
                .as_deref()
                .and_then(|p| p.parent())
                .map(|p| p.to_path_buf())
                .unwrap_or_else(AppConfig::default_projects_dir);
            let _ = std::fs::create_dir_all(&default_dir);
            let default_name = format!("{}.json", sanitize_filename(&self.project.name));
            rfd::FileDialog::new()
                .set_directory(&default_dir)
                .set_file_name(&default_name)
                .add_filter("Proyecto SoundPad (.json)", &["json"])
                .save_file()
        };

        let Some(mut path) = target else {
            return;
        };

        // Ensure clean `.json` extension
        if path.extension().and_then(|e| e.to_str()).map(|e| e.to_ascii_lowercase())
            != Some("json".to_string())
        {
            path.set_extension("json");
        }

        // On "Guardar Como": treat as a brand-new distinct project with its own ID & updated name!
        if save_as {
            let is_different_file = self.project_path.as_ref() != Some(&path);
            if is_different_file {
                self.project.project_id = generate_project_id();
                if let Some(stem) = path.file_stem().and_then(|s| s.to_str()) {
                    let clean_stem = stem.trim_end_matches(".spproj").trim();
                    if !clean_stem.is_empty() {
                        self.project.name = clean_stem.to_string();
                    }
                }
            }
        }

        match self.project.save_to_file(&path) {
            Ok(()) => {
                self.project_path = Some(path.clone());
                self.project_dirty = false;
                clear_emergency_snapshot();
                update_emergency_snapshot(Some(path.clone()), &self.project);
                self.config.add_recent_project(path);
                let lang = self.lang();
                if save_as {
                    self.show_toast(format!(
                        "{} '{}'",
                        tr(lang, "Guardado como proyecto", "Saved as project"),
                        self.project.name
                    ));
                } else {
                    self.show_toast(tr(
                        lang,
                        "Proyecto guardado correctamente",
                        "Project saved successfully",
                    ));
                }
            }
            Err(e) => self.show_toast(format!("Error: {}", e)),
        }
    }

    pub fn export_portable_dialog(&mut self) {
        if let Some(dest) = rfd::FileDialog::new()
            .set_title("Seleccionar carpeta destino para proyecto portable")
            .pick_folder()
        {
            match self
                .project
                .export_portable_bundle(self.project_path.as_deref(), &dest)
            {
                Ok((_file, count)) => {
                    self.show_toast(format!(
                        "Proyecto portable exportado ({} archivos de audio copiados)",
                        count
                    ));
                }
                Err(e) => self.show_toast(format!("Error exportando: {}", e)),
            }
        }
    }

    pub fn resize_grid(&mut self, cols: usize, rows: usize) {
        self.push_undo(tr(self.lang(), "Cambiar tamaño de grilla", "Resize grid"));
        self.project.grid_cols = cols;
        self.project.grid_rows = rows;
        let needed = cols * rows;
        for (p_idx, page) in self.project.pages.iter_mut().enumerate() {
            while page.pads.len() < needed {
                let s = page.pads.len();
                page.pads
                    .push(PadConfig::empty(format!("p{}_slot{}", p_idx, s), s));
            }
        }
        self.project_dirty = true;
    }

    pub fn handle_pad_click(&mut self, page: usize, slot: usize) {
        match self.edit_tool {
            EditTool::Edit => {
                if self.project.pages[page].pads[slot].is_empty() {
                    self.pick_audio_for_pad(page, slot);
                } else {
                    self.open_pad_editor(page, slot);
                }
            }
            EditTool::Copy(None) => {
                self.edit_tool = EditTool::Copy(Some((page, slot)));
            }
            EditTool::Copy(Some((sp, ss))) => {
                if (sp, ss) != (page, slot) {
                    self.push_undo(tr(self.lang(), "Copiar pad", "Copy pad"));
                    let cloned = self.project.pages[sp].pads[ss].clone();
                    self.project.pages[page].pads[slot] = cloned;
                    self.project_dirty = true;
                    self.hotkeys
                        .rebuild_from_project(&self.project, self.config.global_hotkeys_enabled);
                    self.show_toast(tr(self.lang(), "Pad copiado", "Pad copied"));
                }
                self.edit_tool = EditTool::Copy(None);
            }
            EditTool::Move(None) => {
                self.edit_tool = EditTool::Move(Some((page, slot)));
            }
            EditTool::Move(Some((sp, ss))) => {
                if (sp, ss) != (page, slot) {
                    self.push_undo(tr(self.lang(), "Mover pad", "Move pad"));
                    let src = self.project.pages[sp].pads[ss].clone();
                    let dst = self.project.pages[page].pads[slot].clone();
                    self.project.pages[page].pads[slot] = src;
                    self.project.pages[sp].pads[ss] = dst;
                    // Keep any playing audio voice attached to the moved pad's new slot!
                    let key_src = Self::pad_voice_key(sp, ss);
                    let key_dst = Self::pad_voice_key(page, slot);
                    self.audio.swap_voice_keys(&key_src, &key_dst);
                    if self.cue_preview_pad == Some((sp, ss)) {
                        self.cue_preview_pad = Some((page, slot));
                    } else if self.cue_preview_pad == Some((page, slot)) {
                        self.cue_preview_pad = Some((sp, ss));
                    }
                    if sp == page {
                        self.pad_swap_anim = Some((page, ss, slot, Instant::now()));
                    }
                    self.project_dirty = true;
                    self.hotkeys
                        .rebuild_from_project(&self.project, self.config.global_hotkeys_enabled);
                    self.show_toast(tr(self.lang(), "Pads intercambiados", "Pads swapped"));
                }
                self.edit_tool = EditTool::Move(None);
            }
            EditTool::Delete => {
                self.clear_pad(page, slot);
            }
            EditTool::None => {
                if self.project.pages[page].pads[slot].is_empty() {
                    if !self.live_lock {
                        self.pick_audio_for_pad(page, slot);
                    }
                } else {
                    self.trigger_pad(page, slot);
                }
            }
        }
    }

    pub fn trigger_pad(&mut self, page: usize, slot: usize) {
        let Some(pad) = self
            .project
            .pages
            .get(page)
            .and_then(|p| p.pads.get(slot))
            .cloned()
        else {
            return;
        };
        let Some(raw) = &pad.audio_path else {
            return;
        };
        let resolved = Project::resolve_path(self.project_path.as_deref(), raw);
        self.clips.touch(&resolved);
        let Some(clip) = self.clips.get_ready(&resolved) else {
            self.clips.request(&resolved);
            self.show_toast("Cargando audio...");
            return;
        };
        let key = Self::pad_voice_key(page, slot);
        let started = self
            .audio
            .trigger_pad(&key, VoiceGroup::Pad, &pad, clip, 0.0, None, None, None, None);
        if started {
            if let Some(sb_act) = &pad.sb_action_on_start {
                if !sb_act.trim().is_empty() {
                    self.streamerbot.trigger_action(
                        sb_act,
                        &pad.display_title(),
                        page,
                        slot,
                        "start",
                    );
                }
            }
            if pad.solo_mode {
                // Stops other non-SOLO-SAFE pads using each stopping sound's own Release time!
                self.audio.stop_non_solo_safe(&key);
            }
            if pad.timeline_stop {
                self.stop_all_playlists();
            } else if pad.timeline_play && !pad.playlist_play_on_end {
                let target_pl = (pad.playlist_play_target as usize).min(1);
                if self.playlist_playing[target_pl].is_none() {
                    let cursor = self.playlist_cursors[target_pl];
                    self.play_playlist_item(target_pl, cursor);
                }
            }
        }
    }

    pub fn release_pad_hold(&mut self, page: usize, slot: usize) {
        let Some(pad) = self.project.pages.get(page).and_then(|p| p.pads.get(slot)) else {
            return;
        };
        if pad.playback_mode == PlaybackMode::Hold {
            let key = Self::pad_voice_key(page, slot);
            self.audio.stop_voice(&key, Some(pad.release_ms));
        }
    }

    pub fn is_pad_previewing_in_cue(&self, page: usize, slot: usize) -> bool {
        self.cue_preview_pad == Some((page, slot))
            && self.audio.active_voices.contains_key("__sidebar_preview")
    }

    pub fn stop_cue_preview(&mut self) {
        self.audio.stop_voice("__sidebar_preview", Some(30.0));
        self.cue_preview_pad = None;
        self.sidebar_preview_path = None;
    }

    pub fn toggle_preview_pad_in_monitor(&mut self, page: usize, slot: usize) {
        if self.is_pad_previewing_in_cue(page, slot) {
            self.stop_cue_preview();
            return;
        }
        let Some(pad) = self
            .project
            .pages
            .get(page)
            .and_then(|p| p.pads.get(slot))
            .cloned()
        else {
            return;
        };
        let Some(raw) = &pad.audio_path else {
            return;
        };
        let resolved = Project::resolve_path(self.project_path.as_deref(), raw);
        if let Some(clip) = self.clips.get_ready(&resolved) {
            self.audio
                .preview_clip("__sidebar_preview", &pad, clip, None, OutputRouting::Monitor);
            self.cue_preview_pad = Some((page, slot));
            self.sidebar_preview_path = None;
        }
    }

    pub fn pick_audio_for_pad(&mut self, page: usize, slot: usize) {
        if let Some(file) = rfd::FileDialog::new()
            .add_filter(
                "Audio",
                &["wav", "mp3", "flac", "ogg", "m4a", "aac", "aiff"],
            )
            .pick_file()
        {
            self.assign_file_to_pad(page, slot, file);
        }
    }

    pub fn assign_file_to_pad(&mut self, page: usize, slot: usize, path: PathBuf) {
        self.push_undo(format!(
            "{} #{}",
            tr(self.lang(), "Cargar audio en Pad", "Load audio into Pad"),
            slot + 1
        ));
        if let Some(pad) = self
            .project
            .pages
            .get_mut(page)
            .and_then(|p| p.pads.get_mut(slot))
        {
            let key = Self::pad_voice_key(page, slot);
            self.audio.stop_voice(&key, Some(15.0));
            pad.assign_file(path.clone());
            self.clips.request(&path);
            self.project_dirty = true;
            self.dragged_file = None;
        }
    }

    pub fn assign_file_to_next_empty_pad(&mut self, path: PathBuf) {
        let page = self.current_page;
        let lang = self.lang();
        if let Some(slot) = self.project.pages[page]
            .pads
            .iter()
            .position(|p| p.is_empty())
        {
            self.assign_file_to_pad(page, slot, path);
            self.show_toast(format!(
                "{} #{}",
                tr(lang, "Cargado en Pad", "Loaded into Pad"),
                slot + 1
            ));
        } else {
            self.show_toast(tr(
                lang,
                "No hay pads vacíos en esta página",
                "No empty pads on this page",
            ));
        }
    }

    pub fn clear_pad(&mut self, page: usize, slot: usize) {
        self.push_undo(format!(
            "{} #{}",
            tr(self.lang(), "Vaciar Pad", "Clear Pad"),
            slot + 1
        ));
        let key = Self::pad_voice_key(page, slot);
        self.audio.stop_voice(&key, Some(25.0));
        if let Some(pad) = self
            .project
            .pages
            .get_mut(page)
            .and_then(|p| p.pads.get_mut(slot))
        {
            pad.clear();
            self.project_dirty = true;
            self.hotkeys
                .rebuild_from_project(&self.project, self.config.global_hotkeys_enabled);
        }
    }

    pub fn open_pad_editor(&mut self, page: usize, slot: usize) {
        self.open_pad_editor_tab(page, slot, EditorTab::Waveform);
    }

    pub fn open_pad_properties(&mut self, page: usize, slot: usize) {
        self.open_pad_editor_tab(page, slot, EditorTab::Properties);
    }

    fn open_pad_editor_tab(&mut self, page: usize, slot: usize, tab: EditorTab) {
        let Some(pad) = self
            .project
            .pages
            .get(page)
            .and_then(|p| p.pads.get(slot))
            .cloned()
        else {
            return;
        };
        let dur = pad
            .audio_path
            .as_ref()
            .map(|p| Project::resolve_path(self.project_path.as_deref(), p))
            .and_then(|p| self.clips.get_duration_ms(&p))
            .unwrap_or(0.0);
        self.audio.refresh_devices();
        self.pad_editor = Some(PadEditorState::new(
            EditorTarget::Pad { page, slot },
            pad,
            dur,
            tab,
        ));
    }

    pub fn open_playlist_item_properties(&mut self, playlist: usize, index: usize) {
        self.open_playlist_item_editor_tab(playlist, index, EditorTab::Properties);
    }

    pub fn open_playlist_item_editor(&mut self, playlist: usize, index: usize) {
        self.open_playlist_item_editor_tab(playlist, index, EditorTab::Waveform);
    }

    fn open_playlist_item_editor_tab(&mut self, playlist: usize, index: usize, tab: EditorTab) {
        let Some(item) = self.project.playlists[playlist].items.get(index).cloned() else {
            return;
        };
        let dur = item
            .audio_path
            .as_ref()
            .map(|p| Project::resolve_path(self.project_path.as_deref(), p))
            .and_then(|p| self.clips.get_duration_ms(&p))
            .unwrap_or(0.0);
        self.audio.refresh_devices();
        self.pad_editor = Some(PadEditorState::new(
            EditorTarget::PlaylistItem { playlist, index },
            item,
            dur,
            tab,
        ));
    }

    pub fn apply_edited_pad(&mut self, target: EditorTarget, edited: PadConfig) {
        self.push_undo(tr(self.lang(), "Editar propiedades", "Edit properties"));
        if let Some(raw) = &edited.audio_path {
            let resolved = Project::resolve_path(self.project_path.as_deref(), raw);
            self.clips.request(&resolved);
        }
        if edited.loop_mode == LoopMode::Off {
            if let PadNextAction::PlayPad { page: np, slot: ns } = edited.next_on_end {
                if let Some(target_raw) = self
                    .project
                    .pages
                    .get(np)
                    .and_then(|pg| pg.pads.get(ns))
                    .and_then(|tp| tp.audio_path.as_ref())
                {
                    let resolved = Project::resolve_path(self.project_path.as_deref(), target_raw);
                    self.clips.request(&resolved);
                }
            }
        }
        match target {
            EditorTarget::Pad { page, slot } => {
                if let Some(p) = self
                    .project
                    .pages
                    .get_mut(page)
                    .and_then(|pg| pg.pads.get_mut(slot))
                {
                    *p = edited;
                }
                // Clear fired timer markers for this pad so an updated schedule can fire today!
                self.timer_fired_starts
                    .retain(|&(pg, sl, _)| pg != page || sl != slot);
                self.timer_fired_ends
                    .retain(|&(pg, sl, _)| pg != page || sl != slot);
            }
            EditorTarget::PlaylistItem { playlist, index } => {
                if let Some(it) = self.project.playlists[playlist].items.get_mut(index) {
                    *it = edited;
                }
            }
        }
        self.project_dirty = true;
        self.hotkeys
            .rebuild_from_project(&self.project, self.config.global_hotkeys_enabled);
        self.show_toast(tr(
            self.lang(),
            "Propiedades del audio actualizadas",
            "Audio properties updated",
        ));
    }

    pub fn add_file_to_playlist(&mut self, pl_idx: usize, path: PathBuf) {
        self.push_undo(format!(
            "{} {}",
            tr(self.lang(), "Agregar pista a Playlist", "Add track to Playlist"),
            pl_idx + 1
        ));
        let prefix = if pl_idx == 0 { "pl0" } else { "pl1" };
        // Header-only 0-RAM duration probe (actual audio decodes on-demand when played!)
        self.clips.request_duration(&path);
        self.project.playlists[pl_idx].push_file(prefix, path);
        self.project_dirty = true;
    }

    pub fn toggle_play_playlist(&mut self, pl_idx: usize) {
        let key = self.playlist_voice_key(pl_idx);
        if self.audio.active_voices.contains_key(&key) {
            // Pause/resume current track
            let mut tmp = PadConfig::empty("pl", 0);
            tmp.playback_mode = PlaybackMode::PlayPause;
            if let Some(idx) = self.playlist_playing[pl_idx] {
                if let Some(item) = self.project.playlists[pl_idx].items.get(idx) {
                    if let Some(raw) = &item.audio_path {
                        let resolved = Project::resolve_path(self.project_path.as_deref(), raw);
                        if let Some(clip) = self.clips.get_ready(&resolved) {
                            let pl = &self.project.playlists[pl_idx];
                            self.audio.trigger_pad(
                                &key,
                                VoiceGroup::Playlist(pl_idx),
                                &tmp,
                                clip,
                                pl.volume_db,
                                Some(pl.routing),
                                pl.output_device.as_deref(),
                                Some(pl.output_channel_pair),
                                None,
                            );
                            return;
                        }
                    }
                }
            }
        }
        let cursor = self.playlist_cursors[pl_idx];
        self.play_playlist_item(pl_idx, cursor);
    }

    pub fn play_playlist_item(&mut self, pl_idx: usize, index: usize) {
        self.play_playlist_item_internal(pl_idx, index, None);
    }

    fn play_playlist_item_internal(
        &mut self,
        pl_idx: usize,
        index: usize,
        crossfade_ms: Option<f32>,
    ) {
        let len = self.project.playlists[pl_idx].items.len();
        if len == 0 {
            return;
        }
        let idx = index.min(len - 1);
        let item = self.project.playlists[pl_idx].items[idx].clone();
        let Some(raw) = &item.audio_path else {
            return;
        };
        let resolved = Project::resolve_path(self.project_path.as_deref(), raw);
        self.clips.touch(&resolved);
        let Some(clip) = self.clips.get_ready(&resolved) else {
            // Spotify-style on-demand decode: queue track and auto-play the exact ms it's decoded!
            self.clips.request(&resolved);
            self.playlist_cursors[pl_idx] = idx;
            self.pending_playlist_play[pl_idx] = Some((idx, resolved, crossfade_ms));
            return;
        };
        self.pending_playlist_play[pl_idx] = None;

        // Free previous playlist track from PCM RAM (unless pinned by a SoundPad pad!) so playlists never bloat RAM!
        if let Some(prev_path) = self.playlist_last_played_path[pl_idx].replace(resolved.clone()) {
            if prev_path != resolved {
                let pinned = self.collect_pinned_clip_paths();
                if !pinned.contains(&prev_path) {
                    self.clips.evict_path(&prev_path);
                }
            }
        }

        // Preload ONLY the single next upcoming track so Cross-Fade is seamless with minimal RAM!
        if self.project.playlists[pl_idx].shuffle {
            if !self.playlist_shuffle_history[pl_idx].contains(&idx) {
                self.playlist_shuffle_history[pl_idx].push(idx);
            }
            let next_shuf = self.roll_next_shuffle_index(pl_idx, idx);
            self.playlist_shuffle_next[pl_idx] = next_shuf;
            if let Some(ni) = next_shuf {
                if let Some(next_raw) = &self.project.playlists[pl_idx].items[ni].audio_path {
                    self.clips
                        .request(&Project::resolve_path(self.project_path.as_deref(), next_raw));
                }
            }
        } else {
            self.playlist_shuffle_next[pl_idx] = None;
            let next_i = (idx + 1) % len;
            if next_i != idx {
                if let Some(next_raw) = &self.project.playlists[pl_idx].items[next_i].audio_path {
                    self.clips
                        .request(&Project::resolve_path(self.project_path.as_deref(), next_raw));
                }
            }
        }

        let old_key = self.playlist_voice_key(pl_idx);
        let fade_in_override = if let Some(xf_ms) = crossfade_ms {
            self.audio.stop_voice(&old_key, Some(xf_ms));
            self.playlist_voice_slot[pl_idx] = !self.playlist_voice_slot[pl_idx];
            Some(item.fade_in_ms.max(xf_ms * 0.75))
        } else {
            self.audio.stop_group(VoiceGroup::Playlist(pl_idx), None);
            self.playlist_voice_slot[pl_idx] = !self.playlist_voice_slot[pl_idx];
            None
        };

        // Apply MASTER Playlist Properties (Output Device, Channel Pair, Attack, Release, Volume)!
        let pl = &self.project.playlists[pl_idx];
        let mut play_cfg = item;
        play_cfg.playback_mode = PlaybackMode::PlayRestart;
        play_cfg.attack_ms = pl.attack_ms;
        play_cfg.release_ms = pl.release_ms;
        let pl_vol = pl.volume_db;
        let pl_route = pl.routing;
        let pl_dev = pl.output_device.clone();
        let pl_ch = pl.output_channel_pair;
        let stop_pads = pl.stop_pads_on_play;

        let key = self.playlist_voice_key(pl_idx);
        let started = self.audio.trigger_pad(
            &key,
            VoiceGroup::Playlist(pl_idx),
            &play_cfg,
            clip,
            pl_vol,
            Some(pl_route),
            pl_dev.as_deref(),
            Some(pl_ch),
            fade_in_override,
        );
        if started && stop_pads {
            self.audio.stop_non_solo_safe("");
        }
        self.playlist_cursors[pl_idx] = idx;
        self.playlist_playing[pl_idx] = Some(idx);
        self.playlist_xfade_fired[pl_idx] = false;
    }

    pub fn stop_playlist(&mut self, pl_idx: usize) {
        // Activate each playing track's individual Release time!
        self.audio.stop_group(VoiceGroup::Playlist(pl_idx), None);
        self.playlist_playing[pl_idx] = None;
        self.playlist_xfade_fired[pl_idx] = false;
        self.pending_playlist_play[pl_idx] = None;
    }

    pub fn clear_playlist(&mut self, pl_idx: usize) {
        if self.project.playlists[pl_idx].items.is_empty() {
            return;
        }
        let lang = self.lang();
        self.push_undo(format!(
            "{} {}",
            tr(lang, "Vaciar Playlist", "Clear Playlist"),
            pl_idx + 1
        ));
        self.stop_playlist(pl_idx);
        self.project.playlists[pl_idx].items.clear();
        self.playlist_cursors[pl_idx] = 0;
        self.playlist_selected[pl_idx].clear();
        self.playlist_select_anchor[pl_idx] = None;
        self.playlist_shuffle_history[pl_idx].clear();
        self.playlist_shuffle_next[pl_idx] = None;
        self.project_dirty = true;
        self.show_toast(format!(
            "Playlist {} {} (Ctrl+Z)",
            pl_idx + 1,
            tr(lang, "vaciada", "cleared")
        ));
    }

    pub fn remove_selected_playlist_items(&mut self, pl_idx: usize) {
        let len = self.project.playlists[pl_idx].items.len();
        let mut to_remove: Vec<usize> = self.playlist_selected[pl_idx]
            .iter()
            .copied()
            .filter(|&i| i < len)
            .collect();
        if to_remove.is_empty() {
            return;
        }
        let lang = self.lang();
        let count = to_remove.len();
        self.push_undo(format!(
            "{} {} {}",
            tr(lang, "Eliminar", "Remove"),
            count,
            tr(lang, "pistas", "tracks")
        ));
        to_remove.sort_unstable_by(|a, b| b.cmp(a)); // descending order!

        for idx in to_remove {
            if self.playlist_playing[pl_idx] == Some(idx) {
                self.stop_playlist(pl_idx);
            } else if let Some(p) = self.playlist_playing[pl_idx] {
                if p > idx {
                    self.playlist_playing[pl_idx] = Some(p - 1);
                }
            }
            if self.playlist_cursors[pl_idx] > idx {
                self.playlist_cursors[pl_idx] -= 1;
            }
            self.project.playlists[pl_idx].items.remove(idx);
        }

        let new_len = self.project.playlists[pl_idx].items.len();
        if new_len == 0 {
            self.playlist_cursors[pl_idx] = 0;
        } else {
            self.playlist_cursors[pl_idx] = self.playlist_cursors[pl_idx].min(new_len - 1);
        }
        self.playlist_selected[pl_idx].clear();
        self.playlist_select_anchor[pl_idx] = None;
        self.playlist_shuffle_history[pl_idx].clear();
        self.playlist_shuffle_next[pl_idx] = None;
        self.project_dirty = true;
        self.show_toast(format!(
            "{} {} {}",
            count,
            tr(lang, "pistas eliminadas", "tracks removed"),
            "(Ctrl+Z)"
        ));
    }

    pub fn move_selected_playlist_items(&mut self, pl_idx: usize, move_up: bool) {
        let len = self.project.playlists[pl_idx].items.len();
        if len < 2 || self.playlist_selected[pl_idx].is_empty() {
            return;
        }
        let mut sel: Vec<usize> = self.playlist_selected[pl_idx]
            .iter()
            .copied()
            .filter(|&i| i < len)
            .collect();
        sel.sort_unstable();
        if move_up {
            if sel[0] == 0 {
                return;
            }
        } else if *sel.last().unwrap() + 1 >= len {
            return;
        }

        let lang = self.lang();
        self.push_undo(tr(lang, "Mover pistas seleccionadas", "Move selected tracks"));

        let mut new_sel = HashSet::with_capacity(sel.len());
        if move_up {
            for &idx in &sel {
                let target = idx - 1;
                self.project.playlists[pl_idx].items.swap(idx, target);
                if self.playlist_playing[pl_idx] == Some(idx) {
                    self.playlist_playing[pl_idx] = Some(target);
                } else if self.playlist_playing[pl_idx] == Some(target) {
                    self.playlist_playing[pl_idx] = Some(idx);
                }
                if self.playlist_cursors[pl_idx] == idx {
                    self.playlist_cursors[pl_idx] = target;
                } else if self.playlist_cursors[pl_idx] == target {
                    self.playlist_cursors[pl_idx] = idx;
                }
                new_sel.insert(target);
            }
            if let Some(a) = self.playlist_select_anchor[pl_idx] {
                self.playlist_select_anchor[pl_idx] = Some(a.saturating_sub(1));
            }
        } else {
            for &idx in sel.iter().rev() {
                let target = idx + 1;
                self.project.playlists[pl_idx].items.swap(idx, target);
                if self.playlist_playing[pl_idx] == Some(idx) {
                    self.playlist_playing[pl_idx] = Some(target);
                } else if self.playlist_playing[pl_idx] == Some(target) {
                    self.playlist_playing[pl_idx] = Some(idx);
                }
                if self.playlist_cursors[pl_idx] == idx {
                    self.playlist_cursors[pl_idx] = target;
                } else if self.playlist_cursors[pl_idx] == target {
                    self.playlist_cursors[pl_idx] = idx;
                }
                new_sel.insert(target);
            }
            if let Some(a) = self.playlist_select_anchor[pl_idx] {
                self.playlist_select_anchor[pl_idx] = Some((a + 1).min(len - 1));
            }
        }
        self.playlist_selected[pl_idx] = new_sel;
        self.project_dirty = true;
    }

    fn roll_next_shuffle_index(&mut self, pl_idx: usize, cur: usize) -> Option<usize> {
        let pl = &self.project.playlists[pl_idx];
        let len = pl.items.len();
        if len == 0 {
            return None;
        }
        if len == 1 {
            return if pl.mode == PlaylistMode::LoopAll {
                Some(0)
            } else {
                None
            };
        }
        let history = &self.playlist_shuffle_history[pl_idx];
        let mut candidates: Vec<usize> = (0..len)
            .filter(|i| *i != cur && !history.contains(i))
            .collect();
        if candidates.is_empty() {
            if pl.mode == PlaylistMode::LoopAll {
                self.playlist_shuffle_history[pl_idx].clear();
                self.playlist_shuffle_history[pl_idx].push(cur);
                candidates = (0..len).filter(|i| *i != cur).collect();
            } else {
                return None;
            }
        }
        let pick = self.next_rand_usize(candidates.len());
        Some(candidates[pick])
    }

    fn compute_next_playlist_index(&mut self, pl_idx: usize, cur: usize) -> Option<usize> {
        let (len, stop_at_end, loop_at_end, mode, shuffle) = {
            let pl = &self.project.playlists[pl_idx];
            let len = pl.items.len();
            if len == 0 || cur >= len {
                return None;
            }
            let item = &pl.items[cur];
            (
                len,
                item.playlist_stop_at_end,
                item.playlist_loop_at_end,
                pl.mode,
                pl.shuffle,
            )
        };
        if stop_at_end {
            return None;
        }
        if loop_at_end {
            // Find first item of the current block (right after the previous stop marker, or 0)
            let pl = &self.project.playlists[pl_idx];
            let mut block_start = 0;
            for i in (0..cur).rev() {
                if pl.items[i].playlist_stop_at_end {
                    block_start = i + 1;
                    break;
                }
            }
            return Some(block_start.min(len - 1));
        }
        if mode == PlaylistMode::StopAfterEach {
            return None;
        }
        if shuffle {
            if let Some(pre) = self.playlist_shuffle_next[pl_idx].take() {
                if pre < len && pre != cur {
                    return Some(pre);
                }
            }
            return self.roll_next_shuffle_index(pl_idx, cur);
        }
        match mode {
            PlaylistMode::Sequential => {
                if cur + 1 < len {
                    Some(cur + 1)
                } else {
                    None
                }
            }
            PlaylistMode::LoopAll => Some((cur + 1) % len),
            PlaylistMode::StopAfterEach => None,
        }
    }

    pub fn next_playlist_item(&mut self, pl_idx: usize) {
        let len = self.project.playlists[pl_idx].items.len();
        if len == 0 {
            return;
        }
        let cur = self.playlist_playing[pl_idx].unwrap_or(self.playlist_cursors[pl_idx]);
        let next = if self.project.playlists[pl_idx].shuffle {
            self.playlist_shuffle_next[pl_idx]
                .take()
                .filter(|&i| i < len && i != cur)
                .or_else(|| {
                    let candidates: Vec<usize> = (0..len).filter(|&i| i != cur).collect();
                    if candidates.is_empty() {
                        Some(0)
                    } else {
                        let pick = self.next_rand_usize(candidates.len());
                        Some(candidates[pick])
                    }
                })
                .unwrap_or(0)
        } else {
            (cur + 1) % len
        };
        self.play_playlist_item(pl_idx, next);
    }

    pub fn prev_playlist_item(&mut self, pl_idx: usize) {
        let len = self.project.playlists[pl_idx].items.len();
        if len == 0 {
            return;
        }
        let cur = self.playlist_playing[pl_idx].unwrap_or(self.playlist_cursors[pl_idx]);
        let prev = if cur == 0 { len - 1 } else { cur - 1 };
        self.play_playlist_item(pl_idx, prev);
    }

    /// Selects which playlist hardware Media Keys target (active playing playlist, or selected/visible playlist).
    fn target_media_playlist(&self) -> usize {
        if self.playlist_playing[0].is_some() {
            0
        } else if self.playlist_playing[1].is_some() {
            1
        } else if self.main_view == MainView::Playlists
            && self.playlist_display == PlaylistDisplayMode::Only2
        {
            1
        } else if self.main_view == MainView::SoundPad {
            self.config.right_playlist_idx.min(1)
        } else {
            0
        }
    }

    fn handle_media_keys(&mut self, window_focused: bool) {
        let events = self.media_keys.poll(window_focused);
        if events.is_empty() {
            return;
        }
        let pl = self.target_media_playlist();
        let is_playing_any =
            self.playlist_playing[0].is_some() || self.playlist_playing[1].is_some();

        for ev in events {
            match ev {
                MediaKeyEvent::Next => {
                    if is_playing_any {
                        self.next_playlist_item(pl);
                    } else {
                        // Nothing playing in playlist -> Next starts playback!
                        let cur = self.playlist_cursors[pl];
                        self.play_playlist_item(pl, cur);
                    }
                }
                MediaKeyEvent::PlayPause => {
                    if self.playlist_playing[pl].is_some() {
                        self.toggle_play_playlist(pl);
                    } else {
                        let cur = self.playlist_cursors[pl];
                        self.play_playlist_item(pl, cur);
                    }
                }
                MediaKeyEvent::Previous => {
                    self.prev_playlist_item(pl);
                }
                MediaKeyEvent::Stop => {
                    self.stop_all_playlists();
                }
            }
        }
    }

    pub fn stop_all_pads(&mut self) {
        // Activate each playing pad's own Release time!
        self.audio.stop_group(VoiceGroup::Pad, None);
    }

    pub fn stop_all_playlists(&mut self) {
        // Activate each playing playlist track's own Release time!
        self.audio.stop_group(VoiceGroup::Playlist(0), None);
        self.audio.stop_group(VoiceGroup::Playlist(1), None);
        self.playlist_playing = [None, None];
        self.playlist_xfade_fired = [false, false];
    }

    pub fn toggle_input_recording(&mut self) {
        if self.audio.recorder.is_recording() {
            let rec_dir = self
                .project_path
                .as_deref()
                .and_then(|p| p.parent())
                .map(|p| p.join("recordings"))
                .unwrap_or_else(|| AppConfig::default_projects_dir().join("recordings"));
            let stamp = chrono::Local::now().format("%Y%m%d_%H%M%S");
            let dest = rec_dir.join(format!("rec_{}.wav", stamp));
            match self.audio.save_recording(dest) {
                Ok(saved) => {
                    self.assign_file_to_next_empty_pad(saved.clone());
                    self.show_toast(tr(
                        self.lang(),
                        "Grabación guardada y asignada a pad",
                        "Recording saved and assigned to pad",
                    ));
                }
                Err(e) => self.show_toast(format!("Error: {}", e)),
            }
        } else {
            self.audio.recorder.start_recording();
            self.show_toast(tr(
                self.lang(),
                "Grabando desde entrada de audio...",
                "Recording from audio input...",
            ));
        }
    }

    fn process_background_events(&mut self) {
        // 0. Incremental folder-to-playlist import job (smooth percentage progress without freezing UI)
        if let Some(mut job) = self.folder_import.take() {
            let mut done_msg: Option<String> = None;
            if let Some(rx) = &job.scanning_rx {
                if let Ok(files) = rx.try_recv() {
                    job.total = files.len();
                    job.discovered = files;
                    job.scanning_rx = None;
                    if job.total == 0 {
                        let lang = self.lang();
                        done_msg = Some(format!(
                            "{} '{}'",
                            tr(lang, "Sin audios en carpeta", "No audio files in folder"),
                            job.folder_name
                        ));
                    }
                }
            } else {
                // Add tracks in smooth chunks per frame (0-RAM header-only duration probe!)
                let pl_idx = job.playlist_idx;
                let prefix = if pl_idx == 0 { "pl0" } else { "pl1" };
                let batch = ((job.total / 20).max(6)).min(40);
                let end = (job.added + batch).min(job.total);
                for i in job.added..end {
                    let path = job.discovered[i].clone();
                    self.clips.request_duration(&path);
                    self.project.playlists[pl_idx].push_file(prefix, path);
                }
                job.added = end;
                self.project_dirty = true;
                if job.added >= job.total {
                    let lang = self.lang();
                    done_msg = Some(format!(
                        "{} {} {} '{}'",
                        job.total,
                        tr(lang, "pistas agregadas desde", "tracks added from"),
                        tr(lang, "carpeta", "folder"),
                        job.folder_name
                    ));
                }
            }

            if let Some(msg) = done_msg {
                self.show_toast(msg);
            } else {
                self.folder_import = Some(job);
            }
        }

        // 1. Decoded audio clips ready
        let newly_ready = self.clips.poll();
        if let Some(pending) = &self.pending_sidebar_preview {
            if newly_ready.iter().any(|p| p == pending) {
                if let Some(clip) = self.clips.get_ready(pending) {
                    let tmp = PadConfig::empty("prev", 0);
                    self.audio.preview_clip(
                        "__sidebar_preview",
                        &tmp,
                        clip,
                        Some(0.0),
                        OutputRouting::Monitor,
                    );
                }
                self.pending_sidebar_preview = None;
            }
        }
        if let Some((np, ns, pending_path)) = self.pending_next_pad.clone() {
            if newly_ready.iter().any(|p| p == &pending_path) {
                self.pending_next_pad = None;
                self.trigger_pad(np, ns);
            }
        }
        // Auto-start Spotify-style on-demand playlist tracks the instant they finish decoding!
        for pl_idx in 0..2 {
            if let Some((idx, pending_path, xf)) = self.pending_playlist_play[pl_idx].clone() {
                if newly_ready.iter().any(|p| p == &pending_path) {
                    self.pending_playlist_play[pl_idx] = None;
                    self.play_playlist_item_internal(pl_idx, idx, xf);
                }
            }
        }

        // 2. Audio telemetry + Playlist auto-advance & real Cross-Fade
        let finished = self.audio.poll_telemetry();

        // Check if any playing playlist track has Cross-Fade due now (playlist-level OR item-level)!
        for pl_idx in 0..2 {
            if self.playlist_xfade_fired[pl_idx] {
                continue;
            }
            let Some(cur) = self.playlist_playing[pl_idx] else {
                continue;
            };
            let pl = &self.project.playlists[pl_idx];
            let Some(item) = pl.items.get(cur) else {
                continue;
            };
            if item.playlist_stop_at_end {
                continue;
            }
            let xfade_ms = if pl.crossfade_enabled && pl.crossfade_ms >= 50.0 {
                Some(pl.crossfade_ms)
            } else if item.playlist_crossfade_next {
                Some(item.release_ms.max(250.0))
            } else {
                None
            };
            let Some(xf_ms) = xfade_ms else {
                continue;
            };
            if let Some(tel) = self.active_playlist_telemetry(pl_idx) {
                if !tel.paused && !tel.stopping && tel.real_remaining_ms <= xf_ms as f64 {
                    if let Some(next_idx) = self.compute_next_playlist_index(pl_idx, cur) {
                        self.playlist_xfade_fired[pl_idx] = true;
                        self.play_playlist_item_internal(pl_idx, next_idx, Some(xf_ms));
                    }
                }
            }
        }

        for (finished_key, group, natural_end) in finished {
            if finished_key == "__sidebar_preview" {
                self.cue_preview_pad = None;
                self.sidebar_preview_path = None;
            }
            // Trigger Streamer.bot On-End action + next Pad or Playlist on natural pad end!
            if group == VoiceGroup::Pad && natural_end {
                if let Some(rest) = finished_key.strip_prefix("pad_") {
                    let mut parts = rest.split('_');
                    if let (Some(p_s), Some(s_s)) = (parts.next(), parts.next()) {
                        if let (Ok(p_idx), Ok(s_idx)) = (p_s.parse::<usize>(), s_s.parse::<usize>())
                        {
                            if let Some(pad) = self
                                .project
                                .pages
                                .get(p_idx)
                                .and_then(|pg| pg.pads.get(s_idx))
                            {
                                if let Some(sb_act) = &pad.sb_action_on_end {
                                    if !sb_act.trim().is_empty() {
                                        self.streamerbot.trigger_action(
                                            sb_act,
                                            &pad.display_title(),
                                            p_idx,
                                            s_idx,
                                            "end",
                                        );
                                    }
                                }
                            }
                            let next_action = self
                                .project
                                .pages
                                .get(p_idx)
                                .and_then(|pg| pg.pads.get(s_idx))
                                .filter(|pad| pad.loop_mode == LoopMode::Off)
                                .map(|pad| {
                                    if pad.next_on_end != PadNextAction::None {
                                        pad.next_on_end
                                    } else if pad.timeline_play && pad.playlist_play_on_end {
                                        PadNextAction::PlayPlaylist(
                                            (pad.playlist_play_target as usize).min(1),
                                        )
                                    } else {
                                        PadNextAction::None
                                    }
                                })
                                .unwrap_or(PadNextAction::None);

                            match next_action {
                                PadNextAction::None => {}
                                PadNextAction::PlayPad { page: np, slot: ns }
                                    if (np, ns) != (p_idx, s_idx) =>
                                {
                                    let target_raw = self
                                        .project
                                        .pages
                                        .get(np)
                                        .and_then(|pg| pg.pads.get(ns))
                                        .and_then(|tp| tp.audio_path.clone());
                                    if let Some(raw) = target_raw {
                                        let resolved = Project::resolve_path(
                                            self.project_path.as_deref(),
                                            &raw,
                                        );
                                        if self.clips.get_ready(&resolved).is_some() {
                                            self.trigger_pad(np, ns);
                                        } else {
                                            self.clips.request(&resolved);
                                            self.pending_next_pad = Some((np, ns, resolved));
                                        }
                                    }
                                }
                                PadNextAction::PlayPad { .. } => {}
                                PadNextAction::PlayPlaylist(pl_i) => {
                                    let target_pl = pl_i.min(1);
                                    let cursor = self.playlist_cursors[target_pl];
                                    self.play_playlist_item(target_pl, cursor);
                                }
                            }
                        }
                    }
                }
            }
            if let VoiceGroup::Playlist(pl_idx) = group {
                // Only advance if the finished voice is the CURRENT active slot (not an outgoing crossfade!)
                if !natural_end || finished_key != self.playlist_voice_key(pl_idx) {
                    continue;
                }
                let len = self.project.playlists[pl_idx].items.len();
                if let Some(cur) = self.playlist_playing[pl_idx] {
                    if let Some(next_idx) = self.compute_next_playlist_index(pl_idx, cur) {
                        self.play_playlist_item(pl_idx, next_idx);
                    } else {
                        self.playlist_playing[pl_idx] = None;
                        if len > 0 {
                            self.playlist_cursors[pl_idx] = (cur + 1) % len;
                        }
                    }
                }
            }
        }

        // 3. MIDI events (MIDI Learn OR live pad / master playlist triggering)
        let midi_events = self.midi.poll_events();
        for ev in midi_events {
            if let Some(pl_idx) = self.playlist_midi_learning {
                if ev.pressed {
                    let pl = &mut self.project.playlists[pl_idx];
                    pl.midi = Some(ev.binding);
                    pl.midi_enabled = true;
                    self.playlist_midi_learning = None;
                    self.project_dirty = true;
                    self.show_toast(format!(
                        "MIDI maestro asignado a Playlist {}: {}",
                        pl_idx + 1,
                        ev.binding.display()
                    ));
                    continue;
                }
            }
            if let Some(sp) = &mut self.sound_properties {
                if sp.midi_learning && ev.pressed {
                    sp.pad.midi = Some(ev.binding);
                    sp.pad.midi_enabled = true;
                    sp.midi_learning = false;
                    self.show_toast(format!("MIDI asignado: {}", ev.binding.display()));
                    continue;
                }
            }
            if let Some(ed) = &mut self.pad_editor {
                if ed.midi_learning && ev.pressed {
                    ed.pad.midi = Some(ev.binding);
                    ed.pad.midi_enabled = true;
                    ed.midi_learning = false;
                    self.show_toast(format!("MIDI asignado: {}", ev.binding.display()));
                    continue;
                }
            }
            // Match any pad across all pages respecting midi_enabled, channel_mode, and need_armed
            let mut matched = Vec::new();
            for (p_idx, page) in self.project.pages.iter().enumerate() {
                for (s_idx, pad) in page.pads.iter().enumerate() {
                    if !pad.midi_enabled {
                        continue;
                    }
                    if pad.midi_need_armed && !pad.armed {
                        continue;
                    }
                    if let Some(binding) = pad.midi {
                        if binding.matches(ev.binding, pad.midi_channel_mode) {
                            matched.push((p_idx, s_idx));
                        }
                    }
                }
            }
            for (p_idx, s_idx) in matched {
                if ev.pressed {
                    self.trigger_pad(p_idx, s_idx);
                } else {
                    self.release_pad_hold(p_idx, s_idx);
                }
            }

            // Match Master Playlist MIDI triggers (Play / Pause)
            if ev.pressed {
                for pl_idx in 0..2 {
                    let pl = &self.project.playlists[pl_idx];
                    if pl.midi_enabled {
                        if let Some(binding) = pl.midi {
                            if binding.matches(ev.binding, pl.midi_channel_mode) {
                                self.toggle_play_playlist(pl_idx);
                            }
                        }
                    }
                }
            }
        }

        // 4. Global Hotkey events
        let hk_events = self.hotkeys.poll_events();
        for (action, pressed) in hk_events {
            match action {
                HotkeyAction::Pad { page, slot } => {
                    if pressed {
                        self.trigger_pad(page, slot);
                    } else {
                        self.release_pad_hold(page, slot);
                    }
                }
                HotkeyAction::StopAllPads if pressed => self.stop_all_pads(),
                HotkeyAction::StopAllPlaylists if pressed => self.stop_all_playlists(),
                _ => {}
            }
        }

        // 5. Real-time Clock Timer Scheduler (triggers/stops scheduled pads at exact local time!)
        self.process_clock_timers();

        // 6. Experimental Auto LRU RAM Cache Cleanup (runs every 1.5s when enabled)
        if self.config.ram_mode == RamMode::AutoCacheCleanup
            && self.last_lru_cleanup.elapsed() >= Duration::from_millis(1500)
        {
            self.last_lru_cleanup = Instant::now();
            let budget = (self.config.ram_budget_mb.max(64) as usize) * 1024 * 1024;
            if self.clips.total_memory_bytes() > budget {
                let pinned = self.collect_pinned_clip_paths();
                self.clips.evict_lru(&pinned, budget);
            }
        }

        // 7. Streamer.bot WebSocket updates & Local HTTP API remote commands
        let remote_cmds = self.streamerbot.poll();
        for cmd in remote_cmds {
            match cmd {
                RemoteApiCommand::TriggerPad { page, slot } => self.trigger_pad(page, slot),
                RemoteApiCommand::StopPad { page, slot } => {
                    let key = Self::pad_voice_key(page, slot);
                    self.audio.stop_voice(&key, None);
                }
                RemoteApiCommand::StopAllPads => self.stop_all_pads(),
                RemoteApiCommand::StopAllPlaylists => self.stop_all_playlists(),
                RemoteApiCommand::StopAll => {
                    self.stop_all_pads();
                    self.stop_all_playlists();
                }
                RemoteApiCommand::PlaylistPlay(pl_idx) => {
                    let cursor = self.playlist_cursors[pl_idx];
                    self.play_playlist_item(pl_idx, cursor);
                }
                RemoteApiCommand::PlaylistTogglePause(pl_idx) => {
                    self.toggle_play_playlist(pl_idx);
                }
                RemoteApiCommand::PlaylistStop(pl_idx) => self.stop_playlist(pl_idx),
                RemoteApiCommand::PlaylistNext(pl_idx) => self.next_playlist_item(pl_idx),
                RemoteApiCommand::SetMainVolumeDb(db) => {
                    let lin = db_to_linear(db).clamp(0.0, 1.5);
                    self.config.audio.master_volume = lin;
                    self.audio
                        .set_bus_volume(crate::audio::mixer::BusId::Main, lin);
                }
                RemoteApiCommand::SetCueVolumeDb(db) => {
                    let lin = db_to_linear(db).clamp(0.0, 1.5);
                    self.config.audio.monitor_volume = lin;
                    self.audio
                        .set_bus_volume(crate::audio::mixer::BusId::Monitor, lin);
                }
            }
        }
    }

    fn process_clock_timers(&mut self) {
        let now = chrono::Local::now();
        let today = now.ordinal();
        if today != self.timer_day_ordinal {
            self.timer_day_ordinal = today;
            self.timer_fired_starts.clear();
            self.timer_fired_ends.clear();
        }

        let now_sec = now.hour() * 3600 + now.minute() * 60 + now.second();
        let mut to_start: Vec<(usize, usize, u32, bool, String)> = Vec::new();
        let mut to_stop: Vec<(usize, usize, u32, String)> = Vec::new();

        for (p_idx, page) in self.project.pages.iter().enumerate() {
            for (s_idx, pad) in page.pads.iter().enumerate() {
                if !pad.timer_enabled || pad.is_empty() {
                    continue;
                }
                if let Some(start_s) = pad.timer_start_secs {
                    if now_sec >= start_s
                        && now_sec <= start_s.saturating_add(2)
                        && !self.timer_fired_starts.contains(&(p_idx, s_idx, start_s))
                    {
                        to_start.push((
                            p_idx,
                            s_idx,
                            start_s,
                            pad.timer_stop_others,
                            pad.display_title(),
                        ));
                    }
                }
                if let Some(end_s) = pad.timer_end_secs {
                    if now_sec >= end_s
                        && now_sec <= end_s.saturating_add(2)
                        && !self.timer_fired_ends.contains(&(p_idx, s_idx, end_s))
                    {
                        to_stop.push((p_idx, s_idx, end_s, pad.display_title()));
                    }
                }
            }
        }

        for (p_idx, s_idx, start_s, stop_others, title) in to_start {
            self.timer_fired_starts.insert((p_idx, s_idx, start_s));
            let key = Self::pad_voice_key(p_idx, s_idx);
            if stop_others {
                // Stop every active pad AND every active playlist using each sound's own Release!
                self.audio.stop_all_pads_except(&key);
                self.stop_all_playlists();
            }
            // Start the scheduled pad (forcing start if not already playing)
            if !self.audio.active_voices.contains_key(&key) {
                self.trigger_pad(p_idx, s_idx);
            }
            self.show_toast(format!(
                "Timer {} — Reproduciendo '{}'",
                format_clock_hms(start_s),
                title
            ));
        }

        for (p_idx, s_idx, end_s, title) in to_stop {
            self.timer_fired_ends.insert((p_idx, s_idx, end_s));
            let key = Self::pad_voice_key(p_idx, s_idx);
            if self.audio.active_voices.contains_key(&key) {
                // Stop using this pad's own Release!
                self.audio.stop_voice(&key, None);
                self.show_toast(format!(
                    "Timer {} — Deteniendo '{}'",
                    format_clock_hms(end_s),
                    title
                ));
            }
        }
    }
}

impl eframe::App for SoundPadApp {
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        self.process_background_events();

        // Hardware Media Keys (Next / Previous / Play-Pause / Stop) -> control Playlists ONLY when our window is focused!
        let win_focused = ctx.input(|i| i.focused);
        self.handle_media_keys(win_focused);

        // Periodic emergency crash-recovery autosave every 15s while project has unsaved edits!
        if self.project_dirty && self.last_autosave.elapsed() >= Duration::from_secs(15) {
            self.last_autosave = Instant::now();
            update_emergency_snapshot(self.project_path.clone(), &self.project);
            flush_emergency_autosave();
        }

        // Sync fullscreen state with OS viewport
        if let Some(fs) = ctx.input(|i| i.viewport().fullscreen) {
            self.is_fullscreen = fs;
        }

        // F11 toggles fullscreen; ESC exits fullscreen (or cancels Edit Mode)
        if ctx.input(|i| i.key_pressed(egui::Key::F11)) {
            self.is_fullscreen = !self.is_fullscreen;
            ctx.send_viewport_cmd(egui::ViewportCommand::Fullscreen(self.is_fullscreen));
        }

        // Keyboard shortcuts when app is focused (Ctrl+S to save, Ctrl+Z to undo, Esc to exit fullscreen / edit mode)
        if ctx.input(|i| i.modifiers.ctrl && i.key_pressed(egui::Key::S)) && !self.live_lock {
            self.save_project(false);
        }
        if ctx.input(|i| i.modifiers.ctrl && i.key_pressed(egui::Key::Z)) && !self.live_lock {
            self.undo();
        }
        if ctx.input(|i| i.key_pressed(egui::Key::Escape)) {
            if self.is_fullscreen {
                self.is_fullscreen = false;
                ctx.send_viewport_cmd(egui::ViewportCommand::Fullscreen(false));
            } else if self.pad_editor.is_none() {
                self.edit_tool = EditTool::None;
            }
        }

        // OS-level drag & drop from Windows Explorer
        let dropped_os_files: Vec<PathBuf> = ctx.input(|i| {
            i.raw
                .dropped_files
                .iter()
                .filter_map(|f| f.path.clone())
                .filter(|p| is_supported_audio_file(p))
                .collect()
        });
        if !dropped_os_files.is_empty() && !self.live_lock {
            for f in dropped_os_files {
                match self.main_view {
                    MainView::SoundPad => self.assign_file_to_next_empty_pad(f),
                    MainView::Playlists => self.add_file_to_playlist(0, f),
                }
            }
        }

        // Ensure current page pads are decoded on demand (keeps RAM footprint low!)
        self.preload_current_page_clips();

        // Render main layout regions:
        // - SoundPad view: Right-side toggleable Playlist Panel (no left Folder sidebar)
        // - Playlists view: Left-side toggleable Folder Sidebar
        show_top_bar(self, ctx);
        show_bottom_dock(self, ctx);
        show_folder_sidebar(self, ctx);
        show_soundpad_right_playlist_panel(self, ctx);

        egui::CentralPanel::default()
            .frame(
                egui::Frame::NONE
                    .fill(theme::BG_DARK)
                    .inner_margin(egui::Margin::same(10)),
            )
            .show(ctx, |ui| {
                let panel_rect = ui.max_rect();
                match self.main_view {
                    MainView::SoundPad => show_soundpad_view(self, ui),
                    MainView::Playlists => show_playlists_full_view(self, ui),
                }
                // Smooth 300ms transition fade when switching pages or views
                if let Some(start) = self.view_fade_start {
                    let elapsed = start.elapsed().as_secs_f32();
                    if elapsed < theme::ANIM_FADE_SECS {
                        let alpha = ((1.0 - elapsed / theme::ANIM_FADE_SECS) * 145.0) as u8;
                        ui.painter().rect_filled(
                            panel_rect,
                            CornerRadius::ZERO,
                            Color32::from_rgba_unmultiplied(13, 16, 23, alpha),
                        );
                        ctx.request_repaint();
                    } else {
                        self.view_fade_start = None;
                    }
                }
            });

        // Native OS Popup Windows
        show_pad_editor_modal(self, ctx);
        show_sound_properties_modal(self, ctx);
        show_playlist_props_modal(self, ctx);
        show_settings_modal(self, ctx);

        // Emergency Crash Recovery Modal (shown on startup if a previous session crashed with unsaved edits!)
        if let Some(rec) = self.recovery_prompt.clone() {
            let lang = self.lang();
            let mut action_recover = false;
            let mut action_recover_save_as = false;
            let mut action_discard = false;

            let vp_id = egui::ViewportId::from_hash_of("crash_recovery_viewport");
            let size = [480.0, 210.0];
            let mut builder = egui::ViewportBuilder::default()
                .with_title(format!(
                    "SoundPad RS — {}",
                    tr(lang, "Recuperación de Emergencia", "Emergency Crash Recovery")
                ))
                .with_icon(theme::app_icon())
                .with_inner_size(size)
                .with_resizable(false);
            if let Some(init_pos) = self.take_initial_popup_pos(ctx, "crash_recovery", size) {
                builder = builder.with_position(init_pos);
            }
            ctx.show_viewport_immediate(vp_id, builder, |vp_ctx, _class| {
                if vp_ctx.input(|i| i.viewport().close_requested()) {
                    action_discard = true;
                }
                egui::CentralPanel::default()
                    .frame(
                        egui::Frame::NONE
                            .fill(theme::BG_PANEL)
                            .inner_margin(egui::Margin::same(16)),
                    )
                    .show(vp_ctx, |ui| {
                        ui.label(
                            crate::ui::icons::bold_text(
                                tr(
                                    lang,
                                    "Se encontró un autoguardado de emergencia",
                                    "An emergency autosave was found",
                                ),
                                15.0,
                            )
                            .color(theme::ACCENT_AMBER),
                        );
                        ui.add_space(6.0);
                        ui.label(
                            RichText::new(format!(
                                "{}: {}  ({})",
                                tr(lang, "Proyecto", "Project"),
                                rec.project.name,
                                rec.saved_at
                            ))
                            .size(13.0)
                            .color(Color32::WHITE),
                        );
                        if let Some(orig) = &rec.original_path {
                            ui.label(
                                RichText::new(format!(
                                    "{}: {}",
                                    tr(lang, "Archivo original", "Original file"),
                                    orig.display()
                                ))
                                .size(11.0)
                                .color(theme::TEXT_MUTED),
                            );
                        }
                        ui.add_space(6.0);
                        ui.label(
                            RichText::new(tr(
                                lang,
                                "Puedes recuperarlo sobre tu proyecto original (y luego Guardar o Guardar Como) o guardarlo como una copia nueva.",
                                "Recover it into your original project (then Save or Save As), or save it immediately as a new copy.",
                            ))
                            .size(11.5)
                            .color(theme::TEXT_SECONDARY),
                        );
                        ui.add_space(14.0);
                        ui.horizontal(|ui| {
                            if ui
                                .add(
                                    egui::Button::new(
                                        crate::ui::icons::bold_text(
                                            tr(lang, "Recuperar Proyecto", "Recover Project"),
                                            12.5,
                                        )
                                        .color(Color32::WHITE),
                                    )
                                    .fill(theme::ACCENT_EMERALD),
                                )
                                .clicked()
                            {
                                action_recover = true;
                            }
                            if ui
                                .add(
                                    egui::Button::new(
                                        crate::ui::icons::bold_text(
                                            tr(lang, "Guardar Como...", "Save As..."),
                                            12.5,
                                        )
                                        .color(Color32::WHITE),
                                    )
                                    .fill(theme::ACCENT_BLUE),
                                )
                                .clicked()
                            {
                                action_recover_save_as = true;
                            }
                            if ui.button(tr(lang, "Descartar", "Discard")).clicked() {
                                action_discard = true;
                            }
                        });
                    });
            });

            if action_recover || action_recover_save_as {
                self.mark_popup_closed("crash_recovery");
                self.recovery_prompt = None;
                self.project = rec.project;
                self.project_path = rec.original_path;
                self.project_dirty = true;
                self.current_page = 0;
                self.preload_project_clips();
                self.hotkeys
                    .rebuild_from_project(&self.project, self.config.global_hotkeys_enabled);
                clear_emergency_snapshot();
                if action_recover_save_as {
                    self.save_project(true);
                } else {
                    self.show_toast(tr(
                        lang,
                        "Proyecto recuperado — usa Guardar o Guardar Como",
                        "Project recovered — use Save or Save As",
                    ));
                }
            } else if action_discard {
                self.mark_popup_closed("crash_recovery");
                self.recovery_prompt = None;
                clear_emergency_snapshot();
            }
        }

        // Native OS Popup for Page Rename / Manage
        if let Some((pg_idx, mut name_buf)) = self.page_rename_modal.take() {
            let lang = self.lang();
            let mut keep = true;
            let mut save = false;
            let mut duplicate = false;
            let mut delete = false;
            let can_delete = self.project.pages.len() > 1;

            let vp_id = egui::ViewportId::from_hash_of("page_rename_viewport");
            let size = [390.0, 165.0];
            let mut builder = egui::ViewportBuilder::default()
                .with_title(format!(
                    "SoundPad RS — {}",
                    tr(lang, "Editar Página", "Edit Page")
                ))
                .with_icon(theme::app_icon())
                .with_inner_size(size)
                .with_resizable(false);
            if let Some(init_pos) = self.take_initial_popup_pos(ctx, "page_rename", size) {
                builder = builder.with_position(init_pos);
            }

            let mut new_pos: Option<[f32; 2]> = None;
            ctx.show_viewport_immediate(vp_id, builder, |vp_ctx, _class| {
                if let Some(r) = vp_ctx.input(|i| i.viewport().outer_rect) {
                    new_pos = Some([r.left(), r.top()]);
                }
                if vp_ctx.input(|i| i.viewport().close_requested()) {
                    keep = false;
                }
                egui::CentralPanel::default()
                    .frame(
                        egui::Frame::NONE
                            .fill(theme::BG_PANEL)
                            .inner_margin(egui::Margin::same(16)),
                    )
                    .show(vp_ctx, |ui| {
                        ui.label(tr(lang, "Nombre de la página:", "Page name:"));
                        ui.add_space(4.0);
                        let resp = ui.add(
                            egui::TextEdit::singleline(&mut name_buf)
                                .desired_width(ui.available_width()),
                        );
                        if resp.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter)) {
                            save = true;
                        }
                        ui.add_space(12.0);
                        ui.horizontal(|ui| {
                            if ui
                                .add(
                                    egui::Button::new(
                                        RichText::new(tr(lang, "Guardar", "Save")).strong(),
                                    )
                                    .fill(theme::ACCENT_EMERALD),
                                )
                                .clicked()
                            {
                                save = true;
                            }
                            if ui.button(tr(lang, "Duplicar", "Duplicate")).clicked() {
                                duplicate = true;
                            }
                            if can_delete
                                && ui
                                    .add(
                                        egui::Button::new(
                                            RichText::new(tr(lang, "Eliminar", "Delete"))
                                                .color(Color32::WHITE),
                                        )
                                        .fill(theme::ACCENT_RED),
                                    )
                                    .clicked()
                            {
                                delete = true;
                            }
                            if ui.button(tr(lang, "Cancelar", "Cancel")).clicked() {
                                keep = false;
                            }
                        });
                    });
            });

            if let Some(p) = new_pos {
                self.remember_popup_pos("page_rename", p);
            }

            if save {
                self.mark_popup_closed("page_rename");
                let clean = name_buf.trim().to_string();
                if !clean.is_empty() {
                    self.push_undo(tr(lang, "Renombrar página", "Rename page"));
                    if let Some(pg) = self.project.pages.get_mut(pg_idx) {
                        pg.name = clean;
                        self.project_dirty = true;
                        self.show_toast(tr(
                            lang,
                            "Nombre de página actualizado",
                            "Page name updated",
                        ));
                    }
                }
            } else if duplicate {
                self.mark_popup_closed("page_rename");
                self.duplicate_page(pg_idx);
            } else if delete {
                self.mark_popup_closed("page_rename");
                self.delete_page(pg_idx);
            } else if keep {
                self.page_rename_modal = Some((pg_idx, name_buf));
            } else {
                self.mark_popup_closed("page_rename");
            }
        }

        // Floating drag preview badge when dragging a file from Sidebar (clean cursor, no emoji!)
        if let Some(drag_path) = &self.dragged_file {
            ctx.set_cursor_icon(egui::CursorIcon::Grabbing);
            if let Some(pos) = ctx.pointer_hover_pos() {
                let name = drag_path
                    .file_name()
                    .and_then(|s| s.to_str())
                    .unwrap_or("Audio");
                egui::Area::new(egui::Id::new("drag_badge"))
                    .fixed_pos(pos + egui::Vec2::new(14.0, 14.0))
                    .order(egui::Order::Tooltip)
                    .interactable(false)
                    .show(ctx, |ui| {
                        egui::Frame::NONE
                            .fill(theme::ACCENT_BLUE)
                            .corner_radius(CornerRadius::same(6))
                            .inner_margin(egui::Margin::symmetric(10, 5))
                            .show(ui, |ui| {
                                ui.label(
                                    RichText::new(name)
                                        .size(12.5)
                                        .strong()
                                        .color(Color32::WHITE),
                                );
                            });
                    });
            }
            if ctx.input(|i| !i.pointer.any_down()) {
                self.dragged_file = None;
            }
        }

        // Centered animated Toast notification overlay (300ms fade-in + slide, hold, 300ms fade-out)
        if let Some((msg, when)) = &self.toast {
            let elapsed = when.elapsed().as_secs_f32();
            let total_secs = 2.6_f32;
            let fade_secs = theme::ANIM_FADE_SECS; // 0.30 s
            if elapsed < total_secs {
                let (alpha, y_offset) = if elapsed < fade_secs {
                    let t = (elapsed / fade_secs).clamp(0.0, 1.0);
                    let eased = 1.0 - (1.0 - t).powi(3);
                    (eased, (1.0 - eased) * 14.0)
                } else if elapsed > total_secs - fade_secs {
                    let t = ((total_secs - elapsed) / fade_secs).clamp(0.0, 1.0);
                    let eased = t * t * (3.0 - 2.0 * t);
                    (eased, -(1.0 - eased) * 10.0)
                } else {
                    (1.0_f32, 0.0_f32)
                };

                let msg_lower = msg.to_lowercase();
                let is_error = msg_lower.contains("error");
                let is_success = !is_error
                    && (msg_lower.contains("guardad")
                        || msg_lower.contains("saved")
                        || msg_lower.contains("creado")
                        || msg_lower.contains("created")
                        || msg_lower.contains("aplicad")
                        || msg_lower.contains("applied")
                        || msg_lower.contains("actualizad")
                        || msg_lower.contains("updated")
                        || msg_lower.contains("restablecid")
                        || msg_lower.contains("reset")
                        || msg_lower.contains("exportad")
                        || msg_lower.contains("exported")
                        || msg_lower.contains("asignad")
                        || msg_lower.contains("assigned")
                        || msg_lower.contains("copiado")
                        || msg_lower.contains("copied")
                        || msg_lower.contains("intercambiad")
                        || msg_lower.contains("swapped")
                        || msg_lower.contains("agregad")
                        || msg_lower.contains("added")
                        || msg_lower.contains("deshecho")
                        || msg_lower.contains("undone"));
                let accent = if is_error {
                    theme::ACCENT_RED
                } else if is_success {
                    theme::ACCENT_EMERALD
                } else {
                    theme::ACCENT_CYAN
                };
                let bg = Color32::from_rgba_unmultiplied(22, 27, 40, (242.0 * alpha) as u8);
                let border_col = Color32::from_rgba_unmultiplied(
                    accent.r(),
                    accent.g(),
                    accent.b(),
                    (230.0 * alpha) as u8,
                );
                let text_col = Color32::from_rgba_unmultiplied(245, 248, 255, (255.0 * alpha) as u8);
                let shadow_col = Color32::from_black_alpha((130.0 * alpha) as u8);

                egui::Area::new(egui::Id::new("toast_overlay"))
                    .anchor(egui::Align2::CENTER_CENTER, egui::Vec2::new(0.0, y_offset))
                    .order(egui::Order::Tooltip)
                    .interactable(false)
                    .show(ctx, |ui| {
                        let frame_resp = egui::Frame::NONE
                            .fill(bg)
                            .corner_radius(CornerRadius::same(12))
                            .stroke(egui::Stroke::new(1.5_f32, border_col))
                            .inner_margin(egui::Margin::symmetric(20, 12))
                            .show(ui, |ui| {
                                ui.horizontal(|ui| {
                                    ui.spacing_mut().item_spacing.x = 10.0;
                                    let (ic_r, _) = ui.allocate_exact_size(
                                        egui::Vec2::splat(20.0),
                                        egui::Sense::hover(),
                                    );
                                    ui.painter().circle_filled(
                                        ic_r.center(),
                                        10.0,
                                        Color32::from_rgba_unmultiplied(
                                            accent.r(),
                                            accent.g(),
                                            accent.b(),
                                            (48.0 * alpha) as u8,
                                        ),
                                    );
                                    let ic = if is_error {
                                        crate::ui::icons::Icon::Close
                                    } else if is_success {
                                        crate::ui::icons::Icon::Check
                                    } else {
                                        crate::ui::icons::Icon::Play
                                    };
                                    crate::ui::icons::paint_icon(
                                        ui.painter(),
                                        ic_r.shrink(4.0),
                                        ic,
                                        border_col,
                                    );
                                    ui.label(
                                        crate::ui::icons::bold_text(msg, 14.5).color(text_col),
                                    );
                                });
                            });
                        // Subtle drop shadow behind the centered notification card
                        let shadow_r = frame_resp
                            .response
                            .rect
                            .expand(4.0)
                            .translate(egui::Vec2::new(0.0, 4.0));
                        ui.painter().rect_stroke(
                            shadow_r,
                            CornerRadius::same(14),
                            egui::Stroke::new(4.0_f32, shadow_col),
                            egui::StrokeKind::Outside,
                        );
                    });
                ctx.request_repaint();
            } else {
                self.toast = None;
            }
        }

        // Keep crisp 60 FPS refresh while audio, meters, animations, toast, or popups are active
        let (ml, mr) = self.audio.bus_meters(crate::audio::mixer::BusId::Main);
        let (cl, cr) = self.audio.bus_meters(crate::audio::mixer::BusId::Monitor);
        let meters_moving = ml > 1e-4 || mr > 1e-4 || cl > 1e-4 || cr > 1e-4;
        if !self.audio.active_voices.is_empty()
            || meters_moving
            || self.audio.recorder.device_name.is_some()
            || self.pad_editor.is_some()
            || self.view_fade_start.is_some()
            || self.toast.is_some()
            || self.folder_import.is_some()
            || self.clips.has_pending_durations()
            || self.pending_playlist_play[0].is_some()
            || self.pending_playlist_play[1].is_some()
        {
            ctx.request_repaint_after(Duration::from_millis(16));
        } else {
            ctx.request_repaint_after(Duration::from_millis(100));
        }
    }

    fn on_exit(&mut self, _gl: Option<&eframe::glow::Context>) {
        // Persist active project & last_project path cleanly on app close so it always reopens!
        if let Some(path) = self.project_path.clone() {
            if self.project_dirty {
                let _ = self.project.save_to_file(&path);
            }
            self.config.add_recent_project(path);
        } else {
            let dir = AppConfig::default_projects_dir();
            let _ = std::fs::create_dir_all(&dir);
            let fallback = dir.join(format!("{}.json", sanitize_filename(&self.project.name)));
            if self.project.save_to_file(&fallback).is_ok() {
                self.config.add_recent_project(fallback);
            }
        }
        // Clean exit: clear emergency crash-recovery file so next launch opens cleanly!
        clear_emergency_snapshot();
        self.config.save();
    }
}

fn collect_audio_files_recursive(dir: &Path, out: &mut Vec<PathBuf>) {
    let Ok(rd) = std::fs::read_dir(dir) else {
        return;
    };
    let mut subdirs = Vec::new();
    let mut files = Vec::new();
    for entry in rd.flatten() {
        let p = entry.path();
        if p.is_dir() {
            subdirs.push(p);
        } else if is_supported_audio_file(&p) {
            files.push(p);
        }
    }
    files.sort();
    subdirs.sort();
    out.extend(files);
    for sub in subdirs {
        collect_audio_files_recursive(&sub, out);
    }
}
