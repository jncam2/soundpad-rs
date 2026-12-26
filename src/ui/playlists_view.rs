use crate::audio::mixer::BusId;
use crate::model::pad::{format_clock_hms, format_time_short, MidiChannelMode, OutputRouting};
use crate::model::project::{PlaylistMode, Project};
use crate::ui::app::{MainView, PlaylistDisplayMode, SoundPadApp};
use crate::ui::i18n::{midi_channel_label, output_routing_label, playlist_mode_label, tr};
use crate::ui::icons::{self, Icon};
use crate::ui::theme;
use egui::{Color32, CornerRadius, Pos2, Rect, RichText, Sense, Stroke, StrokeKind, Vec2};
use std::time::Instant;

/// Toggleable right-side Playlist panel shown inside the SoundPad view with smooth 300ms slide animation!
pub fn show_soundpad_right_playlist_panel(app: &mut SoundPadApp, ctx: &egui::Context) {
    let target_open = app.main_view == MainView::SoundPad && app.config.right_playlist_open;
    let open_t = ctx.animate_bool_with_time(
        egui::Id::new("right_pl_panel_slide"),
        target_open,
        theme::ANIM_FADE_SECS,
    );
    if open_t <= 0.005 {
        return;
    }

    // Smooth ease-out curve for crisp drawer opening/closing
    let eased = 1.0 - (1.0 - open_t).powi(3);
    let target_w = app.right_playlist_width.clamp(250.0, 520.0);
    let animating = open_t < 0.995;
    if animating {
        ctx.request_repaint();
    }

    let mut panel = egui::SidePanel::right("soundpad_right_playlist").frame(
        egui::Frame::NONE
            .fill(theme::BG_PANEL)
            .inner_margin(egui::Margin::same(8))
            .stroke(Stroke::new(1.0_f32, theme::BORDER_SUBTLE)),
    );

    if animating {
        panel = panel
            .resizable(false)
            .exact_width((target_w * eased).max(8.0));
    } else {
        panel = panel
            .resizable(true)
            .default_width(target_w)
            .min_width(250.0)
            .max_width(520.0);
    }

    let resp = panel.show(ctx, |ui| {
        if animating && ui.available_width() < 120.0 {
            return;
        }
        // Segmented switcher: Playlist 1 | Playlist 2 + Minimize button
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 6.0;
            for (idx, lbl, col) in [
                (0usize, "Playlist 1", theme::ACCENT_CYAN),
                (1usize, "Playlist 2", theme::ACCENT_VIOLET),
            ] {
                let active = app.config.right_playlist_idx == idx;
                if ui
                    .add(
                        egui::Button::new(icons::bold_text(lbl, 12.5).color(if active {
                            if idx == 0 {
                                Color32::BLACK
                            } else {
                                Color32::WHITE
                            }
                        } else {
                            theme::TEXT_SECONDARY
                        }))
                        .fill(if active { col } else { theme::BG_CARD })
                        .min_size(Vec2::new(86.0, 26.0)),
                    )
                    .clicked()
                {
                    app.config.right_playlist_idx = idx;
                    app.config.save();
                }
            }

            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if icons::icon_btn(
                    ui,
                    Icon::Close,
                    Vec2::splat(24.0),
                    theme::BG_CARD,
                    theme::TEXT_SECONDARY,
                    tr(
                        app.lang(),
                        "Ocultar panel lateral de Playlist",
                        "Hide side Playlist panel",
                    ),
                )
                .clicked()
                {
                    app.config.right_playlist_open = false;
                    app.config.save();
                }
            });
        });

        ui.add_space(6.0);
        let pl_idx = app.config.right_playlist_idx.min(1);
        draw_playlist_column(app, ui, pl_idx);

        // Subtle fade veil during the 300ms slide animation
        if animating {
            let alpha = ((1.0 - eased) * 180.0) as u8;
            ui.painter().rect_filled(
                ui.max_rect(),
                CornerRadius::ZERO,
                Color32::from_rgba_unmultiplied(20, 24, 34, alpha),
            );
        }
    });

    if !animating {
        let cur_w = resp.response.rect.width().clamp(250.0, 520.0);
        if (cur_w - app.right_playlist_width).abs() > 1.0 {
            app.right_playlist_width = cur_w;
            app.config.right_playlist_width = cur_w;
        }
    }
}

pub fn show_playlists_full_view(app: &mut SoundPadApp, ui: &mut egui::Ui) {
    let lang = app.lang();
    // Top bar inside Playlists view
    egui::Frame::NONE
        .fill(theme::BG_PANEL)
        .corner_radius(CornerRadius::same(8))
        .stroke(Stroke::new(1.0_f32, theme::BORDER_SUBTLE))
        .inner_margin(egui::Margin::symmetric(12, 7))
        .show(ui, |ui| {
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 8.0;
                ui.label(
                    icons::bold_text(
                        tr(lang, "PLAYLISTS SIMULTÁNEAS", "DUAL PLAYLISTS"),
                        14.0,
                    )
                    .color(theme::TEXT_PRIMARY),
                );
                ui.separator();

                for (mode, lbl) in [
                    (
                        PlaylistDisplayMode::Both,
                        tr(lang, "2 Playlists", "2 Playlists"),
                    ),
                    (
                        PlaylistDisplayMode::Only1,
                        tr(lang, "Solo Lista 1", "Only List 1"),
                    ),
                    (
                        PlaylistDisplayMode::Only2,
                        tr(lang, "Solo Lista 2", "Only List 2"),
                    ),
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
                let grip_col =
                    theme::lerp_color(theme::BORDER_SUBTLE, theme::ACCENT_CYAN, split_hov);
                let grip_rect =
                    Rect::from_center_size(split_rect.center(), Vec2::new(3.0, 56.0));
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
    let compact = col_w < 430.0;
    let ultra_compact = col_w < 330.0;

    let time_secs = ui.ctx().input(|i| i.time);
    let pulse = ((time_secs * 3.4).sin() * 0.5 + 0.5) as f32;

    // Evaluate active 300ms swap animation (if any)
    let swap_anim_state = app.playlist_swap_anim[pl_idx].and_then(|(a, b, start)| {
        let elapsed = start.elapsed().as_secs_f32();
        if elapsed < theme::ANIM_FADE_SECS {
            let t = (elapsed / theme::ANIM_FADE_SECS).clamp(0.0, 1.0);
            // Smooth ease-out cubic curve
            let eased = 1.0 - (1.0 - t).powi(3);
            ui.ctx().request_repaint();
            Some((a, b, eased))
        } else {
            None
        }
    });
    if swap_anim_state.is_none() {
        app.playlist_swap_anim[pl_idx] = None;
    }

    let mut action_add_files = false;
    let mut action_add_folder = false;
    let mut action_clear_playlist = false;
    let mut action_remove_selected = false;
    let mut action_move_selected: Option<bool> = None; // Some(true)=up, Some(false)=down
    let mut action_clear_selection = false;
    let mut action_select_shift: Option<usize> = None;
    let mut action_select_ctrl: Option<usize> = None;
    let mut action_play_item: Option<usize> = None;
    let mut action_stop = false;
    let mut action_next = false;
    let mut action_edit_item: Option<usize> = None;
    let mut action_props_item: Option<usize> = None;
    let mut action_remove_item: Option<usize> = None;
    let mut action_swap: Option<(usize, usize)> = None;
    let mut action_open_pl_props = false;
    let mut dropped_file: Option<std::path::PathBuf> = None;
    let lang = app.lang();

    let frame_resp = egui::Frame::NONE
        .fill(theme::BG_PANEL)
        .corner_radius(CornerRadius::same(8))
        .stroke(Stroke::new(1.0_f32, theme::BORDER_SUBTLE))
        .inner_margin(egui::Margin::same(10))
        .show(ui, |ui| {
            ui.set_min_height(ui.available_height());

            // Row 1: Clean aligned header (Title + Action Buttons + Transport)
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 6.0;
                let pl_name = app.project.playlists[pl_idx].name.clone();
                let item_cnt = app.project.playlists[pl_idx].items.len();
                let mut total_pl_ms = 0.0_f64;
                let mut probed_cnt = 0usize;
                for it in &app.project.playlists[pl_idx].items {
                    if let Some(raw) = &it.audio_path {
                        let res = Project::resolve_path(app.project_path.as_deref(), raw);
                        if let Some(dur) = app.clips.get_duration_ms(&res) {
                            total_pl_ms += it.real_duration_ms(dur);
                            probed_cnt += 1;
                        }
                    }
                }
                ui.add_space(2.0);
                ui.label(icons::bold_text(pl_name, 15.0).color(accent));
                if item_cnt > 0 && !ultra_compact {
                    let total_secs = (total_pl_ms / 1000.0).round() as u32;
                    let total_str = if total_secs >= 3600 {
                        format_clock_hms(total_secs)
                    } else {
                        format!("{:02}:{:02}", total_secs / 60, total_secs % 60)
                    };
                    let suffix = if probed_cnt < item_cnt { "..." } else { "" };
                    theme::badge(
                        ui,
                        &format!(
                            "{} {} · {}{}",
                            item_cnt,
                            tr(lang, "pistas", "tracks"),
                            total_str,
                            suffix
                        ),
                        theme::BG_DARK,
                        theme::TEXT_SECONDARY,
                    );
                }
                ui.add_space(4.0);

                if !app.live_lock {
                    if icons::icon_label_btn(
                        ui,
                        Icon::Plus,
                        if ultra_compact {
                            ""
                        } else {
                            tr(lang, "Audios", "Audio")
                        },
                        theme::ACCENT_BLUE,
                        Color32::WHITE,
                    )
                    .on_hover_text(tr(
                        lang,
                        "Agregar archivos de audio a esta playlist",
                        "Add audio files to this playlist",
                    ))
                    .clicked()
                    {
                        action_add_files = true;
                    }

                    if icons::icon_label_btn(
                        ui,
                        Icon::Folder,
                        if compact {
                            ""
                        } else {
                            tr(lang, "Carpeta", "Folder")
                        },
                        theme::BG_CARD,
                        theme::ACCENT_AMBER,
                    )
                    .on_hover_text(tr(
                        lang,
                        "Agregar una carpeta completa de audios a esta playlist (con barra de progreso)",
                        "Add an entire folder of audio files to this playlist (with progress bar)",
                    ))
                    .clicked()
                    {
                        action_add_folder = true;
                    }

                    if icons::icon_btn(
                        ui,
                        Icon::Gear,
                        Vec2::splat(26.0),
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
                        tr(
                            lang,
                            "Propiedades Maestras de la Playlist (Salida de Audio, Ataque/Release, Cross-Fade, Aleatorio, MIDI)",
                            "Master Playlist Properties (Audio Output, Attack/Release, Cross-Fade, Shuffle, MIDI)",
                        ),
                    )
                    .clicked()
                    {
                        action_open_pl_props = true;
                    }

                    if item_cnt > 0
                        && icons::icon_btn(
                            ui,
                            Icon::Trash,
                            Vec2::splat(26.0),
                            theme::BG_DARK,
                            theme::ACCENT_RED,
                            tr(
                                lang,
                                "Vaciar toda la playlist (puedes deshacer con Ctrl+Z)",
                                "Clear entire playlist (undoable with Ctrl+Z)",
                            ),
                        )
                        .clicked()
                    {
                        action_clear_playlist = true;
                    }
                }

                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    ui.spacing_mut().item_spacing.x = 5.0;
                    if icons::icon_btn(
                        ui,
                        Icon::Next,
                        Vec2::splat(26.0),
                        theme::BG_CARD,
                        theme::TEXT_PRIMARY,
                        tr(lang, "Siguiente pista", "Next track"),
                    )
                    .clicked()
                    {
                        action_next = true;
                    }
                    if icons::icon_btn(
                        ui,
                        Icon::Stop,
                        Vec2::splat(26.0),
                        theme::BG_CARD,
                        theme::TEXT_PRIMARY,
                        tr(lang, "Detener Playlist (activa Release)", "Stop Playlist (with Release)"),
                    )
                    .clicked()
                    {
                        action_stop = true;
                    }
                    let is_playing = active_tel.as_ref().map(|t| !t.paused).unwrap_or(false);
                    if icons::icon_btn(
                        ui,
                        if is_playing { Icon::Pause } else { Icon::Play },
                        Vec2::splat(26.0),
                        if is_playing {
                            theme::ACCENT_EMERALD
                        } else {
                            theme::BG_ELEVATED
                        },
                        Color32::WHITE,
                        tr(lang, "Reproducir / Pausar", "Play / Pause"),
                    )
                    .clicked()
                    {
                        action_play_item = Some(app.playlist_cursors[pl_idx]);
                    }
                });
            });

            // Live Folder Import Progress Bar (percentage + track count!)
            if let Some(job) = &app.folder_import {
                if job.playlist_idx == pl_idx {
                    ui.add_space(5.0);
                    let frac = job.progress_fraction();
                    let pct = (frac * 100.0).round() as u32;
                    let status_txt = if job.scanning_rx.is_some() {
                        format!(
                            "{} '{}'...",
                            tr(lang, "Escaneando carpeta", "Scanning folder"),
                            job.folder_name
                        )
                    } else {
                        format!(
                            "{} '{}': {} / {} ({}%)",
                            tr(lang, "Agregando", "Adding"),
                            job.folder_name,
                            job.added,
                            job.total,
                            pct
                        )
                    };
                    egui::Frame::NONE
                        .fill(theme::BG_DARK)
                        .corner_radius(CornerRadius::same(6))
                        .stroke(Stroke::new(1.0_f32, theme::ACCENT_CYAN))
                        .inner_margin(egui::Margin::symmetric(8, 5))
                        .show(ui, |ui| {
                            ui.label(
                                RichText::new(status_txt)
                                    .size(11.0)
                                    .strong()
                                    .color(theme::ACCENT_CYAN),
                            );
                            ui.add_space(3.0);
                            let (bar_r, _) = ui.allocate_exact_size(
                                Vec2::new(ui.available_width(), 8.0),
                                Sense::hover(),
                            );
                            ui.painter().rect_filled(bar_r, CornerRadius::same(4), theme::BG_CARD);
                            let fill_r = Rect::from_min_max(
                                bar_r.min,
                                Pos2::new(
                                    bar_r.left() + bar_r.width() * frac,
                                    bar_r.bottom(),
                                ),
                            );
                            ui.painter().rect_filled(
                                fill_r,
                                CornerRadius::same(4),
                                theme::ACCENT_CYAN,
                            );
                        });
                }
            }

            ui.add_space(4.0);

            // Row 2: Quick-status strip (Mode, Shuffle / Aleatorio, Cross-Fade, Cut Pads, Output)
            if !ultra_compact {
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = 5.0;
                    let pl = &mut app.project.playlists[pl_idx];

                    egui::ComboBox::from_id_salt(format!("pl_mode_{}", pl_idx))
                        .selected_text(playlist_mode_label(lang, pl.mode))
                        .width(if compact { 88.0 } else { 108.0 })
                        .show_ui(ui, |ui| {
                            for m in PlaylistMode::ALL {
                                if ui
                                    .selectable_value(
                                        &mut pl.mode,
                                        m,
                                        playlist_mode_label(lang, m),
                                    )
                                    .changed()
                                {
                                    app.project_dirty = true;
                                }
                            }
                        });

                    // Shuffle ("Aleatorio") toggle button!
                    let shuf_on = pl.shuffle;
                    if icons::icon_label_btn(
                        ui,
                        Icon::Shuffle,
                        if compact {
                            ""
                        } else {
                            tr(lang, "Aleatorio", "Shuffle")
                        },
                        if shuf_on {
                            theme::ACCENT_VIOLET
                        } else {
                            theme::BG_DARK
                        },
                        if shuf_on {
                            Color32::WHITE
                        } else {
                            theme::TEXT_MUTED
                        },
                    )
                    .on_hover_text(tr(
                        lang,
                        "Reproducción en orden aleatorio sin repetir pistas",
                        "Play tracks in non-repeating random shuffle order",
                    ))
                    .clicked()
                    {
                        pl.shuffle = !pl.shuffle;
                        app.playlist_shuffle_history[pl_idx].clear();
                        app.playlist_shuffle_next[pl_idx] = None;
                        app.project_dirty = true;
                    }

                    let xf_on = pl.crossfade_enabled;
                    let xf_lbl = if xf_on {
                        format!("XF {:.1}s", pl.crossfade_ms / 1000.0)
                    } else {
                        "XF OFF".to_string()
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
                    .on_hover_text(tr(
                        lang,
                        "Cross-Fade maestro de esta playlist (ajusta duración en Propiedades Maestras)",
                        "Master playlist Cross-Fade (adjust duration in Master Properties)",
                    ))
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
                                    RichText::new(if cut_on {
                                        tr(lang, "CORTA PADS", "CUT PADS")
                                    } else {
                                        tr(lang, "Corta Pads", "Cut Pads")
                                    })
                                    .size(11.0)
                                    .color(if cut_on {
                                        Color32::BLACK
                                    } else {
                                        theme::TEXT_MUTED
                                    }),
                                )
                                .fill(if cut_on {
                                    theme::ACCENT_AMBER
                                } else {
                                    theme::BG_DARK
                                }),
                            )
                            .on_hover_text(tr(
                                lang,
                                "Al reproducir esta playlist, detiene los pads activos usando su Release (respeta SOLO SAFE)",
                                "Stops active pads with Release when this playlist starts (respects SOLO SAFE)",
                            ))
                            .clicked()
                        {
                            pl.stop_pads_on_play = !pl.stop_pads_on_play;
                            app.project_dirty = true;
                        }

                        let out_lbl = pl
                            .output_device
                            .as_deref()
                            .map(|d| d.chars().take(12).collect::<String>())
                            .unwrap_or_else(|| pl.routing.short_label().to_string());
                        theme::badge(ui, &out_lbl, theme::BG_DARK, theme::TEXT_SECONDARY);
                    }
                });
            }

            ui.add_space(4.0);
            ui.separator();

            // Multi-selection action bar (Shift+Click range / Ctrl+Click toggle!)
            let sel_count = app.playlist_selected[pl_idx].len();
            if sel_count > 0 && !app.live_lock {
                ui.add_space(4.0);
                egui::Frame::NONE
                    .fill(Color32::from_rgba_unmultiplied(6, 182, 212, 28))
                    .corner_radius(CornerRadius::same(6))
                    .stroke(Stroke::new(1.0_f32, theme::ACCENT_CYAN))
                    .inner_margin(egui::Margin::symmetric(8, 4))
                    .show(ui, |ui| {
                        ui.horizontal(|ui| {
                            ui.spacing_mut().item_spacing.x = 5.0;
                            ui.label(
                                icons::bold_text(
                                    format!(
                                        "{} {}",
                                        sel_count,
                                        tr(lang, "seleccionadas", "selected")
                                    ),
                                    11.5,
                                )
                                .color(theme::ACCENT_CYAN),
                            );
                            if icons::icon_btn(
                                ui,
                                Icon::ChevronUp,
                                Vec2::splat(22.0),
                                theme::BG_CARD,
                                Color32::WHITE,
                                tr(lang, "Subir selección", "Move selection up"),
                            )
                            .clicked()
                            {
                                action_move_selected = Some(true);
                            }
                            if icons::icon_btn(
                                ui,
                                Icon::ChevronDown,
                                Vec2::splat(22.0),
                                theme::BG_CARD,
                                Color32::WHITE,
                                tr(lang, "Bajar selección", "Move selection down"),
                            )
                            .clicked()
                            {
                                action_move_selected = Some(false);
                            }
                            if icons::icon_label_btn(
                                ui,
                                Icon::Trash,
                                &format!(
                                    "{} ({})",
                                    tr(lang, "Eliminar", "Delete"),
                                    sel_count
                                ),
                                theme::ACCENT_RED,
                                Color32::WHITE,
                            )
                            .clicked()
                            {
                                action_remove_selected = true;
                            }
                            ui.with_layout(
                                egui::Layout::right_to_left(egui::Align::Center),
                                |ui| {
                                    if icons::icon_btn(
                                        ui,
                                        Icon::Close,
                                        Vec2::splat(20.0),
                                        theme::BG_DARK,
                                        theme::TEXT_SECONDARY,
                                        tr(lang, "Quitar selección", "Clear selection"),
                                    )
                                    .clicked()
                                    {
                                        action_clear_selection = true;
                                    }
                                },
                            );
                        });
                    });
                // Keyboard Delete shortcut deletes all selected playlist tracks!
                if ui.input(|i| i.key_pressed(egui::Key::Delete)) {
                    action_remove_selected = true;
                }
            }

            ui.add_space(4.0);

            // Playlist track rows with 300ms smooth swap animation + Shift multi-select + disabled 'X' at top/bottom bounds!
            let item_count = app.project.playlists[pl_idx].items.len();
            if item_count == 0 {
                ui.centered_and_justified(|ui| {
                    ui.label(
                        RichText::new(tr(
                            lang,
                            "Sin pistas — pulsa '+ Audios', 'Carpeta' o arrastra archivos aquí",
                            "No tracks — click '+ Audio', 'Folder', or drag files here",
                        ))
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
                            let is_selected = app.playlist_selected[pl_idx].contains(&i);

                            let resolved = item
                                .audio_path
                                .as_ref()
                                .map(|p| Project::resolve_path(app.project_path.as_deref(), p));
                            let dur_ms = resolved
                                .as_ref()
                                .and_then(|p| app.clips.get_duration_ms(p))
                                .map(|d| item.real_duration_ms(d));
                            let is_loading_this = app.pending_playlist_play[pl_idx]
                                .as_ref()
                                .map(|(pi, _, _)| *pi == i)
                                .unwrap_or(false);

                            let row_h = if item.big_display { 44.0 } else { 36.0 };
                            let row_step = row_h + 7.0;

                            // Smooth 300ms vertical glide offset when two tracks swap!
                            let anim_y_offset = if let Some((a, b, eased)) = swap_anim_state {
                                let rem = 1.0 - eased;
                                if i == a {
                                    // Track at `a` just moved from `b` -> slide from `(b - a) * row_step` to 0
                                    (b as f32 - a as f32) * row_step * rem
                                } else if i == b {
                                    // Track at `b` just moved from `a` -> slide from `(a - b) * row_step` to 0
                                    (a as f32 - b as f32) * row_step * rem
                                } else {
                                    0.0
                                }
                            } else {
                                0.0
                            };

                            let action_btns_w = if app.live_lock {
                                0.0
                            } else if compact {
                                58.0 // Edit + Props
                            } else {
                                134.0 // Up/X, Down/X, Edit, Props, Delete
                            };

                            ui.horizontal(|ui| {
                                ui.spacing_mut().item_spacing.x = 4.0;

                                // Main clickable track box
                                let card_w = (list_w - action_btns_w - 6.0).max(110.0);
                                let (raw_rect, card_resp) = ui.allocate_exact_size(
                                    Vec2::new(card_w, row_h),
                                    Sense::click(),
                                );
                                // Visual rect smoothly offset during 300ms swap animation!
                                let card_rect = raw_rect.translate(Vec2::new(0.0, anim_y_offset));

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
                                        theme::lerp_color(
                                            theme::BG_ELEVATED,
                                            accent,
                                            0.36 + 0.14 * pulse,
                                        ),
                                        theme::lerp_color(theme::BG_DARK, accent, 0.18),
                                    )
                                } else if is_selected {
                                    (
                                        theme::lerp_color(theme::BG_ELEVATED, theme::ACCENT_CYAN, 0.28),
                                        theme::lerp_color(theme::BG_DARK, theme::ACCENT_CYAN, 0.14),
                                    )
                                } else {
                                    (
                                        theme::lerp_color(
                                            base_top,
                                            Color32::from_rgb(44, 54, 76),
                                            card_hov,
                                        ),
                                        theme::lerp_color(
                                            base_bot,
                                            Color32::from_rgb(30, 36, 52),
                                            card_hov,
                                        ),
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
                                        let frac = ((t.position_ms - t.start_ms) / span)
                                            .clamp(0.0, 1.0)
                                            as f32;
                                        let pr = Rect::from_min_max(
                                            Pos2::new(
                                                card_rect.left() + 6.0,
                                                card_rect.bottom() - 4.0,
                                            ),
                                            Pos2::new(
                                                card_rect.left()
                                                    + 6.0
                                                    + (card_rect.width() - 12.0) * frac,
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
                                        if is_current_playing
                                            || is_selected
                                            || anim_y_offset.abs() > 0.5
                                        {
                                            1.5_f32
                                        } else {
                                            1.0_f32
                                        },
                                        if anim_y_offset.abs() > 0.5 || is_selected {
                                            theme::ACCENT_CYAN
                                        } else if is_current_playing {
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

                                // Play / Stop indicator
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

                                // Right-aligned duration / remaining time / Spotify-style loading indicator
                                let time_str = if is_loading_this {
                                    tr(lang, "Cargando...", "Loading...").to_string()
                                } else if is_current_playing {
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
                                let time_w = if is_loading_this { 66.0 } else { 50.0 };
                                p.text(
                                    Pos2::new(card_rect.right() - 8.0, card_rect.center().y),
                                    egui::Align2::RIGHT_CENTER,
                                    time_str,
                                    egui::FontId::monospace(11.5),
                                    if is_loading_this {
                                        theme::ACCENT_CYAN
                                    } else if is_current_playing {
                                        theme::ACCENT_EMERALD
                                    } else {
                                        theme::TEXT_SECONDARY
                                    },
                                );

                                // Block stop/loop markers
                                let mut flags = Vec::new();
                                if !compact {
                                    if item.playlist_stop_at_end {
                                        flags.push("STOP");
                                    }
                                    if item.playlist_loop_at_end {
                                        flags.push("LOOP");
                                    }
                                }
                                let flag_text = flags.join(" ");
                                let flag_w = if flag_text.is_empty() { 0.0 } else { 40.0 };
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

                                // Track title
                                let title_left = play_r.right() + 7.0;
                                let title_right = (card_rect.right() - time_w - flag_w - 10.0)
                                    .max(title_left + 20.0);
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
                                    egui::FontId::new(
                                        font_sz,
                                        egui::FontFamily::Name("bold".into()),
                                    ),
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
                                if card_resp.clicked() {
                                    let mods = ui.input(|inp| inp.modifiers);
                                    if !app.live_lock && mods.shift {
                                        action_select_shift = Some(i);
                                    } else if !app.live_lock && (mods.ctrl || mods.command) {
                                        action_select_ctrl = Some(i);
                                    } else {
                                        action_clear_selection = true;
                                        app.playlist_select_anchor[pl_idx] = Some(i);
                                        if is_current_playing {
                                            action_stop = true;
                                        } else {
                                            action_play_item = Some(i);
                                        }
                                    }
                                }

                                // Right-click menu
                                if !app.live_lock {
                                    card_resp.context_menu(|ui| {
                                        if is_selected && sel_count > 1 {
                                            if ui
                                                .button(tr(
                                                    lang,
                                                    "Subir pistas seleccionadas",
                                                    "Move selected tracks up",
                                                ))
                                                .clicked()
                                            {
                                                action_move_selected = Some(true);
                                                ui.close_menu();
                                            }
                                            if ui
                                                .button(tr(
                                                    lang,
                                                    "Bajar pistas seleccionadas",
                                                    "Move selected tracks down",
                                                ))
                                                .clicked()
                                            {
                                                action_move_selected = Some(false);
                                                ui.close_menu();
                                            }
                                            if ui
                                                .button(
                                                    RichText::new(format!(
                                                        "{} {} {}",
                                                        tr(lang, "Eliminar", "Delete"),
                                                        sel_count,
                                                        tr(
                                                            lang,
                                                            "pistas seleccionadas",
                                                            "selected tracks"
                                                        )
                                                    ))
                                                    .color(theme::ACCENT_RED),
                                                )
                                                .clicked()
                                            {
                                                action_remove_selected = true;
                                                ui.close_menu();
                                            }
                                            ui.separator();
                                        }
                                        if ui
                                            .button(tr(lang, "Reproducir ahora", "Play now"))
                                            .clicked()
                                        {
                                            action_play_item = Some(i);
                                            ui.close_menu();
                                        }
                                        if ui
                                            .button(tr(
                                                lang,
                                                "Editar (Onda y Propiedades)...",
                                                "Edit (Waveform & Properties)...",
                                            ))
                                            .clicked()
                                        {
                                            action_edit_item = Some(i);
                                            ui.close_menu();
                                        }
                                        ui.separator();
                                        if i > 0
                                            && ui
                                                .button(tr(lang, "Subir posición", "Move up"))
                                                .clicked()
                                        {
                                            action_swap = Some((i, i - 1));
                                            ui.close_menu();
                                        }
                                        if i + 1 < item_count
                                            && ui
                                                .button(tr(lang, "Bajar posición", "Move down"))
                                                .clicked()
                                        {
                                            action_swap = Some((i, i + 1));
                                            ui.close_menu();
                                        }
                                        if ui
                                            .button(
                                                RichText::new(tr(
                                                    lang,
                                                    "Quitar de playlist",
                                                    "Remove from playlist",
                                                ))
                                                .color(theme::ACCENT_RED),
                                            )
                                            .clicked()
                                        {
                                            action_remove_item = Some(i);
                                            ui.close_menu();
                                        }
                                    });
                                }

                                // Action icon buttons (with 'X' disabled indicators at top/bottom bounds!)
                                if !app.live_lock {
                                    if !compact {
                                        if i > 0 {
                                            if icons::icon_btn(
                                                ui,
                                                Icon::ChevronUp,
                                                Vec2::splat(22.0),
                                                theme::BG_DARK,
                                                theme::TEXT_SECONDARY,
                                                tr(lang, "Subir track", "Move track up"),
                                            )
                                            .clicked()
                                            {
                                                action_swap = Some((i, i - 1));
                                            }
                                        } else {
                                            disabled_bound_btn(
                                                ui,
                                                Vec2::splat(22.0),
                                                tr(
                                                    lang,
                                                    "Este track ya está al inicio de la lista",
                                                    "Already at top of playlist",
                                                ),
                                            );
                                        }

                                        if i + 1 < item_count {
                                            if icons::icon_btn(
                                                ui,
                                                Icon::ChevronDown,
                                                Vec2::splat(22.0),
                                                theme::BG_DARK,
                                                theme::TEXT_SECONDARY,
                                                tr(lang, "Bajar track", "Move track down"),
                                            )
                                            .clicked()
                                            {
                                                action_swap = Some((i, i + 1));
                                            }
                                        } else {
                                            disabled_bound_btn(
                                                ui,
                                                Vec2::splat(22.0),
                                                tr(
                                                    lang,
                                                    "Este track ya está al final de la lista",
                                                    "Already at bottom of playlist",
                                                ),
                                            );
                                        }
                                    }

                                    if icons::icon_btn(
                                        ui,
                                        Icon::Edit,
                                        Vec2::splat(24.0),
                                        theme::BG_CARD,
                                        theme::TEXT_PRIMARY,
                                        tr(
                                            lang,
                                            "Editar onda, ganancia, tono y fundidos",
                                            "Edit waveform, gain, pitch & fades",
                                        ),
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
                                        tr(
                                            lang,
                                            "Propiedades del Track (Apariencia y Marcadores)",
                                            "Track Properties (Display & Markers)",
                                        ),
                                    )
                                    .clicked()
                                    {
                                        action_props_item = Some(i);
                                    }
                                    if !compact {
                                        if icons::icon_btn(
                                            ui,
                                            Icon::Trash,
                                            Vec2::splat(22.0),
                                            theme::BG_DARK,
                                            theme::ACCENT_RED,
                                            tr(lang, "Quitar de playlist", "Remove from playlist"),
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
        app.push_undo(format!(
            "{} {}",
            tr(lang, "Propiedades Playlist", "Playlist Properties"),
            pl_idx + 1
        ));
        app.audio.refresh_devices();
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
            if !files.is_empty() {
                app.push_undo(format!(
                    "{} {}",
                    tr(lang, "Agregar audios a Playlist", "Add audio to Playlist"),
                    pl_idx + 1
                ));
                let prefix = if pl_idx == 0 { "pl0" } else { "pl1" };
                for f in files {
                    // Header-only 0-RAM duration probe (audio loads on-demand when played!)
                    app.clips.request_duration(&f);
                    app.project.playlists[pl_idx].push_file(prefix, f);
                }
                app.project_dirty = true;
            }
        }
    }
    if action_add_folder {
        if let Some(folder) = rfd::FileDialog::new()
            .set_title(tr(
                lang,
                "Seleccionar carpeta de audios para agregar a la playlist",
                "Select audio folder to add to playlist",
            ))
            .pick_folder()
        {
            app.start_folder_import(pl_idx, folder);
        }
    }
    if action_clear_playlist {
        app.clear_playlist(pl_idx);
    }
    if action_clear_selection {
        app.playlist_selected[pl_idx].clear();
    }
    if let Some(target_i) = action_select_shift {
        let anchor = app.playlist_select_anchor[pl_idx].unwrap_or(target_i);
        let (lo, hi) = if anchor <= target_i {
            (anchor, target_i)
        } else {
            (target_i, anchor)
        };
        app.playlist_selected[pl_idx].clear();
        for idx in lo..=hi {
            app.playlist_selected[pl_idx].insert(idx);
        }
        app.playlist_select_anchor[pl_idx] = Some(anchor);
    }
    if let Some(target_i) = action_select_ctrl {
        if !app.playlist_selected[pl_idx].remove(&target_i) {
            app.playlist_selected[pl_idx].insert(target_i);
        }
        app.playlist_select_anchor[pl_idx] = Some(target_i);
    }
    if let Some(move_up) = action_move_selected {
        app.move_selected_playlist_items(pl_idx, move_up);
    }
    if action_remove_selected {
        app.remove_selected_playlist_items(pl_idx);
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
            app.push_undo(tr(lang, "Quitar pista de playlist", "Remove track from playlist"));
            if app.playlist_playing[pl_idx] == Some(idx) {
                app.stop_playlist(pl_idx);
            }
            app.project.playlists[pl_idx].items.remove(idx);
            app.playlist_shuffle_history[pl_idx].clear();
            app.playlist_shuffle_next[pl_idx] = None;
            app.project_dirty = true;
        }
    }
    if let Some((a, b)) = action_swap {
        app.push_undo(tr(lang, "Mover pista en playlist", "Reorder playlist track"));
        app.project.playlists[pl_idx].items.swap(a, b);
        if app.playlist_playing[pl_idx] == Some(a) {
            app.playlist_playing[pl_idx] = Some(b);
        } else if app.playlist_playing[pl_idx] == Some(b) {
            app.playlist_playing[pl_idx] = Some(a);
        }
        if app.playlist_cursors[pl_idx] == a {
            app.playlist_cursors[pl_idx] = b;
        } else if app.playlist_cursors[pl_idx] == b {
            app.playlist_cursors[pl_idx] = a;
        }
        app.playlist_swap_anim[pl_idx] = Some((a, b, Instant::now()));
        app.project_dirty = true;
    }
}

/// Subtle disabled button with an 'X' showing a track cannot move further up or down.
fn disabled_bound_btn(ui: &mut egui::Ui, size: Vec2, tooltip: &str) {
    let (rect, resp) = ui.allocate_exact_size(size, Sense::hover());
    let p = ui.painter();
    p.rect_filled(rect, CornerRadius::same(5), Color32::from_rgb(16, 19, 27));
    p.rect_stroke(
        rect,
        CornerRadius::same(5),
        Stroke::new(1.0_f32, Color32::from_rgb(34, 40, 54)),
        StrokeKind::Inside,
    );
    let icon_r = Rect::from_center_size(rect.center(), Vec2::splat(size.y * 0.45));
    icons::paint_icon(p, icon_r, Icon::Close, Color32::from_rgb(70, 82, 102));
    resp.on_hover_text(tooltip);
}

/// Native OS popup window for MASTER Playlist Properties (Output Device, Attack/Release, Cross-Fade, Shuffle, MIDI)
pub fn show_playlist_props_modal(app: &mut SoundPadApp, ctx: &egui::Context) {
    let Some(pl_idx) = app.playlist_props_modal else {
        return;
    };

    let lang = app.lang();
    let outputs = app.audio.available_outputs.clone();
    let mut keep_open = true;
    let mut refresh_audio = false;
    let vp_id = egui::ViewportId::from_hash_of("playlist_props_viewport");
    let min_size = [460.0, 460.0];
    let size = theme::compute_fit_popup_size(ctx, [550.0, 615.0], min_size);
    let mut builder = egui::ViewportBuilder::default()
        .with_title(format!(
            "SoundPad RS — {}: Playlist #{}",
            tr(lang, "Propiedades Maestras", "Master Properties"),
            pl_idx + 1
        ))
        .with_icon(theme::app_icon())
        .with_inner_size(size)
        .with_min_inner_size(min_size);
    if let Some(init_pos) = app.take_initial_popup_pos(ctx, "playlist_props", size) {
        builder = builder.with_position(init_pos);
    }

    let mut new_pos: Option<[f32; 2]> = None;
    ctx.show_viewport_immediate(vp_id, builder, |vp_ctx, _class| {
        if let Some(r) = vp_ctx.input(|i| i.viewport().outer_rect) {
            new_pos = Some([r.left(), r.top()]);
        }
        if vp_ctx.input(|i| i.viewport().close_requested())
            || vp_ctx.input(|i| i.key_pressed(egui::Key::Escape))
            || vp_ctx.input(|i| i.key_pressed(egui::Key::Enter))
        {
            keep_open = false;
        }

        // Fixed centered bottom footer
        egui::TopBottomPanel::bottom("pl_props_footer")
            .exact_height(48.0)
            .frame(
                egui::Frame::NONE
                    .fill(theme::BG_DARK)
                    .inner_margin(egui::Margin::symmetric(14, 8))
                    .stroke(Stroke::new(1.0_f32, theme::BORDER_SUBTLE)),
            )
            .show(vp_ctx, |ui| {
                ui.vertical_centered(|ui| {
                    if ui
                        .add(
                            egui::Button::new(
                                icons::bold_text(
                                    tr(
                                        lang,
                                        "Listo — Guardar Propiedades Maestras",
                                        "Done — Save Master Properties",
                                    ),
                                    13.0,
                                )
                                .color(Color32::WHITE),
                            )
                            .fill(theme::ACCENT_EMERALD)
                            .min_size(Vec2::new(240.0, 32.0)),
                        )
                        .clicked()
                    {
                        keep_open = false;
                    }
                });
            });

        egui::CentralPanel::default()
            .frame(
                egui::Frame::NONE
                    .fill(theme::BG_PANEL)
                    .inner_margin(egui::Margin::same(14)),
            )
            .show(vp_ctx, |ui| {
                egui::ScrollArea::vertical().show(ui, |ui| {
                    let is_learning = app.playlist_midi_learning == Some(pl_idx);
                    let pl = &mut app.project.playlists[pl_idx];

                    // 1. Identity & Mode
                    pl_section(
                        ui,
                        tr(
                            lang,
                            "General y Control Maestro de Playlist",
                            "General & Master Playlist Control",
                        ),
                        |ui| {
                            ui.horizontal(|ui| {
                                ui.label(tr(lang, "Nombre:", "Name:"));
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
                            ui.add_space(4.0);
                            ui.horizontal(|ui| {
                                ui.label(tr(lang, "Modo:", "Mode:"));
                                egui::ComboBox::from_id_salt("pl_modal_mode")
                                    .selected_text(playlist_mode_label(lang, pl.mode))
                                    .show_ui(ui, |ui| {
                                        for m in PlaylistMode::ALL {
                                            if ui
                                                .selectable_value(
                                                    &mut pl.mode,
                                                    m,
                                                    playlist_mode_label(lang, m),
                                                )
                                                .changed()
                                            {
                                                app.project_dirty = true;
                                            }
                                        }
                                    });
                                ui.separator();
                                ui.label(tr(lang, "Volumen:", "Volume:"));
                                if ui
                                    .add(
                                        egui::DragValue::new(&mut pl.volume_db)
                                            .range(-36.0..=12.0)
                                            .speed(0.2)
                                            .fixed_decimals(1)
                                            .suffix(" dB"),
                                    )
                                    .changed()
                                {
                                    app.project_dirty = true;
                                }
                            });
                            ui.add_space(4.0);
                            if ui
                                .checkbox(
                                    &mut pl.shuffle,
                                    tr(
                                        lang,
                                        "Modo Aleatorio (reproducir pistas en orden al azar sin repetir)",
                                        "Shuffle mode (play tracks in random non-repeating order)",
                                    ),
                                )
                                .changed()
                            {
                                app.playlist_shuffle_history[pl_idx].clear();
                                app.playlist_shuffle_next[pl_idx] = None;
                                app.project_dirty = true;
                            }
                            if ui
                                .checkbox(
                                    &mut pl.stop_pads_on_play,
                                    tr(
                                        lang,
                                        "Detener pads activos al reproducir esta playlist (activa Release, respeta SOLO SAFE)",
                                        "Stop active pads when starting this playlist (uses Release, respects SOLO SAFE)",
                                    ),
                                )
                                .changed()
                            {
                                app.project_dirty = true;
                            }
                        },
                    );

                    ui.add_space(7.0);

                    // 2. Master Output Device
                    pl_section(
                        ui,
                        tr(
                            lang,
                            "Salida Maestra de Audio de la Playlist",
                            "Master Playlist Audio Output",
                        ),
                        |ui| {
                            ui.horizontal(|ui| {
                                ui.label(tr(lang, "Salida directa:", "Direct output:"));
                                let use_bus_lbl = tr(
                                    lang,
                                    "Usar Bus (Principal / Monitor / Aux)",
                                    "Use Bus (Main / Monitor / Aux)",
                                );
                                let sel_dev = pl.output_device.as_deref().unwrap_or(use_bus_lbl);
                                egui::ComboBox::from_id_salt("pl_master_dev")
                                    .selected_text(sel_dev)
                                    .width(290.0)
                                    .show_ui(ui, |ui| {
                                        if ui
                                            .selectable_label(
                                                pl.output_device.is_none(),
                                                use_bus_lbl,
                                            )
                                            .clicked()
                                        {
                                            pl.output_device = None;
                                            app.project_dirty = true;
                                        }
                                        for dev in &outputs {
                                            if ui
                                                .selectable_label(
                                                    pl.output_device.as_deref()
                                                        == Some(dev.as_str()),
                                                    dev,
                                                )
                                                .clicked()
                                            {
                                                pl.output_device = Some(dev.clone());
                                                app.project_dirty = true;
                                            }
                                        }
                                    });
                                if icons::icon_btn(
                                    ui,
                                    Icon::Refresh,
                                    Vec2::splat(22.0),
                                    theme::BG_CARD,
                                    theme::TEXT_PRIMARY,
                                    tr(
                                        lang,
                                        "Refrescar salidas de audio de Windows",
                                        "Refresh Windows audio outputs",
                                    ),
                                )
                                .clicked()
                                {
                                    refresh_audio = true;
                                }
                            });

                            ui.add_space(4.0);
                            ui.horizontal(|ui| {
                                ui.add_enabled_ui(pl.output_device.is_none(), |ui| {
                                    ui.label("Bus:");
                                    egui::ComboBox::from_id_salt("pl_modal_route")
                                        .selected_text(output_routing_label(lang, pl.routing))
                                        .width(135.0)
                                        .show_ui(ui, |ui| {
                                            for r in OutputRouting::ALL {
                                                if ui
                                                    .selectable_value(
                                                        &mut pl.routing,
                                                        r,
                                                        output_routing_label(lang, r),
                                                    )
                                                    .changed()
                                                {
                                                    app.project_dirty = true;
                                                }
                                            }
                                        });
                                });
                                ui.label(tr(lang, "Canales:", "Channels:"));
                                let pair_lbl = |p: u8| match p {
                                    0 => "Ch 1-2",
                                    1 => "Ch 3-4",
                                    2 => "Ch 5-6",
                                    _ => "Ch 7-8",
                                };
                                egui::ComboBox::from_id_salt("pl_master_ch")
                                    .selected_text(pair_lbl(pl.output_channel_pair))
                                    .width(85.0)
                                    .show_ui(ui, |ui| {
                                        for p in 0u8..4 {
                                            if ui
                                                .selectable_value(
                                                    &mut pl.output_channel_pair,
                                                    p,
                                                    pair_lbl(p),
                                                )
                                                .changed()
                                            {
                                                app.project_dirty = true;
                                            }
                                        }
                                    });
                            });
                        },
                    );

                    ui.add_space(7.0);

                    // 3. Master Attack / Release + Cross-Fade
                    pl_section(
                        ui,
                        tr(
                            lang,
                            "Ataque / Release y Cross-Fade Maestro",
                            "Master Attack / Release & Cross-Fade",
                        ),
                        |ui| {
                            ui.horizontal(|ui| {
                                ui.label(tr(lang, "Ataque:", "Attack:"));
                                if ui
                                    .add(
                                        egui::DragValue::new(&mut pl.attack_ms)
                                            .range(0.5..=5_000.0)
                                            .speed(1.0)
                                            .fixed_decimals(1)
                                            .suffix(" ms"),
                                    )
                                    .changed()
                                {
                                    app.project_dirty = true;
                                }
                                ui.separator();
                                ui.label("Release:");
                                if ui
                                    .add(
                                        egui::DragValue::new(&mut pl.release_ms)
                                            .range(1.0..=15_000.0)
                                            .speed(5.0)
                                            .fixed_decimals(1)
                                            .suffix(" ms"),
                                    )
                                    .changed()
                                {
                                    app.project_dirty = true;
                                }
                            });

                            ui.add_space(6.0);
                            if ui
                                .checkbox(
                                    &mut pl.crossfade_enabled,
                                    tr(
                                        lang,
                                        "Activar Cross-Fade maestro (entremezclar pistas automáticamente)",
                                        "Enable master Cross-Fade (blend tracks automatically)",
                                    ),
                                )
                                .changed()
                            {
                                app.project_dirty = true;
                            }
                            ui.add_enabled_ui(pl.crossfade_enabled, |ui| {
                                ui.horizontal(|ui| {
                                    ui.label(tr(lang, "Tiempo de mezcla:", "Blend duration:"));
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
                                        "{} {:.1} s {}",
                                        tr(
                                            lang,
                                            "La siguiente pista comenzará",
                                            "The next track will start"
                                        ),
                                        pl.crossfade_ms / 1000.0,
                                        tr(
                                            lang,
                                            "antes del final, fundiéndose suavemente.",
                                            "before the end, cross-fading smoothly."
                                        )
                                    ))
                                    .size(11.0)
                                    .color(theme::TEXT_MUTED),
                                );
                            });
                        },
                    );

                    ui.add_space(7.0);

                    // 4. Master MIDI Control
                    pl_section(
                        ui,
                        tr(
                            lang,
                            "Control MIDI Maestro (Reproducir / Pausar Playlist)",
                            "Master MIDI Control (Play / Pause Playlist)",
                        ),
                        |ui| {
                            ui.horizontal(|ui| {
                                if ui
                                    .checkbox(
                                        &mut pl.midi_enabled,
                                        tr(lang, "Activar control MIDI", "Enable MIDI Control"),
                                    )
                                    .changed()
                                {
                                    app.project_dirty = true;
                                }
                                ui.with_layout(
                                    egui::Layout::right_to_left(egui::Align::Center),
                                    |ui| {
                                        egui::ComboBox::from_id_salt("pl_midi_ch")
                                            .selected_text(midi_channel_label(
                                                lang,
                                                pl.midi_channel_mode,
                                            ))
                                            .width(115.0)
                                            .show_ui(ui, |ui| {
                                                if ui
                                                    .selectable_value(
                                                        &mut pl.midi_channel_mode,
                                                        MidiChannelMode::Omni,
                                                        midi_channel_label(
                                                            lang,
                                                            MidiChannelMode::Omni,
                                                        ),
                                                    )
                                                    .changed()
                                                {
                                                    app.project_dirty = true;
                                                }
                                                for ch in 0u8..16 {
                                                    let m = MidiChannelMode::Channel(ch);
                                                    if ui
                                                        .selectable_value(
                                                            &mut pl.midi_channel_mode,
                                                            m,
                                                            midi_channel_label(lang, m),
                                                        )
                                                        .changed()
                                                    {
                                                        app.project_dirty = true;
                                                    }
                                                }
                                            });
                                        ui.label(tr(lang, "Canal:", "Channel:"));
                                    },
                                );
                            });

                            ui.add_space(4.0);
                            ui.horizontal(|ui| {
                                let code_txt = pl.midi.map(|m| m.display()).unwrap_or_else(|| {
                                    tr(
                                        lang,
                                        "Sin asignar (pulsa Aprender)",
                                        "Unassigned (click Learn)",
                                    )
                                    .to_string()
                                });
                                theme::badge(ui, &code_txt, theme::BG_PANEL, theme::ACCENT_CYAN);

                                let learn_btn = egui::Button::new(
                                    RichText::new(if is_learning {
                                        tr(lang, "Esperando MIDI...", "Waiting MIDI...")
                                    } else {
                                        tr(lang, "Aprender", "Learn")
                                    })
                                    .strong(),
                                )
                                .fill(if is_learning {
                                    theme::ACCENT_RED
                                } else {
                                    theme::ACCENT_AMBER
                                });
                                if ui.add(learn_btn).clicked() {
                                    app.playlist_midi_learning =
                                        if is_learning { None } else { Some(pl_idx) };
                                }
                                if pl.midi.is_some() && ui.small_button("x").clicked() {
                                    pl.midi = None;
                                    app.project_dirty = true;
                                }
                            });
                        },
                    );
                });
            });
    });

    if refresh_audio {
        app.audio.refresh_devices();
    }
    if let Some(p) = new_pos {
        app.remember_popup_pos("playlist_props", p);
    }
    if !keep_open {
        app.playlist_props_modal = None;
        app.playlist_midi_learning = None;
        app.mark_popup_closed("playlist_props");
        app.config.save();
    }
}

fn pl_section(ui: &mut egui::Ui, title: &str, body: impl FnOnce(&mut egui::Ui)) {
    egui::Frame::NONE
        .fill(theme::BG_DARK)
        .corner_radius(CornerRadius::same(8))
        .stroke(Stroke::new(1.0_f32, theme::BORDER_SUBTLE))
        .inner_margin(egui::Margin::same(10))
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.label(icons::bold_text(title, 12.5).color(theme::ACCENT_CYAN));
            ui.add_space(4.0);
            body(ui);
        });
}

/// Persistent Bottom Dock:
/// - In SoundPad view: shows Playlist 1 & Playlist 2 mini-decks + Stop All + MAIN/CUE dB VU meters.
/// - In Playlists view: replaces the duplicated Playlist mini-decks with an Active Playing Pads Monitor!
pub fn show_bottom_dock(app: &mut SoundPadApp, ctx: &egui::Context) {
    let lang = app.lang();
    let time_secs = ctx.input(|i| i.time);
    let pulse = ((time_secs * 3.4).sin() * 0.5 + 0.5) as f32;

    egui::TopBottomPanel::bottom("bottom_dock")
        .exact_height(114.0)
        .frame(
            egui::Frame::NONE
                .fill(theme::BG_PANEL)
                .inner_margin(egui::Margin::symmetric(12, 7))
                .stroke(Stroke::new(1.0_f32, theme::BORDER_SUBTLE)),
        )
        .show(ctx, |ui| {
            let total_w = ui.available_width();
            let stop_w = 142.0_f32;
            let mixer_outer_w = 248.0_f32;
            let gap = 8.0_f32;
            let deck_outer_w = ((total_w - stop_w - mixer_outer_w - gap * 3.0) * 0.5)
                .floor()
                .max(145.0);

            ui.horizontal_centered(|ui| {
                ui.spacing_mut().item_spacing.x = gap;

                if app.main_view == MainView::SoundPad {
                    draw_playlist_mini_deck(app, ui, 0, deck_outer_w, pulse);
                    draw_playlist_mini_deck(app, ui, 1, deck_outer_w, pulse);
                } else {
                    let full_deck_w = (deck_outer_w * 2.0 + gap).max(300.0);
                    draw_active_pads_monitor_deck(app, ui, full_deck_w, pulse);
                }

                ui.vertical(|ui| {
                    ui.spacing_mut().item_spacing.y = 5.0;
                    ui.set_width(stop_w);
                    if stop_action_btn(
                        ui,
                        tr(lang, "DETENER PADS", "STOP ALL PADS"),
                        Vec2::new(stop_w, 44.0),
                        Color32::from_rgb(220, 38, 38),
                        Color32::from_rgb(153, 27, 27),
                    )
                    .on_hover_text(tr(
                        lang,
                        "Detiene todos los pads activando el Release individual de cada audio",
                        "Stops all playing pads using each track's individual Release time",
                    ))
                    .clicked()
                    {
                        app.stop_all_pads();
                    }
                    if stop_action_btn(
                        ui,
                        tr(lang, "DETENER LISTAS", "STOP PLAYLISTS"),
                        Vec2::new(stop_w, 44.0),
                        Color32::from_rgb(217, 119, 6),
                        Color32::from_rgb(146, 64, 14),
                    )
                    .on_hover_text(tr(
                        lang,
                        "Detiene las playlists activando el Release maestro de cada lista",
                        "Stops active playlists using each playlist's master Release time",
                    ))
                    .clicked()
                    {
                        app.stop_all_playlists();
                    }
                });

                let mixer_inner_w = (mixer_outer_w - 16.0).max(160.0);
                let db_col_w = 46.0_f32;
                let vu_bar_w = (mixer_inner_w - db_col_w - 4.0).max(90.0);
                let mut reset_main = false;
                let mut reset_cue = false;

                egui::Frame::NONE
                    .fill(theme::BG_DARK)
                    .corner_radius(CornerRadius::same(8))
                    .stroke(Stroke::new(1.0_f32, theme::BORDER_SUBTLE))
                    .inner_margin(egui::Margin::symmetric(8, 5))
                    .show(ui, |ui| {
                        ui.set_width(mixer_inner_w);
                        ui.set_max_width(mixer_inner_w);
                        ui.set_height(88.0);
                        ui.spacing_mut().item_spacing.y = 2.0;
                        ui.spacing_mut().item_spacing.x = 4.0;
                        ui.spacing_mut().slider_width =
                            (mixer_inner_w - 30.0 - db_col_w - 8.0).max(60.0);

                        ui.vertical(|ui| {
                            // ===== MAIN VOLUME + dB =====
                            let main_vol = app.config.audio.master_volume;
                            let main_vol_db = theme::format_db_short(main_vol);
                            let main_vol_col = if main_vol > 1.005 {
                                theme::ACCENT_AMBER
                            } else if (main_vol - 1.0).abs() <= 0.005 {
                                theme::ACCENT_EMERALD
                            } else {
                                theme::TEXT_SECONDARY
                            };

                            ui.horizontal(|ui| {
                                let lbl_r = ui
                                    .add_sized(
                                        Vec2::new(30.0, 15.0),
                                        egui::Label::new(
                                            icons::bold_text("MAIN", 10.5)
                                                .color(theme::ACCENT_EMERALD),
                                        )
                                        .sense(Sense::click()),
                                    )
                                    .on_hover_text(tr(
                                        lang,
                                        "Doble clic para restablecer MAIN a 0.0 dB",
                                        "Double-click to reset MAIN to 0.0 dB",
                                    ));
                                if lbl_r.double_clicked() {
                                    reset_main = true;
                                }

                                let s_resp = ui
                                    .add(
                                        egui::Slider::new(
                                            &mut app.config.audio.master_volume,
                                            0.0..=1.5,
                                        )
                                        .show_value(false),
                                    )
                                    .on_hover_text(tr(
                                        lang,
                                        "Volumen MAIN — Doble clic para volver a 0.0 dB (normal)",
                                        "MAIN Volume — Double-click to reset to 0.0 dB (unity)",
                                    ));
                                if s_resp.changed() {
                                    app.audio
                                        .set_bus_volume(BusId::Main, app.config.audio.master_volume);
                                }
                                if s_resp.double_clicked() {
                                    reset_main = true;
                                }

                                let db_r = ui
                                    .add_sized(
                                        Vec2::new(db_col_w, 15.0),
                                        egui::Label::new(
                                            RichText::new(main_vol_db)
                                                .monospace()
                                                .size(10.0)
                                                .color(main_vol_col),
                                        )
                                        .sense(Sense::click()),
                                    )
                                    .on_hover_text(tr(
                                        lang,
                                        "Ganancia MAIN (doble clic = 0.0 dB)",
                                        "MAIN Gain (double-click = 0.0 dB)",
                                    ));
                                if db_r.double_clicked() {
                                    reset_main = true;
                                }
                            });

                            let (ml, mr) = app.audio.bus_meters(BusId::Main);
                            let m_peak = ml.max(mr);
                            let m_peak_col = if m_peak > 0.89 {
                                theme::ACCENT_RED
                            } else if m_peak > 0.50 {
                                theme::ACCENT_AMBER
                            } else if m_peak > 1e-4 {
                                theme::ACCENT_EMERALD
                            } else {
                                theme::TEXT_MUTED
                            };
                            ui.horizontal(|ui| {
                                let (r1, vu1_resp) = ui.allocate_exact_size(
                                    Vec2::new(vu_bar_w, 12.0),
                                    Sense::click(),
                                );
                                theme::draw_vu_horizontal(ui.painter(), r1, ml, mr);
                                if vu1_resp
                                    .on_hover_text(tr(
                                        lang,
                                        "Nivel MAIN (doble clic para volver a 0.0 dB)",
                                        "MAIN Level (double-click to reset to 0.0 dB)",
                                    ))
                                    .double_clicked()
                                {
                                    reset_main = true;
                                }
                                ui.add_sized(
                                    Vec2::new(db_col_w, 12.0),
                                    egui::Label::new(
                                        RichText::new(theme::format_db_short(m_peak))
                                            .monospace()
                                            .size(9.5)
                                            .color(m_peak_col),
                                    ),
                                );
                            });

                            // Shared broadcast dB scale ruler aligned with both VU meters
                            let (ruler_r, _) = ui.allocate_exact_size(
                                Vec2::new(vu_bar_w, 10.0),
                                Sense::hover(),
                            );
                            theme::draw_vu_db_ruler(ui.painter(), ruler_r);

                            ui.add_space(2.0);

                            // ===== CUE VOLUME + dB =====
                            let cue_vol = app.config.audio.monitor_volume;
                            let cue_vol_db = theme::format_db_short(cue_vol);
                            let cue_vol_col = if cue_vol > 1.005 {
                                theme::ACCENT_AMBER
                            } else if (cue_vol - 1.0).abs() <= 0.005 {
                                theme::ACCENT_CYAN
                            } else {
                                theme::TEXT_SECONDARY
                            };

                            ui.horizontal(|ui| {
                                let lbl_r = ui
                                    .add_sized(
                                        Vec2::new(30.0, 15.0),
                                        egui::Label::new(
                                            icons::bold_text("CUE", 10.5)
                                                .color(theme::ACCENT_CYAN),
                                        )
                                        .sense(Sense::click()),
                                    )
                                    .on_hover_text(tr(
                                        lang,
                                        "Doble clic para restablecer CUE a 0.0 dB",
                                        "Double-click to reset CUE to 0.0 dB",
                                    ));
                                if lbl_r.double_clicked() {
                                    reset_cue = true;
                                }

                                let s_resp = ui
                                    .add(
                                        egui::Slider::new(
                                            &mut app.config.audio.monitor_volume,
                                            0.0..=1.5,
                                        )
                                        .show_value(false),
                                    )
                                    .on_hover_text(tr(
                                        lang,
                                        "Volumen CUE — Doble clic para volver a 0.0 dB (normal)",
                                        "CUE Volume — Double-click to reset to 0.0 dB (unity)",
                                    ));
                                if s_resp.changed() {
                                    app.audio.set_bus_volume(
                                        BusId::Monitor,
                                        app.config.audio.monitor_volume,
                                    );
                                }
                                if s_resp.double_clicked() {
                                    reset_cue = true;
                                }

                                let db_r = ui
                                    .add_sized(
                                        Vec2::new(db_col_w, 15.0),
                                        egui::Label::new(
                                            RichText::new(cue_vol_db)
                                                .monospace()
                                                .size(10.0)
                                                .color(cue_vol_col),
                                        )
                                        .sense(Sense::click()),
                                    )
                                    .on_hover_text(tr(
                                        lang,
                                        "Ganancia CUE (doble clic = 0.0 dB)",
                                        "CUE Gain (double-click = 0.0 dB)",
                                    ));
                                if db_r.double_clicked() {
                                    reset_cue = true;
                                }
                            });

                            let (cl, cr) = app.audio.bus_meters(BusId::Monitor);
                            let c_peak = cl.max(cr);
                            let c_peak_col = if c_peak > 0.89 {
                                theme::ACCENT_RED
                            } else if c_peak > 0.50 {
                                theme::ACCENT_AMBER
                            } else if c_peak > 1e-4 {
                                theme::ACCENT_CYAN
                            } else {
                                theme::TEXT_MUTED
                            };
                            ui.horizontal(|ui| {
                                let (r2, vu2_resp) = ui.allocate_exact_size(
                                    Vec2::new(vu_bar_w, 12.0),
                                    Sense::click(),
                                );
                                theme::draw_vu_horizontal(ui.painter(), r2, cl, cr);
                                if vu2_resp
                                    .on_hover_text(tr(
                                        lang,
                                        "Nivel CUE (doble clic para volver a 0.0 dB)",
                                        "CUE Level (double-click to reset to 0.0 dB)",
                                    ))
                                    .double_clicked()
                                {
                                    reset_cue = true;
                                }
                                ui.add_sized(
                                    Vec2::new(db_col_w, 12.0),
                                    egui::Label::new(
                                        RichText::new(theme::format_db_short(c_peak))
                                            .monospace()
                                            .size(9.5)
                                            .color(c_peak_col),
                                    ),
                                );
                            });
                        });
                    });

                if reset_main {
                    app.config.audio.master_volume = 1.0;
                    app.audio.set_bus_volume(BusId::Main, 1.0);
                    app.config.save();
                    app.show_toast(tr(
                        lang,
                        "Volumen MAIN restablecido a 0.0 dB",
                        "MAIN volume reset to 0.0 dB",
                    ));
                }
                if reset_cue {
                    app.config.audio.monitor_volume = 1.0;
                    app.audio.set_bus_volume(BusId::Monitor, 1.0);
                    app.config.save();
                    app.show_toast(tr(
                        lang,
                        "Volumen CUE restablecido a 0.0 dB",
                        "CUE volume reset to 0.0 dB",
                    ));
                }
            });
        });
}

/// Active Pads Monitor shown in the Bottom Dock while in the Playlists view (avoids repeating Playlists!)
fn draw_active_pads_monitor_deck(
    app: &mut SoundPadApp,
    ui: &mut egui::Ui,
    outer_width: f32,
    pulse: f32,
) {
    let lang = app.lang();
    let inner_w = (outer_width - 20.0).max(220.0);

    // Collect all currently active/paused pads across all pages
    let mut active_pads: Vec<(String, String, String, [u8; 3], f32, f64, bool)> = Vec::new();
    for (p_idx, page) in app.project.pages.iter().enumerate() {
        for (s_idx, pad) in page.pads.iter().enumerate() {
            if pad.is_empty() {
                continue;
            }
            let key = SoundPadApp::pad_voice_key(p_idx, s_idx);
            if let Some(tel) = app.audio.active_voices.get(&key) {
                let span = (tel.end_ms - tel.start_ms).max(1.0);
                let frac = ((tel.position_ms - tel.start_ms) / span).clamp(0.0, 1.0) as f32;
                let loc = format!("{} · #{}", page.name, s_idx + 1);
                active_pads.push((
                    key,
                    pad.display_title(),
                    loc,
                    pad.color,
                    frac,
                    tel.real_remaining_ms,
                    tel.paused,
                ));
            }
        }
    }

    let any_playing = active_pads.iter().any(|p| !p.6);
    let mut stop_key: Option<String> = None;

    egui::Frame::NONE
        .fill(theme::BG_DARK)
        .corner_radius(CornerRadius::same(8))
        .stroke(Stroke::new(
            if any_playing { 1.5_f32 } else { 1.0_f32 },
            if any_playing {
                theme::lerp_color(theme::ACCENT_EMERALD, Color32::WHITE, 0.25 * pulse)
            } else {
                theme::BORDER_SUBTLE
            },
        ))
        .inner_margin(egui::Margin::symmetric(10, 6))
        .show(ui, |ui| {
            ui.set_width(inner_w);
            ui.set_max_width(inner_w);
            ui.set_height(84.0);

            ui.vertical(|ui| {
                ui.horizontal(|ui| {
                    let dot_col = if any_playing {
                        theme::ACCENT_EMERALD
                    } else {
                        theme::TEXT_MUTED
                    };
                    let (dr, _) = ui.allocate_exact_size(Vec2::splat(8.0), Sense::hover());
                    ui.painter().circle_filled(dr.center(), 3.8, dot_col);
                    ui.label(
                        icons::bold_text(
                            tr(lang, "PADS EN REPRODUCCIÓN", "PLAYING PADS"),
                            12.5,
                        )
                        .color(if any_playing {
                            theme::ACCENT_EMERALD
                        } else {
                            theme::TEXT_SECONDARY
                        }),
                    );
                    if !active_pads.is_empty() {
                        theme::badge(
                            ui,
                            &format!("{}", active_pads.len()),
                            theme::ACCENT_EMERALD,
                            Color32::BLACK,
                        );
                    }
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if ui
                            .small_button(tr(lang, "Ir a SoundPad", "Open SoundPad"))
                            .clicked()
                        {
                            app.switch_main_view(MainView::SoundPad);
                        }
                    });
                });

                ui.add_space(4.0);

                if active_pads.is_empty() {
                    let (box_r, _) =
                        ui.allocate_exact_size(Vec2::new(inner_w, 50.0), Sense::hover());
                    let p = ui.painter();
                    p.rect_filled(box_r, CornerRadius::same(6), Color32::from_rgb(18, 22, 31));
                    p.rect_stroke(
                        box_r,
                        CornerRadius::same(6),
                        Stroke::new(1.0_f32, theme::BORDER_SUBTLE),
                        StrokeKind::Inside,
                    );
                    p.text(
                        box_r.center(),
                        egui::Align2::CENTER_CENTER,
                        tr(
                            lang,
                            "Sin pads en reproducción — aquí verás el nombre y progreso de cada pad activo",
                            "No pads playing — active pad names and progress appear here",
                        ),
                        egui::FontId::proportional(12.0),
                        theme::TEXT_MUTED,
                    );
                } else {
                    egui::ScrollArea::horizontal()
                        .id_salt("active_pads_dock_scroll")
                        .max_height(52.0)
                        .show(ui, |ui| {
                            ui.horizontal(|ui| {
                                ui.spacing_mut().item_spacing.x = 8.0;
                                let count = active_pads.len();
                                let card_w = if count == 1 {
                                    inner_w
                                } else {
                                    ((inner_w - 8.0 * (count.min(3) as f32 - 1.0))
                                        / count.min(3) as f32)
                                        .max(210.0)
                                };

                                for (key, title, loc, col_rgb, frac, rem_ms, paused) in
                                    &active_pads
                                {
                                    let accent = theme::rgb(*col_rgb);
                                    let (r, resp) = ui.allocate_exact_size(
                                        Vec2::new(card_w, 48.0),
                                        Sense::click(),
                                    );
                                    let p = ui.painter_at(r);
                                    theme::paint_rounded_gradient(
                                        &p,
                                        r,
                                        6,
                                        theme::lerp_color(
                                            theme::BG_ELEVATED,
                                            accent,
                                            if *paused { 0.16 } else { 0.28 + 0.10 * pulse },
                                        ),
                                        Color32::from_rgb(18, 22, 31),
                                    );
                                    p.rect_stroke(
                                        r,
                                        CornerRadius::same(6),
                                        Stroke::new(1.2_f32, accent),
                                        StrokeKind::Inside,
                                    );

                                    // Left color bar
                                    p.rect_filled(
                                        Rect::from_min_max(
                                            Pos2::new(r.left() + 3.0, r.top() + 5.0),
                                            Pos2::new(r.left() + 6.0, r.bottom() - 5.0),
                                        ),
                                        CornerRadius::same(2),
                                        accent,
                                    );

                                    // Pad Title + Location + Remaining Time
                                    let stop_icon_r = Rect::from_center_size(
                                        Pos2::new(r.right() - 16.0, r.top() + 18.0),
                                        Vec2::splat(16.0),
                                    );
                                    p.rect_filled(
                                        stop_icon_r,
                                        CornerRadius::same(4),
                                        Color32::from_rgba_unmultiplied(239, 68, 68, 45),
                                    );
                                    icons::paint_icon(
                                        &p,
                                        stop_icon_r.shrink(3.5),
                                        Icon::Stop,
                                        theme::ACCENT_RED,
                                    );

                                    let rem_str = if *paused {
                                        format!(
                                            "{} -{}",
                                            tr(lang, "PAUSA", "PAUSE"),
                                            format_time_short(*rem_ms)
                                        )
                                    } else {
                                        format!("-{}", format_time_short(*rem_ms))
                                    };
                                    p.text(
                                        Pos2::new(stop_icon_r.left() - 6.0, r.top() + 18.0),
                                        egui::Align2::RIGHT_CENTER,
                                        rem_str,
                                        egui::FontId::monospace(11.5),
                                        if *paused {
                                            theme::ACCENT_AMBER
                                        } else {
                                            theme::ACCENT_EMERALD
                                        },
                                    );

                                    let title_clip = Rect::from_min_max(
                                        Pos2::new(r.left() + 12.0, r.top() + 4.0),
                                        Pos2::new(stop_icon_r.left() - 72.0, r.top() + 32.0),
                                    );
                                    let t_galley = p.layout_no_wrap(
                                        format!("{}  ({})", title, loc),
                                        egui::FontId::new(
                                            13.0,
                                            egui::FontFamily::Name("bold".into()),
                                        ),
                                        Color32::WHITE,
                                    );
                                    p.with_clip_rect(title_clip).galley(
                                        Pos2::new(r.left() + 12.0, r.top() + 10.0),
                                        t_galley,
                                        Color32::WHITE,
                                    );

                                    // Live progress bar
                                    let bar_r = Rect::from_min_max(
                                        Pos2::new(r.left() + 12.0, r.bottom() - 10.0),
                                        Pos2::new(r.right() - 10.0, r.bottom() - 5.0),
                                    );
                                    p.rect_filled(bar_r, CornerRadius::same(2), theme::BG_CARD);
                                    p.rect_filled(
                                        Rect::from_min_max(
                                            bar_r.min,
                                            Pos2::new(
                                                bar_r.left() + bar_r.width() * *frac,
                                                bar_r.bottom(),
                                            ),
                                        ),
                                        CornerRadius::same(2),
                                        accent,
                                    );

                                    if resp.hovered() {
                                        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
                                    }
                                    if resp
                                        .on_hover_text(tr(
                                            lang,
                                            "Clic para detener este pad (activa Release)",
                                            "Click to stop this pad (with Release)",
                                        ))
                                        .clicked()
                                    {
                                        stop_key = Some(key.clone());
                                    }
                                }
                            });
                        });
                }
            });
        });

    if let Some(k) = stop_key {
        app.audio.stop_voice(&k, None);
    }
}

fn stop_action_btn(
    ui: &mut egui::Ui,
    label: &str,
    size: Vec2,
    top_col: Color32,
    bot_col: Color32,
) -> egui::Response {
    let (rect, resp) = ui.allocate_exact_size(size, Sense::click());
    let hov = ui
        .ctx()
        .animate_bool_with_time(resp.id, resp.hovered(), theme::ANIM_FADE_SECS);
    let t = theme::lerp_color(top_col, Color32::WHITE, 0.14 * hov);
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

    let lang = app.lang();
    let active_idx = app.playlist_playing[pl_idx].unwrap_or(app.playlist_cursors[pl_idx]);
    let current_title = app.project.playlists[pl_idx]
        .items
        .get(active_idx)
        .map(|it| it.display_title())
        .unwrap_or_else(|| tr(lang, "Playlist vacía", "Empty playlist").to_string());
    let total_items = app.project.playlists[pl_idx].items.len();
    let pl_name = app.project.playlists[pl_idx].name.clone();
    let xf_on = app.project.playlists[pl_idx].crossfade_enabled;
    let shuf_on = app.project.playlists[pl_idx].shuffle;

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
                        tr(lang, "Detener (activa Release)", "Stop (with Release)"),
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
                        tr(lang, "Siguiente pista", "Next track"),
                    )
                    .clicked()
                    {
                        app.next_playlist_item(pl_idx);
                    }

                    ui.label(icons::bold_text(pl_name, 12.5).color(accent));

                    if shuf_on && inner_w > 220.0 {
                        theme::badge(
                            ui,
                            tr(lang, "ALEAT", "SHUF"),
                            theme::ACCENT_VIOLET,
                            Color32::WHITE,
                        );
                    }
                    if xf_on && inner_w > 220.0 {
                        theme::badge(ui, "XF", theme::ACCENT_CYAN, Color32::BLACK);
                    }

                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if ui
                            .small_button(tr(lang, "Ver", "View"))
                            .on_hover_text(tr(
                                lang,
                                "Abrir vista completa de esta playlist",
                                "Open full view of this playlist",
                            ))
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
                                RichText::new(format!(
                                    "-{}",
                                    format_time_short(t.real_remaining_ms)
                                ))
                                .monospace()
                                .size(11.5)
                                .color(theme::ACCENT_EMERALD),
                            );
                        } else {
                            ui.label(
                                RichText::new(format!(
                                    "{} {}",
                                    total_items,
                                    tr(lang, "pistas", "tracks")
                                ))
                                .size(11.0)
                                .color(theme::TEXT_MUTED),
                            );
                        }
                    });
                });

                ui.add_space(4.0);

                // Clickable pending-track box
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
                    Stroke::new(1.0_f32, theme::lerp_color(theme::BORDER_SUBTLE, accent, hov_t)),
                    StrokeKind::Inside,
                );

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
                let box_resp =
                    box_resp.on_hover_text("Clic para reproducir / pausar la pista pendiente");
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
