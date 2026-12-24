use crate::audio::decoder::{is_supported_audio_file, ClipCache};
use crate::audio::engine::AudioEngine;
use crate::audio::mixer::VoiceGroup;
use crate::control::hotkeys::{HotkeyAction, HotkeyController};
use crate::control::midi::MidiController;
use crate::model::config::AppConfig;
use crate::model::pad::{OutputRouting, PadConfig, PlaybackMode};
use crate::model::project::{PlaylistMode, Project};
use crate::ui::pad_editor::{show_pad_editor_modal, PadEditorState};
use crate::ui::playlists_view::{
    show_bottom_dock, show_playlist_props_modal, show_playlists_full_view,
};
use crate::ui::settings_modal::show_settings_modal;
use crate::ui::sidebar_folders::{scan_directory_audio, show_folder_sidebar};
use crate::ui::sound_properties::{
    show_sound_properties_modal, PropertiesOrigin, SoundPropertiesState,
};
use crate::ui::soundpad_grid::show_soundpad_view;
use crate::ui::theme;
use crate::ui::top_bar::show_top_bar;
use egui::{Color32, CornerRadius, RichText};
use std::collections::HashMap;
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

pub struct SoundPadApp {
    pub config: AppConfig,
    pub project: Project,
    pub project_path: Option<PathBuf>,
    pub project_dirty: bool,
    pub audio: AudioEngine,
    pub clips: ClipCache,
    pub midi: MidiController,
    pub hotkeys: HotkeyController,

    pub main_view: MainView,
    pub playlist_display: PlaylistDisplayMode,
    pub edit_tool: EditTool,
    pub live_lock: bool,
    pub current_page: usize,

    pub playlist_cursors: [usize; 2],
    pub playlist_playing: [Option<usize>; 2],
    /// Alternates voice keys (`pl_0_a` / `pl_0_b`) so real cross-fade overlaps smoothly.
    pub playlist_voice_slot: [bool; 2],
    pub playlist_xfade_fired: [bool; 2],

    pub browser_current_dir: Option<PathBuf>,
    pub browser_entries: Vec<PathBuf>,
    pub browser_search: String,
    pub dragged_file: Option<PathBuf>,
    pub sidebar_preview_path: Option<PathBuf>,
    pub cue_preview_pad: Option<(usize, usize)>,
    pub pending_sidebar_preview: Option<PathBuf>,

    pub pad_editor: Option<PadEditorState>,
    pub sound_properties: Option<SoundPropertiesState>,
    pub playlist_props_modal: Option<usize>,
    pub settings_open: bool,
    pub new_project_name_input: Option<String>,
    pub page_rename_modal: Option<(usize, String)>,
    pub pad_textures: HashMap<PathBuf, egui::TextureHandle>,
    pub is_fullscreen: bool,
    pub view_fade_start: Option<Instant>,
    pub toast: Option<(String, Instant)>,
}

impl SoundPadApp {
    pub fn new(cc: &eframe::CreationContext<'_>) -> Self {
        theme::apply_studio_theme(&cc.egui_ctx);

        let config = AppConfig::load();
        let (project, project_path) = config
            .last_project
            .as_ref()
            .and_then(|p| Project::load_from_file(p).ok().map(|proj| (proj, Some(p.clone()))))
            .unwrap_or_else(|| (Project::new("Mi Proyecto Live"), None));

        let audio = AudioEngine::new(&config.audio);
        let mut clips = ClipCache::new();
        for p in project.collect_all_audio_paths(project_path.as_deref()) {
            clips.request(&p);
        }

        let midi = MidiController::new(config.midi_input_port.as_deref());
        let mut hotkeys = HotkeyController::new();
        hotkeys.rebuild_from_project(&project, config.global_hotkeys_enabled);

        let browser_current_dir = config.pinned_folders.first().cloned();
        let browser_entries = browser_current_dir
            .as_deref()
            .map(scan_directory_audio)
            .unwrap_or_default();

        Self {
            config,
            project,
            project_path,
            project_dirty: false,
            audio,
            clips,
            midi,
            hotkeys,
            main_view: MainView::SoundPad,
            playlist_display: PlaylistDisplayMode::Both,
            edit_tool: EditTool::None,
            live_lock: false,
            current_page: 0,
            playlist_cursors: [0, 0],
            playlist_playing: [None, None],
            playlist_voice_slot: [false, false],
            playlist_xfade_fired: [false, false],
            browser_current_dir,
            browser_entries,
            browser_search: String::new(),
            dragged_file: None,
            sidebar_preview_path: None,
            cue_preview_pad: None,
            pending_sidebar_preview: None,
            pad_editor: None,
            sound_properties: None,
            playlist_props_modal: None,
            settings_open: false,
            new_project_name_input: None,
            page_rename_modal: None,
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

    pub fn popup_initial_pos(
        &self,
        ctx: &egui::Context,
        key: &str,
        size: [f32; 2],
    ) -> egui::Pos2 {
        let saved = self.config.popup_positions.get(key).copied();
        theme::compute_safe_popup_pos(ctx, saved, size)
    }

    pub fn remember_popup_pos(&mut self, key: &str, pos: [f32; 2]) {
        self.config.popup_positions.insert(key.to_string(), pos);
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

    pub fn duplicate_page(&mut self, idx: usize) {
        if let Some(pg) = self.project.pages.get(idx).cloned() {
            let mut copy = pg;
            copy.name = format!("{} (Copia)", copy.name);
            let insert_at = (idx + 1).min(self.project.pages.len());
            self.project.pages.insert(insert_at, copy);
            self.current_page = insert_at;
            self.project_dirty = true;
            self.hotkeys
                .rebuild_from_project(&self.project, self.config.global_hotkeys_enabled);
            self.show_toast("Página duplicada");
        }
    }

    pub fn delete_page(&mut self, idx: usize) {
        if self.project.pages.len() <= 1 || idx >= self.project.pages.len() {
            return;
        }
        self.stop_all_pads();
        self.project.pages.remove(idx);
        if self.current_page >= self.project.pages.len() {
            self.current_page = self.project.pages.len() - 1;
        }
        self.project_dirty = true;
        self.hotkeys
            .rebuild_from_project(&self.project, self.config.global_hotkeys_enabled);
        self.show_toast("Página eliminada");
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
        let paths = self
            .project
            .collect_all_audio_paths(self.project_path.as_deref());
        for p in &paths {
            self.clips.request(p);
        }
        self.clips.prune_unused(&paths);
    }

    pub fn create_new_project(&mut self, name: String) {
        self.stop_all_pads();
        self.stop_all_playlists();
        self.project = Project::new(name.clone());
        self.project_path = None;
        self.project_dirty = true;
        self.current_page = 0;
        self.playlist_cursors = [0, 0];
        self.playlist_playing = [None, None];
        self.hotkeys
            .rebuild_from_project(&self.project, self.config.global_hotkeys_enabled);
        self.show_toast(format!("Proyecto '{}' creado", name));
    }

    pub fn open_project_dialog(&mut self) {
        if let Some(path) = rfd::FileDialog::new()
            .add_filter("SoundPad Project", &["json"])
            .pick_file()
        {
            self.load_project_from_path(path);
        }
    }

    pub fn load_project_from_path(&mut self, path: PathBuf) {
        match Project::load_from_file(&path) {
            Ok(proj) => {
                self.stop_all_pads();
                self.stop_all_playlists();
                let name = proj.name.clone();
                self.project = proj;
                self.project_path = Some(path.clone());
                self.project_dirty = false;
                self.current_page = 0;
                self.playlist_cursors = [0, 0];
                self.playlist_playing = [None, None];
                self.config.add_recent_project(path);
                self.preload_project_clips();
                self.hotkeys
                    .rebuild_from_project(&self.project, self.config.global_hotkeys_enabled);
                self.show_toast(format!("Proyecto '{}' abierto", name));
            }
            Err(e) => self.show_toast(format!("Error: {}", e)),
        }
    }

    pub fn save_project(&mut self, save_as: bool) {
        let target = if !save_as && self.project_path.is_some() {
            self.project_path.clone()
        } else {
            let default_dir = AppConfig::default_projects_dir();
            let _ = std::fs::create_dir_all(&default_dir);
            let default_name = format!("{}.spproj.json", self.project.name.replace(' ', "_"));
            rfd::FileDialog::new()
                .set_directory(&default_dir)
                .set_file_name(&default_name)
                .add_filter("SoundPad Project", &["json"])
                .save_file()
        };

        let Some(path) = target else {
            return;
        };

        match self.project.save_to_file(&path) {
            Ok(()) => {
                self.project_path = Some(path.clone());
                self.project_dirty = false;
                self.config.add_recent_project(path);
                self.show_toast("Proyecto guardado correctamente");
            }
            Err(e) => self.show_toast(format!("Error al guardar: {}", e)),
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
                    let cloned = self.project.pages[sp].pads[ss].clone();
                    self.project.pages[page].pads[slot] = cloned;
                    self.project_dirty = true;
                    self.hotkeys
                        .rebuild_from_project(&self.project, self.config.global_hotkeys_enabled);
                    self.show_toast("Pad copiado");
                }
                self.edit_tool = EditTool::Copy(None);
            }
            EditTool::Move(None) => {
                self.edit_tool = EditTool::Move(Some((page, slot)));
            }
            EditTool::Move(Some((sp, ss))) => {
                if (sp, ss) != (page, slot) {
                    let src = self.project.pages[sp].pads[ss].clone();
                    let dst = self.project.pages[page].pads[slot].clone();
                    self.project.pages[page].pads[slot] = src;
                    self.project.pages[sp].pads[ss] = dst;
                    self.project_dirty = true;
                    self.hotkeys
                        .rebuild_from_project(&self.project, self.config.global_hotkeys_enabled);
                    self.show_toast("Pads intercambiados");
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
        let Some(clip) = self.clips.get_ready(&resolved) else {
            self.clips.request(&resolved);
            self.show_toast("Cargando audio...");
            return;
        };
        let key = Self::pad_voice_key(page, slot);
        let started = self
            .audio
            .trigger_pad(&key, VoiceGroup::Pad, &pad, clip, 0.0, None, None);
        if started {
            if pad.solo_mode {
                // Stops other non-SOLO-SAFE pads using each stopping sound's own Release time!
                self.audio.stop_non_solo_safe(&key);
            }
            if pad.timeline_stop {
                self.stop_all_playlists();
            } else if pad.timeline_play && self.playlist_playing[0].is_none() {
                let cursor = self.playlist_cursors[0];
                self.play_playlist_item(0, cursor);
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
        if let Some(slot) = self.project.pages[page]
            .pads
            .iter()
            .position(|p| p.is_empty())
        {
            self.assign_file_to_pad(page, slot, path);
            self.show_toast(format!("Cargado en Pad #{}", slot + 1));
        } else {
            self.show_toast("No hay pads vacíos en esta página");
        }
    }

    pub fn clear_pad(&mut self, page: usize, slot: usize) {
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
            .and_then(|p| self.clips.get_ready(&p))
            .map(|c| c.duration_ms)
            .unwrap_or(0.0);
        self.pad_editor = Some(PadEditorState::new(
            EditorTarget::Pad { page, slot },
            pad,
            dur,
        ));
    }

    pub fn open_pad_properties(&mut self, page: usize, slot: usize) {
        let Some(pad) = self
            .project
            .pages
            .get(page)
            .and_then(|p| p.pads.get(slot))
            .cloned()
        else {
            return;
        };
        self.audio.refresh_devices();
        self.sound_properties = Some(SoundPropertiesState::new(
            PropertiesOrigin::Direct(EditorTarget::Pad { page, slot }),
            pad,
        ));
    }

    pub fn open_playlist_item_properties(&mut self, playlist: usize, index: usize) {
        let Some(item) = self.project.playlists[playlist].items.get(index).cloned() else {
            return;
        };
        self.audio.refresh_devices();
        self.sound_properties = Some(SoundPropertiesState::new(
            PropertiesOrigin::Direct(EditorTarget::PlaylistItem { playlist, index }),
            item,
        ));
    }

    pub fn open_playlist_item_editor(&mut self, playlist: usize, index: usize) {
        let Some(item) = self.project.playlists[playlist].items.get(index).cloned() else {
            return;
        };
        let dur = item
            .audio_path
            .as_ref()
            .map(|p| Project::resolve_path(self.project_path.as_deref(), p))
            .and_then(|p| self.clips.get_ready(&p))
            .map(|c| c.duration_ms)
            .unwrap_or(0.0);
        self.pad_editor = Some(PadEditorState::new(
            EditorTarget::PlaylistItem { playlist, index },
            item,
            dur,
        ));
    }

    pub fn apply_edited_pad(&mut self, target: EditorTarget, edited: PadConfig) {
        if let Some(raw) = &edited.audio_path {
            let resolved = Project::resolve_path(self.project_path.as_deref(), raw);
            self.clips.request(&resolved);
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
        self.show_toast("Propiedades del audio actualizadas");
    }

    pub fn add_file_to_playlist(&mut self, pl_idx: usize, path: PathBuf) {
        let prefix = if pl_idx == 0 { "pl0" } else { "pl1" };
        self.clips.request(&path);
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
                            let pl_vol = self.project.playlists[pl_idx].volume_db;
                            let pl_route = self.project.playlists[pl_idx].routing;
                            self.audio.trigger_pad(
                                &key,
                                VoiceGroup::Playlist(pl_idx),
                                &tmp,
                                clip,
                                pl_vol,
                                Some(pl_route),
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
        let Some(clip) = self.clips.get_ready(&resolved) else {
            self.clips.request(&resolved);
            self.show_toast("Cargando pista de playlist...");
            return;
        };

        let old_key = self.playlist_voice_key(pl_idx);
        let fade_in_override = if let Some(xf_ms) = crossfade_ms {
            // True broadcast Cross-Fade: fade out outgoing track over `xf_ms` while fading in incoming track!
            self.audio.stop_voice(&old_key, Some(xf_ms));
            self.playlist_voice_slot[pl_idx] = !self.playlist_voice_slot[pl_idx];
            Some(item.fade_in_ms.max(xf_ms * 0.75))
        } else {
            // Stop previous playlist voice using its own Release time
            self.audio.stop_group(VoiceGroup::Playlist(pl_idx), None);
            self.playlist_voice_slot[pl_idx] = !self.playlist_voice_slot[pl_idx];
            None
        };

        let mut play_cfg = item;
        play_cfg.playback_mode = PlaybackMode::PlayRestart;
        let pl_vol = self.project.playlists[pl_idx].volume_db;
        let override_routing = if play_cfg.output_device.is_some() {
            None
        } else {
            Some(self.project.playlists[pl_idx].routing)
        };
        let key = self.playlist_voice_key(pl_idx);
        let started = self.audio.trigger_pad(
            &key,
            VoiceGroup::Playlist(pl_idx),
            &play_cfg,
            clip,
            pl_vol,
            override_routing,
            fade_in_override,
        );
        if started && self.project.playlists[pl_idx].stop_pads_on_play {
            // Stops active pads using each pad's own Release (respecting SOLO SAFE!)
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
    }

    fn compute_next_playlist_index(&self, pl_idx: usize, cur: usize) -> Option<usize> {
        let pl = &self.project.playlists[pl_idx];
        let len = pl.items.len();
        if len == 0 || cur >= len {
            return None;
        }
        let item = &pl.items[cur];
        if item.playlist_stop_at_end {
            return None;
        }
        if item.playlist_loop_at_end {
            // Find first item of the current block (right after the previous stop marker, or 0)
            let mut block_start = 0;
            for i in (0..cur).rev() {
                if pl.items[i].playlist_stop_at_end {
                    block_start = i + 1;
                    break;
                }
            }
            return Some(block_start.min(len - 1));
        }
        match pl.mode {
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
        let next = (cur + 1) % len;
        self.play_playlist_item(pl_idx, next);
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
                    self.show_toast("Grabación guardada y asignada a pad");
                }
                Err(e) => self.show_toast(format!("Error grabación: {}", e)),
            }
        } else {
            self.audio.recorder.start_recording();
            self.show_toast("⏺ Grabando desde entrada de audio...");
        }
    }

    fn process_background_events(&mut self) {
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

        // 3. MIDI events (MIDI Learn OR live pad triggering)
        let midi_events = self.midi.poll_events();
        for ev in midi_events {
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

            // Also match MIDI bindings assigned to Playlist items
            if ev.pressed {
                let mut matched_pl = Vec::new();
                for (pl_idx, pl) in self.project.playlists.iter().enumerate() {
                    for (it_idx, item) in pl.items.iter().enumerate() {
                        if !item.midi_enabled {
                            continue;
                        }
                        if let Some(binding) = item.midi {
                            if binding.matches(ev.binding, item.midi_channel_mode) {
                                matched_pl.push((pl_idx, it_idx));
                            }
                        }
                    }
                }
                for (pl_idx, it_idx) in matched_pl {
                    self.play_playlist_item(pl_idx, it_idx);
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
    }
}

impl eframe::App for SoundPadApp {
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        self.process_background_events();

        // Sync fullscreen state with OS viewport
        if let Some(fs) = ctx.input(|i| i.viewport().fullscreen) {
            self.is_fullscreen = fs;
        }

        // F11 toggles fullscreen; ESC exits fullscreen (or cancels Edit Mode)
        if ctx.input(|i| i.key_pressed(egui::Key::F11)) {
            self.is_fullscreen = !self.is_fullscreen;
            ctx.send_viewport_cmd(egui::ViewportCommand::Fullscreen(self.is_fullscreen));
        }

        // Keyboard shortcuts when app is focused (Ctrl+S to save, Esc to exit fullscreen / edit mode)
        if ctx.input(|i| i.modifiers.ctrl && i.key_pressed(egui::Key::S)) && !self.live_lock {
            self.save_project(false);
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

        // Render main layout regions
        show_top_bar(self, ctx);
        show_bottom_dock(self, ctx);
        show_folder_sidebar(self, ctx);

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

        // Native OS Popup for Page Rename / Manage
        if let Some((pg_idx, mut name_buf)) = self.page_rename_modal.take() {
            let mut keep = true;
            let mut save = false;
            let mut duplicate = false;
            let mut delete = false;
            let can_delete = self.project.pages.len() > 1;

            let vp_id = egui::ViewportId::from_hash_of("page_rename_viewport");
            let size = [390.0, 165.0];
            let init_pos = self.popup_initial_pos(ctx, "page_rename", size);
            let builder = egui::ViewportBuilder::default()
                .with_title("SoundPad RS — Editar Página")
                .with_icon(theme::app_icon())
                .with_position(init_pos)
                .with_inner_size(size)
                .with_resizable(false);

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
                        ui.label("Nombre de la página:");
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
                                    egui::Button::new(RichText::new("Guardar").strong())
                                        .fill(theme::ACCENT_EMERALD),
                                )
                                .clicked()
                            {
                                save = true;
                            }
                            if ui.button("Duplicar").clicked() {
                                duplicate = true;
                            }
                            if can_delete
                                && ui
                                    .add(
                                        egui::Button::new(
                                            RichText::new("Eliminar").color(Color32::WHITE),
                                        )
                                        .fill(theme::ACCENT_RED),
                                    )
                                    .clicked()
                            {
                                delete = true;
                            }
                            if ui.button("Cancelar").clicked() {
                                keep = false;
                            }
                        });
                    });
            });

            if let Some(p) = new_pos {
                self.remember_popup_pos("page_rename", p);
            }

            if save {
                let clean = name_buf.trim().to_string();
                if !clean.is_empty() {
                    if let Some(pg) = self.project.pages.get_mut(pg_idx) {
                        pg.name = clean;
                        self.project_dirty = true;
                        self.show_toast("Nombre de página actualizado");
                    }
                }
            } else if duplicate {
                self.duplicate_page(pg_idx);
            } else if delete {
                self.delete_page(pg_idx);
            } else if keep {
                self.page_rename_modal = Some((pg_idx, name_buf));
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

        // Toast notification overlay
        if let Some((msg, when)) = &self.toast {
            if when.elapsed() < Duration::from_secs(3) {
                egui::Area::new(egui::Id::new("toast_overlay"))
                    .anchor(egui::Align2::CENTER_TOP, egui::Vec2::new(0.0, 62.0))
                    .order(egui::Order::Foreground)
                    .interactable(false)
                    .show(ctx, |ui| {
                        egui::Frame::NONE
                            .fill(theme::BG_ELEVATED)
                            .corner_radius(CornerRadius::same(8))
                            .stroke(egui::Stroke::new(1.0_f32, theme::ACCENT_CYAN))
                            .inner_margin(egui::Margin::symmetric(14, 7))
                            .show(ui, |ui| {
                                ui.label(
                                    RichText::new(msg)
                                        .size(12.5)
                                        .strong()
                                        .color(Color32::WHITE),
                                );
                            });
                    });
            } else {
                self.toast = None;
            }
        }

        // Keep crisp 60 FPS refresh while audio, meters, animations, or popups are active
        let (ml, mr) = self.audio.bus_meters(crate::audio::mixer::BusId::Main);
        let (cl, cr) = self.audio.bus_meters(crate::audio::mixer::BusId::Monitor);
        let meters_moving = ml > 1e-4 || mr > 1e-4 || cl > 1e-4 || cr > 1e-4;
        if !self.audio.active_voices.is_empty()
            || meters_moving
            || self.audio.recorder.device_name.is_some()
            || self.pad_editor.is_some()
            || self.view_fade_start.is_some()
        {
            ctx.request_repaint_after(Duration::from_millis(16));
        } else {
            ctx.request_repaint_after(Duration::from_millis(100));
        }
    }
}
