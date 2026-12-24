use crate::audio::decoder::is_supported_audio_file;
use crate::model::pad::{OutputRouting, PadConfig};
use crate::ui::app::SoundPadApp;
use crate::ui::icons::{self, Icon};
use crate::ui::theme;
use egui::{Color32, CornerRadius, Pos2, Rect, RichText, Sense, Stroke, StrokeKind, Vec2};
use std::fs;
use std::path::{Path, PathBuf};

pub fn show_folder_sidebar(app: &mut SoundPadApp, ctx: &egui::Context) {
    if !app.config.sidebar_open {
        return;
    }

    egui::SidePanel::left("folder_sidebar")
        .resizable(true)
        .default_width(245.0)
        .min_width(190.0)
        .max_width(420.0)
        .frame(
            egui::Frame::NONE
                .fill(theme::BG_PANEL)
                .inner_margin(egui::Margin::same(10))
                .stroke(Stroke::new(1.0_f32, theme::BORDER_SUBTLE)),
        )
        .show(ctx, |ui| {
            // Header with Minimize button + Pin Folder button (explanation hidden in tooltip)
            ui.horizontal(|ui| {
                ui.label(icons::bold_text("CARPETAS", 14.0).color(theme::TEXT_PRIMARY));
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if icons::icon_btn(
                        ui,
                        Icon::ChevronLeft,
                        Vec2::splat(24.0),
                        theme::BG_CARD,
                        theme::TEXT_PRIMARY,
                        "Minimizar panel de carpetas",
                    )
                    .clicked()
                    {
                        app.config.sidebar_open = false;
                        app.config.save();
                    }

                    if !app.live_lock
                        && icons::icon_label_btn(
                            ui,
                            Icon::Plus,
                            "Anclar",
                            theme::ACCENT_BLUE,
                            Color32::WHITE,
                        )
                        .on_hover_text(
                            "Ancla una carpeta local de audios para buscar, pre-escuchar y arrastrar directo a cualquier pad o playlist",
                        )
                        .clicked()
                    {
                        if let Some(folder) = rfd::FileDialog::new().pick_folder() {
                            app.config.pin_folder(folder.clone());
                            app.browser_current_dir = Some(folder);
                            app.refresh_browser_entries();
                        }
                    }
                });
            });

            ui.add_space(6.0);

            // Pinned folders chips (zero clutter text)
            if !app.config.pinned_folders.is_empty() {
                let pinned = app.config.pinned_folders.clone();
                let mut unpin_target: Option<PathBuf> = None;
                for folder in &pinned {
                    let is_active = app
                        .browser_current_dir
                        .as_ref()
                        .map(|cur| cur.starts_with(folder))
                        .unwrap_or(false);
                    let name = folder
                        .file_name()
                        .and_then(|s| s.to_str())
                        .unwrap_or("Carpeta");
                    ui.horizontal(|ui| {
                        let btn = egui::Button::new(
                            RichText::new(name)
                                .size(12.5)
                                .color(if is_active {
                                    Color32::WHITE
                                } else {
                                    theme::TEXT_PRIMARY
                                }),
                        )
                        .fill(if is_active {
                            theme::ACCENT_BLUE
                        } else {
                            theme::BG_CARD
                        })
                        .min_size(Vec2::new(ui.available_width() - 28.0, 24.0));

                        if ui
                            .add(btn)
                            .on_hover_text(folder.display().to_string())
                            .clicked()
                        {
                            app.browser_current_dir = Some(folder.clone());
                            app.refresh_browser_entries();
                        }

                        if !app.live_lock
                            && icons::icon_btn(
                                ui,
                                Icon::Close,
                                Vec2::splat(22.0),
                                theme::BG_DARK,
                                theme::TEXT_MUTED,
                                "Desanclar carpeta",
                            )
                            .clicked()
                        {
                            unpin_target = Some(folder.clone());
                        }
                    });
                }
                if let Some(rm) = unpin_target {
                    app.config.unpin_folder(&rm);
                    if app.browser_current_dir.as_ref() == Some(&rm) {
                        app.browser_current_dir = app.config.pinned_folders.first().cloned();
                        app.refresh_browser_entries();
                    }
                }
            }

            ui.add_space(6.0);
            ui.separator();

            // Search bar & Up navigation
            ui.horizontal(|ui| {
                if icons::icon_btn(
                    ui,
                    Icon::ChevronUp,
                    Vec2::splat(24.0),
                    theme::BG_CARD,
                    theme::TEXT_PRIMARY,
                    "Subir un nivel",
                )
                .clicked()
                {
                    if let Some(cur) = &app.browser_current_dir {
                        if let Some(parent) = cur.parent() {
                            app.browser_current_dir = Some(parent.to_path_buf());
                            app.refresh_browser_entries();
                        }
                    }
                }
                if icons::icon_btn(
                    ui,
                    Icon::Refresh,
                    Vec2::splat(24.0),
                    theme::BG_CARD,
                    theme::TEXT_PRIMARY,
                    "Refrescar carpeta",
                )
                .clicked()
                {
                    app.refresh_browser_entries();
                }
                ui.add(
                    egui::TextEdit::singleline(&mut app.browser_search)
                        .hint_text("Filtrar audios...")
                        .desired_width(ui.available_width()),
                );
            });

            if let Some(cur) = &app.browser_current_dir {
                let short = cur
                    .file_name()
                    .and_then(|s| s.to_str())
                    .map(|s| s.to_string())
                    .unwrap_or_else(|| cur.display().to_string());
                ui.label(
                    RichText::new(format!("Ruta: {}", short))
                        .size(11.0)
                        .color(theme::TEXT_MUTED),
                )
                .on_hover_text(cur.display().to_string());
            }

            ui.add_space(4.0);

            // Directory entries (subfolders + draggable non-selectable audio rows!)
            let filter = app.browser_search.to_ascii_lowercase();
            let entries = app.browser_entries.clone();

            let mut navigate_to: Option<PathBuf> = None;
            let mut preview_file: Option<PathBuf> = None;
            let mut assign_next_pad: Option<PathBuf> = None;
            let mut add_to_pl: Option<(usize, PathBuf)> = None;

            egui::ScrollArea::vertical()
                .auto_shrink([false, false])
                .show(ui, |ui| {
                    let row_w = ui.available_width();
                    for entry in &entries {
                        let name = entry
                            .file_name()
                            .and_then(|s| s.to_str())
                            .unwrap_or("")
                            .to_string();
                        if !filter.is_empty() && !name.to_ascii_lowercase().contains(&filter) {
                            continue;
                        }

                        if entry.is_dir() {
                            let (rect, resp) =
                                ui.allocate_exact_size(Vec2::new(row_w, 26.0), Sense::click());
                            let bg = if resp.hovered() {
                                theme::BG_ELEVATED
                            } else {
                                Color32::TRANSPARENT
                            };
                            ui.painter().rect_filled(rect, CornerRadius::same(5), bg);
                            let icon_r = Rect::from_center_size(
                                Pos2::new(rect.left() + 12.0, rect.center().y),
                                Vec2::splat(13.0),
                            );
                            icons::paint_icon(ui.painter(), icon_r, Icon::Folder, theme::ACCENT_AMBER);
                            let galley = ui.painter().layout_no_wrap(
                                name,
                                egui::FontId::proportional(12.5),
                                theme::ACCENT_AMBER,
                            );
                            ui.painter().with_clip_rect(rect).galley(
                                Pos2::new(icon_r.right() + 6.0, rect.center().y - galley.size().y * 0.5),
                                galley,
                                theme::ACCENT_AMBER,
                            );
                            if resp.hovered() {
                                ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
                            }
                            if resp.clicked() {
                                navigate_to = Some(entry.clone());
                            }
                        } else {
                            let is_previewing = app.sidebar_preview_path.as_ref() == Some(entry)
                                && app.audio.active_voices.contains_key("__sidebar_preview");

                            ui.horizontal(|ui| {
                                ui.spacing_mut().item_spacing.x = 4.0;
                                // Dedicated preview button
                                if icons::icon_btn(
                                    ui,
                                    if is_previewing { Icon::Stop } else { Icon::Play },
                                    Vec2::splat(24.0),
                                    if is_previewing {
                                        theme::ACCENT_CYAN
                                    } else {
                                        theme::BG_DARK
                                    },
                                    if is_previewing {
                                        Color32::BLACK
                                    } else {
                                        theme::TEXT_SECONDARY
                                    },
                                    "Pre-escuchar en Monitor (Cue)",
                                )
                                .clicked()
                                {
                                    preview_file = Some(entry.clone());
                                }

                                // Pure custom-painted draggable row (ZERO selectable text -> ZERO I-beam text cursor!)
                                let drag_w = (ui.available_width()).max(60.0);
                                let (rect, resp) = ui.allocate_exact_size(
                                    Vec2::new(drag_w, 24.0),
                                    Sense::click_and_drag(),
                                );

                                let is_dragging_this =
                                    app.dragged_file.as_ref() == Some(entry);
                                let bg = if is_dragging_this {
                                    theme::ACCENT_BLUE.linear_multiply(0.45)
                                } else if is_previewing {
                                    theme::ACCENT_CYAN.linear_multiply(0.22)
                                } else if resp.hovered() {
                                    theme::BG_ELEVATED
                                } else {
                                    theme::BG_CARD
                                };

                                let painter = ui.painter();
                                painter.rect_filled(rect, CornerRadius::same(5), bg);
                                painter.rect_stroke(
                                    rect,
                                    CornerRadius::same(5),
                                    Stroke::new(
                                        1.0_f32,
                                        if resp.hovered() || is_dragging_this {
                                            theme::ACCENT_BLUE
                                        } else {
                                            theme::BORDER_SUBTLE
                                        },
                                    ),
                                    StrokeKind::Inside,
                                );

                                let galley = painter.layout_no_wrap(
                                    name,
                                    egui::FontId::proportional(12.2),
                                    theme::TEXT_PRIMARY,
                                );
                                let text_clip = rect.shrink2(Vec2::new(6.0, 0.0));
                                painter.with_clip_rect(text_clip).galley(
                                    Pos2::new(
                                        text_clip.left(),
                                        rect.center().y - galley.size().y * 0.5,
                                    ),
                                    galley,
                                    theme::TEXT_PRIMARY,
                                );

                                if resp.drag_started() {
                                    app.dragged_file = Some(entry.clone());
                                }
                                if resp.dragged() {
                                    ui.ctx().set_cursor_icon(egui::CursorIcon::Grabbing);
                                } else if resp.hovered() && app.dragged_file.is_none() {
                                    ui.ctx().set_cursor_icon(egui::CursorIcon::Grab);
                                }
                                if resp.double_clicked() {
                                    assign_next_pad = Some(entry.clone());
                                }

                                resp.context_menu(|ui| {
                                    if ui.button("Cargar en siguiente pad vacío").clicked() {
                                        assign_next_pad = Some(entry.clone());
                                        ui.close_menu();
                                    }
                                    if ui.button("Agregar a Playlist 1").clicked() {
                                        add_to_pl = Some((0, entry.clone()));
                                        ui.close_menu();
                                    }
                                    if ui.button("Agregar a Playlist 2").clicked() {
                                        add_to_pl = Some((1, entry.clone()));
                                        ui.close_menu();
                                    }
                                });
                            });
                            ui.add_space(2.0);
                        }
                    }
                });

            if let Some(dir) = navigate_to {
                app.browser_current_dir = Some(dir);
                app.refresh_browser_entries();
            }

            if let Some(file) = preview_file {
                let already = app.sidebar_preview_path.as_ref() == Some(&file)
                    && app.audio.active_voices.contains_key("__sidebar_preview");
                if already {
                    app.audio.stop_voice("__sidebar_preview", Some(30.0));
                    app.sidebar_preview_path = None;
                } else {
                    app.clips.request(&file);
                    app.sidebar_preview_path = Some(file.clone());
                    if let Some(clip) = app.clips.get_ready(&file) {
                        let tmp_pad = PadConfig::empty("prev", 0);
                        app.audio.preview_clip(
                            "__sidebar_preview",
                            &tmp_pad,
                            clip,
                            Some(0.0),
                            OutputRouting::Monitor,
                        );
                    } else {
                        app.pending_sidebar_preview = Some(file);
                    }
                }
            }

            if let Some(file) = assign_next_pad {
                if !app.live_lock {
                    app.assign_file_to_next_empty_pad(file);
                }
            }

            if let Some((pl_idx, file)) = add_to_pl {
                if !app.live_lock {
                    app.add_file_to_playlist(pl_idx, file);
                }
            }
        });
}

pub fn scan_directory_audio(dir: &Path) -> Vec<PathBuf> {
    let Ok(rd) = fs::read_dir(dir) else {
        return Vec::new();
    };
    let mut dirs = Vec::new();
    let mut files = Vec::new();
    for entry in rd.flatten() {
        let p = entry.path();
        if p.is_dir() {
            dirs.push(p);
        } else if is_supported_audio_file(&p) {
            files.push(p);
        }
    }
    dirs.sort();
    files.sort();
    dirs.extend(files);
    dirs
}
