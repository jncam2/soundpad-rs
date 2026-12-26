use crate::audio::decoder::is_supported_audio_file;
use crate::model::pad::{OutputRouting, PadConfig};
use crate::ui::app::SoundPadApp;
use crate::ui::i18n::tr;
use crate::ui::icons::{self, Icon};
use crate::ui::theme;
use egui::{Color32, CornerRadius, Pos2, Rect, RichText, Sense, Stroke, StrokeKind, Vec2};
use std::fs;
use std::path::{Path, PathBuf};

pub fn show_folder_sidebar(app: &mut SoundPadApp, ctx: &egui::Context) {
    let lang = app.lang();
    // Folders sidebar is shown ONLY when in the full Playlists view, with smooth 300ms slide animation!
    let target_open =
        app.main_view == crate::ui::app::MainView::Playlists && app.config.sidebar_open;
    let open_t = ctx.animate_bool_with_time(
        egui::Id::new("folder_sidebar_slide"),
        target_open,
        theme::ANIM_FADE_SECS,
    );
    if open_t <= 0.005 {
        return;
    }

    let eased = 1.0 - (1.0 - open_t).powi(3);
    let saved_w = app.config.sidebar_width.clamp(190.0, 500.0);
    let animating = open_t < 0.995;
    if animating {
        ctx.request_repaint();
    }

    let mut panel = egui::SidePanel::left("folder_sidebar").frame(
        egui::Frame::NONE
            .fill(theme::BG_PANEL)
            .inner_margin(egui::Margin::same(10))
            .stroke(Stroke::new(1.0_f32, theme::BORDER_SUBTLE)),
    );

    if animating {
        panel = panel
            .resizable(false)
            .exact_width((saved_w * eased).max(8.0));
    } else {
        // Fully resizable by the user once the 300ms animation finishes!
        panel = panel
            .resizable(true)
            .default_width(saved_w)
            .min_width(190.0)
            .max_width(500.0);
    }

    let mut import_folder_to_pl: Option<(usize, PathBuf)> = None;

    let panel_resp = panel.show(ctx, |ui| {
        if animating && ui.available_width() < 110.0 {
            return;
        }
        // Strictly cap inner content width so no child widget can EVER push the sidebar wider on its own!
        let max_inner_w = ui.available_width().max(100.0);
        ui.set_max_width(max_inner_w);

        // Header with Minimize button + Pin Folder button
        ui.horizontal(|ui| {
            ui.label(
                icons::bold_text(tr(lang, "CARPETAS", "FOLDERS"), 14.0).color(theme::TEXT_PRIMARY),
            );
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if icons::icon_btn(
                    ui,
                    Icon::ChevronLeft,
                    Vec2::splat(24.0),
                    theme::BG_CARD,
                    theme::TEXT_PRIMARY,
                    tr(lang, "Minimizar panel de carpetas", "Minimize folders panel"),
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
                        tr(lang, "Anclar", "Pin"),
                        theme::ACCENT_BLUE,
                        Color32::WHITE,
                    )
                    .on_hover_text(tr(
                        lang,
                        "Ancla una carpeta local de audios para buscar, pre-escuchar y arrastrar directo a las playlists",
                        "Pin a local audio folder to browse, preview, and drag straight into playlists",
                    ))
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

        // Pinned folders chips (strictly bounded width -> ZERO auto-expansion!)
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
                    .unwrap_or(tr(lang, "Carpeta", "Folder"));
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = 4.0;
                    let chip_w = (max_inner_w - 28.0).max(60.0);
                    let (chip_rect, chip_resp) =
                        ui.allocate_exact_size(Vec2::new(chip_w, 24.0), Sense::click());
                    let bg = if is_active {
                        theme::ACCENT_BLUE
                    } else if chip_resp.hovered() {
                        theme::BG_ELEVATED
                    } else {
                        theme::BG_CARD
                    };
                    let p = ui.painter();
                    p.rect_filled(chip_rect, CornerRadius::same(5), bg);
                    let galley = p.layout_no_wrap(
                        name.to_string(),
                        egui::FontId::proportional(12.2),
                        if is_active {
                            Color32::WHITE
                        } else {
                            theme::TEXT_PRIMARY
                        },
                    );
                    p.with_clip_rect(chip_rect.shrink2(Vec2::new(7.0, 0.0)))
                        .galley(
                            Pos2::new(
                                chip_rect.left() + 7.0,
                                chip_rect.center().y - galley.size().y * 0.5,
                            ),
                            galley,
                            Color32::WHITE,
                        );
                    if chip_resp.hovered() {
                        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
                    }
                    let chip_resp = chip_resp.on_hover_text(folder.display().to_string());
                    if chip_resp.clicked() {
                        app.browser_current_dir = Some(folder.clone());
                        app.refresh_browser_entries();
                    }
                    if !app.live_lock {
                        chip_resp.context_menu(|ui| {
                            if ui
                                .button(tr(
                                    lang,
                                    "Agregar carpeta completa a Playlist 1",
                                    "Add entire folder to Playlist 1",
                                ))
                                .clicked()
                            {
                                import_folder_to_pl = Some((0, folder.clone()));
                                ui.close_menu();
                            }
                            if ui
                                .button(tr(
                                    lang,
                                    "Agregar carpeta completa a Playlist 2",
                                    "Add entire folder to Playlist 2",
                                ))
                                .clicked()
                            {
                                import_folder_to_pl = Some((1, folder.clone()));
                                ui.close_menu();
                            }
                        });
                    }

                    if !app.live_lock
                        && icons::icon_btn(
                            ui,
                            Icon::Close,
                            Vec2::splat(22.0),
                            theme::BG_DARK,
                            theme::TEXT_MUTED,
                            tr(lang, "Desanclar carpeta", "Unpin folder"),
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
            ui.spacing_mut().item_spacing.x = 4.0;
            if icons::icon_btn(
                ui,
                Icon::ChevronUp,
                Vec2::splat(24.0),
                theme::BG_CARD,
                theme::TEXT_PRIMARY,
                tr(lang, "Subir un nivel", "Go up one level"),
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
                tr(lang, "Refrescar carpeta", "Refresh folder"),
            )
            .clicked()
            {
                app.refresh_browser_entries();
            }
            let search_w = (ui.available_width()).max(40.0);
            ui.add(
                egui::TextEdit::singleline(&mut app.browser_search)
                    .hint_text(tr(lang, "Filtrar audios...", "Filter audio..."))
                    .desired_width(search_w),
            );
        });

        // Current path + quick "Add current folder to PL1 / PL2" buttons
        if let Some(cur) = app.browser_current_dir.clone() {
            let short = cur
                .file_name()
                .and_then(|s| s.to_str())
                .map(|s| s.to_string())
                .unwrap_or_else(|| cur.display().to_string());
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 4.0;
                let max_lbl_w = (max_inner_w - 92.0).max(40.0);
                ui.add_sized(
                    Vec2::new(max_lbl_w, 18.0),
                    egui::Label::new(
                        RichText::new(short)
                            .size(11.0)
                            .color(theme::TEXT_MUTED),
                    )
                    .truncate(),
                )
                .on_hover_text(cur.display().to_string());

                if !app.live_lock {
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if ui
                            .small_button("+PL2")
                            .on_hover_text(tr(
                                lang,
                                "Agregar toda esta carpeta a Playlist 2",
                                "Add entire current folder to Playlist 2",
                            ))
                            .clicked()
                        {
                            import_folder_to_pl = Some((1, cur.clone()));
                        }
                        if ui
                            .small_button("+PL1")
                            .on_hover_text(tr(
                                lang,
                                "Agregar toda esta carpeta a Playlist 1",
                                "Add entire current folder to Playlist 1",
                            ))
                            .clicked()
                        {
                            import_folder_to_pl = Some((0, cur.clone()));
                        }
                    });
                }
            });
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
                let row_w = ui.available_width().max(80.0);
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
                            Pos2::new(
                                icon_r.right() + 6.0,
                                rect.center().y - galley.size().y * 0.5,
                            ),
                            galley,
                            theme::ACCENT_AMBER,
                        );
                        if resp.hovered() {
                            ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
                        }
                        if resp.clicked() {
                            navigate_to = Some(entry.clone());
                        }
                        if !app.live_lock {
                            resp.context_menu(|ui| {
                                if ui
                                    .button(tr(
                                        lang,
                                        "Agregar carpeta completa a Playlist 1",
                                        "Add entire folder to Playlist 1",
                                    ))
                                    .clicked()
                                {
                                    import_folder_to_pl = Some((0, entry.clone()));
                                    ui.close_menu();
                                }
                                if ui
                                    .button(tr(
                                        lang,
                                        "Agregar carpeta completa a Playlist 2",
                                        "Add entire folder to Playlist 2",
                                    ))
                                    .clicked()
                                {
                                    import_folder_to_pl = Some((1, entry.clone()));
                                    ui.close_menu();
                                }
                            });
                        }
                    } else {
                        let is_previewing = app.sidebar_preview_path.as_ref() == Some(entry)
                            && app.audio.active_voices.contains_key("__sidebar_preview");

                        ui.horizontal(|ui| {
                            ui.spacing_mut().item_spacing.x = 4.0;
                            if icons::icon_btn(
                                ui,
                                if is_previewing {
                                    Icon::Stop
                                } else {
                                    Icon::Play
                                },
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
                                tr(lang, "Pre-escuchar en Monitor (Cue)", "Preview on Monitor (Cue)"),
                            )
                            .clicked()
                            {
                                preview_file = Some(entry.clone());
                            }

                            let drag_w = (row_w - 30.0).max(50.0);
                            let (rect, resp) = ui.allocate_exact_size(
                                Vec2::new(drag_w, 24.0),
                                Sense::click_and_drag(),
                            );

                            let is_dragging_this = app.dragged_file.as_ref() == Some(entry);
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
                                add_to_pl = Some((0, entry.clone()));
                            }

                            resp.context_menu(|ui| {
                                if ui
                                    .button(tr(
                                        lang,
                                        "Agregar a Playlist 1",
                                        "Add to Playlist 1",
                                    ))
                                    .clicked()
                                {
                                    add_to_pl = Some((0, entry.clone()));
                                    ui.close_menu();
                                }
                                if ui
                                    .button(tr(
                                        lang,
                                        "Agregar a Playlist 2",
                                        "Add to Playlist 2",
                                    ))
                                    .clicked()
                                {
                                    add_to_pl = Some((1, entry.clone()));
                                    ui.close_menu();
                                }
                                if ui
                                    .button(tr(
                                        lang,
                                        "Cargar en siguiente pad vacío",
                                        "Load into next empty pad",
                                    ))
                                    .clicked()
                                {
                                    assign_next_pad = Some(entry.clone());
                                    ui.close_menu();
                                }
                            });
                        });
                        ui.add_space(2.0);
                    }
                }
            });

        if animating {
            let alpha = ((1.0 - eased) * 180.0) as u8;
            ui.painter().rect_filled(
                ui.max_rect(),
                CornerRadius::ZERO,
                Color32::from_rgba_unmultiplied(20, 24, 34, alpha),
            );
        }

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

    if !animating {
        let cur_w = panel_resp.response.rect.width().clamp(190.0, 500.0);
        if (cur_w - app.config.sidebar_width).abs() > 1.0 {
            app.config.sidebar_width = cur_w;
        }
    }

    if let Some((pl_idx, folder)) = import_folder_to_pl {
        if !app.live_lock {
            app.start_folder_import(pl_idx, folder);
        }
    }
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
