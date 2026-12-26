use crate::audio::decoder::DecodedClip;
use crate::control::hotkeys::AVAILABLE_HOTKEY_KEYS;
use crate::model::pad::{
    format_clock_hms, format_time_ms, parse_clock_hms, parse_time_ms, HotkeyBinding, OutputRouting,
    PadConfig, PadNextAction,
};
use crate::model::project::Project;
use crate::ui::app::{EditorTarget, SoundPadApp};
use crate::ui::i18n::tr;
use crate::ui::icons::{self, Icon};
use crate::ui::sound_properties::{render_sound_properties_tab, SoundPropertiesContext};
use crate::ui::theme;
use chrono::Timelike;
use egui::{Color32, CornerRadius, Pos2, Rect, RichText, Sense, Stroke, StrokeKind, Vec2};
use std::sync::Arc;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum EditorTab {
    #[default]
    Waveform,
    Properties,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum DragHandle {
    None,
    Start,
    StartPosition,
    End,
}

pub struct PadEditorState {
    pub target: EditorTarget,
    pub active_tab: EditorTab,
    pub pad: PadConfig,
    pub zoom: f32,        // 1.0 = full clip visible, up to 60.0
    pub scroll_frac: f32, // 0.0..1.0 left edge of viewport
    pub start_text: String,
    pub start_pos_text: String,
    pub end_text: String,
    pub target_duration_text: String,
    pub synced_duration_ms: f64,
    pub preview_on_monitor: bool,
    pub midi_learning: bool,
    pub timer_start_text: String,
    pub timer_end_enabled: bool,
    pub timer_end_text: String,
    drag_handle: DragHandle,
    pub hotkey_ctrl: bool,
    pub hotkey_alt: bool,
    pub hotkey_shift: bool,
    pub hotkey_key: String,
}

impl PadEditorState {
    pub fn new(
        target: EditorTarget,
        mut pad: PadConfig,
        clip_duration_ms: f64,
        initial_tab: EditorTab,
    ) -> Self {
        if pad.next_on_end == PadNextAction::None && pad.timeline_play && pad.playlist_play_on_end {
            pad.next_on_end =
                PadNextAction::PlayPlaylist((pad.playlist_play_target as usize).min(1));
        }
        let end_ms = pad.end_ms.unwrap_or(clip_duration_ms);
        let real_ms = pad.real_duration_ms(clip_duration_ms);
        let (hk_ctrl, hk_alt, hk_shift, hk_key) = match &pad.hotkey {
            Some(hk) => (hk.ctrl, hk.alt, hk.shift, hk.key.clone()),
            None => (false, false, false, String::new()),
        };
        let now = chrono::Local::now();
        let default_start = (now.hour() * 3600 + now.minute() * 60 + 60) % 86_400;
        let timer_start_text = pad
            .timer_start_secs
            .map(format_clock_hms)
            .unwrap_or_else(|| format_clock_hms(default_start));
        let timer_end_enabled = pad.timer_end_secs.is_some();
        let timer_end_text = pad
            .timer_end_secs
            .map(format_clock_hms)
            .unwrap_or_else(|| format_clock_hms((default_start + 300) % 86_400));

        Self {
            target,
            active_tab: initial_tab,
            start_text: format_time_ms(pad.start_ms),
            start_pos_text: format_time_ms(pad.start_position_ms.max(pad.start_ms)),
            end_text: format_time_ms(end_ms),
            target_duration_text: format_time_ms(real_ms),
            synced_duration_ms: clip_duration_ms,
            pad,
            zoom: 1.0,
            scroll_frac: 0.0,
            preview_on_monitor: true,
            midi_learning: false,
            timer_start_text,
            timer_end_enabled,
            timer_end_text,
            drag_handle: DragHandle::None,
            hotkey_ctrl: hk_ctrl,
            hotkey_alt: hk_alt,
            hotkey_shift: hk_shift,
            hotkey_key: hk_key,
        }
    }

    fn sync_time_strings(&mut self, clip_duration_ms: f64) {
        let end_ms = self.pad.end_ms.unwrap_or(clip_duration_ms);
        if self.pad.start_position_ms < self.pad.start_ms {
            self.pad.start_position_ms = self.pad.start_ms;
        }
        if self.pad.start_position_ms > end_ms {
            self.pad.start_position_ms = end_ms;
        }
        self.start_text = format_time_ms(self.pad.start_ms);
        self.start_pos_text = format_time_ms(self.pad.start_position_ms);
        self.end_text = format_time_ms(end_ms);
        self.target_duration_text = format_time_ms(self.pad.real_duration_ms(clip_duration_ms));
    }
}

pub fn show_pad_editor_modal(app: &mut SoundPadApp, ctx: &egui::Context) {
    let Some(mut editor) = app.pad_editor.take() else {
        return;
    };

    let is_playlist_item = matches!(editor.target, EditorTarget::PlaylistItem { .. });
    let resolved_path = editor
        .pad
        .audio_path
        .as_ref()
        .map(|p| Project::resolve_path(app.project_path.as_deref(), p));

    if let Some(p) = &resolved_path {
        app.clips.request(p);
    }
    let clip: Option<Arc<DecodedClip>> = resolved_path
        .as_ref()
        .and_then(|p| app.clips.get_ready(p));

    let clip_duration_ms = clip.as_ref().map(|c| c.duration_ms).unwrap_or(0.0);
    if clip_duration_ms > 0.0 && (editor.synced_duration_ms - clip_duration_ms).abs() > 1.0 {
        editor.synced_duration_ms = clip_duration_ms;
        editor.sync_time_strings(clip_duration_ms);
    }
    let preview_voice_key = "__editor_preview";
    let preview_tel = app.audio.active_voices.get(preview_voice_key).cloned();
    let live_tel = match editor.target {
        EditorTarget::Pad { page, slot } => app
            .audio
            .active_voices
            .get(&SoundPadApp::pad_voice_key(page, slot))
            .cloned(),
        EditorTarget::PlaylistItem { playlist, index } => {
            if app.playlist_playing[playlist] == Some(index) {
                app.active_playlist_telemetry(playlist)
            } else {
                None
            }
        }
    };
    let active_playhead_tel = preview_tel.clone().or(live_tel);

    // Snapshot project/audio info for the Properties tab inside this unified window!
    let outputs = app.audio.available_outputs.clone();
    let sb_actions: Vec<String> = app
        .streamerbot
        .actions
        .iter()
        .map(|a| a.name.clone())
        .collect();
    let playlist_names: [String; 2] = [
        app.project.playlists[0].name.clone(),
        app.project.playlists[1].name.clone(),
    ];
    let pages_summary: Vec<(String, Vec<(usize, String, bool)>)> = app
        .project
        .pages
        .iter()
        .map(|pg| {
            let pads = pg
                .pads
                .iter()
                .enumerate()
                .map(|(idx, p)| (idx, p.display_title(), !p.is_empty()))
                .collect();
            (pg.name.clone(), pads)
        })
        .collect();
    let self_pad_coords: Option<(usize, usize)> = match editor.target {
        EditorTarget::Pad { page, slot } => Some((page, slot)),
        _ => None,
    };

    let mut save_and_close = false;
    let mut cancel_and_close = false;
    let mut trigger_preview: Option<Option<f64>> = None;
    let mut stop_preview = false;
    let mut change_file = false;
    let mut live_params_changed = false;
    let mut refresh_audio_devices = false;

    let lang = app.lang();
    let title = format!(
        "SoundPad RS — {}: {}",
        tr(lang, "Editar", "Edit"),
        editor.pad.display_title()
    );
    let viewport_id = egui::ViewportId::from_hash_of("pad_editor_viewport");
    let min_size = [760.0, 520.0];
    let ideal_size = if is_playlist_item {
        [940.0, 630.0]
    } else {
        [960.0, 745.0]
    };
    let size = theme::compute_fit_popup_size(ctx, ideal_size, min_size);
    let mut builder = egui::ViewportBuilder::default()
        .with_title(title)
        .with_icon(theme::app_icon())
        .with_inner_size(size)
        .with_min_inner_size(min_size);
    // Only set position on the FIRST frame the window opens -> zero drag jitter!
    if let Some(init_pos) = app.take_initial_popup_pos(ctx, "pad_editor", size) {
        builder = builder.with_position(init_pos);
    }

    let mut new_pos: Option<[f32; 2]> = None;
    ctx.show_viewport_immediate(viewport_id, builder, |vp_ctx, _class| {
        if let Some(r) = vp_ctx.input(|i| i.viewport().outer_rect) {
            new_pos = Some([r.left(), r.top()]);
        }
        if vp_ctx.input(|i| i.viewport().close_requested()) {
            cancel_and_close = true;
        }
        // Keyboard shortcuts: Esc = Cancel, Enter = Accept (save & apply!)
        if vp_ctx.input(|i| i.key_pressed(egui::Key::Escape)) {
            cancel_and_close = true;
        }
        if vp_ctx.input(|i| i.key_pressed(egui::Key::Enter)) {
            if let Some(ms) = parse_time_ms(&editor.start_text) {
                let end = editor.pad.end_ms.unwrap_or(clip_duration_ms);
                editor.pad.start_ms = ms.clamp(0.0, (end - 10.0).max(0.0));
            }
            if let Some(ms) = parse_time_ms(&editor.end_text) {
                if clip_duration_ms > 0.0 {
                    editor.pad.end_ms =
                        Some(ms.clamp(editor.pad.start_ms + 10.0, clip_duration_ms));
                }
            }
            if let Some(ms) = parse_time_ms(&editor.start_pos_text) {
                let end = editor.pad.end_ms.unwrap_or(clip_duration_ms);
                editor.pad.start_position_ms =
                    ms.clamp(editor.pad.start_ms, (end - 10.0).max(editor.pad.start_ms));
            }
            save_and_close = true;
        }

        // Top Tab Bar: [Edición de Onda] | [Propiedades del Sonido] (identical style to Settings!)
        egui::TopBottomPanel::top("editor_tabs_panel")
            .exact_height(46.0)
            .frame(
                egui::Frame::NONE
                    .fill(theme::BG_DARK)
                    .inner_margin(egui::Margin::symmetric(14, 8))
                    .stroke(Stroke::new(1.0_f32, theme::BORDER_SUBTLE)),
            )
            .show(vp_ctx, |ui| {
                ui.horizontal_centered(|ui| {
                    ui.spacing_mut().item_spacing.x = 8.0;
                    for (tab, lbl, accent) in [
                        (
                            EditorTab::Waveform,
                            tr(lang, "Edición de Onda", "Waveform Editor"),
                            theme::ACCENT_CYAN,
                        ),
                        (
                            EditorTab::Properties,
                            if is_playlist_item {
                                tr(lang, "Propiedades del Track", "Track Properties")
                            } else {
                                tr(lang, "Propiedades del Sonido", "Sound Properties")
                            },
                            theme::ACCENT_AMBER,
                        ),
                    ] {
                        let active = editor.active_tab == tab;
                        if ui
                            .add(
                                egui::Button::new(icons::bold_text(lbl, 13.0).color(if active {
                                    Color32::BLACK
                                } else {
                                    theme::TEXT_SECONDARY
                                }))
                                .fill(if active { accent } else { theme::BG_CARD })
                                .min_size(Vec2::new(168.0, 28.0)),
                            )
                            .clicked()
                        {
                            editor.active_tab = tab;
                        }
                    }

                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        ui.label(
                            RichText::new(tr(
                                lang,
                                "Enter: Aceptar  ·  ESC: Cancelar",
                                "Enter: Apply  ·  ESC: Cancel",
                            ))
                            .size(11.0)
                            .color(theme::TEXT_MUTED),
                        );
                    });
                });
            });

        // Fixed footer bar so buttons are ALWAYS visible and cleanly aligned!
        egui::TopBottomPanel::bottom("editor_footer_panel")
            .exact_height(48.0)
            .frame(
                egui::Frame::NONE
                    .fill(theme::BG_DARK)
                    .inner_margin(egui::Margin::symmetric(14, 8))
                    .stroke(Stroke::new(1.0_f32, theme::BORDER_SUBTLE)),
            )
            .show(vp_ctx, |ui| {
                ui.horizontal_centered(|ui| {
                    if icons::icon_label_btn(
                        ui,
                        Icon::Folder,
                        tr(lang, "Cambiar Audio", "Change Audio"),
                        theme::BG_CARD,
                        Color32::WHITE,
                    )
                    .clicked()
                    {
                        change_file = true;
                    }

                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if icons::icon_label_btn(
                            ui,
                            Icon::Check,
                            tr(lang, "Aceptar — Guardar Cambios", "Ok — Save Changes"),
                            theme::ACCENT_EMERALD,
                            Color32::WHITE,
                        )
                        .clicked()
                        {
                            save_and_close = true;
                        }
                        if ui.button(tr(lang, "Cancelar", "Cancel")).clicked() {
                            cancel_and_close = true;
                        }
                    });
                });
            });

        egui::CentralPanel::default()
            .frame(
                egui::Frame::NONE
                    .fill(theme::BG_PANEL)
                    .inner_margin(egui::Margin::same(12)),
            )
            .show(vp_ctx, |ui| {
                egui::ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| {
                if editor.active_tab == EditorTab::Properties {
                    let sp_ctx = SoundPropertiesContext {
                        lang,
                        is_playlist: is_playlist_item,
                        outputs: &outputs,
                        playlist_names: &playlist_names,
                        pages_summary: &pages_summary,
                        self_pad_coords,
                        sb_actions: &sb_actions,
                    };
                    render_sound_properties_tab(
                        ui,
                        &sp_ctx,
                        &mut editor.pad,
                        &mut editor.midi_learning,
                        &mut editor.timer_start_text,
                        &mut editor.timer_end_enabled,
                        &mut editor.timer_end_text,
                        &mut refresh_audio_devices,
                    );
                    return;
                }
                // ==================== TAB 1: WAVEFORM EDITOR ====================
                // 1. Stereo Waveform Display + Zoom Controls
                ui.horizontal(|ui| {
                    ui.label(
                        RichText::new(tr(
                            lang,
                            "Forma de Onda Estéreo — Marcadores arrastrables: [S] Inicio · [P] Posición de inicio (sin cortar loop) · [E] Fin",
                            "Stereo Waveform — Draggable markers: [S] Start Point · [P] Start Position (preserves loop) · [E] End Point",
                        ))
                        .size(11.5)
                        .color(theme::TEXT_SECONDARY),
                    );
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if ui
                            .button("100%")
                            .on_hover_text(tr(lang, "Ver onda completa", "View full waveform"))
                            .clicked()
                        {
                            editor.zoom = 1.0;
                            editor.scroll_frac = 0.0;
                        }
                        if icons::icon_btn(
                            ui,
                            Icon::Minus,
                            Vec2::splat(24.0),
                            theme::BG_CARD,
                            theme::TEXT_PRIMARY,
                            tr(lang, "Alejar", "Zoom Out"),
                        )
                        .clicked()
                        {
                            editor.zoom = (editor.zoom / 1.5).max(1.0);
                            let max_scroll = (1.0 - 1.0 / editor.zoom).max(0.0);
                            editor.scroll_frac = editor.scroll_frac.min(max_scroll);
                        }
                        if icons::icon_btn(
                            ui,
                            Icon::Plus,
                            Vec2::splat(24.0),
                            theme::BG_CARD,
                            theme::TEXT_PRIMARY,
                            tr(lang, "Acercar (alta definición)", "Zoom In (HD)"),
                        )
                        .clicked()
                        {
                            editor.zoom = (editor.zoom * 1.5).min(60.0);
                        }
                        ui.label(
                            RichText::new(format!("Zoom x{:.1}", editor.zoom))
                                .size(11.5)
                                .color(theme::TEXT_MUTED),
                        );
                    });
                });

                if let Some(clip_ref) = &clip {
                    let (clicked_pos_ms, changed_trim) =
                        draw_stereo_waveform(ui, &mut editor, clip_ref, active_playhead_tel.as_ref());
                    if changed_trim {
                        editor.sync_time_strings(clip_duration_ms);
                    }
                    if let Some(ms) = clicked_pos_ms {
                        trigger_preview = Some(Some(ms));
                    }

                    if editor.zoom > 1.01 {
                        let max_scroll = (1.0 - 1.0 / editor.zoom).max(0.0);
                        ui.add(
                            egui::Slider::new(&mut editor.scroll_frac, 0.0..=max_scroll)
                                .show_value(false)
                                .text(tr(lang, "Desplazar", "Scroll")),
                        );
                    }
                } else {
                    egui::Frame::NONE
                        .fill(theme::BG_DARK)
                        .corner_radius(CornerRadius::same(8))
                        .inner_margin(egui::Margin::same(24))
                        .show(ui, |ui| {
                            ui.centered_and_justified(|ui| {
                                ui.label(
                                    RichText::new(tr(
                                        lang,
                                        "Cargando forma de onda...",
                                        "Loading waveform...",
                                    ))
                                    .size(14.0)
                                    .color(theme::TEXT_MUTED),
                                );
                            });
                        });
                }

                ui.add_space(6.0);

                // 2. DSP Bar (exclusive to Waveform Editor: Gain, Normalize, Pitch, Speed, Fade In/Out!)
                egui::Frame::NONE
                    .fill(theme::BG_DARK)
                    .corner_radius(CornerRadius::same(8))
                    .stroke(Stroke::new(1.0_f32, theme::BORDER_SUBTLE))
                    .inner_margin(egui::Margin::same(10))
                    .show(ui, |ui| {
                        ui.columns(3, |cols| {
                            // Col 1: Gain & Normalize
                            cols[0].label(
                                icons::bold_text(
                                    tr(lang, "Ganancia y Nivel", "Gain & Level"),
                                    12.5,
                                )
                                .color(theme::ACCENT_CYAN),
                            );
                            cols[0].horizontal(|ui| {
                                if ui
                                    .add(
                                        egui::Slider::new(&mut editor.pad.gain_db, -36.0..=18.0)
                                            .suffix(" dB")
                                            .text(tr(lang, "Ganancia", "Main Gain")),
                                    )
                                    .changed()
                                {
                                    live_params_changed = true;
                                }
                            });
                            cols[0].horizontal(|ui| {
                                if let Some(c) = &clip {
                                    if ui
                                        .add(
                                            egui::Button::new(tr(
                                                lang,
                                                "Normalizar (-0.5 dB)",
                                                "Normalize (-0.5 dB)",
                                            ))
                                            .fill(theme::BG_ELEVATED),
                                        )
                                        .clicked()
                                    {
                                        editor.pad.gain_db = c.normalize_gain_db(-0.5);
                                        live_params_changed = true;
                                    }
                                }
                                if ui.small_button("0 dB").clicked() {
                                    editor.pad.gain_db = 0.0;
                                    editor.pad.gain_l_db = 0.0;
                                    editor.pad.gain_r_db = 0.0;
                                    live_params_changed = true;
                                }
                            });
                            cols[0].horizontal(|ui| {
                                if ui
                                    .add(
                                        egui::DragValue::new(&mut editor.pad.gain_l_db)
                                            .range(-24.0..=12.0)
                                            .speed(0.2)
                                            .prefix("L: ")
                                            .suffix(" dB"),
                                    )
                                    .changed()
                                {
                                    live_params_changed = true;
                                }
                                if ui
                                    .add(
                                        egui::DragValue::new(&mut editor.pad.gain_r_db)
                                            .range(-24.0..=12.0)
                                            .speed(0.2)
                                            .prefix("R: ")
                                            .suffix(" dB"),
                                    )
                                    .changed()
                                {
                                    live_params_changed = true;
                                }
                            });

                            // Col 2: Signalsmith Studio Pitch Shift + Speed/Duration
                            cols[1].label(
                                icons::bold_text(
                                    tr(lang, "Tono (Signalsmith) y Velocidad", "Pitch (Signalsmith) & Speed"),
                                    12.5,
                                )
                                .color(theme::ACCENT_AMBER),
                            );
                            cols[1].horizontal(|ui| {
                                let mut st = editor.pad.semitones();
                                if ui
                                    .add(
                                        egui::Slider::new(&mut st, -12.0..=12.0)
                                            .suffix(" st")
                                            .fixed_decimals(1)
                                            .text(tr(lang, "Tono", "Pitch")),
                                    )
                                    .on_hover_text(tr(
                                        lang,
                                        "Transposición espectral Signalsmith Stretch sin alterar velocidad",
                                        "Signalsmith Stretch spectral pitch shift without changing speed",
                                    ))
                                    .changed()
                                {
                                    editor.pad.set_semitones(st);
                                    live_params_changed = true;
                                }
                                if ui.small_button("0 st").clicked() {
                                    editor.pad.pitch_ratio = 1.0;
                                    live_params_changed = true;
                                }
                            });
                            cols[1].horizontal(|ui| {
                                if ui
                                    .add(
                                        egui::Slider::new(&mut editor.pad.speed_ratio, 0.5..=2.0)
                                            .prefix("x")
                                            .fixed_decimals(3)
                                            .text(tr(lang, "Velocidad", "Speed")),
                                    )
                                    .changed()
                                {
                                    editor.target_duration_text = format_time_ms(
                                        editor.pad.real_duration_ms(clip_duration_ms),
                                    );
                                    live_params_changed = true;
                                }
                                if ui.small_button("1x").clicked() {
                                    editor.pad.speed_ratio = 1.0;
                                    editor.target_duration_text = format_time_ms(
                                        editor.pad.real_duration_ms(clip_duration_ms),
                                    );
                                    live_params_changed = true;
                                }
                            });
                            cols[1].horizontal(|ui| {
                                ui.label(
                                    RichText::new(tr(lang, "Duración:", "Duration:")).size(11.5),
                                );
                                ui.add(
                                    egui::TextEdit::singleline(&mut editor.target_duration_text)
                                        .desired_width(86.0)
                                        .font(egui::TextStyle::Monospace),
                                );
                                if ui
                                    .small_button(tr(lang, "Ajustar", "Fit"))
                                    .on_hover_text(tr(
                                        lang,
                                        "Ajusta la velocidad para lograr esta duración",
                                        "Adjusts playback speed to match this duration",
                                    ))
                                    .clicked()
                                {
                                    if let Some(target_ms) =
                                        parse_time_ms(&editor.target_duration_text)
                                    {
                                        editor
                                            .pad
                                            .set_speed_by_duration(target_ms, clip_duration_ms);
                                        editor.target_duration_text = format_time_ms(
                                            editor.pad.real_duration_ms(clip_duration_ms),
                                        );
                                        live_params_changed = true;
                                    }
                                }
                            });

                            // Col 3: Fades & Real Duration (Attack/Release live ONLY in Sound Properties!)
                            cols[2].label(
                                icons::bold_text(
                                    tr(lang, "Fundidos (Fades) y Duración", "Fades & Duration"),
                                    12.5,
                                )
                                .color(theme::ACCENT_EMERALD),
                            );
                            cols[2].horizontal(|ui| {
                                ui.label(tr(lang, "Entrada:", "Fade In:"));
                                ui.add(
                                    egui::DragValue::new(&mut editor.pad.fade_in_ms)
                                        .range(0.0..=30_000.0)
                                        .speed(25.0)
                                        .suffix(" ms"),
                                );
                                if editor.pad.fade_in_ms > 0.0 && ui.small_button("0").clicked() {
                                    editor.pad.fade_in_ms = 0.0;
                                }
                            });
                            cols[2].horizontal(|ui| {
                                ui.label(tr(lang, "Salida:", "Fade Out:"));
                                ui.add(
                                    egui::DragValue::new(&mut editor.pad.fade_out_ms)
                                        .range(0.0..=30_000.0)
                                        .speed(25.0)
                                        .suffix(" ms"),
                                );
                                if editor.pad.fade_out_ms > 0.0 && ui.small_button("0").clicked() {
                                    editor.pad.fade_out_ms = 0.0;
                                }
                            });
                            cols[2].label(
                                RichText::new(format!(
                                    "{}: {}",
                                    tr(lang, "Duración real", "Real length"),
                                    format_time_ms(editor.pad.real_duration_ms(clip_duration_ms))
                                ))
                                .size(11.5)
                                .monospace()
                                .color(theme::TEXT_SECONDARY),
                            );
                        });
                    });

                ui.add_space(6.0);

                // 3. Start Point / Start Position / End Point + Local Transport + Identity & Hotkey
                ui.columns(2, |cols| {
                    cols[0].group(|ui| {
                        ui.horizontal(|ui| {
                            ui.vertical(|ui| {
                                ui.label(
                                    RichText::new(tr(lang, "Punto Inicio (Recorte)", "Start Point (Trim)"))
                                        .size(10.5)
                                        .color(theme::ACCENT_BLUE),
                                );
                                let r = ui.add(
                                    egui::TextEdit::singleline(&mut editor.start_text)
                                        .desired_width(92.0)
                                        .font(egui::TextStyle::Monospace),
                                );
                                if r.lost_focus() {
                                    if let Some(ms) = parse_time_ms(&editor.start_text) {
                                        let end = editor.pad.end_ms.unwrap_or(clip_duration_ms);
                                        editor.pad.start_ms = ms.clamp(0.0, (end - 10.0).max(0.0));
                                        editor.sync_time_strings(clip_duration_ms);
                                    }
                                }
                            });

                            ui.vertical(|ui| {
                                ui.label(
                                    RichText::new(tr(lang, "Posición de Inicio", "Start Position"))
                                        .size(10.5)
                                        .color(theme::ACCENT_EMERALD),
                                )
                                .on_hover_text(tr(
                                    lang,
                                    "Dónde inicia el tema al darle Play, sin recortar el Loop ni el audio",
                                    "Where playback begins on trigger without cropping the Loop region",
                                ));
                                let r = ui.add(
                                    egui::TextEdit::singleline(&mut editor.start_pos_text)
                                        .desired_width(92.0)
                                        .font(egui::TextStyle::Monospace),
                                );
                                if r.lost_focus() {
                                    if let Some(ms) = parse_time_ms(&editor.start_pos_text) {
                                        let end = editor.pad.end_ms.unwrap_or(clip_duration_ms);
                                        editor.pad.start_position_ms = ms.clamp(
                                            editor.pad.start_ms,
                                            (end - 10.0).max(editor.pad.start_ms),
                                        );
                                        editor.sync_time_strings(clip_duration_ms);
                                    }
                                }
                            });

                            ui.vertical(|ui| {
                                ui.label(
                                    RichText::new(tr(lang, "Punto Fin (Recorte)", "End Point (Trim)"))
                                        .size(10.5)
                                        .color(theme::ACCENT_AMBER),
                                );
                                let r = ui.add(
                                    egui::TextEdit::singleline(&mut editor.end_text)
                                        .desired_width(92.0)
                                        .font(egui::TextStyle::Monospace),
                                );
                                if r.lost_focus() {
                                    if let Some(ms) = parse_time_ms(&editor.end_text) {
                                        let clamped =
                                            ms.clamp(editor.pad.start_ms + 10.0, clip_duration_ms);
                                        editor.pad.end_ms = Some(clamped);
                                        editor.sync_time_strings(clip_duration_ms);
                                    }
                                }
                            });
                        });

                        ui.add_space(6.0);
                        // Local Transport
                        ui.horizontal(|ui| {
                            if icons::icon_btn(
                                ui,
                                Icon::Prev,
                                Vec2::splat(26.0),
                                theme::BG_CARD,
                                theme::TEXT_PRIMARY,
                                tr(lang, "Pre-escuchar desde Posición de Inicio", "Preview from Start Position"),
                            )
                            .clicked()
                            {
                                trigger_preview =
                                    Some(Some(editor.pad.start_position_ms.max(editor.pad.start_ms)));
                            }
                            let playing = preview_tel.is_some();
                            if icons::icon_btn(
                                ui,
                                if playing { Icon::Stop } else { Icon::Play },
                                Vec2::splat(26.0),
                                if playing {
                                    theme::ACCENT_EMERALD
                                } else {
                                    theme::ACCENT_BLUE
                                },
                                Color32::WHITE,
                                tr(lang, "Reproducir / Detener pre-escucha", "Play / Stop preview"),
                            )
                            .clicked()
                            {
                                if playing {
                                    stop_preview = true;
                                } else {
                                    trigger_preview = Some(Some(
                                        editor.pad.start_position_ms.max(editor.pad.start_ms),
                                    ));
                                }
                            }
                            if ui
                                .button("-3s")
                                .on_hover_text(tr(
                                    lang,
                                    "Escuchar los últimos 3 segundos antes del final",
                                    "Preview last 3 seconds before End Point",
                                ))
                                .clicked()
                            {
                                let end = editor.pad.end_ms.unwrap_or(clip_duration_ms);
                                let from = (end - 3000.0).max(editor.pad.start_ms);
                                trigger_preview = Some(Some(from));
                            }
                            ui.checkbox(
                                &mut editor.preview_on_monitor,
                                tr(lang, "Pre-escuchar en Monitor (Cue)", "Preview on Monitor (Cue)"),
                            );
                        });
                    });

                    // Right: Name, Subtitle & Global Hotkey (Color, Playback Mode, Loop & MIDI live exclusively in Properties!)
                    cols[1].group(|ui| {
                        ui.horizontal(|ui| {
                            ui.label(tr(lang, "Nombre:", "Name:"));
                            ui.add(
                                egui::TextEdit::singleline(&mut editor.pad.name)
                                    .desired_width(ui.available_width()),
                            );
                        });
                        ui.horizontal(|ui| {
                            ui.label(tr(lang, "Subtítulo:", "Subtitle:"));
                            ui.add(
                                egui::TextEdit::singleline(&mut editor.pad.sub_name)
                                    .hint_text(tr(
                                        lang,
                                        "Opcional (ej. Cortina, Intro, SFX)",
                                        "Optional (e.g. Stinger, Intro, SFX)",
                                    ))
                                    .desired_width(ui.available_width()),
                            );
                        });

                        if !is_playlist_item {
                            ui.add_space(4.0);
                            ui.horizontal(|ui| {
                                ui.label(tr(lang, "Atajo de teclado:", "Global Hotkey:"));
                                ui.checkbox(&mut editor.hotkey_ctrl, "Ctrl");
                                ui.checkbox(&mut editor.hotkey_alt, "Alt");
                                ui.checkbox(&mut editor.hotkey_shift, "Shift");
                                let none_lbl = tr(lang, "Ninguno", "None");
                                let sel_key = if editor.hotkey_key.is_empty() {
                                    none_lbl
                                } else {
                                    editor.hotkey_key.as_str()
                                };
                                egui::ComboBox::from_id_salt("ed_hotkey_key")
                                    .selected_text(sel_key)
                                    .width(86.0)
                                    .show_ui(ui, |ui| {
                                        if ui
                                            .selectable_label(
                                                editor.hotkey_key.is_empty(),
                                                none_lbl,
                                            )
                                            .clicked()
                                        {
                                            editor.hotkey_key.clear();
                                        }
                                        for &k in AVAILABLE_HOTKEY_KEYS {
                                            if ui
                                                .selectable_label(editor.hotkey_key == k, k)
                                                .clicked()
                                            {
                                                editor.hotkey_key = k.to_string();
                                            }
                                        }
                                    });
                            });
                        }

                        ui.add_space(2.0);
                        ui.label(
                            RichText::new(tr(
                                lang,
                                "Ataque/Release, Modo, Loop, MIDI, Color y Salida se configuran en Propiedades.",
                                "Attack/Release, Mode, Loop, MIDI, Color & Output are configured in Properties.",
                            ))
                            .size(10.5)
                            .color(theme::TEXT_MUTED),
                        );
                    });
                });
                });
            });
    });

    if let Some(p) = new_pos {
        app.remember_popup_pos("pad_editor", p);
    }

    if live_params_changed {
        app.audio.update_live_params(preview_voice_key, &editor.pad);
        if let EditorTarget::Pad { page, slot } = editor.target {
            app.audio
                .update_live_params(&SoundPadApp::pad_voice_key(page, slot), &editor.pad);
        }
    }

    if stop_preview {
        app.audio.stop_voice(preview_voice_key, Some(25.0));
    } else if let Some(from_ms) = trigger_preview {
        if let Some(c) = clip {
            let routing = if editor.preview_on_monitor {
                OutputRouting::Monitor
            } else {
                editor.pad.routing
            };
            app.audio
                .preview_clip(preview_voice_key, &editor.pad, c, from_ms, routing);
        }
    }

    if change_file {
        if let Some(path) = rfd::FileDialog::new()
            .add_filter(
                "Audio",
                &["wav", "mp3", "flac", "ogg", "m4a", "aac", "aiff"],
            )
            .pick_file()
        {
            editor.pad.assign_file(path.clone());
            app.clips.request(&path);
            editor.zoom = 1.0;
            editor.scroll_frac = 0.0;
            editor.sync_time_strings(0.0);
        }
    }

    if refresh_audio_devices {
        app.audio.refresh_devices();
    }

    if save_and_close {
        app.audio.stop_voice(preview_voice_key, Some(20.0));
        app.mark_popup_closed("pad_editor");
        app.config.save();
        editor.pad.timer_start_secs = parse_clock_hms(&editor.timer_start_text);
        editor.pad.timer_end_secs = if editor.timer_end_enabled {
            parse_clock_hms(&editor.timer_end_text)
        } else {
            None
        };
        editor.pad.hotkey = if editor.hotkey_key.is_empty() {
            None
        } else {
            Some(HotkeyBinding {
                ctrl: editor.hotkey_ctrl,
                alt: editor.hotkey_alt,
                shift: editor.hotkey_shift,
                key: editor.hotkey_key.clone(),
            })
        };
        app.apply_edited_pad(editor.target, editor.pad);
    } else if cancel_and_close {
        app.audio.stop_voice(preview_voice_key, Some(20.0));
        app.mark_popup_closed("pad_editor");
        app.config.save();
    } else {
        app.pad_editor = Some(editor);
    }
}

fn draw_stereo_waveform(
    ui: &mut egui::Ui,
    editor: &mut PadEditorState,
    clip: &DecodedClip,
    preview_tel: Option<&crate::audio::mixer::VoiceTelemetry>,
) -> (Option<f64>, bool) {
    let desired = Vec2::new(ui.available_width(), 210.0);
    let (rect, resp) = ui.allocate_exact_size(desired, Sense::click_and_drag());
    let painter = ui.painter_at(rect);

    painter.rect_filled(rect, CornerRadius::same(8), Color32::from_rgb(10, 13, 19));

    let duration_ms = clip.duration_ms.max(1.0);
    let view_span = (1.0 / editor.zoom.max(1.0)).clamp(0.012, 1.0) as f64;
    let view_start = (editor.scroll_frac as f64).clamp(0.0, (1.0 - view_span).max(0.0));
    let view_end = (view_start + view_span).min(1.0);

    let frac_to_x = |frac: f64| -> f32 {
        let norm = ((frac - view_start) / (view_end - view_start).max(1e-6)) as f32;
        rect.left() + norm * rect.width()
    };
    let x_to_ms = |x: f32| -> f64 {
        let norm = ((x - rect.left()) / rect.width().max(1.0)).clamp(0.0, 1.0) as f64;
        (view_start + norm * (view_end - view_start)) * duration_ms
    };

    let start_frac = (editor.pad.start_ms / duration_ms).clamp(0.0, 1.0);
    let end_ms = editor.pad.end_ms.unwrap_or(duration_ms).min(duration_ms);
    let end_frac = (end_ms / duration_ms).clamp(start_frac, 1.0);
    let start_pos_ms = editor.pad.start_position_ms.clamp(editor.pad.start_ms, end_ms);
    let start_pos_frac = (start_pos_ms / duration_ms).clamp(start_frac, end_frac);

    let x_start = frac_to_x(start_frac);
    let x_pos = frac_to_x(start_pos_frac);
    let x_end = frac_to_x(end_frac);

    // Active trimmed region
    let active_rect = Rect::from_min_max(
        Pos2::new(x_start.clamp(rect.left(), rect.right()), rect.top()),
        Pos2::new(x_end.clamp(rect.left(), rect.right()), rect.bottom()),
    );
    painter.rect_filled(active_rect, CornerRadius::ZERO, theme::rgba([59, 130, 246], 34));

    // Left (top) & Right (bottom) HD waveforms!
    let mid_y = rect.center().y;
    let rect_l = Rect::from_min_max(rect.min, Pos2::new(rect.max.x, mid_y - 1.0));
    let rect_r = Rect::from_min_max(Pos2::new(rect.min.x, mid_y + 1.0), rect.max);

    let pcm_l_slice: &[i16] = if clip.is_full_pcm() {
        &clip.samples_l
    } else {
        &[]
    };
    let pcm_r_slice: &[i16] = if clip.is_full_pcm() {
        &clip.samples_r
    } else {
        &[]
    };
    draw_channel_wave_hd(
        &painter,
        rect_l,
        &clip.waveform_l,
        pcm_l_slice,
        view_start,
        view_end,
        theme::ACCENT_CYAN,
    );
    draw_channel_wave_hd(
        &painter,
        rect_r,
        &clip.waveform_r,
        pcm_r_slice,
        view_start,
        view_end,
        theme::ACCENT_BLUE,
    );

    painter.line_segment(
        [Pos2::new(rect.left(), mid_y), Pos2::new(rect.right(), mid_y)],
        Stroke::new(1.0_f32, theme::BORDER_SUBTLE),
    );

    // Visual Fade In & Fade Out slopes
    if editor.pad.fade_in_ms > 1.0 {
        let fi_end_x = frac_to_x(
            ((start_pos_ms + editor.pad.fade_in_ms as f64) / duration_ms).min(end_frac),
        );
        painter.line_segment(
            [Pos2::new(x_pos, rect.bottom()), Pos2::new(fi_end_x, rect.top())],
            Stroke::new(1.5_f32, theme::ACCENT_EMERALD),
        );
    }
    if editor.pad.fade_out_ms > 1.0 {
        let fo_start_x =
            frac_to_x(((end_ms - editor.pad.fade_out_ms as f64) / duration_ms).max(start_frac));
        painter.line_segment(
            [Pos2::new(fo_start_x, rect.top()), Pos2::new(x_end, rect.bottom())],
            Stroke::new(1.5_f32, theme::ACCENT_EMERALD),
        );
    }

    // Channel labels + MAX / AVR dB
    painter.text(
        Pos2::new(rect_l.left() + 8.0, rect_l.top() + 6.0),
        egui::Align2::LEFT_TOP,
        format!("CH 1 (L)   MAX: {:.1} dB   AVR: {:.1} dB", clip.peak_l_db, clip.rms_l_db),
        egui::FontId::monospace(10.5),
        theme::TEXT_PRIMARY,
    );
    painter.text(
        Pos2::new(rect_r.left() + 8.0, rect_r.top() + 6.0),
        egui::Align2::LEFT_TOP,
        format!("CH 2 (R)   MAX: {:.1} dB   AVR: {:.1} dB", clip.peak_r_db, clip.rms_r_db),
        egui::FontId::monospace(10.5),
        theme::TEXT_PRIMARY,
    );

    // Start Point marker (Blue 'S')
    if x_start >= rect.left() - 8.0 && x_start <= rect.right() + 8.0 {
        painter.line_segment(
            [Pos2::new(x_start, rect.top()), Pos2::new(x_start, rect.bottom())],
            Stroke::new(2.0_f32, theme::ACCENT_BLUE),
        );
        let handle =
            Rect::from_center_size(Pos2::new(x_start, rect.top() + 10.0), Vec2::new(14.0, 16.0));
        painter.rect_filled(handle, CornerRadius::same(3), theme::ACCENT_BLUE);
        painter.text(
            handle.center(),
            egui::Align2::CENTER_CENTER,
            "S",
            egui::FontId::proportional(10.0),
            Color32::WHITE,
        );
    }

    // Start Position marker (Emerald 'P' — non-destructive cue!)
    if x_pos >= rect.left() - 8.0 && x_pos <= rect.right() + 8.0 {
        painter.line_segment(
            [Pos2::new(x_pos, rect.top()), Pos2::new(x_pos, rect.bottom())],
            Stroke::new(2.0_f32, theme::ACCENT_EMERALD),
        );
        let handle = Rect::from_center_size(Pos2::new(x_pos, mid_y), Vec2::new(15.0, 17.0));
        painter.rect_filled(handle, CornerRadius::same(3), theme::ACCENT_EMERALD);
        painter.text(
            handle.center(),
            egui::Align2::CENTER_CENTER,
            "P",
            egui::FontId::proportional(10.0),
            Color32::BLACK,
        );
    }

    // End Point marker (Amber 'E')
    if x_end >= rect.left() - 8.0 && x_end <= rect.right() + 8.0 {
        painter.line_segment(
            [Pos2::new(x_end, rect.top()), Pos2::new(x_end, rect.bottom())],
            Stroke::new(2.0_f32, theme::ACCENT_AMBER),
        );
        let handle =
            Rect::from_center_size(Pos2::new(x_end, rect.bottom() - 10.0), Vec2::new(14.0, 16.0));
        painter.rect_filled(handle, CornerRadius::same(3), theme::ACCENT_AMBER);
        painter.text(
            handle.center(),
            egui::Align2::CENTER_CENTER,
            "E",
            egui::FontId::proportional(10.0),
            Color32::BLACK,
        );
    }

    // Live Playhead cursor during preview OR live pad/playlist playback
    if let Some(tel) = preview_tel {
        let px = frac_to_x((tel.position_ms / duration_ms).clamp(0.0, 1.0));
        if px >= rect.left() && px <= rect.right() {
            let cursor_col = if tel.group == crate::audio::mixer::VoiceGroup::Preview {
                theme::ACCENT_RED
            } else {
                theme::ACCENT_EMERALD
            };
            painter.line_segment(
                [Pos2::new(px, rect.top()), Pos2::new(px, rect.bottom())],
                Stroke::new(2.2_f32, cursor_col),
            );
            let pos_txt = format_time_ms(tel.position_ms);
            let pill_x = (px + 6.0).min(rect.right() - 86.0).max(rect.left() + 4.0);
            let pill_r =
                Rect::from_min_size(Pos2::new(pill_x, rect.top() + 4.0), Vec2::new(80.0, 16.0));
            painter.rect_filled(pill_r, CornerRadius::same(3), cursor_col);
            painter.text(
                pill_r.center(),
                egui::Align2::CENTER_CENTER,
                pos_txt,
                egui::FontId::proportional(10.5),
                Color32::BLACK,
            );
        }
    }

    painter.rect_stroke(
        rect,
        CornerRadius::same(8),
        Stroke::new(1.0_f32, theme::BORDER_SUBTLE),
        StrokeKind::Inside,
    );

    // Drag interactions for Start ('S'), Start Position ('P'), and End ('E')
    let mut changed_trim = false;
    let mut clicked_pos_ms = None;

    if resp.drag_started() {
        if let Some(pos) = resp.interact_pointer_pos() {
            let d_pos = (pos.x - x_pos).abs();
            let d_start = (pos.x - x_start).abs();
            let d_end = (pos.x - x_end).abs();
            // Prioritize 'P' when near middle y or closest handle
            if d_pos <= 14.0 && (pos.y - mid_y).abs() < 26.0 {
                editor.drag_handle = DragHandle::StartPosition;
            } else if d_start <= 14.0 && d_start <= d_end && d_start <= d_pos {
                editor.drag_handle = DragHandle::Start;
            } else if d_pos <= 14.0 && d_pos <= d_end {
                editor.drag_handle = DragHandle::StartPosition;
            } else if d_end <= 14.0 {
                editor.drag_handle = DragHandle::End;
            } else {
                editor.drag_handle = DragHandle::None;
            }
        }
    }

    if resp.dragged() {
        if let Some(pos) = resp.interact_pointer_pos() {
            let ms = x_to_ms(pos.x);
            match editor.drag_handle {
                DragHandle::Start => {
                    editor.pad.start_ms = ms.clamp(0.0, (end_ms - 10.0).max(0.0));
                    changed_trim = true;
                }
                DragHandle::StartPosition => {
                    editor.pad.start_position_ms =
                        ms.clamp(editor.pad.start_ms, (end_ms - 10.0).max(editor.pad.start_ms));
                    changed_trim = true;
                }
                DragHandle::End => {
                    let new_end = ms.clamp(editor.pad.start_ms + 10.0, duration_ms);
                    editor.pad.end_ms = Some(new_end);
                    changed_trim = true;
                }
                DragHandle::None => {}
            }
        }
    }

    if resp.drag_stopped() {
        editor.drag_handle = DragHandle::None;
    }

    if resp.clicked() {
        if let Some(pos) = resp.interact_pointer_pos() {
            clicked_pos_ms = Some(x_to_ms(pos.x));
        }
    }

    if resp.hovered() {
        let scroll_y = ui.input(|i| i.smooth_scroll_delta.y);
        if scroll_y.abs() > 1.0 {
            let factor = if scroll_y > 0.0 { 1.20 } else { 1.0 / 1.20 };
            editor.zoom = (editor.zoom * factor).clamp(1.0, 60.0);
            let max_s = (1.0 - 1.0 / editor.zoom).max(0.0);
            editor.scroll_frac = editor.scroll_frac.clamp(0.0, max_s);
        }
    }

    (clicked_pos_ms, changed_trim)
}

/// High-definition waveform renderer: uses fast precomputed buckets when zoomed out,
/// and switches seamlessly to exact per-pixel raw PCM scanning when zoomed in!
fn draw_channel_wave_hd(
    painter: &egui::Painter,
    rect: Rect,
    buckets: &[(f32, f32)],
    raw_pcm: &[i16],
    view_start: f64,
    view_end: f64,
    color: Color32,
) {
    if buckets.is_empty() {
        return;
    }
    let cy = rect.center().y;
    let half_h = (rect.height() * 0.44).max(4.0);
    let cols = rect.width().ceil().max(1.0) as usize;

    painter.line_segment(
        [Pos2::new(rect.left(), cy), Pos2::new(rect.right(), cy)],
        Stroke::new(0.6_f32, theme::BORDER_SUBTLE),
    );

    let visible_buckets = ((view_end - view_start) * buckets.len() as f64) as usize;
    let use_raw_hd = !raw_pcm.is_empty() && visible_buckets < cols;

    if use_raw_hd {
        // Direct high-definition sample-accurate scan from raw i16 PCM!
        let total = raw_pcm.len();
        let inv = 1.0_f32 / 32768.0;
        let max_stride_samples = 64usize;
        let mut prev_pt: Option<Pos2> = None;

        for px in 0..cols {
            let f0 = view_start + (px as f64 / cols as f64) * (view_end - view_start);
            let f1 = view_start + ((px + 1) as f64 / cols as f64) * (view_end - view_start);
            let i0 = ((f0 * total as f64) as usize).min(total - 1);
            let i1 = (((f1 * total as f64) as usize).max(i0 + 1)).min(total);
            let span = i1 - i0;
            let stride = (span / max_stride_samples).max(1);

            let mut min_v = 1.0_f32;
            let mut max_v = -1.0_f32;
            let mut idx = i0;
            while idx < i1 {
                let s = raw_pcm[idx] as f32 * inv;
                if s < min_v {
                    min_v = s;
                }
                if s > max_v {
                    max_v = s;
                }
                idx += stride;
            }
            if min_v > max_v {
                let s = raw_pcm[i0] as f32 * inv;
                min_v = s;
                max_v = s;
            }

            let x = rect.left() + px as f32;
            let y_top = cy - max_v.clamp(-1.0, 1.0) * half_h;
            let y_bot = cy - min_v.clamp(-1.0, 1.0) * half_h;

            if (y_bot - y_top).abs() < 1.5 {
                let pt = Pos2::new(x, (y_top + y_bot) * 0.5);
                if let Some(p0) = prev_pt {
                    painter.line_segment([p0, pt], Stroke::new(1.2_f32, color));
                }
                prev_pt = Some(pt);
            } else {
                painter.line_segment(
                    [Pos2::new(x, y_top), Pos2::new(x, y_bot)],
                    Stroke::new(1.0_f32, color),
                );
                prev_pt = Some(Pos2::new(x, (y_top + y_bot) * 0.5));
            }
        }
    } else {
        let total = buckets.len();
        for px in 0..cols {
            let f0 = view_start + (px as f64 / cols as f64) * (view_end - view_start);
            let f1 = view_start + ((px + 1) as f64 / cols as f64) * (view_end - view_start);
            let i0 = ((f0 * total as f64) as usize).min(total - 1);
            let i1 = (((f1 * total as f64) as usize).max(i0 + 1)).min(total);

            let mut min_v = 0.0_f32;
            let mut max_v = 0.0_f32;
            for &(mn, mx) in &buckets[i0..i1] {
                if mn < min_v {
                    min_v = mn;
                }
                if mx > max_v {
                    max_v = mx;
                }
            }

            let x = rect.left() + px as f32;
            let y_top = cy - max_v.clamp(0.0, 1.0) * half_h;
            let y_bot = cy - min_v.clamp(-1.0, 0.0) * half_h;
            painter.line_segment(
                [Pos2::new(x, y_top), Pos2::new(x, y_bot)],
                Stroke::new(1.0_f32, color),
            );
        }
    }
}
