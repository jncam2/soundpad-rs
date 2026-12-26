use crate::ui::app::SoundPadApp;
use crate::ui::i18n::tr;
use crate::ui::icons::{self, Icon};
use crate::ui::theme;
use chrono::Local;
use egui::{Color32, CornerRadius, RichText, Stroke, Vec2};

pub fn show_top_bar(app: &mut SoundPadApp, ctx: &egui::Context) {
    let lang = app.lang();

    egui::TopBottomPanel::top("top_header")
        .exact_height(52.0)
        .frame(
            egui::Frame::NONE
                .fill(theme::BG_PANEL)
                .inner_margin(egui::Margin::symmetric(12, 8))
                .stroke(Stroke::new(1.0_f32, theme::BORDER_SUBTLE)),
        )
        .show(ctx, |ui| {
            // Subtle header gradient backdrop
            let bar_rect = ui.max_rect().expand2(Vec2::new(12.0, 8.0));
            theme::paint_rounded_gradient(
                ui.painter(),
                bar_rect,
                0,
                Color32::from_rgb(26, 32, 46),
                theme::BG_PANEL,
            );

            ui.horizontal_centered(|ui| {
                // Settings button (disabled in Live Lock)
                ui.add_enabled_ui(!app.live_lock, |ui| {
                    if icons::icon_label_btn(
                        ui,
                        Icon::Gear,
                        tr(lang, "Audio & MIDI", "Audio & MIDI"),
                        if app.settings_open {
                            theme::ACCENT_BLUE
                        } else {
                            theme::BG_CARD
                        },
                        Color32::WHITE,
                    )
                    .clicked()
                    {
                        app.settings_open = !app.settings_open;
                        if app.settings_open {
                            app.audio.refresh_devices();
                            app.midi.refresh_ports();
                        }
                    }
                });

                // Context-aware panel toggle:
                // - In SoundPad view: toggle Right-Side Playlist Panel!
                // - In Playlists full view: toggle Left-Side Folders Panel!
                if app.main_view == crate::ui::app::MainView::SoundPad {
                    if icons::icon_label_btn(
                        ui,
                        Icon::Playlist,
                        tr(lang, "Panel Playlist", "Playlist Panel"),
                        if app.config.right_playlist_open {
                            theme::ACCENT_VIOLET
                        } else {
                            theme::BG_CARD
                        },
                        Color32::WHITE,
                    )
                    .on_hover_text(tr(
                        lang,
                        "Mostrar u ocultar la playlist lateral a la derecha de los pads",
                        "Show or hide the side playlist panel next to the pads",
                    ))
                    .clicked()
                    {
                        app.config.right_playlist_open = !app.config.right_playlist_open;
                        app.config.save();
                    }
                } else if icons::icon_label_btn(
                    ui,
                    Icon::Folder,
                    tr(lang, "Carpetas", "Folders"),
                    if app.config.sidebar_open {
                        theme::BG_ELEVATED
                    } else {
                        theme::BG_CARD
                    },
                    Color32::WHITE,
                )
                .on_hover_text(tr(
                    lang,
                    "Mostrar u ocultar el explorador de carpetas",
                    "Show or hide the folder browser",
                ))
                .clicked()
                {
                    app.config.sidebar_open = !app.config.sidebar_open;
                    app.config.save();
                }

                ui.separator();

                // Audio engine status pill
                let running = app.audio.is_running();
                let sr_khz = app.audio.main_sample_rate() as f32 / 1000.0;
                let (dot_color, status_text) = if running {
                    (theme::ACCENT_EMERALD, format!("{:.1} kHz", sr_khz))
                } else {
                    (theme::ACCENT_RED, tr(lang, "Sin Audio", "No Audio").to_string())
                };
                egui::Frame::NONE
                    .fill(theme::BG_DARK)
                    .corner_radius(CornerRadius::same(6))
                    .stroke(Stroke::new(1.0_f32, theme::BORDER_SUBTLE))
                    .inner_margin(egui::Margin::symmetric(8, 4))
                    .show(ui, |ui| {
                        ui.horizontal(|ui| {
                            let (dr, _) =
                                ui.allocate_exact_size(Vec2::splat(8.0), egui::Sense::hover());
                            ui.painter().circle_filled(dr.center(), 3.5, dot_color);
                            ui.label(
                                RichText::new(status_text)
                                    .size(12.0)
                                    .strong()
                                    .color(dot_color),
                            );
                            if let Some(mon) =
                                app.audio.bus_device_name(crate::audio::mixer::BusId::Monitor)
                            {
                                ui.label(
                                    RichText::new("| CUE")
                                        .size(11.0)
                                        .strong()
                                        .color(theme::ACCENT_CYAN),
                                )
                                .on_hover_text(format!("Monitor: {}", mon));
                            }
                        });
                    });

                ui.separator();

                // Project selector menu + Rename + Save + Undo
                let dirty_mark = if app.project_dirty { " *" } else { "" };
                let proj_label = format!(
                    "{}: {}{}",
                    tr(lang, "Proyecto", "Project"),
                    app.project.name,
                    dirty_mark
                );
                let file_tip = app
                    .project_path
                    .as_ref()
                    .map(|p| {
                        format!(
                            "{}: {}",
                            tr(lang, "Archivo actual", "Current file"),
                            p.display()
                        )
                    })
                    .unwrap_or_else(|| {
                        tr(
                            lang,
                            "Proyecto aún no guardado en disco",
                            "Project not yet saved to disk",
                        )
                        .to_string()
                    });

                ui.menu_button(
                    icons::bold_text(proj_label, 13.5).color(theme::TEXT_PRIMARY),
                    |ui| {
                        ui.set_min_width(240.0);
                        ui.label(
                            RichText::new(&file_tip)
                                .size(10.5)
                                .color(theme::TEXT_MUTED),
                        );
                        ui.separator();
                        if !app.live_lock {
                            if ui
                                .button(tr(lang, "Nuevo Proyecto...", "New Project..."))
                                .clicked()
                            {
                                app.new_project_name_input = Some(
                                    tr(lang, "Nuevo Show", "New Show").to_string(),
                                );
                                ui.close_menu();
                            }
                            if ui
                                .button(tr(lang, "Renombrar Proyecto...", "Rename Project..."))
                                .clicked()
                            {
                                app.rename_project_input = Some(app.project.name.clone());
                                ui.close_menu();
                            }
                        }
                        if ui
                            .button(tr(
                                lang,
                                "Abrir Proyecto (.json)...",
                                "Open Project (.json)...",
                            ))
                            .clicked()
                        {
                            app.open_project_dialog();
                            ui.close_menu();
                        }
                        ui.separator();
                        if ui
                            .button(tr(
                                lang,
                                "Guardar Proyecto (Ctrl+S)",
                                "Save Project (Ctrl+S)",
                            ))
                            .clicked()
                        {
                            app.save_project(false);
                            ui.close_menu();
                        }
                        if ui
                            .button(tr(lang, "Guardar Como...", "Save As..."))
                            .clicked()
                        {
                            app.save_project(true);
                            ui.close_menu();
                        }
                        if ui
                            .button(tr(
                                lang,
                                "Exportar Proyecto Portable (Empaquetar Audios)",
                                "Export Portable Project (Bundle Audio)",
                            ))
                            .clicked()
                        {
                            app.export_portable_dialog();
                            ui.close_menu();
                        }

                        if !app.config.recent_projects.is_empty() {
                            ui.separator();
                            ui.label(
                                RichText::new(tr(
                                    lang,
                                    "Proyectos Recientes",
                                    "Recent Projects",
                                ))
                                .size(11.0)
                                .color(theme::TEXT_MUTED),
                            );
                            let recents = app.config.recent_projects.clone();
                            for recent in recents {
                                let stem = recent
                                    .file_stem()
                                    .and_then(|s| s.to_str())
                                    .unwrap_or(tr(lang, "Proyecto", "Project"))
                                    .trim_end_matches(".spproj");
                                let is_current = app.project_path.as_ref() == Some(&recent);
                                let lbl = if is_current {
                                    format!(
                                        "  * {} ({})",
                                        stem,
                                        tr(lang, "Actual", "Current")
                                    )
                                } else {
                                    format!("  - {}", stem)
                                };
                                if ui
                                    .button(lbl)
                                    .on_hover_text(recent.display().to_string())
                                    .clicked()
                                {
                                    app.load_project_from_path(recent);
                                    ui.close_menu();
                                }
                            }
                        }
                    },
                )
                .response
                .on_hover_text(file_tip);

                if !app.live_lock
                    && icons::icon_btn(
                        ui,
                        Icon::Edit,
                        Vec2::splat(24.0),
                        theme::BG_CARD,
                        theme::TEXT_SECONDARY,
                        tr(
                            lang,
                            "Renombrar proyecto actual (independiente del archivo .json)",
                            "Rename current project (independent from .json filename)",
                        ),
                    )
                    .clicked()
                {
                    app.rename_project_input = Some(app.project.name.clone());
                }

                if icons::icon_btn(
                    ui,
                    Icon::Save,
                    Vec2::splat(26.0),
                    theme::BG_CARD,
                    theme::TEXT_PRIMARY,
                    tr(lang, "Guardar proyecto actual (Ctrl+S)", "Save current project (Ctrl+S)"),
                )
                .clicked()
                {
                    app.save_project(false);
                }

                // UNDO button in top bar (works for both Pads and Playlists!)
                let can_undo = !app.undo_stack.is_empty() && !app.live_lock;
                let undo_tip = if let Some((last_lbl, _)) = app.undo_stack.last() {
                    format!(
                        "{}: {} (Ctrl+Z)",
                        tr(lang, "Deshacer", "Undo"),
                        last_lbl
                    )
                } else {
                    tr(lang, "Deshacer (Ctrl+Z) — Sin cambios recientes", "Undo (Ctrl+Z) — No recent actions").to_string()
                };
                ui.add_enabled_ui(can_undo, |ui| {
                    if icons::icon_label_btn(
                        ui,
                        Icon::Undo,
                        tr(lang, "Deshacer", "Undo"),
                        if can_undo {
                            theme::BG_CARD
                        } else {
                            theme::BG_DARK
                        },
                        if can_undo {
                            Color32::WHITE
                        } else {
                            theme::TEXT_MUTED
                        },
                    )
                    .on_hover_text(undo_tip)
                    .clicked()
                    {
                        app.undo();
                    }
                });

                if crate::model::config::AppConfig::is_portable() {
                    theme::badge(ui, "PORTABLE", theme::ACCENT_CYAN, Color32::BLACK);
                }

                // Right-aligned live controls
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    let (lock_icon, lock_text, lock_bg, lock_fg, lock_tip) = if app.live_lock {
                        (
                            Icon::Lock,
                            tr(lang, "BLOQ. VIVO", "LIVE LOCK"),
                            theme::ACCENT_RED,
                            Color32::WHITE,
                            tr(
                                lang,
                                "Modo En Vivo activo: bloquea todas las ediciones, menús, borrado y configuración. Clic para volver a editar.",
                                "Live Lock active: blocks all edits, menus, deletion, and settings. Click to unlock editing.",
                            ),
                        )
                    } else {
                        (
                            Icon::Unlock,
                            tr(lang, "Edición Libre", "Unlocked"),
                            theme::BG_CARD,
                            theme::TEXT_SECONDARY,
                            tr(
                                lang,
                                "Activar bloqueo en vivo para evitar ediciones accidentales durante un evento.",
                                "Enable Live Lock to prevent accidental edits during a live show.",
                            ),
                        )
                    };
                    if icons::icon_label_btn(ui, lock_icon, lock_text, lock_bg, lock_fg)
                        .on_hover_text(lock_tip)
                        .clicked()
                    {
                        app.live_lock = !app.live_lock;
                        if app.live_lock {
                            app.edit_tool = crate::ui::app::EditTool::None;
                            app.settings_open = false;
                            app.pad_editor = None;
                            app.sound_properties = None;
                            app.playlist_props_modal = None;
                        }
                    }

                    ui.separator();

                    // Live clock in Roboto Condensed Bold
                    let now = Local::now().format("%H:%M:%S").to_string();
                    ui.label(icons::bold_text(now, 15.0).color(theme::TEXT_PRIMARY));

                    ui.separator();

                    // Quick 1-click Stop CUE button whenever a Cue preview is playing!
                    if app.audio.active_voices.contains_key("__sidebar_preview") {
                        if icons::icon_label_btn(
                            ui,
                            Icon::Stop,
                            tr(lang, "Detener CUE", "Stop CUE"),
                            theme::ACCENT_CYAN,
                            Color32::BLACK,
                        )
                        .on_hover_text(tr(
                            lang,
                            "Detener la pre-escucha actual en Monitor (CUE)",
                            "Stop current Monitor (CUE) preview",
                        ))
                        .clicked()
                        {
                            app.stop_cue_preview();
                        }
                    }

                    // Playing count badge
                    let playing = app.audio.playing_count();
                    let (p_bg, p_fg) = if playing > 0 {
                        (theme::ACCENT_EMERALD, Color32::WHITE)
                    } else {
                        (theme::BG_DARK, theme::TEXT_SECONDARY)
                    };
                    theme::badge(
                        ui,
                        &format!("{}: {}", tr(lang, "AL AIRE", "ON AIR"), playing),
                        p_bg,
                        p_fg,
                    );

                    // RAM used by cached decoded clips
                    let mb = app.clips.total_memory_bytes() as f64 / (1024.0 * 1024.0);
                    ui.label(
                        RichText::new(format!("RAM {:.0} MB", mb))
                            .size(11.5)
                            .color(theme::TEXT_MUTED),
                    )
                    .on_hover_text(tr(
                        lang,
                        "Memoria usada por audios precargados (disparo instantáneo)",
                        "RAM used by preloaded audio clips (instant trigger)",
                    ));

                    // Caption Display toggles
                    let meter_btn = egui::Button::new(RichText::new("VU").size(11.0).color(
                        if app.config.show_meter_caption {
                            Color32::WHITE
                        } else {
                            theme::TEXT_MUTED
                        },
                    ))
                    .fill(if app.config.show_meter_caption {
                        theme::BG_ELEVATED
                    } else {
                        theme::BG_DARK
                    });
                    if ui
                        .add(meter_btn)
                        .on_hover_text(tr(lang, "Mostrar vúmetros en pads", "Show VU meters on pads"))
                        .clicked()
                    {
                        app.config.show_meter_caption = !app.config.show_meter_caption;
                        app.config.save();
                    }

                    let time_btn = egui::Button::new(
                        RichText::new(tr(lang, "Tiempo", "Time")).size(11.0).color(
                            if app.config.show_time_caption {
                                Color32::WHITE
                            } else {
                                theme::TEXT_MUTED
                            },
                        ),
                    )
                    .fill(if app.config.show_time_caption {
                        theme::BG_ELEVATED
                    } else {
                        theme::BG_DARK
                    });
                    if ui
                        .add(time_btn)
                        .on_hover_text(tr(lang, "Mostrar tiempo en pads", "Show time on pads"))
                        .clicked()
                    {
                        app.config.show_time_caption = !app.config.show_time_caption;
                        app.config.save();
                    }
                });
            });
        });

    // Native OS popup for New Project
    if let Some(mut name_buf) = app.new_project_name_input.clone() {
        let mut keep_open = true;
        let mut create_now = false;
        let vp_id = egui::ViewportId::from_hash_of("new_project_viewport");
        let size = [380.0, 145.0];
        let mut builder = egui::ViewportBuilder::default()
            .with_title(format!(
                "SoundPad RS — {}",
                tr(lang, "Nuevo Proyecto", "New Project")
            ))
            .with_icon(theme::app_icon())
            .with_inner_size(size)
            .with_resizable(false);
        if let Some(init_pos) = app.take_initial_popup_pos(ctx, "new_project", size) {
            builder = builder.with_position(init_pos);
        }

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
                    ui.label(tr(
                        lang,
                        "Nombre del proyecto (puedes crear todos los que necesites):",
                        "Project name (create as many as you need):",
                    ));
                    ui.add_space(6.0);
                    let resp = ui.add(
                        egui::TextEdit::singleline(&mut name_buf)
                            .desired_width(ui.available_width()),
                    );
                    if resp.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter)) {
                        create_now = true;
                    }
                    ui.add_space(12.0);
                    ui.horizontal(|ui| {
                        if ui
                            .add(
                                egui::Button::new(
                                    RichText::new(tr(lang, "Crear Proyecto", "Create Project"))
                                        .strong(),
                                )
                                .fill(theme::ACCENT_BLUE),
                            )
                            .clicked()
                        {
                            create_now = true;
                        }
                        if ui.button(tr(lang, "Cancelar", "Cancel")).clicked() {
                            keep_open = false;
                        }
                    });
                });
        });

        if let Some(p) = new_pos {
            app.remember_popup_pos("new_project", p);
        }
        if create_now {
            let clean = name_buf.trim().to_string();
            let final_name = if clean.is_empty() {
                tr(lang, "Nuevo Proyecto", "New Project").to_string()
            } else {
                clean
            };
            app.create_new_project(final_name);
            app.new_project_name_input = None;
            app.mark_popup_closed("new_project");
        } else if !keep_open {
            app.new_project_name_input = None;
            app.mark_popup_closed("new_project");
        } else {
            app.new_project_name_input = Some(name_buf);
        }
    }

    // Native OS popup for Renaming the current Project
    if let Some(mut name_buf) = app.rename_project_input.clone() {
        let mut keep_open = true;
        let mut apply_now = false;
        let vp_id = egui::ViewportId::from_hash_of("rename_project_viewport");
        let size = [400.0, 150.0];
        let mut builder = egui::ViewportBuilder::default()
            .with_title(format!(
                "SoundPad RS — {}",
                tr(lang, "Renombrar Proyecto", "Rename Project")
            ))
            .with_icon(theme::app_icon())
            .with_inner_size(size)
            .with_resizable(false);
        if let Some(init_pos) = app.take_initial_popup_pos(ctx, "rename_project", size) {
            builder = builder.with_position(init_pos);
        }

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
                    ui.label(tr(
                        lang,
                        "Nombre del proyecto (independiente del nombre del archivo .json):",
                        "Project name (independent from the .json filename):",
                    ));
                    ui.add_space(6.0);
                    let resp = ui.add(
                        egui::TextEdit::singleline(&mut name_buf)
                            .desired_width(ui.available_width()),
                    );
                    if resp.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter)) {
                        apply_now = true;
                    }
                    ui.add_space(12.0);
                    ui.horizontal(|ui| {
                        if ui
                            .add(
                                egui::Button::new(
                                    icons::bold_text(
                                        tr(lang, "Guardar Nombre", "Save Name"),
                                        12.5,
                                    )
                                    .color(Color32::WHITE),
                                )
                                .fill(theme::ACCENT_EMERALD),
                            )
                            .clicked()
                        {
                            apply_now = true;
                        }
                        if ui.button(tr(lang, "Cancelar", "Cancel")).clicked() {
                            keep_open = false;
                        }
                    });
                });
        });

        if let Some(p) = new_pos {
            app.remember_popup_pos("rename_project", p);
        }
        if apply_now {
            let clean = name_buf.trim().to_string();
            if !clean.is_empty() {
                app.push_undo(tr(lang, "Renombrar proyecto", "Rename project"));
                app.project.name = clean;
                app.project_dirty = true;
                if app.project_path.is_some() {
                    app.save_project(false);
                } else {
                    app.show_toast(tr(
                        lang,
                        "Nombre del proyecto actualizado",
                        "Project name updated",
                    ));
                }
            }
            app.rename_project_input = None;
            app.mark_popup_closed("rename_project");
        } else if !keep_open {
            app.rename_project_input = None;
            app.mark_popup_closed("rename_project");
        } else {
            app.rename_project_input = Some(name_buf);
        }
    }
}
