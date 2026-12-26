use crate::audio::decoder::ClipState;
use crate::model::pad::{format_clock_hm, format_time_short, LoopMode, PadNextAction, PlaybackMode};
use crate::model::project::Project;
use crate::ui::app::{EditTool, MainView, SoundPadApp};
use crate::ui::i18n::{playback_mode_short, tr};
use crate::ui::icons::{self, Icon};
use crate::ui::theme;
use egui::{Color32, CornerRadius, Pos2, Rect, RichText, Sense, Stroke, StrokeKind, Vec2};

pub fn show_soundpad_view(app: &mut SoundPadApp, ui: &mut egui::Ui) {
    let lang = app.lang();
    // 1. Pad Toolbar (Edit Mode, Copy, Move, Delete, Scrollable Editable Pages, Switch to Playlists)
    egui::Frame::NONE
        .fill(theme::BG_PANEL)
        .corner_radius(CornerRadius::same(8))
        .stroke(Stroke::new(1.0_f32, theme::BORDER_SUBTLE))
        .inner_margin(egui::Margin::symmetric(10, 6))
        .show(ui, |ui| {
            let row_w = ui.available_width();
            ui.allocate_ui_with_layout(
                Vec2::new(row_w, 28.0),
                egui::Layout::left_to_right(egui::Align::Center),
                |ui| {
                // Edit tools (disabled in Live Lock)
                ui.add_enabled_ui(!app.live_lock, |ui| {
                    let edit_active = matches!(app.edit_tool, EditTool::Edit);
                    if icons::icon_label_btn(
                        ui,
                        Icon::Edit,
                        tr(lang, "Editar", "Edit"),
                        if edit_active {
                            theme::ACCENT_AMBER
                        } else {
                            theme::BG_CARD
                        },
                        if edit_active {
                            Color32::BLACK
                        } else {
                            Color32::WHITE
                        },
                    )
                    .clicked()
                    {
                        app.edit_tool = if edit_active {
                            EditTool::None
                        } else {
                            EditTool::Edit
                        };
                    }

                    let copy_active = matches!(app.edit_tool, EditTool::Copy(_));
                    if icons::icon_label_btn(
                        ui,
                        Icon::Copy,
                        tr(lang, "Copiar", "Copy"),
                        if copy_active {
                            theme::ACCENT_BLUE
                        } else {
                            theme::BG_CARD
                        },
                        Color32::WHITE,
                    )
                    .clicked()
                    {
                        app.edit_tool = if copy_active {
                            EditTool::None
                        } else {
                            EditTool::Copy(None)
                        };
                    }

                    let move_active = matches!(app.edit_tool, EditTool::Move(_));
                    if icons::icon_label_btn(
                        ui,
                        Icon::Move,
                        tr(lang, "Mover", "Move"),
                        if move_active {
                            theme::ACCENT_CYAN
                        } else {
                            theme::BG_CARD
                        },
                        if move_active {
                            Color32::BLACK
                        } else {
                            Color32::WHITE
                        },
                    )
                    .clicked()
                    {
                        app.edit_tool = if move_active {
                            EditTool::None
                        } else {
                            EditTool::Move(None)
                        };
                    }

                    let del_active = matches!(app.edit_tool, EditTool::Delete);
                    if icons::icon_label_btn(
                        ui,
                        Icon::Trash,
                        tr(lang, "Borrar", "Delete"),
                        if del_active {
                            theme::ACCENT_RED
                        } else {
                            theme::BG_CARD
                        },
                        Color32::WHITE,
                    )
                    .clicked()
                    {
                        app.edit_tool = if del_active {
                            EditTool::None
                        } else {
                            EditTool::Delete
                        };
                    }
                });

                ui.separator();

                // Page selector tabs with horizontal ScrollArea + Add/Edit Page buttons (strictly vertically centered!)
                let page_count = app.project.pages.len();
                let mut page_action: Option<PageBarAction> = None;

                let scroll_max_w = (ui.available_width() - 210.0).max(140.0);
                egui::ScrollArea::horizontal()
                    .id_salt("pages_tab_scroll")
                    .max_width(scroll_max_w)
                    .max_height(28.0)
                    .auto_shrink([true, true])
                    .scroll_bar_visibility(
                        egui::scroll_area::ScrollBarVisibility::VisibleWhenNeeded,
                    )
                    .show(ui, |ui| {
                        ui.allocate_ui_with_layout(
                            Vec2::new(ui.available_width(), 26.0),
                            egui::Layout::left_to_right(egui::Align::Center),
                            |ui| {
                                for idx in 0..page_count {
                                    let active = app.current_page == idx;
                                    let label = app.project.pages[idx].name.clone();
                                    let resp = ui.add(
                                        egui::Button::new(
                                            icons::bold_text(label, 12.5).color(if active {
                                                Color32::WHITE
                                            } else {
                                                theme::TEXT_SECONDARY
                                            }),
                                        )
                                        .min_size(Vec2::new(0.0, 26.0))
                                        .fill(if active {
                                            theme::ACCENT_BLUE
                                        } else {
                                            theme::BG_CARD
                                        }),
                                    );
                                    if resp.clicked() && app.current_page != idx {
                                        app.current_page = idx;
                                        app.trigger_view_fade();
                                    }
                                    if !app.live_lock && resp.double_clicked() {
                                        page_action = Some(PageBarAction::Rename(idx));
                                    }
                                    if !app.live_lock {
                                        resp.context_menu(|ui| {
                                            if ui
                                                .button(tr(
                                                    lang,
                                                    "Renombrar página...",
                                                    "Rename page...",
                                                ))
                                                .clicked()
                                            {
                                                page_action = Some(PageBarAction::Rename(idx));
                                                ui.close_menu();
                                            }
                                            if ui
                                                .button(tr(lang, "Duplicar página", "Duplicate page"))
                                                .clicked()
                                            {
                                                page_action = Some(PageBarAction::Duplicate(idx));
                                                ui.close_menu();
                                            }
                                            if idx > 0
                                                && ui
                                                    .button(tr(
                                                        lang,
                                                        "Mover a la izquierda",
                                                        "Move left",
                                                    ))
                                                    .clicked()
                                            {
                                                page_action = Some(PageBarAction::MoveLeft(idx));
                                                ui.close_menu();
                                            }
                                            if idx + 1 < page_count
                                                && ui
                                                    .button(tr(
                                                        lang,
                                                        "Mover a la derecha",
                                                        "Move right",
                                                    ))
                                                    .clicked()
                                            {
                                                page_action = Some(PageBarAction::MoveRight(idx));
                                                ui.close_menu();
                                            }
                                            if page_count > 1 {
                                                ui.separator();
                                                if ui
                                                    .button(
                                                        RichText::new(tr(
                                                            lang,
                                                            "Eliminar página",
                                                            "Delete page",
                                                        ))
                                                        .color(theme::ACCENT_RED),
                                                    )
                                                    .clicked()
                                                {
                                                    page_action = Some(PageBarAction::Delete(idx));
                                                    ui.close_menu();
                                                }
                                            }
                                        });
                                    }
                                }
                            },
                        );
                    });

                if !app.live_lock {
                    if icons::icon_btn(
                        ui,
                        Icon::Plus,
                        Vec2::splat(26.0),
                        theme::BG_CARD,
                        theme::TEXT_PRIMARY,
                        tr(lang, "Agregar nueva página de pads", "Add new pad page"),
                    )
                    .clicked()
                    {
                        app.push_undo(tr(lang, "Agregar página", "Add page"));
                        app.project.add_page();
                        app.current_page = app.project.pages.len() - 1;
                        app.project_dirty = true;
                    }
                    if icons::icon_btn(
                        ui,
                        Icon::Edit,
                        Vec2::splat(26.0),
                        theme::BG_CARD,
                        theme::TEXT_PRIMARY,
                        tr(
                            lang,
                            "Renombrar o administrar la página actual (o doble clic en la pestaña)",
                            "Rename or manage current page (or double-click tab)",
                        ),
                    )
                    .clicked()
                    {
                        page_action = Some(PageBarAction::Rename(app.current_page));
                    }
                }

                if let Some(act) = page_action {
                    match act {
                        PageBarAction::Rename(idx) => {
                            if let Some(pg) = app.project.pages.get(idx) {
                                app.page_rename_modal = Some((idx, pg.name.clone()));
                            }
                        }
                        PageBarAction::Duplicate(idx) => {
                            app.duplicate_page(idx);
                        }
                        PageBarAction::MoveLeft(idx) => {
                            if idx > 0 && idx < app.project.pages.len() {
                                app.push_undo(tr(lang, "Reordenar páginas", "Reorder pages"));
                                app.project.pages.swap(idx, idx - 1);
                                if app.current_page == idx {
                                    app.current_page = idx - 1;
                                }
                                app.project_dirty = true;
                            }
                        }
                        PageBarAction::MoveRight(idx) => {
                            if idx + 1 < app.project.pages.len() {
                                app.push_undo(tr(lang, "Reordenar páginas", "Reorder pages"));
                                app.project.pages.swap(idx, idx + 1);
                                if app.current_page == idx {
                                    app.current_page = idx + 1;
                                }
                                app.project_dirty = true;
                            }
                        }
                        PageBarAction::Delete(idx) => {
                            app.delete_page(idx);
                        }
                    }
                }

                // Right side: switch to Playlists view
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if icons::icon_label_btn(
                        ui,
                        Icon::Playlist,
                        "Playlists",
                        theme::ACCENT_VIOLET,
                        Color32::WHITE,
                    )
                    .clicked()
                    {
                        app.switch_main_view(MainView::Playlists);
                    }

                    let hint = match app.edit_tool {
                        EditTool::Copy(None) => Some((
                            tr(lang, "Origen para copiar", "Select source to copy"),
                            theme::ACCENT_BLUE,
                        )),
                        EditTool::Copy(Some(_)) => Some((
                            tr(lang, "Clic en destino", "Click destination"),
                            theme::ACCENT_EMERALD,
                        )),
                        EditTool::Move(None) => Some((
                            tr(lang, "Origen para mover", "Select source to move"),
                            theme::ACCENT_CYAN,
                        )),
                        EditTool::Move(Some(_)) => Some((
                            tr(lang, "Clic en destino", "Click destination"),
                            theme::ACCENT_EMERALD,
                        )),
                        EditTool::Delete => Some((
                            tr(lang, "Clic para vaciar", "Click pad to clear"),
                            theme::ACCENT_RED,
                        )),
                        EditTool::Edit => Some((
                            tr(lang, "Clic para editar", "Click pad to edit"),
                            theme::ACCENT_AMBER,
                        )),
                        EditTool::None => None,
                    };
                    if let Some((txt, col)) = hint {
                        ui.label(RichText::new(txt).size(11.5).color(col));
                    }
                });
                },
            );
        });

    ui.add_space(7.0);

    // 2. Responsive Pad Grid (strictly bounded inside available_size!)
    let cols = app.project.grid_cols.max(1);
    let rows = app.project.grid_rows.max(1);
    let page_idx = app.current_page.min(app.project.pages.len().saturating_sub(1));

    let avail = ui.available_size();
    let spacing = 8.0_f32;
    let pad_w = ((avail.x - spacing * (cols as f32 - 1.0) - 4.0) / cols as f32)
        .floor()
        .max(96.0);
    let pad_h = ((avail.y - spacing * (rows as f32 - 1.0) - 4.0) / rows as f32)
        .floor()
        .max(58.0);

    // Preload any pad reference images for the current page
    let img_paths: Vec<std::path::PathBuf> = app.project.pages[page_idx]
        .pads
        .iter()
        .filter_map(|p| {
            p.image_path
                .as_ref()
                .map(|ip| Project::resolve_path(app.project_path.as_deref(), ip))
        })
        .collect();
    for ip in img_paths {
        app.ensure_pad_texture(ui.ctx(), &ip);
    }

    let time_secs = ui.ctx().input(|i| i.time);
    let pulse = ((time_secs * 3.4).sin() * 0.5 + 0.5) as f32;

    // Evaluate active 300ms 2D Move/Swap glide animation between two pads!
    let swap_anim = app.pad_swap_anim.and_then(|(anim_pg, a, b, start)| {
        if anim_pg != page_idx {
            return None;
        }
        let elapsed = start.elapsed().as_secs_f32();
        if elapsed < theme::ANIM_FADE_SECS {
            let t = (elapsed / theme::ANIM_FADE_SECS).clamp(0.0, 1.0);
            let eased = 1.0 - (1.0 - t).powi(3);
            ui.ctx().request_repaint();
            Some((a, b, eased))
        } else {
            None
        }
    });
    if swap_anim.is_none()
        && app
            .pad_swap_anim
            .map(|(_, _, _, st)| st.elapsed().as_secs_f32() >= theme::ANIM_FADE_SECS)
            .unwrap_or(false)
    {
        app.pad_swap_anim = None;
    }

    let step_x = pad_w + spacing;
    let step_y = pad_h + spacing;

    let mut actions: Vec<PadUiAction> = Vec::new();

    ui.scope(|ui| {
        ui.spacing_mut().item_spacing = Vec2::splat(spacing);
        for r in 0..rows {
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = spacing;
                for c in 0..cols {
                    let slot = r * cols + c;
                    if slot >= app.project.pages[page_idx].pads.len() {
                        continue;
                    }
                    let anim_offset = if let Some((a, b, eased)) = swap_anim {
                        let rem = 1.0 - eased;
                        let (ar, ac) = ((a / cols) as f32, (a % cols) as f32);
                        let (br, bc) = ((b / cols) as f32, (b % cols) as f32);
                        if slot == a {
                            Vec2::new((bc - ac) * step_x * rem, (br - ar) * step_y * rem)
                        } else if slot == b {
                            Vec2::new((ac - bc) * step_x * rem, (ar - br) * step_y * rem)
                        } else {
                            Vec2::ZERO
                        }
                    } else {
                        Vec2::ZERO
                    };

                    if let Some(act) = draw_single_pad(
                        app,
                        ui,
                        page_idx,
                        slot,
                        Vec2::new(pad_w, pad_h),
                        pulse,
                        anim_offset,
                    ) {
                        actions.push(act);
                    }
                }
            });
        }
    });

    for act in actions {
        match act {
            PadUiAction::Press(p, s) => app.handle_pad_click(p, s),
            PadUiAction::ReleaseHold(p, s) => app.release_pad_hold(p, s),
            PadUiAction::OpenEditor(p, s) => app.open_pad_editor(p, s),
            PadUiAction::OpenProperties(p, s) => app.open_pad_properties(p, s),
            PadUiAction::ToggleArmed(p, s) => {
                if let Some(pad) = app
                    .project
                    .pages
                    .get_mut(p)
                    .and_then(|pg| pg.pads.get_mut(s))
                {
                    pad.armed = !pad.armed;
                    app.project_dirty = true;
                }
            }
            PadUiAction::PickAudioFile(p, s) => app.pick_audio_for_pad(p, s),
            PadUiAction::PickImageFile(p, s) => app.pick_image_for_pad(p, s),
            PadUiAction::DropFile(p, s, path) => app.assign_file_to_pad(p, s, path),
            PadUiAction::PreviewCue(p, s) => app.toggle_preview_pad_in_monitor(p, s),
            PadUiAction::Clear(p, s) => app.clear_pad(p, s),
        }
    }
}

enum PageBarAction {
    Rename(usize),
    Duplicate(usize),
    MoveLeft(usize),
    MoveRight(usize),
    Delete(usize),
}

enum PadUiAction {
    Press(usize, usize),
    ReleaseHold(usize, usize),
    OpenEditor(usize, usize),
    #[allow(dead_code)]
    OpenProperties(usize, usize),
    ToggleArmed(usize, usize),
    PickAudioFile(usize, usize),
    PickImageFile(usize, usize),
    DropFile(usize, usize, std::path::PathBuf),
    PreviewCue(usize, usize),
    Clear(usize, usize),
}

fn draw_single_pad(
    app: &SoundPadApp,
    ui: &mut egui::Ui,
    page_idx: usize,
    slot: usize,
    size: Vec2,
    pulse: f32,
    anim_offset: Vec2,
) -> Option<PadUiAction> {
    let pad = &app.project.pages[page_idx].pads[slot];
    let voice_key = SoundPadApp::pad_voice_key(page_idx, slot);
    let telemetry = app.audio.active_voices.get(&voice_key);
    let is_playing = telemetry.map(|t| !t.paused).unwrap_or(false);
    let is_paused = telemetry.map(|t| t.paused).unwrap_or(false);

    let resolved_path = pad
        .audio_path
        .as_ref()
        .map(|p| Project::resolve_path(app.project_path.as_deref(), p));

    let clip_state = resolved_path.as_ref().and_then(|p| app.clips.get(p));
    let clip_duration_ms = match clip_state {
        Some(ClipState::Ready(c)) => Some(c.duration_ms),
        _ => None,
    };

    let (raw_rect, resp) = ui.allocate_exact_size(size, Sense::click());
    let is_moving = anim_offset.length_sq() > 0.5;
    let rect = raw_rect.translate(anim_offset);
    // When moving, paint on a higher layer so the gliding pad slides smoothly over neighbors!
    let (halo_painter, painter) = if is_moving {
        let top_p = ui
            .ctx()
            .layer_painter(egui::LayerId::new(egui::Order::Foreground, egui::Id::new(("pad_move", slot))));
        (top_p.clone(), top_p)
    } else {
        (ui.painter_at(rect.expand(8.0)), ui.painter_at(rect))
    };

    let is_selected_source = matches!(
        app.edit_tool,
        EditTool::Copy(Some((p, s))) | EditTool::Move(Some((p, s))) if p == page_idx && s == slot
    );
    let is_drag_hover = app.dragged_file.is_some() && resp.hovered();

    let accent = theme::rgb(pad.color);
    let radius = 10u8;

    // Smooth 300ms hover & active entry/exit fade animations (60 FPS while transitioning!)
    let hover_t = ui.ctx().animate_bool_with_time(
        egui::Id::new(("pad_hov", page_idx, slot)),
        resp.hovered(),
        theme::ANIM_FADE_SECS,
    );
    let play_t = ui.ctx().animate_bool_with_time(
        egui::Id::new(("pad_play", page_idx, slot)),
        is_playing,
        theme::ANIM_FADE_SECS,
    );
    if (play_t > 0.001 && play_t < 0.999) || (hover_t > 0.001 && hover_t < 0.999) {
        ui.ctx().request_repaint();
    }
    let play_eased = play_t * play_t * (3.0 - 2.0 * play_t);

    // 1. Background gradient (rich studio depth, smooth 300ms hover & play-in / play-out fade)
    if pad.is_empty() {
        let base_top = theme::lerp_color(
            Color32::from_rgb(25, 30, 42),
            Color32::from_rgb(35, 43, 60),
            hover_t,
        );
        let base_bot = theme::lerp_color(
            Color32::from_rgb(18, 21, 30),
            Color32::from_rgb(25, 31, 44),
            hover_t,
        );
        let (top_c, bot_c) = if is_drag_hover {
            (theme::rgba([59, 130, 246], 75), theme::rgba([6, 182, 212], 35))
        } else {
            (base_top, base_bot)
        };
        theme::paint_rounded_gradient(&painter, rect, radius, top_c, bot_c);
    } else {
        let idle_top = theme::lerp_color(
            theme::lerp_color(Color32::from_rgb(32, 39, 54), accent, 0.22),
            theme::lerp_color(Color32::from_rgb(44, 54, 76), accent, 0.34),
            hover_t,
        );
        let active_top =
            theme::lerp_color(Color32::from_rgb(34, 42, 58), accent, 0.44 + 0.16 * pulse);
        let top_mix = if is_paused {
            theme::lerp_color(idle_top, accent, 0.18)
        } else {
            theme::lerp_color(idle_top, active_top, play_eased)
        };
        let bot_mix = theme::lerp_color(
            Color32::from_rgb(19, 23, 33),
            theme::lerp_color(Color32::from_rgb(16, 20, 29), accent, 0.24 + 0.10 * pulse),
            play_eased,
        );
        theme::paint_rounded_gradient(&painter, rect, radius, top_mix, bot_mix);

        // Optional reference image: aspect-preserving centered cover (NEVER distorts!) with 300ms fade
        if let Some(img_raw) = &pad.image_path {
            let img_resolved = Project::resolve_path(app.project_path.as_deref(), img_raw);
            if let Some(tex) = app.pad_textures.get(&img_resolved) {
                let img_rect = rect.shrink(2.0);
                let uv = theme::cover_uv(tex.size_vec2(), img_rect);
                let img_alpha = (115.0 + 40.0 * hover_t + 30.0 * play_eased).clamp(0.0, 210.0) as u8;
                painter.image(tex.id(), img_rect, uv, Color32::from_white_alpha(img_alpha));
                // Dark readability scrim so white text & dark shadow pop cleanly
                let scrim_alpha = (142.0 - 24.0 * hover_t).clamp(90.0, 160.0) as u8;
                painter.rect_filled(
                    img_rect,
                    CornerRadius::same(radius.saturating_sub(2)),
                    Color32::from_black_alpha(scrim_alpha),
                );
            }
        }

        // Clean recessed inner accent pill (strictly inside bounds, NEVER protrudes!)
        let accent_bar = Rect::from_min_max(
            Pos2::new(rect.left() + 10.0, rect.top() + 5.0),
            Pos2::new(rect.right() - 10.0, rect.top() + 8.0),
        );
        let bar_col = theme::lerp_color(accent, Color32::WHITE, 0.25 * play_eased);
        painter.rect_filled(accent_bar, CornerRadius::same(2), bar_col);
    }

    // 2. Soft blurred breathing glow around active playing pad (smooth 300ms fade-in AND 300ms fade-out!)
    if play_eased > 0.005 {
        let glow_strength = (0.55 + 0.45 * pulse) * play_eased;
        theme::paint_soft_pulse_glow(&halo_painter, rect, radius, pad.color, glow_strength);
    }

    // 3. Live progress bar along bottom edge (also fades in/out smoothly over 300ms!)
    let frac_mem_id = egui::Id::new(("pad_last_frac", page_idx, slot));
    let bar_alpha = if is_paused { 0.85_f32 } else { play_eased };
    let prog_frac = if let Some(tel) = telemetry {
        let span = (tel.end_ms - tel.start_ms).max(1.0);
        let f = ((tel.position_ms - tel.start_ms) / span).clamp(0.0, 1.0) as f32;
        ui.ctx().memory_mut(|m| m.data.insert_temp(frac_mem_id, f));
        Some(f)
    } else if bar_alpha > 0.005 {
        let last_f = ui
            .ctx()
            .memory(|m| m.data.get_temp::<f32>(frac_mem_id))
            .unwrap_or(1.0);
        Some(last_f)
    } else {
        None
    };
    if let Some(frac) = prog_frac {
        if bar_alpha > 0.005 {
            let track_r = Rect::from_min_max(
                Pos2::new(rect.left() + 8.0, rect.bottom() - 6.0),
                Pos2::new(rect.right() - 8.0, rect.bottom() - 3.0),
            );
            painter.rect_filled(
                track_r,
                CornerRadius::same(2),
                Color32::from_black_alpha((120.0 * bar_alpha) as u8),
            );
            let prog_r = Rect::from_min_max(
                track_r.min,
                Pos2::new(track_r.left() + track_r.width() * frac, track_r.bottom()),
            );
            painter.rect_filled(
                prog_r,
                CornerRadius::same(2),
                Color32::from_rgba_unmultiplied(
                    accent.r(),
                    accent.g(),
                    accent.b(),
                    (255.0 * bar_alpha) as u8,
                ),
            );
        }
    }

    // 4. Vertical VU Meter on right side if enabled & pad loaded
    let meter_w = if !pad.is_empty() && app.config.show_meter_caption {
        15.0
    } else {
        0.0
    };
    if meter_w > 0.0 {
        let vu_rect = Rect::from_min_max(
            Pos2::new(rect.right() - meter_w - 6.0, rect.top() + 13.0),
            Pos2::new(rect.right() - 6.0, rect.bottom() - 11.0),
        );
        let (pl, pr) = telemetry.map(|t| (t.peak_l, t.peak_r)).unwrap_or((0.0, 0.0));
        theme::draw_vu_vertical(&painter, vu_rect, pl, pr);
    }

    // 5. Inner content area
    let content_rect = Rect::from_min_max(
        Pos2::new(rect.left() + 10.0, rect.top() + 11.0),
        Pos2::new(rect.right() - meter_w - 10.0, rect.bottom() - 10.0),
    );

    // Top row: Pad index + compact tags
    painter.text(
        content_rect.left_top(),
        egui::Align2::LEFT_TOP,
        format!("#{}", slot + 1),
        egui::FontId::proportional(11.0),
        theme::TEXT_MUTED,
    );

    if !pad.is_empty() {
        let mut right_tags = Vec::new();
        if pad.timer_enabled {
            if let Some(ts) = pad.timer_start_secs {
                right_tags.push(format!("TMR {}", format_clock_hm(ts)));
            }
        }
        if pad.solo_mode {
            right_tags.push("SOLO".to_string());
        }
        if pad.solo_safe {
            right_tags.push("SAFE".to_string());
        }
        if pad.timeline_play {
            right_tags.push(format!("PL{} PLAY", pad.playlist_play_target + 1));
        }
        if pad.timeline_stop {
            right_tags.push("PL STOP".to_string());
        }
        if pad.loop_mode == LoopMode::Off {
            match pad.next_on_end {
                PadNextAction::None => {}
                PadNextAction::PlayPad {
                    page: np,
                    slot: ns,
                } => {
                    if np == page_idx {
                        right_tags.push(format!("-> #{}", ns + 1));
                    } else {
                        right_tags.push(format!("-> P{}#{}", np + 1, ns + 1));
                    }
                }
                PadNextAction::PlayPlaylist(pl_i) => {
                    right_tags.push(format!("-> PL{}", pl_i + 1));
                }
            }
        }
        if pad.midi_need_armed {
            right_tags.push(if pad.armed { "ARMED" } else { "DISARM" }.to_string());
        }
        if let Some(hk) = &pad.hotkey {
            right_tags.push(hk.display());
        }
        if pad.midi.is_some() && pad.midi_enabled {
            right_tags.push("MIDI".to_string());
        }
        right_tags.push(pad.routing_badge());
        let tag_str = right_tags.join(" · ");
        painter.text(
            content_rect.right_top(),
            egui::Align2::RIGHT_TOP,
            tag_str,
            egui::FontId::proportional(10.0),
            if pad.timer_enabled {
                theme::ACCENT_EMERALD
            } else if pad.solo_mode {
                theme::ACCENT_AMBER
            } else if pad.solo_safe {
                theme::ACCENT_CYAN
            } else {
                theme::TEXT_SECONDARY
            },
        );

        // CENTERED LARGE BOLD TITLE (truly centered multi-line!) with genuine DARK shadow behind white text!
        let title = pad.display_title();
        let font_sz = pad.effective_font_size();
        let title_font = egui::FontId::new(font_sz, egui::FontFamily::Name("bold".into()));
        let wrap_w = (content_rect.width() - 6.0).max(40.0);
        let shadow_galley = layout_centered(
            &painter,
            title.clone(),
            title_font.clone(),
            Color32::from_rgba_unmultiplied(0, 0, 0, 225),
            wrap_w,
        );
        let title_galley = layout_centered(&painter, title, title_font, Color32::WHITE, wrap_w);

        let sub_galley = if !pad.sub_name.is_empty() {
            let sub_font = egui::FontId::proportional((font_sz * 0.62).clamp(11.0, 15.0));
            Some((
                layout_centered(
                    &painter,
                    pad.sub_name.clone(),
                    sub_font.clone(),
                    Color32::from_rgba_unmultiplied(0, 0, 0, 200),
                    wrap_w,
                ),
                layout_centered(
                    &painter,
                    pad.sub_name.clone(),
                    sub_font,
                    theme::TEXT_SECONDARY,
                    wrap_w,
                ),
            ))
        } else {
            None
        };

        let total_text_h = title_galley.size().y
            + sub_galley
                .as_ref()
                .map(|(_, g)| g.size().y + 2.0)
                .unwrap_or(0.0);
        let center_y = content_rect.center().y - total_text_h * 0.5;

        // Paint true dark drop shadow first, then crisp centered white text on top
        let title_pos = Pos2::new(
            content_rect.center().x - title_galley.rect.center().x,
            center_y,
        );
        painter.galley(
            title_pos + Vec2::new(1.5, 2.0),
            shadow_galley,
            Color32::BLACK,
        );
        painter.galley(title_pos, title_galley.clone(), Color32::WHITE);

        if let Some((sub_sh, sg)) = sub_galley {
            let sub_pos = Pos2::new(
                content_rect.center().x - sg.rect.center().x,
                center_y + title_galley.size().y + 2.0,
            );
            painter.galley(sub_pos + Vec2::new(1.0, 1.5), sub_sh, Color32::BLACK);
            painter.galley(sub_pos, sg, theme::TEXT_SECONDARY);
        }

        // Bottom info row: Playback mode + Loop + Time
        let lang = app.lang();
        let mut mode_str = playback_mode_short(lang, pad.playback_mode).to_string();
        if pad.loop_mode != LoopMode::Off {
            mode_str.push_str(&format!(" · {}", pad.loop_mode.label()));
        }
        painter.text(
            content_rect.left_bottom(),
            egui::Align2::LEFT_BOTTOM,
            mode_str,
            egui::FontId::proportional(10.5),
            theme::lerp_color(theme::TEXT_MUTED, Color32::WHITE, play_eased),
        );

        if app.config.show_time_caption {
            let time_text = if let Some(tel) = telemetry {
                if tel.paused {
                    format!(
                        "{} -{}",
                        tr(lang, "PAUSA", "PAUSE"),
                        format_time_short(tel.real_remaining_ms)
                    )
                } else {
                    format!("-{}", format_time_short(tel.real_remaining_ms))
                }
            } else if let Some(dur) = clip_duration_ms {
                format_time_short(pad.real_duration_ms(dur))
            } else if matches!(clip_state, Some(ClipState::Loading)) {
                tr(lang, "Cargando...", "Loading...").to_string()
            } else if let Some(ClipState::Error(err)) = clip_state {
                format!("Error: {}", err.chars().take(16).collect::<String>())
            } else {
                "--:--".to_string()
            };

            painter.text(
                content_rect.right_bottom(),
                egui::Align2::RIGHT_BOTTOM,
                time_text,
                egui::FontId::monospace(12.0),
                if is_playing {
                    theme::ACCENT_EMERALD
                } else if is_paused {
                    theme::ACCENT_AMBER
                } else {
                    theme::TEXT_SECONDARY
                },
            );
        }
    } else {
        let lang = app.lang();
        let msg = if is_drag_hover {
            tr(lang, "Soltar audio aquí", "Drop audio here")
        } else {
            tr(lang, "Arrastra audio o clic\npara cargar", "Drop audio or click\nto load")
        };
        painter.text(
            rect.center(),
            egui::Align2::CENTER_CENTER,
            msg,
            egui::FontId::proportional(12.5),
            if is_drag_hover {
                theme::ACCENT_CYAN
            } else {
                theme::TEXT_MUTED
            },
        );
    }

    // Crisp outer border with smooth 300ms hover / play-in / play-out blend
    let border_color = if is_moving || is_drag_hover {
        theme::ACCENT_CYAN
    } else if is_selected_source {
        theme::ACCENT_AMBER
    } else if !pad.is_empty() {
        let idle_b = theme::lerp_color(theme::BORDER_SUBTLE, accent, 0.75 * hover_t);
        let play_b = theme::lerp_color(accent, Color32::WHITE, 0.35 * pulse);
        theme::lerp_color(idle_b, play_b, play_eased)
    } else {
        theme::lerp_color(theme::BORDER_SUBTLE, theme::ACCENT_BLUE, 0.5 * hover_t)
    };
    let border_w = if is_moving || is_drag_hover || is_selected_source {
        2.0_f32
    } else if !pad.is_empty() {
        1.0_f32 + 1.0_f32 * play_eased
    } else {
        1.0_f32
    };
    painter.rect_stroke(
        rect,
        CornerRadius::same(radius),
        Stroke::new(border_w, border_color),
        StrokeKind::Inside,
    );

    if resp.hovered() && app.dragged_file.is_none() {
        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
    }

    // Handle drag & drop from Sidebar
    if let Some(drag_path) = &app.dragged_file {
        if resp.hovered() && ui.input(|i| i.pointer.any_released()) && !app.live_lock {
            return Some(PadUiAction::DropFile(page_idx, slot, drag_path.clone()));
        }
    }

    // Handle mouse interaction (including Hold mode)
    if pad.playback_mode == PlaybackMode::Hold
        && matches!(app.edit_tool, EditTool::None)
        && !pad.is_empty()
    {
        if resp.is_pointer_button_down_on() && ui.input(|i| i.pointer.primary_pressed()) {
            return Some(PadUiAction::Press(page_idx, slot));
        }
        if resp.clicked() || (is_playing && ui.input(|i| i.pointer.primary_released())) {
            return Some(PadUiAction::ReleaseHold(page_idx, slot));
        }
    } else if resp.clicked() {
        return Some(PadUiAction::Press(page_idx, slot));
    }

    // Context menu (disabled during Live Lock)
    let mut ctx_action: Option<PadUiAction> = None;
    let lang = app.lang();
    if !app.live_lock {
        resp.context_menu(|ui| {
            if !pad.is_empty() {
                if ui
                    .button(tr(
                        lang,
                        "Editar (Onda y Propiedades)...",
                        "Edit (Waveform & Properties)...",
                    ))
                    .clicked()
                {
                    ctx_action = Some(PadUiAction::OpenEditor(page_idx, slot));
                    ui.close_menu();
                }
                if ui
                    .button(tr(
                        lang,
                        "Asignar Imagen de Referencia...",
                        "Assign Reference Image...",
                    ))
                    .clicked()
                {
                    ctx_action = Some(PadUiAction::PickImageFile(page_idx, slot));
                    ui.close_menu();
                }
                if pad.midi_need_armed {
                    let lbl = if pad.armed {
                        tr(lang, "Desarmar MIDI", "Disarm MIDI")
                    } else {
                        tr(lang, "Armar para MIDI", "Arm for MIDI")
                    };
                    if ui.button(lbl).clicked() {
                        ctx_action = Some(PadUiAction::ToggleArmed(page_idx, slot));
                        ui.close_menu();
                    }
                }
                let is_cue_this = app.is_pad_previewing_in_cue(page_idx, slot);
                let cue_lbl = if is_cue_this {
                    tr(lang, "Detener pre-escucha (CUE)", "Stop CUE preview")
                } else {
                    tr(lang, "Pre-escuchar en Monitor (CUE)", "Preview on Monitor (CUE)")
                };
                if ui.button(cue_lbl).clicked() {
                    ctx_action = Some(PadUiAction::PreviewCue(page_idx, slot));
                    ui.close_menu();
                }
                ui.separator();
            }
            if ui
                .button(tr(
                    lang,
                    "Cargar / Cambiar Archivo de Audio...",
                    "Load / Change Audio File...",
                ))
                .clicked()
            {
                ctx_action = Some(PadUiAction::PickAudioFile(page_idx, slot));
                ui.close_menu();
            }
            if !pad.is_empty() {
                ui.separator();
                if ui
                    .button(
                        RichText::new(tr(lang, "Vaciar Pad", "Clear Pad"))
                            .color(theme::ACCENT_RED),
                    )
                    .clicked()
                {
                    ctx_action = Some(PadUiAction::Clear(page_idx, slot));
                    ui.close_menu();
                }
            }
        });
    }

    ctx_action
}

/// Lay out wrapped text with true per-line horizontal centering (fixes multi-line left alignment).
fn layout_centered(
    painter: &egui::Painter,
    text: String,
    font_id: egui::FontId,
    color: Color32,
    max_width: f32,
) -> std::sync::Arc<egui::Galley> {
    let mut job = egui::text::LayoutJob::simple(text, font_id, color, max_width);
    job.halign = egui::Align::Center;
    painter.layout_job(job)
}
