use crate::audio::decoder::ClipState;
use crate::audio::mixer::BusId;
use crate::model::pad::{format_time_short, OutputRouting};
use crate::model::project::{PlaylistMode, Project};
use crate::ui::app::{MainView, PlaylistDisplayMode, SoundPadApp};
use crate::ui::theme;
use egui::{Color32, CornerRadius, Pos2, Rect, RichText, Stroke, Vec2};

pub fn show_playlists_full_view(app: &mut SoundPadApp, ui: &mut egui::Ui) {
    // Top bar inside Playlists view
    egui::Frame::NONE
        .fill(theme::BG_PANEL)
        .corner_radius(CornerRadius::same(8))
        .stroke(Stroke::new(1.0_f32, theme::BORDER_SUBTLE))
        .inner_margin(egui::Margin::symmetric(10, 6))
        .show(ui, |ui| {
            ui.horizontal(|ui| {
                ui.label(
                    RichText::new("🎵 Playlists Simultáneas")
                        .size(13.5)
                        .strong()
                        .color(theme::TEXT_PRIMARY),
                );
                ui.separator();

                for (mode, lbl) in [
                    (PlaylistDisplayMode::Both, "Ver 2 Playlists"),
                    (PlaylistDisplayMode::Only1, "Solo Playlist 1"),
                    (PlaylistDisplayMode::Only2, "Solo Playlist 2"),
                ] {
                    let active = app.playlist_display == mode;
                    if ui
                        .add(
                            egui::Button::new(RichText::new(lbl).size(12.0))
                                .fill(if active {
                                    theme::ACCENT_BLUE
                                } else {
                                    theme::BG_CARD
                                }),
                        )
                        .clicked()
                    {
                        app.playlist_display = mode;
                    }
                }

                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if ui
                        .add(
                            egui::Button::new(RichText::new("🎛 Volver a SoundPad").size(12.5).strong())
                                .fill(theme::ACCENT_BLUE),
                        )
                        .clicked()
                    {
                        app.main_view = MainView::SoundPad;
                    }
                });
            });
        });

    ui.add_space(8.0);

    match app.playlist_display {
        PlaylistDisplayMode::Both => {
            ui.columns(2, |cols| {
                draw_playlist_column(app, &mut cols[0], 0);
                draw_playlist_column(app, &mut cols[1], 1);
            });
        }
        PlaylistDisplayMode::Only1 => {
            draw_playlist_column(app, ui, 0);
        }
        PlaylistDisplayMode::Only2 => {
            draw_playlist_column(app, ui, 1);
        }
    }
}

fn draw_playlist_column(app: &mut SoundPadApp, ui: &mut egui::Ui, pl_idx: usize) {
    let prefix = if pl_idx == 0 { "A" } else { "B" };
    let active_tel = app.active_playlist_telemetry(pl_idx);
    let playing_item = app.playlist_playing[pl_idx];

    let mut action_add_files = false;
    let mut action_play_item: Option<usize> = None;
    let mut action_stop = false;
    let mut action_next = false;
    let mut action_edit_item: Option<usize> = None;
    let mut action_props_item: Option<usize> = None;
    let mut action_remove_item: Option<usize> = None;
    let mut action_swap: Option<(usize, usize)> = None;
    let mut dropped_file: Option<std::path::PathBuf> = None;

    let frame_resp = egui::Frame::NONE
        .fill(theme::BG_PANEL)
        .corner_radius(CornerRadius::same(8))
        .stroke(Stroke::new(1.0_f32, theme::BORDER_SUBTLE))
        .inner_margin(egui::Margin::same(10))
        .show(ui, |ui| {
            ui.set_min_height(ui.available_height());

            // Playlist header controls
            ui.horizontal(|ui| {
                ui.label(
                    RichText::new(format!("Playlist #{}", pl_idx + 1))
                        .size(14.0)
                        .strong()
                        .color(if pl_idx == 0 {
                            theme::ACCENT_CYAN
                        } else {
                            theme::ACCENT_VIOLET
                        }),
                );

                if !app.live_lock
                    && ui
                        .add(
                            egui::Button::new(RichText::new("+ Audios").size(11.5).strong())
                                .fill(theme::ACCENT_BLUE),
                        )
                        .clicked()
                {
                    action_add_files = true;
                }

                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if ui.button("⏭").on_hover_text("Siguiente pista").clicked() {
                        action_next = true;
                    }
                    if ui.button("⏹").on_hover_text("Detener Playlist").clicked() {
                        action_stop = true;
                    }
                    let is_playing = active_tel.as_ref().map(|t| !t.paused).unwrap_or(false);
                    if ui
                        .add(
                            egui::Button::new(if is_playing { "⏸" } else { "▶" }).fill(
                                if is_playing {
                                    theme::ACCENT_EMERALD
                                } else {
                                    theme::BG_ELEVATED
                                },
                            ),
                        )
                        .on_hover_text("Reproducir / Pausar")
                        .clicked()
                    {
                        action_play_item = Some(app.playlist_cursors[pl_idx]);
                    }
                });
            });

            // Mode, Routing & Volume row
            ui.horizontal(|ui| {
                let pl = &mut app.project.playlists[pl_idx];
                egui::ComboBox::from_id_salt(format!("pl_mode_{}", pl_idx))
                    .selected_text(pl.mode.label())
                    .width(120.0)
                    .show_ui(ui, |ui| {
                        for m in PlaylistMode::ALL {
                            if ui.selectable_value(&mut pl.mode, m, m.label()).changed() {
                                app.project_dirty = true;
                            }
                        }
                    });

                egui::ComboBox::from_id_salt(format!("pl_route_{}", pl_idx))
                    .selected_text(pl.routing.label())
                    .width(110.0)
                    .show_ui(ui, |ui| {
                        for r in OutputRouting::ALL {
                            if ui.selectable_value(&mut pl.routing, r, r.label()).changed() {
                                app.project_dirty = true;
                            }
                        }
                    });

                if ui
                    .add(
                        egui::DragValue::new(&mut pl.volume_db)
                            .range(-36.0..=12.0)
                            .speed(0.3)
                            .prefix("Vol: ")
                            .suffix(" dB"),
                    )
                    .changed()
                {
                    app.project_dirty = true;
                }
            });

            ui.separator();

            // Playlist track rows
            let item_count = app.project.playlists[pl_idx].items.len();
            if item_count == 0 {
                ui.centered_and_justified(|ui| {
                    ui.label(
                        RichText::new("Arrastra audios desde la barra lateral o pulsa '+ Audios'")
                            .size(12.5)
                            .color(theme::TEXT_MUTED),
                    );
                });
            } else {
                egui::ScrollArea::vertical()
                    .id_salt(format!("pl_scroll_{}", pl_idx))
                    .auto_shrink([false, false])
                    .show(ui, |ui| {
                        for i in 0..item_count {
                            let item = &app.project.playlists[pl_idx].items[i];
                            let is_current_playing =
                                playing_item == Some(i) && active_tel.is_some();
                            let is_cursor = app.playlist_cursors[pl_idx] == i;

                            let resolved = item
                                .audio_path
                                .as_ref()
                                .map(|p| Project::resolve_path(app.project_path.as_deref(), p));
                            let dur_ms = resolved.as_ref().and_then(|p| match app.clips.get(p) {
                                Some(ClipState::Ready(c)) => Some(item.real_duration_ms(c.duration_ms)),
                                _ => None,
                            });

                            let row_bg = if is_current_playing {
                                theme::ACCENT_EMERALD.linear_multiply(0.22)
                            } else if is_cursor {
                                theme::BG_ELEVATED
                            } else {
                                theme::BG_CARD
                            };

                            egui::Frame::NONE
                                .fill(row_bg)
                                .corner_radius(CornerRadius::same(6))
                                .stroke(Stroke::new(
                                    1.0_f32,
                                    if is_current_playing {
                                        theme::ACCENT_EMERALD
                                    } else {
                                        theme::BORDER_SUBTLE
                                    },
                                ))
                                .inner_margin(egui::Margin::symmetric(8, 6))
                                .show(ui, |ui| {
                                    ui.horizontal(|ui| {
                                        theme::badge(
                                            ui,
                                            &format!("{}{}", prefix, i + 1),
                                            theme::BG_DARK,
                                            theme::TEXT_SECONDARY,
                                        );

                                        if ui
                                            .small_button(if is_current_playing { "⏹" } else { "▶" })
                                            .clicked()
                                        {
                                            if is_current_playing {
                                                action_stop = true;
                                            } else {
                                                action_play_item = Some(i);
                                            }
                                        }

                                        let title = item.display_title();
                                        let lbl = ui.add(
                                            egui::Label::new(
                                                RichText::new(title)
                                                    .size(if item.big_display { 15.0 } else { 12.5 })
                                                    .strong()
                                                    .color(Color32::WHITE),
                                            )
                                            .truncate()
                                            .sense(egui::Sense::click()),
                                        );
                                        if lbl.clicked() {
                                            app.playlist_cursors[pl_idx] = i;
                                        }
                                        if lbl.double_clicked() {
                                            action_play_item = Some(i);
                                        }

                                        if item.playlist_stop_at_end {
                                            theme::badge(ui, "⬇ STOP", theme::ACCENT_RED, Color32::WHITE);
                                        }
                                        if item.playlist_loop_at_end {
                                            theme::badge(ui, "⬆ LOOP", theme::ACCENT_AMBER, Color32::BLACK);
                                        }
                                        if item.playlist_crossfade_next {
                                            theme::badge(ui, "🔀 XFADE", theme::ACCENT_CYAN, Color32::BLACK);
                                        }
                                        if item.output_device.is_some() {
                                            theme::badge(
                                                ui,
                                                &item.routing_badge(),
                                                theme::BG_DARK,
                                                theme::ACCENT_EMERALD,
                                            );
                                        }

                                        ui.with_layout(
                                            egui::Layout::right_to_left(egui::Align::Center),
                                            |ui| {
                                                if !app.live_lock {
                                                    if ui
                                                        .small_button("×")
                                                        .on_hover_text("Quitar de playlist")
                                                        .clicked()
                                                    {
                                                        action_remove_item = Some(i);
                                                    }
                                                    if ui
                                                        .small_button("⚙")
                                                        .on_hover_text("Sound Properties (Salida de audio de este track, Solo, MIDI...)")
                                                        .clicked()
                                                    {
                                                        action_props_item = Some(i);
                                                    }
                                                    if ui
                                                        .small_button("✏")
                                                        .on_hover_text("Editar onda, fades, pitch...")
                                                        .clicked()
                                                    {
                                                        action_edit_item = Some(i);
                                                    }
                                                    if i + 1 < item_count && ui.small_button("▼").clicked() {
                                                        action_swap = Some((i, i + 1));
                                                    }
                                                    if i > 0 && ui.small_button("▲").clicked() {
                                                        action_swap = Some((i, i - 1));
                                                    }
                                                }

                                                let time_str = if is_current_playing {
                                                    if let Some(t) = &active_tel {
                                                        format!("-{}", format_time_short(t.real_remaining_ms))
                                                    } else {
                                                        "--:--".into()
                                                    }
                                                } else if let Some(d) = dur_ms {
                                                    format_time_short(d)
                                                } else {
                                                    "--:--".into()
                                                };
                                                ui.label(
                                                    RichText::new(time_str)
                                                        .monospace()
                                                        .size(11.5)
                                                        .color(if is_current_playing {
                                                            theme::ACCENT_EMERALD
                                                        } else {
                                                            theme::TEXT_SECONDARY
                                                        }),
                                                );
                                            },
                                        );
                                    });
                                });
                            ui.add_space(3.0);
                        }
                    });
            }
        });

    // Drag & drop from sidebar onto playlist panel
    if let Some(drag_path) = &app.dragged_file {
        if frame_resp.response.hovered() && ui.input(|i| i.pointer.any_released()) && !app.live_lock
        {
            dropped_file = Some(drag_path.clone());
        }
    }

    if let Some(f) = dropped_file {
        app.add_file_to_playlist(pl_idx, f);
        app.dragged_file = None;
    }
    if action_add_files {
        if let Some(files) = rfd::FileDialog::new()
            .add_filter("Audio", &["wav", "mp3", "flac", "ogg", "m4a", "aac", "aiff"])
            .pick_files()
        {
            for f in files {
                app.add_file_to_playlist(pl_idx, f);
            }
        }
    }
    if let Some(idx) = action_play_item {
        app.play_playlist_item(pl_idx, idx);
    }
    if action_stop {
        app.stop_playlist(pl_idx);
    }
    if action_next {
        app.next_playlist_item(pl_idx);
    }
    if let Some(idx) = action_edit_item {
        app.open_playlist_item_editor(pl_idx, idx);
    }
    if let Some(idx) = action_props_item {
        app.open_playlist_item_properties(pl_idx, idx);
    }
    if let Some(idx) = action_remove_item {
        if idx < app.project.playlists[pl_idx].items.len() {
            if app.playlist_playing[pl_idx] == Some(idx) {
                app.stop_playlist(pl_idx);
            }
            app.project.playlists[pl_idx].items.remove(idx);
            app.project_dirty = true;
        }
    }
    if let Some((a, b)) = action_swap {
        app.project.playlists[pl_idx].items.swap(a, b);
        app.project_dirty = true;
    }
}

/// Persistent Bottom Dock (always visible in both SoundPad and Playlists views!)
pub fn show_bottom_dock(app: &mut SoundPadApp, ctx: &egui::Context) {
    egui::TopBottomPanel::bottom("bottom_dock")
        .exact_height(106.0)
        .frame(
            egui::Frame::NONE
                .fill(theme::BG_PANEL)
                .inner_margin(egui::Margin::symmetric(12, 7))
                .stroke(Stroke::new(1.0_f32, theme::BORDER_SUBTLE)),
        )
        .show(ctx, |ui| {
            let total_w = ui.available_width();
            let stop_w = 148.0;
            let mixer_w = 214.0;
            let deck_w = ((total_w - stop_w - mixer_w - 36.0) * 0.5).max(175.0);

            ui.horizontal_centered(|ui| {
                // Playlist 1 mini-deck
                draw_playlist_mini_deck(app, ui, 0, deck_w);
                ui.add_space(6.0);
                // Playlist 2 mini-deck
                draw_playlist_mini_deck(app, ui, 1, deck_w);
                ui.add_space(8.0);

                // Emergency Stop All Pads & Stop All Playlists
                ui.vertical(|ui| {
                    ui.spacing_mut().item_spacing.y = 5.0;
                    ui.set_width(stop_w);
                    if ui
                        .add(
                            egui::Button::new(
                                RichText::new("⏹ STOP ALL PADS")
                                    .size(12.0)
                                    .strong()
                                    .color(Color32::WHITE),
                            )
                            .fill(theme::ACCENT_RED)
                            .min_size(Vec2::new(stop_w, 40.0)),
                        )
                        .on_hover_text(format!(
                            "Detiene todos los pads con fade de {:.0} ms",
                            app.project.stop_all_fade_ms
                        ))
                        .clicked()
                    {
                        app.stop_all_pads();
                    }
                    if ui
                        .add(
                            egui::Button::new(
                                RichText::new("⏹ STOP PLAYLISTS")
                                    .size(11.5)
                                    .strong()
                                    .color(Color32::WHITE),
                            )
                            .fill(Color32::from_rgb(180, 83, 9))
                            .min_size(Vec2::new(stop_w, 40.0)),
                        )
                        .clicked()
                    {
                        app.stop_all_playlists();
                    }
                });

                ui.add_space(8.0);

                // Master & Monitor Volume + Live VU Meters (strictly sized to fit inside dock!)
                egui::Frame::NONE
                    .fill(theme::BG_DARK)
                    .corner_radius(CornerRadius::same(8))
                    .stroke(Stroke::new(1.0_f32, theme::BORDER_SUBTLE))
                    .inner_margin(egui::Margin::symmetric(8, 5))
                    .show(ui, |ui| {
                        ui.set_width(mixer_w - 16.0);
                        ui.set_height(80.0);
                        ui.spacing_mut().item_spacing.y = 2.0;
                        ui.vertical(|ui| {
                            // Main bus
                            ui.horizontal(|ui| {
                                ui.label(
                                    RichText::new("MAIN")
                                        .size(10.0)
                                        .strong()
                                        .color(theme::ACCENT_EMERALD),
                                );
                                if ui
                                    .add(
                                        egui::Slider::new(
                                            &mut app.config.audio.master_volume,
                                            0.0..=1.5,
                                        )
                                        .show_value(false),
                                    )
                                    .changed()
                                {
                                    app.audio
                                        .set_bus_volume(BusId::Main, app.config.audio.master_volume);
                                }
                            });
                            let (ml, mr) = app.audio.bus_meters(BusId::Main);
                            let (r1, _) = ui.allocate_exact_size(
                                Vec2::new(ui.available_width(), 10.0),
                                egui::Sense::hover(),
                            );
                            theme::draw_vu_horizontal(ui.painter(), r1, ml, mr);

                            ui.add_space(4.0);

                            // Monitor / Cue bus
                            ui.horizontal(|ui| {
                                ui.label(
                                    RichText::new("CUE ")
                                        .size(10.0)
                                        .strong()
                                        .color(theme::ACCENT_CYAN),
                                );
                                if ui
                                    .add(
                                        egui::Slider::new(
                                            &mut app.config.audio.monitor_volume,
                                            0.0..=1.5,
                                        )
                                        .show_value(false),
                                    )
                                    .changed()
                                {
                                    app.audio.set_bus_volume(
                                        BusId::Monitor,
                                        app.config.audio.monitor_volume,
                                    );
                                }
                            });
                            let (cl, cr) = app.audio.bus_meters(BusId::Monitor);
                            let (r2, _) = ui.allocate_exact_size(
                                Vec2::new(ui.available_width(), 10.0),
                                egui::Sense::hover(),
                            );
                            theme::draw_vu_horizontal(ui.painter(), r2, cl, cr);
                        });
                    });
            });
        });
}

fn draw_playlist_mini_deck(
    app: &mut SoundPadApp,
    ui: &mut egui::Ui,
    pl_idx: usize,
    width: f32,
) {
    let accent = if pl_idx == 0 {
        theme::ACCENT_CYAN
    } else {
        theme::ACCENT_VIOLET
    };
    let tel = app.active_playlist_telemetry(pl_idx);
    let is_playing = tel.as_ref().map(|t| !t.paused).unwrap_or(false);

    let active_idx = app.playlist_playing[pl_idx].unwrap_or(app.playlist_cursors[pl_idx]);
    let current_title = app.project.playlists[pl_idx]
        .items
        .get(active_idx)
        .map(|it| it.display_title())
        .unwrap_or_else(|| "Playlist vacía".to_string());
    let total_items = app.project.playlists[pl_idx].items.len();

    egui::Frame::NONE
        .fill(theme::BG_DARK)
        .corner_radius(CornerRadius::same(8))
        .stroke(Stroke::new(
            if is_playing { 1.5 } else { 1.0_f32 },
            if is_playing { accent } else { theme::BORDER_SUBTLE },
        ))
        .inner_margin(egui::Margin::symmetric(10, 6))
        .show(ui, |ui| {
            ui.set_width(width);
            ui.set_height(72.0);
            ui.vertical(|ui| {
                ui.horizontal(|ui| {
                    if ui
                        .small_button(if is_playing { "⏸" } else { "▶" })
                        .on_hover_text("Reproducir / Pausar")
                        .clicked()
                    {
                        app.toggle_play_playlist(pl_idx);
                    }
                    if ui.small_button("⏹").on_hover_text("Detener").clicked() {
                        app.stop_playlist(pl_idx);
                    }
                    if ui.small_button("⏭").on_hover_text("Siguiente").clicked() {
                        app.next_playlist_item(pl_idx);
                    }

                    ui.label(
                        RichText::new(format!("Playlist {}", pl_idx + 1))
                            .size(12.0)
                            .strong()
                            .color(accent),
                    );

                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if ui
                            .small_button("Ver")
                            .on_hover_text("Abrir vista completa de esta playlist")
                            .clicked()
                        {
                            app.main_view = MainView::Playlists;
                            app.playlist_display = if pl_idx == 0 {
                                PlaylistDisplayMode::Only1
                            } else {
                                PlaylistDisplayMode::Only2
                            };
                        }
                        if let Some(t) = &tel {
                            ui.label(
                                RichText::new(format!("-{}", format_time_short(t.real_remaining_ms)))
                                    .monospace()
                                    .size(11.5)
                                    .color(theme::ACCENT_EMERALD),
                            );
                        } else {
                            ui.label(
                                RichText::new(format!("{} pistas", total_items))
                                    .size(11.0)
                                    .color(theme::TEXT_MUTED),
                            );
                        }
                    });
                });

                ui.add_space(3.0);
                ui.add(
                    egui::Label::new(
                        RichText::new(current_title)
                            .size(12.0)
                            .color(theme::TEXT_PRIMARY),
                    )
                    .truncate(),
                );

                // Progress bar
                ui.add_space(4.0);
                let (bar_rect, _) =
                    ui.allocate_exact_size(Vec2::new(ui.available_width(), 6.0), egui::Sense::hover());
                ui.painter()
                    .rect_filled(bar_rect, CornerRadius::same(3), theme::BG_CARD);
                if let Some(t) = &tel {
                    let span = (t.end_ms - t.start_ms).max(1.0);
                    let frac = ((t.position_ms - t.start_ms) / span).clamp(0.0, 1.0) as f32;
                    let fill = Rect::from_min_max(
                        bar_rect.min,
                        Pos2::new(bar_rect.left() + bar_rect.width() * frac, bar_rect.bottom()),
                    );
                    ui.painter().rect_filled(fill, CornerRadius::same(3), accent);
                }
            });
        });
}
