use crate::audio::decoder::ClipState;
use crate::model::pad::{format_time_short, LoopMode, PlaybackMode};
use crate::model::project::Project;
use crate::ui::app::{EditTool, MainView, SoundPadApp};
use crate::ui::theme;
use egui::{Color32, CornerRadius, Pos2, Rect, RichText, Sense, Stroke, StrokeKind, Vec2};

pub fn show_soundpad_view(app: &mut SoundPadApp, ui: &mut egui::Ui) {
    // 1. Pad Toolbar (Edit Mode, Copy, Move, Delete, Pages A..D+, Switch to Playlists)
    egui::Frame::NONE
        .fill(theme::BG_PANEL)
        .corner_radius(CornerRadius::same(8))
        .stroke(Stroke::new(1.0_f32, theme::BORDER_SUBTLE))
        .inner_margin(egui::Margin::symmetric(10, 6))
        .show(ui, |ui| {
            ui.horizontal(|ui| {
                // Edit tools (disabled in Live Lock)
                ui.add_enabled_ui(!app.live_lock, |ui| {
                    let edit_active = matches!(app.edit_tool, EditTool::Edit);
                    if ui
                        .add(
                            egui::Button::new(RichText::new("✏ Edit Mode").size(12.0).strong())
                                .fill(if edit_active {
                                    theme::ACCENT_AMBER
                                } else {
                                    theme::BG_CARD
                                }),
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
                    if ui
                        .add(
                            egui::Button::new(RichText::new("📋 Copy").size(12.0))
                                .fill(if copy_active {
                                    theme::ACCENT_BLUE
                                } else {
                                    theme::BG_CARD
                                }),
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
                    if ui
                        .add(
                            egui::Button::new(RichText::new("↔ Move").size(12.0))
                                .fill(if move_active {
                                    theme::ACCENT_CYAN
                                } else {
                                    theme::BG_CARD
                                }),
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
                    if ui
                        .add(
                            egui::Button::new(RichText::new("🗑 Delete").size(12.0))
                                .fill(if del_active {
                                    theme::ACCENT_RED
                                } else {
                                    theme::BG_CARD
                                }),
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

                // Page selector tabs with horizontal ScrollArea + Edit/Add Page controls
                let page_count = app.project.pages.len();
                let mut page_action: Option<PageBarAction> = None;

                let scroll_max_w = (ui.available_width() - 210.0).max(160.0);
                egui::ScrollArea::horizontal()
                    .id_salt("pages_tab_scroll")
                    .max_width(scroll_max_w)
                    .scroll_bar_visibility(egui::scroll_area::ScrollBarVisibility::VisibleWhenNeeded)
                    .show(ui, |ui| {
                        ui.horizontal(|ui| {
                            for idx in 0..page_count {
                                let active = app.current_page == idx;
                                let label = app.project.pages[idx].name.clone();
                                let resp = ui.add(
                                    egui::Button::new(
                                        RichText::new(label)
                                            .size(12.0)
                                            .strong()
                                            .color(if active {
                                                Color32::WHITE
                                            } else {
                                                theme::TEXT_SECONDARY
                                            }),
                                    )
                                    .fill(if active {
                                        theme::ACCENT_BLUE
                                    } else {
                                        theme::BG_CARD
                                    }),
                                );
                                if resp.clicked() {
                                    app.current_page = idx;
                                }
                                if !app.live_lock && resp.double_clicked() {
                                    page_action = Some(PageBarAction::Rename(idx));
                                }
                                if !app.live_lock {
                                    resp.context_menu(|ui| {
                                        if ui.button("✏ Renombrar página...").clicked() {
                                            page_action = Some(PageBarAction::Rename(idx));
                                            ui.close_menu();
                                        }
                                        if ui.button("📋 Duplicar página").clicked() {
                                            page_action = Some(PageBarAction::Duplicate(idx));
                                            ui.close_menu();
                                        }
                                        if idx > 0 && ui.button("⬅ Mover a la izquierda").clicked() {
                                            page_action = Some(PageBarAction::MoveLeft(idx));
                                            ui.close_menu();
                                        }
                                        if idx + 1 < page_count
                                            && ui.button("➡ Mover a la derecha").clicked()
                                        {
                                            page_action = Some(PageBarAction::MoveRight(idx));
                                            ui.close_menu();
                                        }
                                        if page_count > 1 {
                                            ui.separator();
                                            if ui
                                                .button(
                                                    RichText::new("🗑 Eliminar página")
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
                        });
                    });

                if !app.live_lock {
                    if ui
                        .small_button("＋")
                        .on_hover_text("Agregar nueva página de pads")
                        .clicked()
                    {
                        app.project.add_page();
                        app.current_page = app.project.pages.len() - 1;
                        app.project_dirty = true;
                    }
                    if ui
                        .small_button("✏")
                        .on_hover_text("Renombrar o administrar la página actual (también doble clic o clic derecho en la pestaña)")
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
                                app.project.pages.swap(idx, idx - 1);
                                if app.current_page == idx {
                                    app.current_page = idx - 1;
                                }
                                app.project_dirty = true;
                            }
                        }
                        PageBarAction::MoveRight(idx) => {
                            if idx + 1 < app.project.pages.len() {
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

                // Right side: mode indicator + switch to Playlists view
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if ui
                        .add(
                            egui::Button::new(
                                RichText::new("🎵 Vista Playlists").size(12.5).strong(),
                            )
                            .fill(theme::ACCENT_VIOLET),
                        )
                        .clicked()
                    {
                        app.main_view = MainView::Playlists;
                    }

                    match app.edit_tool {
                        EditTool::Copy(None) => {
                            ui.label(
                                RichText::new("Selecciona pad origen para copiar")
                                    .size(11.5)
                                    .color(theme::ACCENT_BLUE),
                            );
                        }
                        EditTool::Copy(Some(_)) => {
                            ui.label(
                                RichText::new("Ahora clic en el pad destino")
                                    .size(11.5)
                                    .color(theme::ACCENT_EMERALD),
                            );
                        }
                        EditTool::Move(None) => {
                            ui.label(
                                RichText::new("Selecciona pad origen para mover")
                                    .size(11.5)
                                    .color(theme::ACCENT_CYAN),
                            );
                        }
                        EditTool::Move(Some(_)) => {
                            ui.label(
                                RichText::new("Ahora clic en el pad destino")
                                    .size(11.5)
                                    .color(theme::ACCENT_EMERALD),
                            );
                        }
                        EditTool::Delete => {
                            ui.label(
                                RichText::new("Clic en un pad para vaciarlo")
                                    .size(11.5)
                                    .color(theme::ACCENT_RED),
                            );
                        }
                        EditTool::Edit => {
                            ui.label(
                                RichText::new("Clic en un pad para editar onda y propiedades")
                                    .size(11.5)
                                    .color(theme::ACCENT_AMBER),
                            );
                        }
                        EditTool::None => {}
                    }
                });
            });
        });

    ui.add_space(8.0);

    // 2. Responsive Pad Grid (strictly bounded inside available_size so bottom row never overflows!)
    let cols = app.project.grid_cols.max(1);
    let rows = app.project.grid_rows.max(1);
    let page_idx = app.current_page.min(app.project.pages.len().saturating_sub(1));

    let avail = ui.available_size();
    let spacing = 7.0_f32;
    let pad_w = ((avail.x - spacing * (cols as f32 - 1.0) - 2.0) / cols as f32)
        .floor()
        .max(96.0);
    let pad_h = ((avail.y - spacing * (rows as f32 - 1.0) - 2.0) / rows as f32)
        .floor()
        .max(58.0);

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
                    if let Some(act) =
                        draw_single_pad(app, ui, page_idx, slot, Vec2::new(pad_w, pad_h))
                    {
                        actions.push(act);
                    }
                }
            });
        }
    });

    // Apply collected pad actions cleanly
    for act in actions {
        match act {
            PadUiAction::Press(p, s) => app.handle_pad_click(p, s),
            PadUiAction::ReleaseHold(p, s) => app.release_pad_hold(p, s),
            PadUiAction::OpenEditor(p, s) => app.open_pad_editor(p, s),
            PadUiAction::OpenProperties(p, s) => app.open_pad_properties(p, s),
            PadUiAction::ToggleArmed(p, s) => {
                if let Some(pad) = app.project.pages.get_mut(p).and_then(|pg| pg.pads.get_mut(s)) {
                    pad.armed = !pad.armed;
                    app.project_dirty = true;
                }
            }
            PadUiAction::PickAudioFile(p, s) => app.pick_audio_for_pad(p, s),
            PadUiAction::DropFile(p, s, path) => app.assign_file_to_pad(p, s, path),
            PadUiAction::PreviewCue(p, s) => app.preview_pad_in_monitor(p, s),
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
    OpenProperties(usize, usize),
    ToggleArmed(usize, usize),
    PickAudioFile(usize, usize),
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

    let (rect, resp) = ui.allocate_exact_size(size, Sense::click());
    let painter = ui.painter_at(rect);

    let is_selected_source = matches!(
        app.edit_tool,
        EditTool::Copy(Some((p, s))) | EditTool::Move(Some((p, s))) if p == page_idx && s == slot
    );
    let is_drag_hover = app.dragged_file.is_some() && resp.hovered();

    let accent = theme::rgb(pad.color);
    let bg_color = if pad.is_empty() {
        if is_drag_hover {
            theme::ACCENT_BLUE.linear_multiply(0.25)
        } else if resp.hovered() {
            theme::BG_CARD
        } else {
            theme::BG_CARD_EMPTY
        }
    } else if is_playing {
        theme::rgba(pad.color, 55)
    } else if is_paused {
        theme::rgba(pad.color, 35)
    } else if resp.hovered() {
        theme::BG_ELEVATED
    } else {
        theme::BG_CARD
    };

    let border_color = if is_drag_hover {
        theme::ACCENT_CYAN
    } else if is_selected_source {
        theme::ACCENT_AMBER
    } else if is_playing {
        accent
    } else if !pad.is_empty() && resp.hovered() {
        accent.linear_multiply(0.8)
    } else {
        theme::BORDER_SUBTLE
    };
    let border_w = if is_playing || is_drag_hover || is_selected_source {
        2.0
    } else {
        1.0_f32
    };

    painter.rect_filled(rect, CornerRadius::same(8), bg_color);

    // Top color accent bar for loaded pads
    if !pad.is_empty() {
        let strip = Rect::from_min_max(rect.min, Pos2::new(rect.max.x, rect.min.y + 4.0));
        painter.rect_filled(strip, CornerRadius::same(2), accent);
    }

    // Live progress overlay bar along bottom when playing/paused
    if let Some(tel) = telemetry {
        let span = (tel.end_ms - tel.start_ms).max(1.0);
        let frac = ((tel.position_ms - tel.start_ms) / span).clamp(0.0, 1.0) as f32;
        let prog_rect = Rect::from_min_max(
            Pos2::new(rect.left() + 2.0, rect.bottom() - 6.0),
            Pos2::new(rect.left() + 2.0 + (rect.width() - 4.0) * frac, rect.bottom() - 2.0),
        );
        painter.rect_filled(prog_rect, CornerRadius::same(2), accent);
    }

    // Vertical VU Meter on right side if enabled & pad loaded
    let meter_w = if !pad.is_empty() && app.config.show_meter_caption {
        16.0
    } else {
        0.0
    };
    if meter_w > 0.0 {
        let vu_rect = Rect::from_min_max(
            Pos2::new(rect.right() - meter_w - 6.0, rect.top() + 10.0),
            Pos2::new(rect.right() - 6.0, rect.bottom() - 10.0),
        );
        let (pl, pr) = telemetry.map(|t| (t.peak_l, t.peak_r)).unwrap_or((0.0, 0.0));
        theme::draw_vu_vertical(&painter, vu_rect, pl, pr);
    }

    // Inner content area
    let content_rect = Rect::from_min_max(
        Pos2::new(rect.left() + 10.0, rect.top() + 10.0),
        Pos2::new(rect.right() - meter_w - 12.0, rect.bottom() - 10.0),
    );

    // Top row: Pad index + Hotkey/MIDI + Routing
    painter.text(
        content_rect.left_top(),
        egui::Align2::LEFT_TOP,
        format!("#{}", slot + 1),
        egui::FontId::proportional(11.0),
        theme::TEXT_MUTED,
    );

    if !pad.is_empty() {
        let mut right_tags = Vec::new();
        if pad.solo_mode {
            right_tags.push("SOLO".to_string());
        }
        if pad.solo_safe {
            right_tags.push("SAFE".to_string());
        }
        if pad.timeline_play {
            right_tags.push("▶TL".to_string());
        }
        if pad.timeline_stop {
            right_tags.push("■TL".to_string());
        }
        if pad.midi_need_armed {
            right_tags.push(if pad.armed { "●ARM".to_string() } else { "○ARM".to_string() });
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
            if pad.solo_mode {
                theme::ACCENT_AMBER
            } else if pad.solo_safe {
                theme::ACCENT_CYAN
            } else {
                theme::TEXT_SECONDARY
            },
        );

        // Title & subtitle (BIG DISPLAY uses larger bold font!)
        let title = pad.display_title();
        let title_font_size = if pad.big_display { 19.0 } else { 14.0 };
        let title_galley = painter.layout(
            title,
            egui::FontId::proportional(title_font_size),
            Color32::WHITE,
            content_rect.width(),
        );
        painter.galley(
            Pos2::new(content_rect.left(), content_rect.top() + 18.0),
            title_galley,
            Color32::WHITE,
        );

        if !pad.sub_name.is_empty() {
            let sub_y = if pad.big_display { 44.0 } else { 38.0 };
            painter.text(
                Pos2::new(content_rect.left(), content_rect.top() + sub_y),
                egui::Align2::LEFT_TOP,
                &pad.sub_name,
                egui::FontId::proportional(11.0),
                theme::TEXT_SECONDARY,
            );
        }

        // Bottom info row: Playback mode + Loop + Remaining / Total Time
        let mut mode_str = pad.playback_mode.short_label().to_string();
        if pad.loop_mode != LoopMode::Off {
            mode_str.push_str(&format!(" · {}", pad.loop_mode.label()));
        }
        painter.text(
            content_rect.left_bottom(),
            egui::Align2::LEFT_BOTTOM,
            mode_str,
            egui::FontId::proportional(10.5),
            if is_playing {
                Color32::WHITE
            } else {
                theme::TEXT_MUTED
            },
        );

        if app.config.show_time_caption {
            let time_text = if let Some(tel) = telemetry {
                if tel.paused {
                    format!("⏸ -{}", format_time_short(tel.real_remaining_ms))
                } else {
                    format!("▶ -{}", format_time_short(tel.real_remaining_ms))
                }
            } else if let Some(dur) = clip_duration_ms {
                format_time_short(pad.real_duration_ms(dur))
            } else if matches!(clip_state, Some(ClipState::Loading)) {
                "Cargando...".to_string()
            } else if let Some(ClipState::Error(err)) = clip_state {
                format!("Error: {}", err.chars().take(18).collect::<String>())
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
        // Empty pad prompt
        let msg = if is_drag_hover {
            "⬇ Soltar audio aquí"
        } else {
            "Arrastra audio o clic\npara cargar"
        };
        painter.text(
            rect.center(),
            egui::Align2::CENTER_CENTER,
            msg,
            egui::FontId::proportional(11.5),
            if is_drag_hover {
                theme::ACCENT_CYAN
            } else {
                theme::TEXT_MUTED
            },
        );
    }

    painter.rect_stroke(
        rect,
        CornerRadius::same(8),
        Stroke::new(border_w, border_color),
        StrokeKind::Inside,
    );

    // Handle drag & drop from Sidebar
    if let Some(drag_path) = &app.dragged_file {
        if resp.hovered() && ui.input(|i| i.pointer.any_released()) && !app.live_lock {
            return Some(PadUiAction::DropFile(page_idx, slot, drag_path.clone()));
        }
    }

    // Handle mouse interaction (including Hold mode!)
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
    if !app.live_lock {
        resp.context_menu(|ui| {
            if !pad.is_empty() {
                if ui.button("🎛 Editar Onda (Waveform)").clicked() {
                    ctx_action = Some(PadUiAction::OpenEditor(page_idx, slot));
                    ui.close_menu();
                }
                if ui.button("⚙ Sound Properties (Salida, Solo, MIDI...)").clicked() {
                    ctx_action = Some(PadUiAction::OpenProperties(page_idx, slot));
                    ui.close_menu();
                }
                if pad.midi_need_armed {
                    let lbl = if pad.armed {
                        "🎯 Desarmar MIDI"
                    } else {
                        "🎯 Armar para MIDI"
                    };
                    if ui.button(lbl).clicked() {
                        ctx_action = Some(PadUiAction::ToggleArmed(page_idx, slot));
                        ui.close_menu();
                    }
                }
                if ui.button("🎧 Pre-escuchar en Monitor (Cue)").clicked() {
                    ctx_action = Some(PadUiAction::PreviewCue(page_idx, slot));
                    ui.close_menu();
                }
                ui.separator();
            }
            if ui.button("📂 Cargar / Cambiar Archivo de Audio...").clicked() {
                ctx_action = Some(PadUiAction::PickAudioFile(page_idx, slot));
                ui.close_menu();
            }
            if !pad.is_empty() {
                ui.separator();
                if ui
                    .button(RichText::new("🗑 Vaciar Pad").color(theme::ACCENT_RED))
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
