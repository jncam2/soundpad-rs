use crate::model::pad::{
    LoopMode, MidiChannelMode, OutputRouting, PadConfig, PlaybackMode, PAD_PALETTE,
};
use crate::ui::app::{EditorTarget, SoundPadApp};
use crate::ui::icons::{self, Icon};
use crate::ui::theme;
use egui::{Color32, CornerRadius, RichText, Sense, Stroke, StrokeKind, Vec2};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PropertiesOrigin {
    FromPadEditor { is_playlist: bool },
    Direct(EditorTarget),
}

impl PropertiesOrigin {
    pub fn is_playlist(&self) -> bool {
        match self {
            PropertiesOrigin::FromPadEditor { is_playlist } => *is_playlist,
            PropertiesOrigin::Direct(EditorTarget::PlaylistItem { .. }) => true,
            PropertiesOrigin::Direct(EditorTarget::Pad { .. }) => false,
        }
    }
}

pub struct SoundPropertiesState {
    pub origin: PropertiesOrigin,
    pub pad: PadConfig,
    pub midi_learning: bool,
}

impl SoundPropertiesState {
    pub fn new(origin: PropertiesOrigin, pad: PadConfig) -> Self {
        Self {
            origin,
            pad,
            midi_learning: false,
        }
    }
}

pub fn show_sound_properties_modal(app: &mut SoundPadApp, ctx: &egui::Context) {
    let Some(mut state) = app.sound_properties.take() else {
        return;
    };

    let is_playlist = state.origin.is_playlist();
    let outputs = app.audio.available_outputs.clone();
    let mut save_clicked = false;
    let mut cancel_clicked = false;
    let mut refresh_audio_devices = false;

    let kind_lbl = if is_playlist {
        "Playlist Sound Properties"
    } else {
        "Sound Properties"
    };
    let viewport_id = egui::ViewportId::from_hash_of("sound_properties_viewport");
    let size = [880.0, 640.0];
    let init_pos = app.popup_initial_pos(ctx, "sound_properties", size);
    let builder = egui::ViewportBuilder::default()
        .with_title(format!("{} — {}", kind_lbl, state.pad.display_title()))
        .with_icon(theme::app_icon())
        .with_position(init_pos)
        .with_inner_size(size)
        .with_min_inner_size([740.0, 540.0]);

    let mut new_pos: Option<[f32; 2]> = None;
    ctx.show_viewport_immediate(viewport_id, builder, |vp_ctx, _class| {
        if let Some(r) = vp_ctx.input(|i| i.viewport().outer_rect) {
            new_pos = Some([r.left(), r.top()]);
        }
        if vp_ctx.input(|i| i.viewport().close_requested()) {
            cancel_clicked = true;
        }
        egui::CentralPanel::default()
            .frame(
                egui::Frame::NONE
                    .fill(theme::BG_PANEL)
                    .inner_margin(egui::Margin::same(12)),
            )
            .show(vp_ctx, |ui| {
                egui::ScrollArea::vertical()
                    .max_height(ui.available_height() - 52.0)
                    .show(ui, |ui| {
                        ui.columns(2, |cols| {
                            // ==================== LEFT COLUMN ====================
                            // 1. Attack / Release Time
                            section_card(&mut cols[0], "Attack / Release Time", |ui| {
                                ui.columns(2, |c| {
                                    c[0].vertical_centered_justified(|ui| {
                                        ui.label(
                                            RichText::new("Attack")
                                                .size(11.0)
                                                .color(theme::TEXT_MUTED),
                                        );
                                        ui.add(
                                            egui::DragValue::new(&mut state.pad.attack_ms)
                                                .range(0.5..=5_000.0)
                                                .speed(1.0)
                                                .fixed_decimals(1)
                                                .suffix(" ms"),
                                        );
                                    });
                                    c[1].vertical_centered_justified(|ui| {
                                        ui.label(
                                            RichText::new("Release")
                                                .size(11.0)
                                                .color(theme::TEXT_MUTED),
                                        );
                                        ui.add(
                                            egui::DragValue::new(&mut state.pad.release_ms)
                                                .range(1.0..=15_000.0)
                                                .speed(2.0)
                                                .fixed_decimals(1)
                                                .suffix(" ms"),
                                        );
                                    });
                                });
                            });

                            cols[0].add_space(6.0);

                            // 2. M.I.D.I. Implementation
                            section_card(&mut cols[0], "M.I.D.I. Implementation", |ui| {
                                ui.horizontal(|ui| {
                                    ui.checkbox(
                                        &mut state.pad.midi_enabled,
                                        RichText::new("Activate M.I.D.I. Control").strong(),
                                    );
                                    ui.with_layout(
                                        egui::Layout::right_to_left(egui::Align::Center),
                                        |ui| {
                                            egui::ComboBox::from_id_salt("sp_midi_ch_mode")
                                                .selected_text(state.pad.midi_channel_mode.label())
                                                .width(120.0)
                                                .show_ui(ui, |ui| {
                                                    ui.selectable_value(
                                                        &mut state.pad.midi_channel_mode,
                                                        MidiChannelMode::Omni,
                                                        "Omni (Todos)",
                                                    );
                                                    for ch in 0u8..16 {
                                                        ui.selectable_value(
                                                            &mut state.pad.midi_channel_mode,
                                                            MidiChannelMode::Channel(ch),
                                                            format!("Canal {}", ch + 1),
                                                        );
                                                    }
                                                });
                                            ui.label(
                                                RichText::new("Channel:")
                                                    .size(11.5)
                                                    .color(theme::TEXT_MUTED),
                                            );
                                        },
                                    );
                                });

                                ui.add_space(4.0);
                                ui.horizontal(|ui| {
                                    let code_txt = state
                                        .pad
                                        .midi
                                        .map(|m| m.display())
                                        .unwrap_or_else(|| "Sin asignar (pulsa Learn)".to_string());
                                    theme::badge(ui, &code_txt, theme::BG_DARK, theme::ACCENT_CYAN);

                                    let learn_btn = egui::Button::new(
                                        RichText::new(if state.midi_learning {
                                            "Esperando MIDI..."
                                        } else {
                                            "Learn"
                                        })
                                        .strong(),
                                    )
                                    .fill(if state.midi_learning {
                                        theme::ACCENT_RED
                                    } else {
                                        theme::ACCENT_AMBER
                                    });
                                    if ui.add(learn_btn).clicked() {
                                        state.midi_learning = !state.midi_learning;
                                    }
                                    if state.pad.midi.is_some()
                                        && ui
                                            .small_button("×")
                                            .on_hover_text("Borrar código MIDI")
                                            .clicked()
                                    {
                                        state.pad.midi = None;
                                    }
                                });

                                if !is_playlist {
                                    ui.add_space(4.0);
                                    ui.horizontal(|ui| {
                                        ui.checkbox(
                                            &mut state.pad.midi_need_armed,
                                            "NEED TO BE ARMED (Requiere armado para MIDI)",
                                        );
                                        if state.pad.midi_need_armed {
                                            ui.checkbox(&mut state.pad.armed, "Armado");
                                        }
                                    });
                                }
                            });

                            cols[0].add_space(6.0);

                            // 3. Playlist Control (for Playlist items) OR Sound/Timeline Interactions (for Pads)
                            if is_playlist {
                                section_card(&mut cols[0], "Playlist Control", |ui| {
                                    playlist_control_toggle(
                                        ui,
                                        &mut state.pad.playlist_stop_at_end,
                                        "STOP PLAYLIST AT END OF SOUND",
                                        "Otherwise playlist will continue on next item...",
                                        "STOP",
                                        theme::ACCENT_RED,
                                        Color32::WHITE,
                                    );
                                    ui.add_space(5.0);
                                    playlist_control_toggle(
                                        ui,
                                        &mut state.pad.playlist_loop_at_end,
                                        "LOOP PLAYLIST AT END OF SOUND",
                                        "Playlist will restart from first item of the block...",
                                        "LOOP",
                                        theme::ACCENT_AMBER,
                                        Color32::BLACK,
                                    );
                                    ui.add_space(5.0);
                                    playlist_control_toggle(
                                        ui,
                                        &mut state.pad.playlist_crossfade_next,
                                        "CROSS-FADE TO NEXT SOUND",
                                        "Next item will start 'release time' before end of sound...",
                                        "XFADE",
                                        theme::ACCENT_CYAN,
                                        Color32::BLACK,
                                    );
                                });
                            } else {
                                section_card(&mut cols[0], "Sound Interactions", |ui| {
                                    ui.columns(2, |c| {
                                        interaction_toggle(
                                            &mut c[0],
                                            &mut state.pad.solo_mode,
                                            "SOLO MODE",
                                            "Stop All Sounds (con Release)",
                                            "SOLO",
                                            theme::ACCENT_AMBER,
                                            Color32::BLACK,
                                        );
                                        interaction_toggle(
                                            &mut c[1],
                                            &mut state.pad.solo_safe,
                                            "SOLO SAFE",
                                            "Don't Stop By Solo",
                                            "SAFE",
                                            theme::ACCENT_BLUE,
                                            Color32::WHITE,
                                        );
                                    });
                                });

                                cols[0].add_space(6.0);

                                section_card(&mut cols[0], "Timeline / Playlist Interactions", |ui| {
                                    ui.columns(2, |c| {
                                        interaction_toggle(
                                            &mut c[0],
                                            &mut state.pad.timeline_play,
                                            "TIMELINE PLAY",
                                            "Transport Play button",
                                            "PLAY",
                                            theme::ACCENT_EMERALD,
                                            Color32::WHITE,
                                        );
                                        interaction_toggle(
                                            &mut c[1],
                                            &mut state.pad.timeline_stop,
                                            "TIMELINE STOP",
                                            "Transport Stop button",
                                            "STOP",
                                            theme::ACCENT_RED,
                                            Color32::WHITE,
                                        );
                                    });
                                });
                            }

                            // ==================== RIGHT COLUMN ====================
                            // 5. Fade In / Fade Out
                            section_card(&mut cols[1], "Fade In / Fade Out", |ui| {
                                ui.columns(2, |c| {
                                    c[0].horizontal(|ui| {
                                        ui.label(RichText::new("Fade In:").size(11.5));
                                        ui.add(
                                            egui::DragValue::new(&mut state.pad.fade_in_ms)
                                                .range(0.0..=30_000.0)
                                                .speed(25.0)
                                                .suffix(" ms"),
                                        );
                                        if state.pad.fade_in_ms > 0.0
                                            && ui.small_button("−").clicked()
                                        {
                                            state.pad.fade_in_ms = 0.0;
                                        }
                                    });
                                    c[1].horizontal(|ui| {
                                        ui.label(RichText::new("Fade Out:").size(11.5));
                                        ui.add(
                                            egui::DragValue::new(&mut state.pad.fade_out_ms)
                                                .range(0.0..=30_000.0)
                                                .speed(25.0)
                                                .suffix(" ms"),
                                        );
                                        if state.pad.fade_out_ms > 0.0
                                            && ui.small_button("−").clicked()
                                        {
                                            state.pad.fade_out_ms = 0.0;
                                        }
                                    });
                                });
                            });

                            cols[1].add_space(6.0);

                            // 6. Playback Mode & Loop Mode
                            section_card(&mut cols[1], "Playback Mode", |ui| {
                                ui.horizontal(|ui| {
                                    let mut is_loop = state.pad.loop_mode != LoopMode::Off;
                                    if ui.checkbox(&mut is_loop, "LOOP MODE").changed() {
                                        state.pad.loop_mode = if is_loop {
                                            LoopMode::Infinite
                                        } else {
                                            LoopMode::Off
                                        };
                                    }
                                    if is_loop {
                                        let lbl = state.pad.loop_mode.label();
                                        egui::ComboBox::from_id_salt("sp_loop_cnt")
                                            .selected_text(lbl)
                                            .width(86.0)
                                            .show_ui(ui, |ui| {
                                                ui.selectable_value(
                                                    &mut state.pad.loop_mode,
                                                    LoopMode::Infinite,
                                                    "LOOP ∞",
                                                );
                                                for n in [2u32, 3, 4, 8] {
                                                    ui.selectable_value(
                                                        &mut state.pad.loop_mode,
                                                        LoopMode::Count(n),
                                                        format!("LOOP ×{}", n),
                                                    );
                                                }
                                            });
                                    }

                                    ui.with_layout(
                                        egui::Layout::right_to_left(egui::Align::Center),
                                        |ui| {
                                            egui::ComboBox::from_id_salt("sp_pb_mode")
                                                .selected_text(state.pad.playback_mode.label())
                                                .width(160.0)
                                                .show_ui(ui, |ui| {
                                                    for m in PlaybackMode::ALL {
                                                        ui.selectable_value(
                                                            &mut state.pad.playback_mode,
                                                            m,
                                                            m.label(),
                                                        );
                                                    }
                                                });
                                        },
                                    );
                                });
                            });

                            cols[1].add_space(6.0);

                            // 7. Display Mode (BIG DISPLAY, Custom Font Size, Reference Image, Button Color)
                            section_card(&mut cols[1], "Display Mode (Texto, Imagen y Color)", |ui| {
                                ui.horizontal(|ui| {
                                    ui.checkbox(
                                        &mut state.pad.big_display,
                                        RichText::new("BIG DISPLAY").strong(),
                                    );
                                    ui.separator();
                                    ui.label(RichText::new("Texto:").size(11.5).color(theme::TEXT_MUTED));
                                    let mut custom_sz = state.pad.effective_font_size();
                                    if ui
                                        .add(
                                            egui::DragValue::new(&mut custom_sz)
                                                .range(10.0..=40.0)
                                                .speed(0.5)
                                                .suffix(" px"),
                                        )
                                        .changed()
                                    {
                                        state.pad.font_size = custom_sz;
                                    }
                                    if state.pad.font_size > 0.0 && ui.small_button("Auto").clicked() {
                                        state.pad.font_size = 0.0;
                                    }

                                    ui.with_layout(
                                        egui::Layout::right_to_left(egui::Align::Center),
                                        |ui| {
                                            let mut rgb = state.pad.color;
                                            if ui.color_edit_button_srgb(&mut rgb).changed() {
                                                state.pad.color = rgb;
                                            }
                                            ui.label(
                                                RichText::new("Color:")
                                                    .size(11.5)
                                                    .color(theme::TEXT_MUTED),
                                            );
                                        },
                                    );
                                });
                                ui.add_space(4.0);
                                ui.horizontal(|ui| {
                                    for c in PAD_PALETTE {
                                        let selected = state.pad.color == c;
                                        let (r, resp) = ui.allocate_exact_size(
                                            Vec2::new(22.0, 18.0),
                                            Sense::click(),
                                        );
                                        ui.painter().rect_filled(
                                            r,
                                            CornerRadius::same(4),
                                            theme::rgb(c),
                                        );
                                        if selected {
                                            ui.painter().rect_stroke(
                                                r,
                                                CornerRadius::same(4),
                                                Stroke::new(2.0_f32, Color32::WHITE),
                                                StrokeKind::Inside,
                                            );
                                        }
                                        if resp.clicked() {
                                            state.pad.color = c;
                                        }
                                    }
                                });
                                ui.add_space(4.0);
                                // Reference image selector
                                ui.horizontal(|ui| {
                                    if icons::icon_label_btn(
                                        ui,
                                        Icon::Image,
                                        "Imagen de referencia...",
                                        theme::BG_CARD,
                                        Color32::WHITE,
                                    )
                                    .clicked()
                                    {
                                        if let Some(img) = rfd::FileDialog::new()
                                            .add_filter("Imágenes", &["png", "jpg", "jpeg", "webp"])
                                            .pick_file()
                                        {
                                            state.pad.image_path = Some(img);
                                        }
                                    }
                                    if let Some(p) = &state.pad.image_path {
                                        let fname = p
                                            .file_name()
                                            .and_then(|s| s.to_str())
                                            .unwrap_or("imagen");
                                        ui.label(
                                            RichText::new(fname)
                                                .size(11.0)
                                                .color(theme::ACCENT_CYAN),
                                        );
                                        if ui.small_button("Quitar").clicked() {
                                            state.pad.image_path = None;
                                        }
                                    }
                                });
                            });

                            cols[1].add_space(6.0);

                            // 8. Audio Output Routing (Per-Track Device + Bus + Multi-Channel + Monitoring)
                            section_card(
                                &mut cols[1],
                                "Salida de Audio de este Track (Routing)",
                                |ui| {
                                    ui.horizontal(|ui| {
                                        ui.label("Salida directa:");
                                        let sel_dev = state
                                            .pad
                                            .output_device
                                            .as_deref()
                                            .unwrap_or("Usar Bus (Main / Monitor / Aux)");
                                        egui::ComboBox::from_id_salt("sp_track_device")
                                            .selected_text(sel_dev)
                                            .width(235.0)
                                            .show_ui(ui, |ui| {
                                                if ui
                                                    .selectable_label(
                                                        state.pad.output_device.is_none(),
                                                        "Usar Bus (Main / Monitor / Aux)",
                                                    )
                                                    .clicked()
                                                {
                                                    state.pad.output_device = None;
                                                }
                                                for dev in &outputs {
                                                    if ui
                                                        .selectable_label(
                                                            state.pad.output_device.as_deref()
                                                                == Some(dev.as_str()),
                                                            dev,
                                                        )
                                                        .clicked()
                                                    {
                                                        state.pad.output_device =
                                                            Some(dev.clone());
                                                    }
                                                }
                                            });
                                        if icons::icon_btn(
                                            ui,
                                            Icon::Refresh,
                                            Vec2::splat(22.0),
                                            theme::BG_CARD,
                                            theme::TEXT_PRIMARY,
                                            "Refrescar salidas de Windows",
                                        )
                                        .clicked()
                                        {
                                            refresh_audio_devices = true;
                                        }
                                    });

                                    ui.horizontal(|ui| {
                                        ui.add_enabled_ui(
                                            state.pad.output_device.is_none(),
                                            |ui| {
                                                ui.label("Bus:");
                                                egui::ComboBox::from_id_salt("sp_bus_route")
                                                    .selected_text(state.pad.routing.label())
                                                    .width(120.0)
                                                    .show_ui(ui, |ui| {
                                                        for r in OutputRouting::ALL {
                                                            ui.selectable_value(
                                                                &mut state.pad.routing,
                                                                r,
                                                                r.label(),
                                                            );
                                                        }
                                                    });
                                            },
                                        );

                                        ui.label("Canales:");
                                        let pair_label = |p: u8| match p {
                                            0 => "Ch 1-2",
                                            1 => "Ch 3-4",
                                            2 => "Ch 5-6",
                                            _ => "Ch 7-8",
                                        };
                                        egui::ComboBox::from_id_salt("sp_ch_pair")
                                            .selected_text(pair_label(
                                                state.pad.output_channel_pair,
                                            ))
                                            .width(85.0)
                                            .show_ui(ui, |ui| {
                                                for p in 0u8..4 {
                                                    ui.selectable_value(
                                                        &mut state.pad.output_channel_pair,
                                                        p,
                                                        pair_label(p),
                                                    );
                                                }
                                            });
                                    });

                                    ui.horizontal(|ui| {
                                        ui.checkbox(
                                            &mut state.pad.monitoring_enabled,
                                            "Enviar copia a Monitor (Cue)",
                                        );
                                    });
                                },
                            );

                            cols[1].add_space(6.0);

                            // 9. Gain / Pitch (true semitone transposition) + Channel 1..8 Gains
                            section_card(&mut cols[1], "Gain / Pitch (Tono) & Channel 1–8", |ui| {
                                ui.horizontal(|ui| {
                                    ui.label("Main Gain:");
                                    ui.add(
                                        egui::DragValue::new(&mut state.pad.gain_db)
                                            .range(-48.0..=24.0)
                                            .speed(0.2)
                                            .fixed_decimals(1)
                                            .suffix(" dB"),
                                    );
                                    ui.separator();
                                    ui.label("Pitch:");
                                    let mut st = state.pad.semitones();
                                    if ui
                                        .add(
                                            egui::DragValue::new(&mut st)
                                                .range(-12.0..=12.0)
                                                .speed(0.1)
                                                .fixed_decimals(1)
                                                .suffix(" st"),
                                        )
                                        .changed()
                                    {
                                        state.pad.set_semitones(st);
                                    }
                                    if ui.small_button("Reset").clicked() {
                                        state.pad.gain_db = 0.0;
                                        state.pad.pitch_ratio = 1.0;
                                        state.pad.speed_ratio = 1.0;
                                        state.pad.channel_gains_db = [0.0; 8];
                                    }
                                });

                                ui.add_space(4.0);
                                egui::Grid::new("sp_ch_gains_grid")
                                    .num_columns(4)
                                    .spacing([8.0, 6.0])
                                    .show(ui, |ui| {
                                        for ch in 0..8 {
                                            ui.vertical(|ui| {
                                                ui.label(
                                                    RichText::new(format!("Channel {}", ch + 1))
                                                        .size(10.5)
                                                        .color(theme::TEXT_MUTED),
                                                );
                                                ui.add(
                                                    egui::DragValue::new(
                                                        &mut state.pad.channel_gains_db[ch],
                                                    )
                                                    .range(-48.0..=18.0)
                                                    .speed(0.2)
                                                    .fixed_decimals(1)
                                                    .suffix(" dB"),
                                                );
                                            });
                                            if ch == 3 {
                                                ui.end_row();
                                            }
                                        }
                                    });
                            });
                        });
                    });

                ui.add_space(6.0);
                ui.separator();
                ui.add_space(4.0);

                // Ok / Cancel Footer
                ui.horizontal(|ui| {
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if icons::icon_label_btn(
                            ui,
                            Icon::Check,
                            "Ok — Aplicar Propiedades",
                            theme::ACCENT_EMERALD,
                            Color32::WHITE,
                        )
                        .clicked()
                        {
                            save_clicked = true;
                        }
                        if ui
                            .add(egui::Button::new("Cancelar").min_size(Vec2::new(110.0, 32.0)))
                            .clicked()
                        {
                            cancel_clicked = true;
                        }
                    });
                });
            });
    });

    if let Some(p) = new_pos {
        app.remember_popup_pos("sound_properties", p);
    }

    if refresh_audio_devices {
        app.audio.refresh_devices();
    }

    if save_clicked {
        app.config.save();
        match state.origin {
            PropertiesOrigin::FromPadEditor { .. } => {
                if let Some(ed) = &mut app.pad_editor {
                    ed.pad = state.pad;
                }
            }
            PropertiesOrigin::Direct(target) => {
                app.apply_edited_pad(target, state.pad);
            }
        }
    } else if cancel_clicked {
        app.config.save();
    } else {
        app.sound_properties = Some(state);
    }
}

fn section_card(ui: &mut egui::Ui, title: &str, body: impl FnOnce(&mut egui::Ui)) {
    egui::Frame::NONE
        .fill(theme::BG_DARK)
        .corner_radius(CornerRadius::same(8))
        .stroke(Stroke::new(1.0_f32, theme::BORDER_SUBTLE))
        .inner_margin(egui::Margin::same(10))
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.label(
                RichText::new(title)
                    .size(12.0)
                    .strong()
                    .color(theme::TEXT_SECONDARY),
            );
            ui.add_space(4.0);
            body(ui);
        });
}

fn interaction_toggle(
    ui: &mut egui::Ui,
    value: &mut bool,
    title: &str,
    subtitle: &str,
    badge_txt: &str,
    badge_bg: Color32,
    badge_fg: Color32,
) {
    let bg = if *value {
        badge_bg.linear_multiply(0.22)
    } else {
        theme::BG_CARD
    };
    let border = if *value { badge_bg } else { theme::BORDER_SUBTLE };

    let resp = egui::Frame::NONE
        .fill(bg)
        .corner_radius(CornerRadius::same(6))
        .stroke(Stroke::new(if *value { 1.5_f32 } else { 1.0_f32 }, border))
        .inner_margin(egui::Margin::same(8))
        .show(ui, |ui| {
            ui.horizontal(|ui| {
                ui.checkbox(value, "");
                ui.vertical(|ui| {
                    ui.horizontal(|ui| {
                        ui.label(RichText::new(title).size(11.5).strong().color(Color32::WHITE));
                        theme::badge(ui, badge_txt, badge_bg, badge_fg);
                    });
                    ui.label(RichText::new(subtitle).size(10.5).color(theme::TEXT_MUTED));
                });
            });
        })
        .response;

    if resp.interact(Sense::click()).clicked() {
        *value = !*value;
    }
}

fn playlist_control_toggle(
    ui: &mut egui::Ui,
    value: &mut bool,
    title: &str,
    subtitle: &str,
    badge_txt: &str,
    badge_bg: Color32,
    badge_fg: Color32,
) {
    let bg = if *value {
        badge_bg.linear_multiply(0.22)
    } else {
        theme::BG_CARD
    };
    let border = if *value { badge_bg } else { theme::BORDER_SUBTLE };

    let resp = egui::Frame::NONE
        .fill(bg)
        .corner_radius(CornerRadius::same(6))
        .stroke(Stroke::new(if *value { 1.5_f32 } else { 1.0_f32 }, border))
        .inner_margin(egui::Margin::same(9))
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.horizontal(|ui| {
                ui.checkbox(value, "");
                ui.vertical(|ui| {
                    ui.label(RichText::new(title).size(12.0).strong().color(Color32::WHITE));
                    ui.label(RichText::new(subtitle).size(11.0).color(theme::TEXT_MUTED));
                });
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    theme::badge(ui, badge_txt, badge_bg, badge_fg);
                });
            });
        })
        .response;

    if resp.interact(Sense::click()).clicked() {
        *value = !*value;
    }
}
