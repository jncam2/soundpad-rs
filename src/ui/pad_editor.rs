use crate::audio::decoder::DecodedClip;
use crate::control::hotkeys::AVAILABLE_HOTKEY_KEYS;
use crate::model::pad::{
    format_time_ms, parse_time_ms, HotkeyBinding, LoopMode, OutputRouting, PadConfig,
    PlaybackMode, PAD_PALETTE,
};
use crate::model::project::Project;
use crate::ui::app::{EditorTarget, SoundPadApp};
use crate::ui::icons::{self, Icon};
use crate::ui::theme;
use egui::{Color32, CornerRadius, Pos2, Rect, RichText, Sense, Stroke, StrokeKind, Vec2};
use std::sync::Arc;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum DragHandle {
    None,
    Start,
    End,
}

pub struct PadEditorState {
    pub target: EditorTarget,
    pub pad: PadConfig,
    pub zoom: f32,        // 1.0 = full clip visible, up to 40.0
    pub scroll_frac: f32, // 0.0..1.0 left edge of viewport
    pub start_text: String,
    pub end_text: String,
    pub target_duration_text: String,
    pub preview_on_monitor: bool,
    pub midi_learning: bool,
    drag_handle: DragHandle,
    pub hotkey_ctrl: bool,
    pub hotkey_alt: bool,
    pub hotkey_shift: bool,
    pub hotkey_key: String,
}

impl PadEditorState {
    pub fn new(target: EditorTarget, pad: PadConfig, clip_duration_ms: f64) -> Self {
        let end_ms = pad.end_ms.unwrap_or(clip_duration_ms);
        let real_ms = pad.real_duration_ms(clip_duration_ms);
        let (hk_ctrl, hk_alt, hk_shift, hk_key) = match &pad.hotkey {
            Some(hk) => (hk.ctrl, hk.alt, hk.shift, hk.key.clone()),
            None => (false, false, false, String::new()),
        };
        Self {
            target,
            start_text: format_time_ms(pad.start_ms),
            end_text: format_time_ms(end_ms),
            target_duration_text: format_time_ms(real_ms),
            pad,
            zoom: 1.0,
            scroll_frac: 0.0,
            preview_on_monitor: true,
            midi_learning: false,
            drag_handle: DragHandle::None,
            hotkey_ctrl: hk_ctrl,
            hotkey_alt: hk_alt,
            hotkey_shift: hk_shift,
            hotkey_key: hk_key,
        }
    }

    fn sync_time_strings(&mut self, clip_duration_ms: f64) {
        let end_ms = self.pad.end_ms.unwrap_or(clip_duration_ms);
        self.start_text = format_time_ms(self.pad.start_ms);
        self.end_text = format_time_ms(end_ms);
        self.target_duration_text = format_time_ms(self.pad.real_duration_ms(clip_duration_ms));
    }
}

pub fn show_pad_editor_modal(app: &mut SoundPadApp, ctx: &egui::Context) {
    let Some(mut editor) = app.pad_editor.take() else {
        return;
    };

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
    let preview_voice_key = "__editor_preview";
    let preview_tel = app.audio.active_voices.get(preview_voice_key).cloned();
    // Also detect if this exact pad or playlist item is currently playing LIVE!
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

    let mut save_and_close = false;
    let mut cancel_and_close = false;
    let mut open_properties = false;
    let mut trigger_preview: Option<Option<f64>> = None;
    let mut stop_preview = false;
    let mut change_file = false;
    let mut live_params_changed = false;

    let title = format!("SoundPad RS — Editor de Onda: {}", editor.pad.display_title());
    let viewport_id = egui::ViewportId::from_hash_of("pad_editor_viewport");
    let size = [960.0, 640.0];
    let init_pos = app.popup_initial_pos(ctx, "pad_editor", size);
    let builder = egui::ViewportBuilder::default()
        .with_title(title)
        .with_icon(theme::app_icon())
        .with_position(init_pos)
        .with_inner_size(size)
        .with_min_inner_size([780.0, 540.0]);

    let mut new_pos: Option<[f32; 2]> = None;
    ctx.show_viewport_immediate(viewport_id, builder, |vp_ctx, _class| {
        if let Some(r) = vp_ctx.input(|i| i.viewport().outer_rect) {
            new_pos = Some([r.left(), r.top()]);
        }
        if vp_ctx.input(|i| i.viewport().close_requested()) {
            cancel_and_close = true;
        }
        egui::CentralPanel::default()
            .frame(
                egui::Frame::NONE
                    .fill(theme::BG_PANEL)
                    .inner_margin(egui::Margin::same(12)),
            )
            .show(vp_ctx, |ui| {
                // 1. Stereo Waveform Display + Zoom Controls
            ui.horizontal(|ui| {
                ui.label(
                    RichText::new("Forma de Onda Estéreo (Arrastra los marcadores azul/ámbar para Start y End)")
                        .size(12.0)
                        .color(theme::TEXT_SECONDARY),
                );
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if ui.button("100%").on_hover_text("Ver onda completa").clicked() {
                        editor.zoom = 1.0;
                        editor.scroll_frac = 0.0;
                    }
                    if icons::icon_btn(
                        ui,
                        Icon::Minus,
                        Vec2::splat(24.0),
                        theme::BG_CARD,
                        theme::TEXT_PRIMARY,
                        "Zoom Out",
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
                        "Zoom In",
                    )
                    .clicked()
                    {
                        editor.zoom = (editor.zoom * 1.5).min(40.0);
                    }
                    ui.label(
                        RichText::new(format!("Zoom ×{:.1}", editor.zoom))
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

                // Horizontal scroll bar when zoomed in
                if editor.zoom > 1.01 {
                    let max_scroll = (1.0 - 1.0 / editor.zoom).max(0.0);
                    ui.add(
                        egui::Slider::new(&mut editor.scroll_frac, 0.0..=max_scroll)
                            .show_value(false)
                            .text("Desplazar"),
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
                                RichText::new("Cargando forma de onda...")
                                    .size(14.0)
                                    .color(theme::TEXT_MUTED),
                            );
                        });
                    });
            }

            ui.add_space(6.0);

            // 2. Quick DSP Bar (Gain, Normalize, Channel Balance, Pitch, Semitones, Duration, Fades)
            egui::Frame::NONE
                .fill(theme::BG_DARK)
                .corner_radius(CornerRadius::same(8))
                .stroke(Stroke::new(1.0_f32, theme::BORDER_SUBTLE))
                .inner_margin(egui::Margin::same(10))
                .show(ui, |ui| {
                    ui.columns(3, |cols| {
                        // Col 1: Gain & Normalize
                        cols[0].label(RichText::new("Ganancia y Nivel").strong().size(12.5).color(theme::ACCENT_CYAN));
                        cols[0].horizontal(|ui| {
                            if ui
                                .add(
                                    egui::Slider::new(&mut editor.pad.gain_db, -36.0..=18.0)
                                        .suffix(" dB")
                                        .text("Main Gain"),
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
                                        egui::Button::new("Normalize (-0.5 dB)")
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

                        // Col 2: True Pitch Shift (tonality without changing speed!) + Independent Speed/Duration
                        cols[1].label(
                            icons::bold_text("Pitch (Tonalidad sin cambiar velocidad)", 12.5)
                                .color(theme::ACCENT_AMBER),
                        );
                        cols[1].horizontal(|ui| {
                            let mut st = editor.pad.semitones();
                            if ui
                                .add(
                                    egui::Slider::new(&mut st, -12.0..=12.0)
                                        .suffix(" st")
                                        .fixed_decimals(1)
                                        .text("Tono (1/2T)"),
                                )
                                .on_hover_text("Cambia la tonalidad en semitonos conservando la velocidad original")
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
                                        .text("Velocidad"),
                                )
                                .changed()
                            {
                                editor.target_duration_text =
                                    format_time_ms(editor.pad.real_duration_ms(clip_duration_ms));
                                live_params_changed = true;
                            }
                            if ui.small_button("1x").clicked() {
                                editor.pad.speed_ratio = 1.0;
                                editor.target_duration_text =
                                    format_time_ms(editor.pad.real_duration_ms(clip_duration_ms));
                                live_params_changed = true;
                            }
                        });
                        cols[1].horizontal(|ui| {
                            ui.label(RichText::new("Duración:").size(11.5));
                            ui.add(
                                egui::TextEdit::singleline(&mut editor.target_duration_text)
                                    .desired_width(88.0)
                                    .font(egui::TextStyle::Monospace),
                            );
                            if ui
                                .small_button("Ajustar")
                                .on_hover_text("Ajusta la velocidad para lograr exactamente esta duración")
                                .clicked()
                            {
                                if let Some(target_ms) = parse_time_ms(&editor.target_duration_text)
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

                        // Col 3: Fades & Envelopes
                        cols[2].label(RichText::new("Fades y Envolvente").strong().size(12.5).color(theme::ACCENT_EMERALD));
                        cols[2].horizontal(|ui| {
                            ui.label("Fade In:");
                            ui.add(
                                egui::DragValue::new(&mut editor.pad.fade_in_ms)
                                    .range(0.0..=30_000.0)
                                    .speed(25.0)
                                    .suffix(" ms"),
                            );
                            ui.label("Fade Out:");
                            ui.add(
                                egui::DragValue::new(&mut editor.pad.fade_out_ms)
                                    .range(0.0..=30_000.0)
                                    .speed(25.0)
                                    .suffix(" ms"),
                            );
                        });
                        cols[2].horizontal(|ui| {
                            ui.label("Attack:");
                            ui.add(
                                egui::DragValue::new(&mut editor.pad.attack_ms)
                                    .range(0.5..=2_000.0)
                                    .speed(2.0)
                                    .suffix(" ms"),
                            );
                            ui.label("Release:");
                            ui.add(
                                egui::DragValue::new(&mut editor.pad.release_ms)
                                    .range(1.0..=5_000.0)
                                    .speed(5.0)
                                    .suffix(" ms"),
                            );
                        });
                        cols[2].label(
                            RichText::new(format!(
                                "Real length: {}",
                                format_time_ms(editor.pad.real_duration_ms(clip_duration_ms))
                            ))
                            .size(11.5)
                            .monospace()
                            .color(theme::TEXT_SECONDARY),
                        );
                    });
                });

            ui.add_space(6.0);

            // 3. Start / End Points + Local Transport + Name & Color
            ui.columns(2, |cols| {
                // Left: Start/End, Local Transport, Playback & Loop Modes, Routing
                cols[0].group(|ui| {
                    ui.horizontal(|ui| {
                        ui.vertical(|ui| {
                            ui.label(RichText::new("Start Point").size(11.0).color(theme::ACCENT_BLUE));
                            let r = ui.add(
                                egui::TextEdit::singleline(&mut editor.start_text)
                                    .desired_width(105.0)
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
                            ui.label(RichText::new("End Point").size(11.0).color(theme::ACCENT_AMBER));
                            let r = ui.add(
                                egui::TextEdit::singleline(&mut editor.end_text)
                                    .desired_width(105.0)
                                    .font(egui::TextStyle::Monospace),
                            );
                            if r.lost_focus() {
                                if let Some(ms) = parse_time_ms(&editor.end_text) {
                                    let clamped = ms.clamp(editor.pad.start_ms + 10.0, clip_duration_ms);
                                    editor.pad.end_ms = Some(clamped);
                                    editor.sync_time_strings(clip_duration_ms);
                                }
                            }
                        });

                        ui.separator();

                        // Local Transport (clean vector icons)
                        ui.vertical(|ui| {
                            ui.label(RichText::new("Transporte Local").size(11.0).color(theme::TEXT_MUTED));
                            ui.horizontal(|ui| {
                                if icons::icon_btn(
                                    ui,
                                    Icon::Prev,
                                    Vec2::splat(26.0),
                                    theme::BG_CARD,
                                    theme::TEXT_PRIMARY,
                                    "Pre-escuchar desde Start Point",
                                )
                                .clicked()
                                {
                                    trigger_preview = Some(Some(editor.pad.start_ms));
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
                                    "Play / Stop pre-escucha",
                                )
                                .clicked()
                                {
                                    if playing {
                                        stop_preview = true;
                                    } else {
                                        trigger_preview = Some(Some(editor.pad.start_ms));
                                    }
                                }
                                if ui
                                    .button("-3s")
                                    .on_hover_text("Escuchar los últimos 3 segundos antes del End Point")
                                    .clicked()
                                {
                                    let end = editor.pad.end_ms.unwrap_or(clip_duration_ms);
                                    let from = (end - 3000.0).max(editor.pad.start_ms);
                                    trigger_preview = Some(Some(from));
                                }
                            });
                        });
                    });

                    ui.add_space(4.0);
                    ui.horizontal(|ui| {
                        ui.checkbox(&mut editor.preview_on_monitor, "Pre-escuchar en Monitor (Cue)");
                    });

                    ui.separator();

                    // Playback Mode + Loop Mode
                    ui.horizontal(|ui| {
                        ui.label("Modo:");
                        egui::ComboBox::from_id_salt("ed_pb_mode")
                            .selected_text(editor.pad.playback_mode.label())
                            .show_ui(ui, |ui| {
                                for m in PlaybackMode::ALL {
                                    ui.selectable_value(&mut editor.pad.playback_mode, m, m.label());
                                }
                            });

                        ui.label("Loop:");
                        let loop_lbl = editor.pad.loop_mode.label();
                        egui::ComboBox::from_id_salt("ed_loop_mode")
                            .selected_text(loop_lbl)
                            .width(95.0)
                            .show_ui(ui, |ui| {
                                if ui
                                    .selectable_label(editor.pad.loop_mode == LoopMode::Off, "OFF")
                                    .clicked()
                                {
                                    editor.pad.loop_mode = LoopMode::Off;
                                    live_params_changed = true;
                                }
                                if ui
                                    .selectable_label(
                                        editor.pad.loop_mode == LoopMode::Infinite,
                                        "LOOP ∞",
                                    )
                                    .clicked()
                                {
                                    editor.pad.loop_mode = LoopMode::Infinite;
                                    live_params_changed = true;
                                }
                                for n in [2u32, 3, 4, 8] {
                                    if ui
                                        .selectable_label(
                                            editor.pad.loop_mode == LoopMode::Count(n),
                                            format!("LOOP ×{}", n),
                                        )
                                        .clicked()
                                    {
                                        editor.pad.loop_mode = LoopMode::Count(n);
                                        live_params_changed = true;
                                    }
                                }
                            });
                    });

                    ui.add_space(4.0);
                    ui.horizontal(|ui| {
                        ui.label("Salida / Monitoreo:");
                        egui::ComboBox::from_id_salt("ed_routing")
                            .selected_text(editor.pad.routing.label())
                            .show_ui(ui, |ui| {
                                for r in OutputRouting::ALL {
                                    ui.selectable_value(&mut editor.pad.routing, r, r.label());
                                }
                            });
                    });
                });

                // Right: Identity, Color, Hotkey & MIDI Learn
                cols[1].group(|ui| {
                    ui.horizontal(|ui| {
                        ui.label("Nombre:");
                        ui.add(
                            egui::TextEdit::singleline(&mut editor.pad.name)
                                .desired_width(ui.available_width()),
                        );
                    });
                    ui.horizontal(|ui| {
                        ui.label("Subtítulo:");
                        ui.add(
                            egui::TextEdit::singleline(&mut editor.pad.sub_name)
                                .hint_text("Opcional (ej. Cortina, Intro, SFX)")
                                .desired_width(ui.available_width()),
                        );
                    });

                    // Color palette swatches
                    ui.horizontal(|ui| {
                        ui.label("Color:");
                        for c in PAD_PALETTE {
                            let selected = editor.pad.color == c;
                            let (r, resp) = ui.allocate_exact_size(Vec2::new(20.0, 20.0), Sense::click());
                            ui.painter().rect_filled(r, CornerRadius::same(4), theme::rgb(c));
                            if selected {
                                ui.painter().rect_stroke(
                                    r,
                                    CornerRadius::same(4),
                                    Stroke::new(2.0_f32, Color32::WHITE),
                                    StrokeKind::Inside,
                                );
                            }
                            if resp.clicked() {
                                editor.pad.color = c;
                            }
                        }
                    });

                    ui.separator();

                    // Global Hotkey assignment
                    ui.horizontal(|ui| {
                        ui.label("Atajo:");
                        ui.checkbox(&mut editor.hotkey_ctrl, "Ctrl");
                        ui.checkbox(&mut editor.hotkey_alt, "Alt");
                        ui.checkbox(&mut editor.hotkey_shift, "Shift");
                        let sel_key = if editor.hotkey_key.is_empty() {
                            "Ninguno"
                        } else {
                            editor.hotkey_key.as_str()
                        };
                        egui::ComboBox::from_id_salt("ed_hotkey_key")
                            .selected_text(sel_key)
                            .width(95.0)
                            .show_ui(ui, |ui| {
                                if ui
                                    .selectable_label(editor.hotkey_key.is_empty(), "Ninguno")
                                    .clicked()
                                {
                                    editor.hotkey_key.clear();
                                }
                                for &k in AVAILABLE_HOTKEY_KEYS {
                                    if ui.selectable_label(editor.hotkey_key == k, k).clicked() {
                                        editor.hotkey_key = k.to_string();
                                    }
                                }
                            });
                    });

                    // MIDI Learn
                    ui.horizontal(|ui| {
                        ui.label("MIDI:");
                        let midi_txt = editor
                            .pad
                            .midi
                            .map(|m| m.display())
                            .unwrap_or_else(|| "Sin asignar".to_string());
                        theme::badge(ui, &midi_txt, theme::BG_DARK, theme::ACCENT_CYAN);

                        let learn_btn = egui::Button::new(if editor.midi_learning {
                            "Esperando MIDI..."
                        } else {
                            "MIDI Learn"
                        })
                        .fill(if editor.midi_learning {
                            theme::ACCENT_RED
                        } else {
                            theme::BG_ELEVATED
                        });
                        if ui.add(learn_btn).clicked() {
                            editor.midi_learning = !editor.midi_learning;
                        }
                        if editor.pad.midi.is_some() && ui.small_button("x").clicked() {
                            editor.pad.midi = None;
                        }
                    });
                });
            });

            ui.add_space(8.0);

            // Footer buttons (Properties + Change Audio + Monitoring 01..08 + Ok/Cancel)
            ui.horizontal(|ui| {
                if icons::icon_label_btn(
                    ui,
                    Icon::Gear,
                    "Properties",
                    theme::ACCENT_AMBER,
                    Color32::BLACK,
                )
                .on_hover_text("Abrir Sound Properties (Salidas por track, Texto, Imagen, Solo, MIDI, Channel 1-8)")
                .clicked()
                {
                    open_properties = true;
                }

                if icons::icon_label_btn(
                    ui,
                    Icon::Folder,
                    "Cambiar Audio",
                    theme::BG_CARD,
                    Color32::WHITE,
                )
                .clicked()
                {
                    change_file = true;
                }

                ui.separator();

                // Monitoring quick strip
                ui.checkbox(&mut editor.pad.monitoring_enabled, "Mon Cue");
                for ch in 0..8 {
                    let active = editor.pad.monitoring_channels[ch];
                    let btn = egui::Button::new(
                        RichText::new(format!("{:02}", ch + 1))
                            .size(10.0)
                            .color(if active { Color32::BLACK } else { theme::TEXT_MUTED }),
                    )
                    .fill(if active {
                        theme::ACCENT_CYAN
                    } else {
                        theme::BG_DARK
                    })
                    .min_size(Vec2::new(22.0, 20.0));
                    if ui.add(btn).clicked() {
                        editor.pad.monitoring_channels[ch] = !active;
                    }
                }

                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if icons::icon_label_btn(
                        ui,
                        Icon::Check,
                        "Guardar Cambios",
                        theme::ACCENT_EMERALD,
                        Color32::WHITE,
                    )
                    .clicked()
                    {
                        save_and_close = true;
                    }
                    if ui.button("Cancelar").clicked() {
                        cancel_and_close = true;
                    }
                });
            });
            });
    });

    if let Some(p) = new_pos {
        app.remember_popup_pos("pad_editor", p);
    }

    if live_params_changed {
        app.audio.update_live_params(preview_voice_key, &editor.pad);
        // Also update live playing pad/playlist voice in real time!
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

    if open_properties {
        app.audio.refresh_devices();
        let is_playlist = matches!(editor.target, EditorTarget::PlaylistItem { .. });
        app.sound_properties = Some(crate::ui::sound_properties::SoundPropertiesState::new(
            crate::ui::sound_properties::PropertiesOrigin::FromPadEditor { is_playlist },
            editor.pad.clone(),
        ));
    }

    if save_and_close {
        app.audio.stop_voice(preview_voice_key, Some(20.0));
        app.config.save();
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
    let desired = Vec2::new(ui.available_width(), 196.0);
    let (rect, resp) = ui.allocate_exact_size(desired, Sense::click_and_drag());
    let painter = ui.painter_at(rect);

    painter.rect_filled(rect, CornerRadius::same(8), Color32::from_rgb(10, 13, 19));

    let duration_ms = clip.duration_ms.max(1.0);
    let view_span = (1.0 / editor.zoom.max(1.0)).clamp(0.02, 1.0) as f64;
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

    let x_start = frac_to_x(start_frac);
    let x_end = frac_to_x(end_frac);

    // Highlight active trimmed region
    let active_rect = Rect::from_min_max(
        Pos2::new(x_start.clamp(rect.left(), rect.right()), rect.top()),
        Pos2::new(x_end.clamp(rect.left(), rect.right()), rect.bottom()),
    );
    painter.rect_filled(active_rect, CornerRadius::ZERO, theme::rgba([59, 130, 246], 36));

    // Draw Left (top half) and Right (bottom half) waveforms
    let mid_y = rect.center().y;
    let rect_l = Rect::from_min_max(rect.min, Pos2::new(rect.max.x, mid_y - 1.0));
    let rect_r = Rect::from_min_max(Pos2::new(rect.min.x, mid_y + 1.0), rect.max);

    draw_channel_wave(&painter, rect_l, &clip.waveform_l, view_start, view_end, theme::ACCENT_CYAN);
    draw_channel_wave(&painter, rect_r, &clip.waveform_r, view_start, view_end, theme::ACCENT_BLUE);

    // Channel divider
    painter.line_segment(
        [Pos2::new(rect.left(), mid_y), Pos2::new(rect.right(), mid_y)],
        Stroke::new(1.0_f32, theme::BORDER_SUBTLE),
    );

    // Visual Fade In & Fade Out overlay wedges
    if editor.pad.fade_in_ms > 1.0 {
        let fi_end_x = frac_to_x(((editor.pad.start_ms + editor.pad.fade_in_ms as f64) / duration_ms).min(end_frac));
        painter.line_segment(
            [Pos2::new(x_start, rect.bottom()), Pos2::new(fi_end_x, rect.top())],
            Stroke::new(1.5_f32, theme::ACCENT_EMERALD),
        );
    }
    if editor.pad.fade_out_ms > 1.0 {
        let fo_start_x = frac_to_x(((end_ms - editor.pad.fade_out_ms as f64) / duration_ms).max(start_frac));
        painter.line_segment(
            [Pos2::new(fo_start_x, rect.top()), Pos2::new(x_end, rect.bottom())],
            Stroke::new(1.5_f32, theme::ACCENT_EMERALD),
        );
    }

    // Channel labels + MAX / AVR dB pills (just like MT32!)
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

    // Start Point vertical marker & handle
    if x_start >= rect.left() - 8.0 && x_start <= rect.right() + 8.0 {
        painter.line_segment(
            [Pos2::new(x_start, rect.top()), Pos2::new(x_start, rect.bottom())],
            Stroke::new(2.0_f32, theme::ACCENT_BLUE),
        );
        let handle = Rect::from_center_size(Pos2::new(x_start, rect.top() + 10.0), Vec2::new(14.0, 16.0));
        painter.rect_filled(handle, CornerRadius::same(3), theme::ACCENT_BLUE);
        painter.text(handle.center(), egui::Align2::CENTER_CENTER, "S", egui::FontId::proportional(10.0), Color32::WHITE);
    }

    // End Point vertical marker & handle
    if x_end >= rect.left() - 8.0 && x_end <= rect.right() + 8.0 {
        painter.line_segment(
            [Pos2::new(x_end, rect.top()), Pos2::new(x_end, rect.bottom())],
            Stroke::new(2.0_f32, theme::ACCENT_AMBER),
        );
        let handle = Rect::from_center_size(Pos2::new(x_end, rect.bottom() - 10.0), Vec2::new(14.0, 16.0));
        painter.rect_filled(handle, CornerRadius::same(3), theme::ACCENT_AMBER);
        painter.text(handle.center(), egui::Align2::CENTER_CENTER, "E", egui::FontId::proportional(10.0), Color32::BLACK);
    }

    // Live Playhead cursor during preview OR live pad/playlist playback!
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
            // Crisp live position pill right next to the moving playhead!
            let pos_txt = format_time_ms(tel.position_ms);
            let pill_x = (px + 6.0).min(rect.right() - 86.0).max(rect.left() + 4.0);
            let pill_r = Rect::from_min_size(Pos2::new(pill_x, rect.top() + 4.0), Vec2::new(80.0, 16.0));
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

    // Handle interactions: Drag Start/End markers, or click to audition
    let mut changed_trim = false;
    let mut clicked_pos_ms = None;

    if resp.drag_started() {
        if let Some(pos) = resp.interact_pointer_pos() {
            let d_start = (pos.x - x_start).abs();
            let d_end = (pos.x - x_end).abs();
            if d_start <= 14.0 && d_start <= d_end {
                editor.drag_handle = DragHandle::Start;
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

    // Mouse wheel zoom while hovering waveform
    if resp.hovered() {
        let scroll_y = ui.input(|i| i.smooth_scroll_delta.y);
        if scroll_y.abs() > 1.0 {
            let factor = if scroll_y > 0.0 { 1.15 } else { 1.0 / 1.15 };
            editor.zoom = (editor.zoom * factor).clamp(1.0, 40.0);
            let max_s = (1.0 - 1.0 / editor.zoom).max(0.0);
            editor.scroll_frac = editor.scroll_frac.clamp(0.0, max_s);
        }
    }

    (clicked_pos_ms, changed_trim)
}

fn draw_channel_wave(
    painter: &egui::Painter,
    rect: Rect,
    buckets: &[(f32, f32)],
    view_start: f64,
    view_end: f64,
    color: Color32,
) {
    if buckets.is_empty() {
        return;
    }
    let cy = rect.center().y;
    let half_h = (rect.height() * 0.44).max(4.0);
    let cols = rect.width().ceil() as usize;
    let total = buckets.len();

    // Center line
    painter.line_segment(
        [Pos2::new(rect.left(), cy), Pos2::new(rect.right(), cy)],
        Stroke::new(0.6_f32, theme::BORDER_SUBTLE),
    );

    for px in 0..cols {
        let f0 = view_start + (px as f64 / cols.max(1) as f64) * (view_end - view_start);
        let f1 = view_start + ((px + 1) as f64 / cols.max(1) as f64) * (view_end - view_start);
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
        painter.line_segment([Pos2::new(x, y_top), Pos2::new(x, y_bot)], Stroke::new(1.0_f32, color));
    }
}
