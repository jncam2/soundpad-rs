use crate::audio::decoder::ClipState;
use crate::audio::mixer::BusId;
use crate::model::pad::{format_time_short, OutputRouting};
use crate::model::project::{PlaylistMode, Project};
use crate::ui::app::{MainView, PlaylistDisplayMode, SoundPadApp};
use crate::ui::icons::{self, Icon};
use crate::ui::theme;
use egui::{Color32, CornerRadius, Pos2, Rect, RichText, Sense, Stroke, StrokeKind, Vec2};

pub fn show_playlists_full_view(app: &mut SoundPadApp, ui: &mut egui::Ui) {
    // Top bar inside Playlists view
    egui::Frame::NONE
        .fill(theme::BG_PANEL)
        .corner_radius(CornerRadius::same(8))
        .stroke(Stroke::new(1.0_f32, theme::BORDER_SUBTLE))
        .inner_margin(egui::Margin::symmetric(10, 6))
        .show(ui, |ui| {
            ui.horizontal(|ui| {
                ui.label(icons::bold_text("PLAYLISTS SIMULTÁNEAS", 13.5).color(theme::TEXT_PRIMARY));
                ui.separator();

                for (mode, lbl) in [
                    (PlaylistDisplayMode::Both, "2 Playlists"),
                    (PlaylistDisplayMode::Only1, "Solo Lista 1"),
                    (PlaylistDisplayMode::Only2, "Solo Lista 2"),
                ] {
                    let active = app.playlist_display == mode;
                    if ui
                        .add(
                            egui::Button::new(RichText::new(lbl).size(12.0).color(if active {
                                Color32::WHITE
                            } else {
                                theme::TEXT_SECONDARY
                            }))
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
                    if icons::icon_label_btn(
                        ui,
                        Icon::Grid,
                        "SoundPad",
                        theme::ACCENT_BLUE,
                        Color32::WHITE,
                    )
                    .clicked()
                    {
                        app.switch_main_view(MainView::SoundPad);
                    }
                });
            });
        });

    ui.add_space(8.0);

    match app.playlist_display {
        PlaylistDisplayMode::Both => {
            // Draggable center splitter between Playlist 1 and Playlist 2!
            let avail = ui.available_size();
            let splitter_w = 10.0_f32;
            let usable_w = (avail.x - splitter_w).max(240.0);
            let ratio = app.config.playlist_split_ratio.clamp(0.22, 0.78);
            let left_w = (usable_w * ratio).floor();
            let right_w = (usable_w - left_w).max(120.0);

            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 0.0;

                ui.allocate_ui_with_layout(
                    Vec2::new(left_w, avail.y),
                    egui::Layout::top_down(egui::Align::Min),
                    |ui| {
                        draw_playlist_column(app, ui, 0);
                    },
                );

                // Interactive center resize splitter
                let (split_rect, split_resp) =
                    ui.allocate_exact_size(Vec2::new(splitter_w, avail.y), Sense::drag());
                let split_hov = ui.ctx().animate_bool_with_time(
                    split_resp.id,
                    split_resp.hovered() || split_resp.dragged(),
                    theme::ANIM_FADE_SECS,
                );
                let grip_col = theme::lerp_color(theme::BORDER_SUBTLE, theme::ACCENT_CYAN, split_hov);
                let grip_rect = Rect::from_center_size(
                    split_rect.center(),
                    Vec2::new(3.0, 56.0),
                );
                ui.painter()
                    .rect_filled(grip_rect, CornerRadius::same(2), grip_col);

                if split_resp.hovered() || split_resp.dragged() {
                    ui.ctx().set_cursor_icon(egui::CursorIcon::ResizeHorizontal);
                }
                if split_resp.dragged() {
                    let delta = split_resp.drag_delta().x;
                    if delta.abs() > 0.1 {
                        let new_ratio = ((left_w + delta) / usable_w).clamp(0.22, 0.78);
                        app.config.playlist_split_ratio = new_ratio;
                    }
                }
                if split_resp.drag_stopped() {
                    app.config.save();
                }

                ui.allocate_ui_with_layout(
                    Vec2::new(right_w, avail.y),
                    egui::Layout::top_down(egui::Align::Min),
                    |ui| {
                        draw_playlist_column(app, ui, 1);
                    },
                );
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
    let accent_rgb = if pl_idx == 0 {
        [6, 182, 212]
    } else {
        [168, 85, 247]
    };
    let accent = theme::rgb(accent_rgb);

    let active_tel = app.active_playlist_telemetry(pl_idx);
    let playing_item = app.playlist_playing[pl_idx];
    let col_w = ui.available_width();
    let compact = col_w < 440.0;
    let ultra_compact = col_w < 340.0;

    let time_secs = ui.ctx().input(|i| i.time);
    let pulse = ((time_secs * 3.4).sin() * 0.5 + 0.5) as f32;

    let mut action_add_files = false;
    let mut action_play_item: Option<usize> = None;
    let mut action_stop = false;
    let mut action_next = false;
    let mut action_edit_item: Option<usize> = None;
    let mut action_props_item: Option<usize> = None;
    let mut action_remove_item: Option<usize> = None;
    let mut action_swap: Option<(usize, usize)> = None;
    let mut action_open_pl_props = false;
    let mut dropped_file: Option<std::path::PathBuf> = None;

    let frame_resp = egui::Frame::NONE
        .fill(theme::BG_PANEL)
        .corner_radius(CornerRadius::same(8))
        .stroke(Stroke::new(1.0_f32, theme::BORDER_SUBTLE))
        .inner_margin(egui::Margin::same(10))
        .show(ui, |ui| {
            ui.set_min_height(ui.available_height());

            // Row 1: Header + Transport + Playlist Properties
            ui.horizontal(|ui| {
                let pl_name = app.project.playlists[pl_idx].name.clone();
                ui.label(icons::bold_text(pl_name, 14.5).color(accent));

                if !app.live_lock {
                    if icons::icon_label_btn(
                        ui,
                        Icon::Plus,
                        if ultra_compact { "" } else { "Audios" },
                        theme::ACCENT_BLUE,
                        Color32::WHITE,
                    )
                    .on_hover_text("Agregar archivos de audio a esta playlist")
                    .clicked()
                    {
                        action_add_files = true;
                    }
                }

                if !app.live_lock
                    && icons::icon_btn(
                        ui,
                        Icon::Gear,
                        Vec2::splat(25.0),
                        if app.project.playlists[pl_idx].crossfade_enabled {
                            theme::ACCENT_CYAN
                        } else {
                            theme::BG_CARD
                        },
                        if app.project.playlists[pl_idx].crossfade_enabled {
                            Color32::BLACK
                        } else {
                            theme::TEXT_PRIMARY
                        },
                        "Propiedades de la Lista (Cross-Fade entre pistas, Cortar Pads, Modo, Salida, Volumen)",
                    )
                    .clicked()
                {
                    action_open_pl_props = true;
                }

                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if icons::icon_btn(
                        ui,
                        Icon::Next,
                        Vec2::splat(25.0),
                        theme::BG_CARD,
                        theme::TEXT_PRIMARY,
                        "Siguiente pista",
                    )
                    .clicked()
                    {
                        action_next = true;
                    }
                    if icons::icon_btn(
                        ui,
                        Icon::Stop,
                        Vec2::splat(25.0),
                        theme::BG_CARD,
                        theme::TEXT_PRIMARY,
                        "Detener Playlist (activa Release)",
                    )
                    .clicked()
                    {
                        action_stop = true;
                    }
                    let is_playing = active_tel.as_ref().map(|t| !t.paused).unwrap_or(false);
                    if icons::icon_btn(
                        ui,
                        if is_playing { Icon::Pause } else { Icon::Play },
                        Vec2::splat(25.0),
                        if is_playing {
                            theme::ACCENT_EMERALD
                        } else {
                            theme::BG_ELEVATED
                        },
                        Color32::WHITE,
                        "Reproducir / Pausar",
                    )
                    .clicked()
                    {
                        action_play_item = Some(app.playlist_cursors[pl_idx]);
                    }
                });
            });

            // Row 2: Responsive Mode / Routing / Cross-Fade quick summary (hides secondary controls when narrow!)
            if !ultra_compact {
                ui.horizontal_wrapped(|ui| {
                    let pl = &mut app.project.playlists[pl_idx];
                    egui::ComboBox::from_id_salt(format!("pl_mode_{}", pl_idx))
                        .selected_text(pl.mode.label())
                        .width(if compact { 96.0 } else { 118.0 })
                        .show_ui(ui, |ui| {
                            for m in PlaylistMode::ALL {
                                if ui.selectable_value(&mut pl.mode, m, m.label()).changed() {
                                    app.project_dirty = true;
                                }
                            }
                        });

                    if !compact {
                        egui::ComboBox::from_id_salt(format!("pl_route_{}", pl_idx))
                            .selected_text(pl.routing.label())
                            .width(108.0)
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
                    }

                    // Quick Cross-Fade toggle pill right on the playlist bar!
                    let xf_on = pl.crossfade_enabled;
                    let xf_lbl = if xf_on {
                        format!("XFADE {:.1}s", pl.crossfade_ms / 1000.0)
                    } else {
                        "XFADE OFF".to_string()
                    };
                    if icons::icon_label_btn(
                        ui,
                        Icon::Crossfade,
                        &xf_lbl,
                        if xf_on {
                            theme::ACCENT_CYAN
                        } else {
                            theme::BG_DARK
                        },
                        if xf_on {
                            Color32::BLACK
                        } else {
                            theme::TEXT_MUTED
                        },
                    )
                    .on_hover_text("Activar/Desactivar mezcla Cross-Fade entre pistas (ajusta duración en Propiedades de la Lista)")
                    .clicked()
                    {
                        pl.crossfade_enabled = !pl.crossfade_enabled;
                        app.project_dirty = true;
                    }

                    if !compact {
                        let cut_on = pl.stop_pads_on_play;
                        if ui
                            .add(
                                egui::Button::new(
                                    RichText::new(if cut_on { "CORTA PADS: ON" } else { "CORTA PADS" })
                                        .size(11.0)
                                        .color(if cut_on { Color32::BLACK } else { theme::TEXT_MUTED }),
                                )
                                .fill(if cut_on { theme::ACCENT_AMBER } else { theme::BG_DARK }),
                            )
                            .on_hover_text("Al reproducir un track de esta playlist, detiene los pads activos con su Release (respeta SOLO SAFE)")
                            .clicked()
                        {
                            pl.stop_pads_on_play = !pl.stop_pads_on_play;
                            app.project_dirty = true;
                        }
                    }
                });
            }

            ui.separator();

            // Playlist track rows — clicking ANYWHERE on the card plays that track!
            let item_count = app.project.playlists[pl_idx].items.len();
            if item_count == 0 {
                ui.centered_and_justified(|ui| {
                    ui.label(
                        RichText::new("Arrastra audios desde Carpetas o pulsa '+ Audios'")
                            .size(12.5)
                            .color(theme::TEXT_MUTED),
                    );
                });
            } else {
                egui::ScrollArea::vertical()
                    .id_salt(format!("pl_scroll_{}", pl_idx))
                    .auto_shrink([false, false])
                    .show(ui, |ui| {
                        let list_w = ui.available_width();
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

                            let row_h = if item.big_display { 44.0 } else { 36.0 };
                            let action_btns_w = if app.live_lock {
                                0.0
                            } else if compact {
                                56.0 // Edit + Props only; move/delete in right-click menu
                            } else {
                                126.0 // Up, Down, Edit, Props, Delete
                            };

                            ui.horizontal(|ui| {
                                ui.spacing_mut().item_spacing.x = 4.0;
                                // Main clickable track box (click anywhere inside to play!)
                                let card_w = (list_w - action_btns_w - 6.0).max(110.0);
                                let (card_rect, card_resp) = ui.allocate_exact_size(
                                    Vec2::new(card_w, row_h),
                                    Sense::click(),
                                );

                                let halo_p = ui.painter_at(card_rect.expand(4.0));
                                let p = ui.painter_at(card_rect);

                                let card_hov = ui.ctx().animate_bool_with_time(
                                    egui::Id::new(("pl_row_hov", pl_idx, i)),
                                    card_resp.hovered(),
                                    theme::ANIM_FADE_SECS,
                                );
                                let base_top = if is_cursor {
                                    Color32::from_rgb(35, 42, 58)
                                } else {
                                    Color32::from_rgb(28, 34, 47)
                                };
                                let base_bot = if is_cursor {
                                    Color32::from_rgb(24, 29, 41)
                                } else {
                                    Color32::from_rgb(21, 25, 36)
                                };
                                let (top_c, bot_c) = if is_current_playing {
                                    (
                                        theme::lerp_color(theme::BG_ELEVATED, accent, 0.36 + 0.14 * pulse),
                                        theme::lerp_color(theme::BG_DARK, accent, 0.18),
                                    )
                                } else {
                                    (
                                        theme::lerp_color(base_top, Color32::from_rgb(44, 54, 76), card_hov),
                                        theme::lerp_color(base_bot, Color32::from_rgb(30, 36, 52), card_hov),
                                    )
                                };
                                theme::paint_rounded_gradient(&p, card_rect, 7, top_c, bot_c);

                                if is_current_playing {
                                    theme::paint_soft_pulse_glow(
                                        &halo_p,
                                        card_rect,
                                        7,
                                        accent_rgb,
                                        pulse,
                                    );
                                    if let Some(t) = &active_tel {
                                        let span = (t.end_ms - t.start_ms).max(1.0);
                                        let frac =
                                            ((t.position_ms - t.start_ms) / span).clamp(0.0, 1.0)
                                                as f32;
                                        let pr = Rect::from_min_max(
                                            Pos2::new(card_rect.left() + 6.0, card_rect.bottom() - 4.0),
                                            Pos2::new(
                                                card_rect.left() + 6.0 + (card_rect.width() - 12.0) * frac,
                                                card_rect.bottom() - 1.5,
                                            ),
                                        );
                                        p.rect_filled(pr, CornerRadius::same(1), accent);
                                    }
                                }

                                p.rect_stroke(
                                    card_rect,
                                    CornerRadius::same(7),
                                    Stroke::new(
                                        if is_current_playing { 1.5_f32 } else { 1.0_f32 },
                                        if is_current_playing {
                                            accent
                                        } else if card_resp.hovered() {
                                            theme::ACCENT_BLUE
                                        } else {
                                            theme::BORDER_SUBTLE
                                        },
                                    ),
                                    StrokeKind::Inside,
                                );

                                // Index badge (A1 / B1)
                                let idx_rect = Rect::from_min_size(
                                    Pos2::new(card_rect.left() + 6.0, card_rect.center().y - 10.0),
                                    Vec2::new(26.0, 20.0),
                                );
                                p.rect_filled(idx_rect, CornerRadius::same(4), theme::BG_DARK);
                                p.text(
                                    idx_rect.center(),
                                    egui::Align2::CENTER_CENTER,
                                    format!("{}{}", prefix, i + 1),
                                    egui::FontId::proportional(10.5),
                                    theme::TEXT_SECONDARY,
                                );

                                // Play / Stop indicator icon
                                let play_r = Rect::from_center_size(
                                    Pos2::new(idx_rect.right() + 12.0, card_rect.center().y),
                                    Vec2::splat(12.0),
                                );
                                icons::paint_icon(
                                    &p,
                                    play_r,
                                    if is_current_playing {
                                        Icon::Stop
                                    } else {
                                        Icon::Play
                                    },
                                    if is_current_playing {
                                        theme::ACCENT_EMERALD
                                    } else {
                                        theme::TEXT_SECONDARY
                                    },
                                );

                                // Right-aligned duration/remaining time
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
                                let time_w = 50.0;
                                p.text(
                                    Pos2::new(card_rect.right() - 8.0, card_rect.center().y),
                                    egui::Align2::RIGHT_CENTER,
                                    time_str,
                                    egui::FontId::monospace(11.5),
                                    if is_current_playing {
                                        theme::ACCENT_EMERALD
                                    } else {
                                        theme::TEXT_SECONDARY
                                    },
                                );

                                // Compact status flags (hidden in ultra_compact)
                                let mut flags = Vec::new();
                                if !compact {
                                    if item.playlist_stop_at_end {
                                        flags.push("STOP");
                                    }
                                    if item.playlist_loop_at_end {
                                        flags.push("LOOP");
                                    }
                                    if item.playlist_crossfade_next {
                                        flags.push("XF");
                                    }
                                }
                                let flag_text = flags.join(" ");
                                let flag_w = if flag_text.is_empty() { 0.0 } else { 44.0 };
                                if !flag_text.is_empty() {
                                    p.text(
                                        Pos2::new(
                                            card_rect.right() - time_w - 8.0,
                                            card_rect.center().y,
                                        ),
                                        egui::Align2::RIGHT_CENTER,
                                        flag_text,
                                        egui::FontId::proportional(10.0),
                                        theme::ACCENT_AMBER,
                                    );
                                }

                                // Track title (clipped cleanly so it never overlaps time/buttons!)
                                let title_left = play_r.right() + 7.0;
                                let title_right =
                                    (card_rect.right() - time_w - flag_w - 10.0).max(title_left + 20.0);
                                let title_clip = Rect::from_min_max(
                                    Pos2::new(title_left, card_rect.top()),
                                    Pos2::new(title_right, card_rect.bottom()),
                                );
                                let font_sz = if item.font_size >= 10.0 {
                                    item.font_size.min(20.0)
                                } else if item.big_display {
                                    16.0
                                } else {
                                    13.0
                                };
                                let galley = p.layout_no_wrap(
                                    item.display_title(),
                                    egui::FontId::new(font_sz, egui::FontFamily::Name("bold".into())),
                                    Color32::WHITE,
                                );
                                p.with_clip_rect(title_clip).galley(
                                    Pos2::new(
                                        title_left,
                                        card_rect.center().y - galley.size().y * 0.5,
                                    ),
                                    galley,
                                    Color32::WHITE,
                                );

                                if card_resp.hovered() {
                                    ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
                                }
                                // Click ANYWHERE on the track card to play (or stop if already playing)!
                                if card_resp.clicked() {
                                    if is_current_playing {
                                        action_stop = true;
                                    } else {
                                        action_play_item = Some(i);
                                    }
                                }

                                // Right-click context menu (always has full actions even in compact mode!)
                                if !app.live_lock {
                                    card_resp.context_menu(|ui| {
                                        if ui.button("Reproducir ahora").clicked() {
                                            action_play_item = Some(i);
                                            ui.close_menu();
                                        }
                                        if ui.button("Editar Onda (Waveform)").clicked() {
                                            action_edit_item = Some(i);
                                            ui.close_menu();
                                        }
                                        if ui.button("Sound Properties (Playlist Control, Salida...)").clicked() {
                                            action_props_item = Some(i);
                                            ui.close_menu();
                                        }
                                        ui.separator();
                                        if i > 0 && ui.button("Subir posición").clicked() {
                                            action_swap = Some((i, i - 1));
                                            ui.close_menu();
                                        }
                                        if i + 1 < item_count && ui.button("Bajar posición").clicked() {
                                            action_swap = Some((i, i + 1));
                                            ui.close_menu();
                                        }
                                        if ui
                                            .button(RichText::new("Quitar de playlist").color(theme::ACCENT_RED))
                                            .clicked()
                                        {
                                            action_remove_item = Some(i);
                                            ui.close_menu();
                                        }
                                    });
                                }

                                // Action icon buttons (responsive: fewer buttons when column is narrow!)
                                if !app.live_lock {
                                    if !compact {
                                        if i > 0 {
                                            if icons::icon_btn(
                                                ui,
                                                Icon::ChevronUp,
                                                Vec2::splat(22.0),
                                                theme::BG_DARK,
                                                theme::TEXT_SECONDARY,
                                                "Subir",
                                            )
                                            .clicked()
                                            {
                                                action_swap = Some((i, i - 1));
                                            }
                                        } else {
                                            ui.add_space(22.0);
                                        }
                                        if i + 1 < item_count {
                                            if icons::icon_btn(
                                                ui,
                                                Icon::ChevronDown,
                                                Vec2::splat(22.0),
                                                theme::BG_DARK,
                                                theme::TEXT_SECONDARY,
                                                "Bajar",
                                            )
                                            .clicked()
                                            {
                                                action_swap = Some((i, i + 1));
                                            }
                                        } else {
                                            ui.add_space(22.0);
                                        }
                                    }

                                    if icons::icon_btn(
                                        ui,
                                        Icon::Edit,
                                        Vec2::splat(24.0),
                                        theme::BG_CARD,
                                        theme::TEXT_PRIMARY,
                                        "Editar onda, fades, pitch...",
                                    )
                                    .clicked()
                                    {
                                        action_edit_item = Some(i);
                                    }
                                    if icons::icon_btn(
                                        ui,
                                        Icon::Gear,
                                        Vec2::splat(24.0),
                                        theme::BG_CARD,
                                        theme::ACCENT_AMBER,
                                        "Playlist Sound Properties (Salida, Stop/Loop/Crossfade)",
                                    )
                                    .clicked()
                                    {
                                        action_props_item = Some(i);
                                    }
                                    if !compact {
                                        if icons::icon_btn(
                                            ui,
                                            Icon::Close,
                                            Vec2::splat(22.0),
                                            theme::BG_DARK,
                                            theme::ACCENT_RED,
                                            "Quitar de playlist",
                                        )
                                        .clicked()
                                        {
                                            action_remove_item = Some(i);
                                        }
                                    }
                                }
                            });
                            ui.add_space(3.0);
                        }
                    });
            }
        });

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
    if action_open_pl_props {
        app.playlist_props_modal = Some(pl_idx);
    }
    if action_add_files {
        if let Some(files) = rfd::FileDialog::new()
            .add_filter(
                "Audio",
                &["wav", "mp3", "flac", "ogg", "m4a", "aac", "aiff"],
            )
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

/// Native OS popup window for Playlist-level Properties (Cross-Fade mixing, Output Routing, Volume, Mode)
pub fn show_playlist_props_modal(app: &mut SoundPadApp, ctx: &egui::Context) {
    let Some(pl_idx) = app.playlist_props_modal else {
        return;
    };

    let mut keep_open = true;
    let vp_id = egui::ViewportId::from_hash_of("playlist_props_viewport");
    let size = [450.0, 365.0];
    let init_pos = app.popup_initial_pos(ctx, "playlist_props", size);
    let builder = egui::ViewportBuilder::default()
        .with_title(format!("SoundPad RS — Propiedades de Playlist #{}", pl_idx + 1))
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
            keep_open = false;
        }
        egui::CentralPanel::default()
            .frame(
                egui::Frame::NONE
                    .fill(theme::BG_PANEL)
                    .inner_margin(egui::Margin::same(16)),
            )
            .show(vp_ctx, |ui| {
                let pl = &mut app.project.playlists[pl_idx];

                ui.horizontal(|ui| {
                    ui.label("Nombre:");
                    if ui
                        .add(
                            egui::TextEdit::singleline(&mut pl.name)
                                .desired_width(ui.available_width()),
                        )
                        .changed()
                    {
                        app.project_dirty = true;
                    }
                });

                ui.add_space(6.0);
                ui.horizontal(|ui| {
                    ui.label("Modo de reproducción:");
                    egui::ComboBox::from_id_salt("pl_modal_mode")
                        .selected_text(pl.mode.label())
                        .show_ui(ui, |ui| {
                            for m in PlaylistMode::ALL {
                                if ui.selectable_value(&mut pl.mode, m, m.label()).changed() {
                                    app.project_dirty = true;
                                }
                            }
                        });
                });

                ui.horizontal(|ui| {
                    ui.label("Bus de salida por defecto:");
                    egui::ComboBox::from_id_salt("pl_modal_route")
                        .selected_text(pl.routing.label())
                        .show_ui(ui, |ui| {
                            for r in OutputRouting::ALL {
                                if ui.selectable_value(&mut pl.routing, r, r.label()).changed() {
                                    app.project_dirty = true;
                                }
                            }
                        });
                });

                ui.horizontal(|ui| {
                    ui.label("Volumen de la lista:");
                    if ui
                        .add(
                            egui::Slider::new(&mut pl.volume_db, -36.0..=12.0)
                                .suffix(" dB")
                                .fixed_decimals(1),
                        )
                        .changed()
                    {
                        app.project_dirty = true;
                    }
                });

                ui.add_space(6.0);
                if ui
                    .checkbox(
                        &mut pl.stop_pads_on_play,
                        "Detener pads activos al reproducir esta playlist (activa Release, respeta SOLO SAFE)",
                    )
                    .changed()
                {
                    app.project_dirty = true;
                }

                ui.add_space(8.0);
                ui.separator();
                ui.add_space(6.0);

                // Cross-Fade section
                ui.label(
                    icons::bold_text("CROSS-FADE (ENTREMEZCLAR PISTAS)", 13.0)
                        .color(theme::ACCENT_CYAN),
                );
                if ui
                    .checkbox(
                        &mut pl.crossfade_enabled,
                        "Activar Cross-Fade automático entre todos los tracks de esta playlist",
                    )
                    .changed()
                {
                    app.project_dirty = true;
                }
                ui.add_enabled_ui(pl.crossfade_enabled, |ui| {
                    ui.horizontal(|ui| {
                        ui.label("Tiempo de mezcla:");
                        if ui
                            .add(
                                egui::Slider::new(&mut pl.crossfade_ms, 200.0..=15_000.0)
                                    .suffix(" ms")
                                    .fixed_decimals(0),
                            )
                            .changed()
                        {
                            app.project_dirty = true;
                        }
                    });
                    ui.label(
                        RichText::new(format!(
                            "La siguiente pista comenzará {:.1} s antes de terminar la actual, fundiéndose suavemente.",
                            pl.crossfade_ms / 1000.0
                        ))
                        .size(11.0)
                        .color(theme::TEXT_MUTED),
                    );
                });

                ui.with_layout(egui::Layout::bottom_up(egui::Align::RIGHT), |ui| {
                    if ui
                        .add(
                            egui::Button::new(
                                icons::bold_text("Listo", 13.0).color(Color32::WHITE),
                            )
                            .fill(theme::ACCENT_EMERALD)
                            .min_size(Vec2::new(110.0, 30.0)),
                        )
                        .clicked()
                    {
                        keep_open = false;
                    }
                });
            });
    });

    if let Some(p) = new_pos {
        app.remember_popup_pos("playlist_props", p);
    }
    if !keep_open {
        app.playlist_props_modal = None;
        app.config.save();
    }
}

/// Persistent Bottom Dock (always visible in both SoundPad and Playlists views!)
pub fn show_bottom_dock(app: &mut SoundPadApp, ctx: &egui::Context) {
    let time_secs = ctx.input(|i| i.time);
    let pulse = ((time_secs * 3.4).sin() * 0.5 + 0.5) as f32;

    egui::TopBottomPanel::bottom("bottom_dock")
        .exact_height(106.0)
        .frame(
            egui::Frame::NONE
                .fill(theme::BG_PANEL)
                .inner_margin(egui::Margin::symmetric(12, 7))
                .stroke(Stroke::new(1.0_f32, theme::BORDER_SUBTLE)),
        )
        .show(ctx, |ui| {
            // Exact width budget so MAIN & CUE box NEVER overflows on the right!
            let total_w = ui.available_width();
            let stop_w = 142.0_f32;
            let mixer_outer_w = 198.0_f32;
            let gap = 8.0_f32;
            let deck_outer_w = ((total_w - stop_w - mixer_outer_w - gap * 3.0) * 0.5)
                .floor()
                .max(145.0);

            ui.horizontal_centered(|ui| {
                ui.spacing_mut().item_spacing.x = gap;

                // Playlist 1 mini-deck (clicking the track box plays/pauses immediately!)
                draw_playlist_mini_deck(app, ui, 0, deck_outer_w, pulse);
                // Playlist 2 mini-deck
                draw_playlist_mini_deck(app, ui, 1, deck_outer_w, pulse);

                // Emergency Stop All Pads & Stop Playlists (both activate each track's Release!)
                ui.vertical(|ui| {
                    ui.spacing_mut().item_spacing.y = 5.0;
                    ui.set_width(stop_w);
                    if stop_action_btn(
                        ui,
                        "STOP ALL PADS",
                        Vec2::new(stop_w, 40.0),
                        Color32::from_rgb(220, 38, 38),
                        Color32::from_rgb(153, 27, 27),
                    )
                    .on_hover_text("Detiene todos los pads activando el Release individual de cada audio")
                    .clicked()
                    {
                        app.stop_all_pads();
                    }
                    if stop_action_btn(
                        ui,
                        "STOP PLAYLISTS",
                        Vec2::new(stop_w, 40.0),
                        Color32::from_rgb(217, 119, 6),
                        Color32::from_rgb(146, 64, 14),
                    )
                    .on_hover_text("Detiene las playlists activando el Release individual de cada audio")
                    .clicked()
                    {
                        app.stop_all_playlists();
                    }
                });

                // Master & Monitor Volume + Live VU Meters (strictly constrained inside mixer_outer_w!)
                let mixer_inner_w = (mixer_outer_w - 16.0).max(120.0);
                egui::Frame::NONE
                    .fill(theme::BG_DARK)
                    .corner_radius(CornerRadius::same(8))
                    .stroke(Stroke::new(1.0_f32, theme::BORDER_SUBTLE))
                    .inner_margin(egui::Margin::symmetric(8, 5))
                    .show(ui, |ui| {
                        ui.set_width(mixer_inner_w);
                        ui.set_max_width(mixer_inner_w);
                        ui.set_height(80.0);
                        ui.spacing_mut().item_spacing.y = 2.0;
                        ui.spacing_mut().slider_width = (mixer_inner_w - 42.0).max(70.0);
                        ui.vertical(|ui| {
                            ui.horizontal(|ui| {
                                ui.add_sized(
                                    Vec2::new(32.0, 14.0),
                                    egui::Label::new(
                                        icons::bold_text("MAIN", 10.5)
                                            .color(theme::ACCENT_EMERALD),
                                    ),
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
                                Vec2::new(mixer_inner_w, 10.0),
                                Sense::hover(),
                            );
                            theme::draw_vu_horizontal(ui.painter(), r1, ml, mr);

                            ui.add_space(4.0);

                            ui.horizontal(|ui| {
                                ui.add_sized(
                                    Vec2::new(32.0, 14.0),
                                    egui::Label::new(
                                        icons::bold_text("CUE", 10.5).color(theme::ACCENT_CYAN),
                                    ),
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
                                Vec2::new(mixer_inner_w, 10.0),
                                Sense::hover(),
                            );
                            theme::draw_vu_horizontal(ui.painter(), r2, cl, cr);
                        });
                    });
            });
        });
}

fn stop_action_btn(
    ui: &mut egui::Ui,
    label: &str,
    size: Vec2,
    top_col: Color32,
    bot_col: Color32,
) -> egui::Response {
    let (rect, resp) = ui.allocate_exact_size(size, Sense::click());
    let t = if resp.hovered() {
        theme::lerp_color(top_col, Color32::WHITE, 0.12)
    } else {
        top_col
    };
    theme::paint_rounded_gradient(ui.painter(), rect, 7, t, bot_col);
    ui.painter().rect_stroke(
        rect,
        CornerRadius::same(7),
        Stroke::new(1.0_f32, theme::lerp_color(top_col, Color32::WHITE, 0.25)),
        StrokeKind::Inside,
    );
    let icon_r = Rect::from_center_size(
        Pos2::new(rect.left() + 18.0, rect.center().y),
        Vec2::splat(12.0),
    );
    icons::paint_icon(ui.painter(), icon_r, Icon::Stop, Color32::WHITE);
    ui.painter().text(
        Pos2::new(rect.center().x + 8.0, rect.center().y),
        egui::Align2::CENTER_CENTER,
        label,
        egui::FontId::new(12.5, egui::FontFamily::Name("bold".into())),
        Color32::WHITE,
    );
    if resp.hovered() {
        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
    }
    resp
}

fn draw_playlist_mini_deck(
    app: &mut SoundPadApp,
    ui: &mut egui::Ui,
    pl_idx: usize,
    outer_width: f32,
    pulse: f32,
) {
    let inner_w = (outer_width - 20.0).max(120.0);
    let accent_rgb = if pl_idx == 0 {
        [6, 182, 212]
    } else {
        [168, 85, 247]
    };
    let accent = theme::rgb(accent_rgb);
    let tel = app.active_playlist_telemetry(pl_idx);
    let is_playing = tel.as_ref().map(|t| !t.paused).unwrap_or(false);

    let active_idx = app.playlist_playing[pl_idx].unwrap_or(app.playlist_cursors[pl_idx]);
    let current_title = app.project.playlists[pl_idx]
        .items
        .get(active_idx)
        .map(|it| it.display_title())
        .unwrap_or_else(|| "Playlist vacía".to_string());
    let total_items = app.project.playlists[pl_idx].items.len();
    let pl_name = app.project.playlists[pl_idx].name.clone();
    let xf_on = app.project.playlists[pl_idx].crossfade_enabled;

    let mut trigger_toggle = false;

    let frame_resp = egui::Frame::NONE
        .fill(theme::BG_DARK)
        .corner_radius(CornerRadius::same(8))
        .stroke(Stroke::new(
            if is_playing { 1.5_f32 } else { 1.0_f32 },
            if is_playing {
                theme::lerp_color(accent, Color32::WHITE, 0.3 * pulse)
            } else {
                theme::BORDER_SUBTLE
            },
        ))
        .inner_margin(egui::Margin::symmetric(10, 6))
        .show(ui, |ui| {
            ui.set_width(inner_w);
            ui.set_max_width(inner_w);
            ui.set_height(78.0);
            ui.vertical(|ui| {
                ui.horizontal(|ui| {
                    if icons::icon_btn(
                        ui,
                        if is_playing { Icon::Pause } else { Icon::Play },
                        Vec2::splat(22.0),
                        if is_playing {
                            theme::ACCENT_EMERALD
                        } else {
                            theme::BG_CARD
                        },
                        Color32::WHITE,
                        "Reproducir / Pausar",
                    )
                    .clicked()
                    {
                        trigger_toggle = true;
                    }
                    if icons::icon_btn(
                        ui,
                        Icon::Stop,
                        Vec2::splat(22.0),
                        theme::BG_CARD,
                        theme::TEXT_PRIMARY,
                        "Detener (activa Release)",
                    )
                    .clicked()
                    {
                        app.stop_playlist(pl_idx);
                    }
                    if icons::icon_btn(
                        ui,
                        Icon::Next,
                        Vec2::splat(22.0),
                        theme::BG_CARD,
                        theme::TEXT_PRIMARY,
                        "Siguiente pista",
                    )
                    .clicked()
                    {
                        app.next_playlist_item(pl_idx);
                    }

                    ui.label(icons::bold_text(pl_name, 12.5).color(accent));

                    if xf_on && inner_w > 220.0 {
                        theme::badge(ui, "XF", theme::ACCENT_CYAN, Color32::BLACK);
                    }

                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if ui
                            .small_button("Ver")
                            .on_hover_text("Abrir vista completa de esta playlist")
                            .clicked()
                        {
                            app.switch_main_view(MainView::Playlists);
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

                ui.add_space(4.0);

                // Clickable pending-track box: clicking ANYWHERE here starts/pauses the playlist!
                let (box_rect, box_resp) =
                    ui.allocate_exact_size(Vec2::new(inner_w, 42.0), Sense::click());
                let hov_t = ui.ctx().animate_bool_with_time(
                    egui::Id::new(("mini_deck_hov", pl_idx)),
                    box_resp.hovered(),
                    theme::ANIM_FADE_SECS,
                );
                let box_bg = theme::lerp_color(
                    Color32::from_rgb(20, 24, 34),
                    theme::lerp_color(theme::BG_ELEVATED, accent, 0.22),
                    hov_t,
                );
                let p = ui.painter_at(box_rect);
                p.rect_filled(box_rect, CornerRadius::same(6), box_bg);
                p.rect_stroke(
                    box_rect,
                    CornerRadius::same(6),
                    Stroke::new(
                        1.0_f32,
                        theme::lerp_color(theme::BORDER_SUBTLE, accent, hov_t),
                    ),
                    StrokeKind::Inside,
                );

                // Track title inside clickable box
                let title_galley = p.layout_no_wrap(
                    current_title,
                    egui::FontId::new(13.0, egui::FontFamily::Name("bold".into())),
                    Color32::WHITE,
                );
                p.with_clip_rect(box_rect.shrink2(Vec2::new(8.0, 2.0))).galley(
                    Pos2::new(box_rect.left() + 8.0, box_rect.top() + 7.0),
                    title_galley,
                    Color32::WHITE,
                );

                // Progress bar inside clickable box
                let bar_rect = Rect::from_min_max(
                    Pos2::new(box_rect.left() + 8.0, box_rect.bottom() - 10.0),
                    Pos2::new(box_rect.right() - 8.0, box_rect.bottom() - 4.0),
                );
                p.rect_filled(bar_rect, CornerRadius::same(3), theme::BG_CARD);
                if let Some(t) = &tel {
                    let span = (t.end_ms - t.start_ms).max(1.0);
                    let frac = ((t.position_ms - t.start_ms) / span).clamp(0.0, 1.0) as f32;
                    let fill = Rect::from_min_max(
                        bar_rect.min,
                        Pos2::new(bar_rect.left() + bar_rect.width() * frac, bar_rect.bottom()),
                    );
                    p.rect_filled(fill, CornerRadius::same(3), accent);
                }

                if box_resp.hovered() && total_items > 0 {
                    ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
                }
                let box_resp = box_resp.on_hover_text("Clic para reproducir / pausar la pista pendiente");
                if box_resp.clicked() && total_items > 0 {
                    trigger_toggle = true;
                }
            });
        });

    if trigger_toggle {
        app.toggle_play_playlist(pl_idx);
    }

    if is_playing {
        let halo_p = ui.painter_at(frame_resp.response.rect.expand(4.0));
        theme::paint_soft_pulse_glow(&halo_p, frame_resp.response.rect, 8, accent_rgb, pulse);
    }
}
