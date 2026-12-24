use crate::audio::decoder::is_supported_audio_file;
use crate::model::pad::{OutputRouting, PadConfig};
use crate::ui::app::SoundPadApp;
use crate::ui::theme;
use egui::{Color32, CornerRadius, RichText, Sense, Stroke};
use std::fs;
use std::path::{Path, PathBuf};

pub fn show_folder_sidebar(app: &mut SoundPadApp, ctx: &egui::Context) {
    if !app.config.sidebar_open {
        return;
    }

    egui::SidePanel::left("folder_sidebar")
        .resizable(true)
        .default_width(250.0)
        .min_width(200.0)
        .max_width(420.0)
        .frame(
            egui::Frame::NONE
                .fill(theme::BG_PANEL)
                .inner_margin(egui::Margin::same(10))
                .stroke(Stroke::new(1.0_f32, theme::BORDER_SUBTLE)),
        )
        .show(ctx, |ui| {
            // Header
            ui.horizontal(|ui| {
                ui.label(
                    RichText::new("📁 Carpetas")
                        .size(14.0)
                        .strong()
                        .color(theme::TEXT_PRIMARY),
                );
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if ui
                        .add(
                            egui::Button::new(RichText::new("+ Anclar").size(11.5).strong())
                                .fill(theme::ACCENT_BLUE),
                        )
                        .on_hover_text("Alojar una carpeta local de audios en la barra lateral")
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

            // Pinned folders chips
            if app.config.pinned_folders.is_empty() {
                egui::Frame::NONE
                    .fill(theme::BG_DARK)
                    .corner_radius(CornerRadius::same(6))
                    .inner_margin(egui::Margin::same(8))
                    .show(ui, |ui| {
                        ui.label(
                            RichText::new("Ancla tus carpetas de música o efectos para arrastrar audios directo a cualquier pad o playlist.")
                                .size(11.5)
                                .color(theme::TEXT_MUTED),
                        );
                    });
            } else {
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
                            RichText::new(format!("📂 {}", name))
                                .size(12.0)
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
                        .min_size(egui::Vec2::new(ui.available_width() - 28.0, 24.0));

                        if ui.add(btn).on_hover_text(folder.display().to_string()).clicked() {
                            app.browser_current_dir = Some(folder.clone());
                            app.refresh_browser_entries();
                        }

                        if ui
                            .small_button("×")
                            .on_hover_text("Desanclar carpeta")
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
                if ui
                    .button("⬆")
                    .on_hover_text("Subir un nivel")
                    .clicked()
                {
                    if let Some(cur) = &app.browser_current_dir {
                        if let Some(parent) = cur.parent() {
                            app.browser_current_dir = Some(parent.to_path_buf());
                            app.refresh_browser_entries();
                        }
                    }
                }
                if ui.button("🔄").on_hover_text("Refrescar carpeta").clicked() {
                    app.refresh_browser_entries();
                }
                ui.add(
                    egui::TextEdit::singleline(&mut app.browser_search)
                        .hint_text("🔍 Filtrar audios...")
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

            // Directory entries (subfolders + audio files)
            let filter = app.browser_search.to_ascii_lowercase();
            let entries = app.browser_entries.clone();

            let mut navigate_to: Option<PathBuf> = None;
            let mut preview_file: Option<PathBuf> = None;
            let mut assign_next_pad: Option<PathBuf> = None;
            let mut add_to_pl: Option<(usize, PathBuf)> = None;

            egui::ScrollArea::vertical()
                .auto_shrink([false, false])
                .show(ui, |ui| {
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
                            let resp = ui.add(
                                egui::Button::new(
                                    RichText::new(format!("📁 {}", name))
                                        .size(12.0)
                                        .color(theme::ACCENT_AMBER),
                                )
                                .fill(Color32::TRANSPARENT)
                                .min_size(egui::Vec2::new(ui.available_width(), 24.0)),
                            );
                            if resp.clicked() {
                                navigate_to = Some(entry.clone());
                            }
                        } else {
                            let is_previewing = app.sidebar_preview_path.as_ref() == Some(entry)
                                && app.audio.active_voices.contains_key("__sidebar_preview");

                            egui::Frame::NONE
                                .fill(if is_previewing {
                                    theme::ACCENT_CYAN.linear_multiply(0.2)
                                } else {
                                    theme::BG_CARD
                                })
                                .corner_radius(CornerRadius::same(5))
                                .inner_margin(egui::Margin::symmetric(6, 4))
                                .show(ui, |ui| {
                                    ui.horizontal(|ui| {
                                        let play_lbl = if is_previewing { "⏹" } else { "▶" };
                                        if ui
                                            .small_button(play_lbl)
                                            .on_hover_text("Pre-escuchar en Monitor (Cue)")
                                            .clicked()
                                        {
                                            preview_file = Some(entry.clone());
                                        }

                                        let label_resp = ui.add(
                                            egui::Label::new(
                                                RichText::new(&name)
                                                    .size(11.8)
                                                    .color(theme::TEXT_PRIMARY),
                                            )
                                            .truncate()
                                            .sense(Sense::click_and_drag()),
                                        );

                                        if label_resp.drag_started() {
                                            app.dragged_file = Some(entry.clone());
                                        }
                                        if label_resp.double_clicked() {
                                            assign_next_pad = Some(entry.clone());
                                        }

                                        label_resp.context_menu(|ui| {
                                            if ui.button("🎛 Cargar en siguiente pad vacío").clicked() {
                                                assign_next_pad = Some(entry.clone());
                                                ui.close_menu();
                                            }
                                            if ui.button("🎵 Agregar a Playlist 1").clicked() {
                                                add_to_pl = Some((0, entry.clone()));
                                                ui.close_menu();
                                            }
                                            if ui.button("🎵 Agregar a Playlist 2").clicked() {
                                                add_to_pl = Some((1, entry.clone()));
                                                ui.close_menu();
                                            }
                                        });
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
