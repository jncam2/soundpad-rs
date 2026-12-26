use crate::model::config::Language;
use crate::model::pad::{
    format_clock_hms, parse_clock_hms, LoopMode, MidiChannelMode, OutputRouting, PadConfig,
    PadNextAction, PlaybackMode, PAD_PALETTE,
};
use crate::ui::app::{EditorTarget, SoundPadApp};
use crate::ui::i18n::{midi_channel_label, output_routing_label, playback_mode_label, tr};
use crate::ui::icons::{self, Icon};
use crate::ui::theme;
use chrono::Timelike;
use egui::{Color32, CornerRadius, RichText, Sense, Stroke, StrokeKind, Vec2};

/// Context snapshot passed into the reusable Sound Properties tab content.
pub struct SoundPropertiesContext<'a> {
    pub lang: Language,
    pub is_playlist: bool,
    pub outputs: &'a [String],
    pub playlist_names: &'a [String; 2],
    pub pages_summary: &'a [(String, Vec<(usize, String, bool)>)],
    pub self_pad_coords: Option<(usize, usize)>,
    pub sb_actions: &'a [String],
}

/// Reusable Sound Properties / Track Properties tab body (rendered directly inside the unified Tabbed Editor!).
#[allow(clippy::too_many_arguments)]
pub fn render_sound_properties_tab(
    ui: &mut egui::Ui,
    ctx: &SoundPropertiesContext<'_>,
    pad: &mut PadConfig,
    midi_learning: &mut bool,
    timer_start_text: &mut String,
    timer_end_enabled: &mut bool,
    timer_end_text: &mut String,
    refresh_audio_devices: &mut bool,
) {
    let lang = ctx.lang;
    let is_playlist = ctx.is_playlist;
    let outputs = ctx.outputs;
    let playlist_names = ctx.playlist_names;
    let pages_summary = ctx.pages_summary;
    let self_pad_coords = ctx.self_pad_coords;
    let sb_actions = ctx.sb_actions;

    if is_playlist {
        ui.label(
            RichText::new(tr(
                lang,
                "Ganancia, Tono y Fundidos se editan en la pestaña Edición de Onda. Salida, Ataque/Release, Cross-Fade y MIDI se configuran en Propiedades Maestras de la Playlist.",
                "Gain, Pitch & Fades live in the Waveform Editor tab. Output, Attack/Release, Cross-Fade & MIDI are configured in Master Playlist Properties.",
            ))
            .size(11.2)
            .color(theme::TEXT_MUTED),
        );
        ui.add_space(6.0);

        section_card(
            ui,
            tr(lang, "Apariencia (Texto y Color)", "Display Mode (Text & Color)"),
            |ui| {
                ui.horizontal(|ui| {
                    ui.checkbox(
                        &mut pad.big_display,
                        RichText::new(tr(lang, "TEXTO GRANDE", "BIG DISPLAY")).strong(),
                    );
                    ui.separator();
                    ui.label(tr(lang, "Tamaño:", "Size:"));
                    let mut custom_sz = pad.effective_font_size();
                    if ui
                        .add(
                            egui::DragValue::new(&mut custom_sz)
                                .range(10.0..=40.0)
                                .speed(0.5)
                                .suffix(" px"),
                        )
                        .changed()
                    {
                        pad.font_size = custom_sz;
                    }
                    if pad.font_size > 0.0 && ui.small_button("Auto").clicked() {
                        pad.font_size = 0.0;
                    }
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        let mut rgb = pad.color;
                        if ui.color_edit_button_srgb(&mut rgb).changed() {
                            pad.color = rgb;
                        }
                        ui.label("Color:");
                    });
                });
                ui.add_space(4.0);
                ui.horizontal(|ui| {
                    for c in PAD_PALETTE {
                        let selected = pad.color == c;
                        let (r, resp) =
                            ui.allocate_exact_size(Vec2::new(22.0, 18.0), Sense::click());
                        ui.painter()
                            .rect_filled(r, CornerRadius::same(4), theme::rgb(c));
                        if selected {
                            ui.painter().rect_stroke(
                                r,
                                CornerRadius::same(4),
                                Stroke::new(2.0_f32, Color32::WHITE),
                                StrokeKind::Inside,
                            );
                        }
                        if resp.clicked() {
                            pad.color = c;
                        }
                    }
                });
            },
        );

        ui.add_space(6.0);

        section_card(
            ui,
            tr(
                lang,
                "Marcadores de Fin de Bloque (Opcional)",
                "End-of-Block Markers (Optional)",
            ),
            |ui| {
                playlist_control_toggle(
                    ui,
                    &mut pad.playlist_stop_at_end,
                    tr(
                        lang,
                        "DETENER PLAYLIST AL TERMINAR ESTE TRACK",
                        "STOP PLAYLIST AT END OF TRACK",
                    ),
                    tr(
                        lang,
                        "Pausa la secuencia al finalizar este tema específico",
                        "Pauses playlist sequence when this track finishes",
                    ),
                    "STOP",
                    theme::ACCENT_RED,
                    Color32::WHITE,
                );
                ui.add_space(4.0);
                playlist_control_toggle(
                    ui,
                    &mut pad.playlist_loop_at_end,
                    tr(
                        lang,
                        "REINICIAR BLOQUE AL TERMINAR ESTE TRACK",
                        "LOOP BLOCK AT END OF TRACK",
                    ),
                    tr(
                        lang,
                        "Vuelve al primer tema del bloque actual al finalizar",
                        "Restarts from the first track of the current block",
                    ),
                    "LOOP",
                    theme::ACCENT_AMBER,
                    Color32::BLACK,
                );
            },
        );
        return;
    }

    // FULL PAD PROPERTIES (2 clean balanced columns)
    ui.columns(2, |cols| {
        // LEFT COLUMN
        section_card(
            &mut cols[0],
            tr(lang, "Tiempo de Ataque / Release", "Attack / Release Time"),
            |ui| {
                ui.columns(2, |c| {
                    c[0].vertical_centered_justified(|ui| {
                        ui.label(
                            RichText::new(tr(lang, "Ataque", "Attack"))
                                .size(11.0)
                                .color(theme::TEXT_MUTED),
                        );
                        ui.add(
                            egui::DragValue::new(&mut pad.attack_ms)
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
                            egui::DragValue::new(&mut pad.release_ms)
                                .range(1.0..=15_000.0)
                                .speed(2.0)
                                .fixed_decimals(1)
                                .suffix(" ms"),
                        );
                    });
                });
            },
        );

        cols[0].add_space(6.0);

        section_card(&mut cols[0], tr(lang, "Control MIDI", "MIDI Control"), |ui| {
            ui.horizontal(|ui| {
                ui.checkbox(
                    &mut pad.midi_enabled,
                    RichText::new(tr(lang, "Activar control MIDI", "Enable MIDI Control")).strong(),
                );
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    egui::ComboBox::from_id_salt("sp_midi_ch_mode")
                        .selected_text(midi_channel_label(lang, pad.midi_channel_mode))
                        .width(115.0)
                        .show_ui(ui, |ui| {
                            ui.selectable_value(
                                &mut pad.midi_channel_mode,
                                MidiChannelMode::Omni,
                                midi_channel_label(lang, MidiChannelMode::Omni),
                            );
                            for ch in 0u8..16 {
                                let m = MidiChannelMode::Channel(ch);
                                ui.selectable_value(
                                    &mut pad.midi_channel_mode,
                                    m,
                                    midi_channel_label(lang, m),
                                );
                            }
                        });
                    ui.label(
                        RichText::new(tr(lang, "Canal:", "Channel:"))
                            .size(11.5)
                            .color(theme::TEXT_MUTED),
                    );
                });
            });

            ui.add_space(4.0);
            ui.horizontal(|ui| {
                let code_txt = pad.midi.map(|m| m.display()).unwrap_or_else(|| {
                    tr(
                        lang,
                        "Sin asignar (pulsa Aprender)",
                        "Unassigned (click Learn)",
                    )
                    .to_string()
                });
                theme::badge(ui, &code_txt, theme::BG_DARK, theme::ACCENT_CYAN);

                let learn_btn = egui::Button::new(
                    RichText::new(if *midi_learning {
                        tr(lang, "Esperando MIDI...", "Waiting MIDI...")
                    } else {
                        tr(lang, "Aprender", "Learn")
                    })
                    .strong(),
                )
                .fill(if *midi_learning {
                    theme::ACCENT_RED
                } else {
                    theme::ACCENT_AMBER
                });
                if ui.add(learn_btn).clicked() {
                    *midi_learning = !*midi_learning;
                }
                if pad.midi.is_some()
                    && ui
                        .small_button("x")
                        .on_hover_text(tr(lang, "Borrar código MIDI", "Clear MIDI binding"))
                        .clicked()
                {
                    pad.midi = None;
                }
            });

            ui.add_space(4.0);
            ui.horizontal(|ui| {
                ui.checkbox(
                    &mut pad.midi_need_armed,
                    tr(
                        lang,
                        "Requiere armado para disparar por MIDI",
                        "Require armed state for MIDI trigger",
                    ),
                );
                if pad.midi_need_armed {
                    ui.checkbox(&mut pad.armed, tr(lang, "Armado", "Armed"));
                }
            });
        });

        cols[0].add_space(6.0);

        section_card(
            &mut cols[0],
            tr(lang, "Interacciones de Sonido", "Sound Interactions"),
            |ui| {
                ui.columns(2, |c| {
                    interaction_toggle(
                        &mut c[0],
                        &mut pad.solo_mode,
                        tr(lang, "MODO SOLO", "SOLO MODE"),
                        tr(
                            lang,
                            "Detiene otros pads (Release)",
                            "Stops other pads (Release)",
                        ),
                        "SOLO",
                        theme::ACCENT_AMBER,
                        Color32::BLACK,
                    );
                    interaction_toggle(
                        &mut c[1],
                        &mut pad.solo_safe,
                        tr(lang, "PROTEGIDO", "SOLO SAFE"),
                        tr(lang, "No se detiene con Solo", "Ignored by Solo Mode"),
                        "SAFE",
                        theme::ACCENT_BLUE,
                        Color32::WHITE,
                    );
                });
            },
        );

        cols[0].add_space(6.0);

        section_card(
            &mut cols[0],
            tr(lang, "Temporizador Programado (Reloj)", "Scheduled Clock Timer"),
            |ui| {
                ui.horizontal(|ui| {
                    ui.checkbox(
                        &mut pad.timer_enabled,
                        RichText::new(tr(
                            lang,
                            "Activar disparo programado por hora",
                            "Enable scheduled playback by clock time",
                        ))
                        .strong(),
                    );
                    if pad.timer_enabled {
                        theme::badge(ui, "TMR", theme::ACCENT_EMERALD, Color32::BLACK);
                    }
                });

                ui.add_enabled_ui(pad.timer_enabled, |ui| {
                    ui.add_space(4.0);
                    ui.horizontal(|ui| {
                        ui.label(tr(lang, "Inicio (HH:MM:SS):", "Start (HH:MM:SS):"));
                        let valid_start = parse_clock_hms(timer_start_text).is_some();
                        ui.add(
                            egui::TextEdit::singleline(timer_start_text)
                                .desired_width(78.0)
                                .font(egui::TextStyle::Monospace)
                                .text_color(if valid_start {
                                    theme::ACCENT_EMERALD
                                } else {
                                    theme::ACCENT_RED
                                }),
                        );
                        if ui
                            .small_button("+1 min")
                            .on_hover_text(tr(
                                lang,
                                "Programar 1 minuto desde la hora actual",
                                "Schedule 1 minute from current time",
                            ))
                            .clicked()
                        {
                            let now = chrono::Local::now();
                            let s = (now.hour() * 3600 + now.minute() * 60 + now.second() + 60)
                                % 86_400;
                            *timer_start_text = format_clock_hms(s);
                        }
                    });

                    ui.horizontal(|ui| {
                        ui.checkbox(
                            timer_end_enabled,
                            tr(lang, "Fin (HH:MM:SS):", "End (HH:MM:SS):"),
                        );
                        ui.add_enabled_ui(*timer_end_enabled, |ui| {
                            let valid_end = parse_clock_hms(timer_end_text).is_some();
                            ui.add(
                                egui::TextEdit::singleline(timer_end_text)
                                    .desired_width(78.0)
                                    .font(egui::TextStyle::Monospace)
                                    .text_color(if valid_end {
                                        theme::ACCENT_AMBER
                                    } else {
                                        theme::ACCENT_RED
                                    }),
                            );
                        });
                    });

                    ui.checkbox(
                        &mut pad.timer_stop_others,
                        tr(
                            lang,
                            "Detener pads y playlists activos al iniciar (con Release)",
                            "Stop active pads & playlists on start (with Release)",
                        ),
                    );
                });
            },
        );

        // RIGHT COLUMN
        section_card(
            &mut cols[1],
            tr(lang, "Modo de Reproducción y Loop", "Playback & Loop Mode"),
            |ui| {
                ui.horizontal(|ui| {
                    let mut is_loop = pad.loop_mode != LoopMode::Off;
                    if ui
                        .checkbox(&mut is_loop, tr(lang, "MODO LOOP", "LOOP MODE"))
                        .changed()
                    {
                        pad.loop_mode = if is_loop {
                            LoopMode::Infinite
                        } else {
                            LoopMode::Off
                        };
                    }
                    if is_loop {
                        let lbl = pad.loop_mode.label();
                        egui::ComboBox::from_id_salt("sp_loop_cnt")
                            .selected_text(lbl)
                            .width(86.0)
                            .show_ui(ui, |ui| {
                                ui.selectable_value(
                                    &mut pad.loop_mode,
                                    LoopMode::Infinite,
                                    "LOOP ∞",
                                );
                                for n in [2u32, 3, 4, 8] {
                                    ui.selectable_value(
                                        &mut pad.loop_mode,
                                        LoopMode::Count(n),
                                        format!("LOOP ×{}", n),
                                    );
                                }
                            });
                    }

                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        egui::ComboBox::from_id_salt("sp_pb_mode")
                            .selected_text(playback_mode_label(lang, pad.playback_mode))
                            .width(175.0)
                            .show_ui(ui, |ui| {
                                for m in PlaybackMode::ALL {
                                    ui.selectable_value(
                                        &mut pad.playback_mode,
                                        m,
                                        playback_mode_label(lang, m),
                                    );
                                }
                            });
                    });
                });
            },
        );

        cols[1].add_space(6.0);

        section_card(
            &mut cols[1],
            tr(
                lang,
                "Playlists y Siguiente (A Continuación)",
                "Playlists & Next Action",
            ),
            |ui| {
                ui.columns(2, |c| {
                    interaction_toggle(
                        &mut c[0],
                        &mut pad.timeline_play,
                        tr(lang, "INICIAR PLAYLIST", "PLAYLIST PLAY"),
                        if pad.playlist_play_on_end {
                            tr(lang, "Inicia al terminar pad", "Starts when pad ends")
                        } else {
                            tr(lang, "Inicia al disparar pad", "Starts on pad trigger")
                        },
                        "PLAY",
                        theme::ACCENT_EMERALD,
                        Color32::WHITE,
                    );
                    interaction_toggle(
                        &mut c[1],
                        &mut pad.timeline_stop,
                        tr(lang, "DETENER PLAYLIST", "PLAYLIST STOP"),
                        tr(
                            lang,
                            "Detiene playlists (Release)",
                            "Stops playlists (Release)",
                        ),
                        "STOP",
                        theme::ACCENT_RED,
                        Color32::WHITE,
                    );
                });

                if pad.timeline_play {
                    ui.add_space(4.0);
                    ui.horizontal(|ui| {
                        ui.label(
                            RichText::new(tr(lang, "Destino:", "Target:"))
                                .size(11.0)
                                .color(theme::TEXT_MUTED),
                        );
                        egui::ComboBox::from_id_salt("sp_pl_play_target")
                            .selected_text(
                                &playlist_names[(pad.playlist_play_target as usize).min(1)],
                            )
                            .width(105.0)
                            .show_ui(ui, |ui| {
                                ui.selectable_value(
                                    &mut pad.playlist_play_target,
                                    0,
                                    &playlist_names[0],
                                );
                                ui.selectable_value(
                                    &mut pad.playlist_play_target,
                                    1,
                                    &playlist_names[1],
                                );
                            });

                        ui.label(
                            RichText::new(tr(lang, "Cuándo:", "When:"))
                                .size(11.0)
                                .color(theme::TEXT_MUTED),
                        );
                        egui::ComboBox::from_id_salt("sp_pl_play_when")
                            .selected_text(if pad.playlist_play_on_end {
                                tr(lang, "Al terminar pad", "When pad ends")
                            } else {
                                tr(lang, "Al iniciar pad", "When pad starts")
                            })
                            .width(115.0)
                            .show_ui(ui, |ui| {
                                ui.selectable_value(
                                    &mut pad.playlist_play_on_end,
                                    true,
                                    tr(lang, "Al terminar pad", "When pad ends"),
                                );
                                ui.selectable_value(
                                    &mut pad.playlist_play_on_end,
                                    false,
                                    tr(lang, "Al iniciar pad", "When pad starts"),
                                );
                            });
                    });
                }

                ui.add_space(5.0);
                ui.separator();
                ui.add_space(4.0);

                let is_looping = pad.loop_mode != LoopMode::Off;
                ui.horizontal(|ui| {
                    ui.label(
                        RichText::new(tr(
                            lang,
                            "A continuación (al terminar este pad):",
                            "Next action (when this pad ends):",
                        ))
                        .size(11.5)
                        .strong()
                        .color(if is_looping {
                            theme::TEXT_MUTED
                        } else {
                            theme::ACCENT_CYAN
                        }),
                    );
                    if is_looping {
                        theme::badge(
                            ui,
                            tr(lang, "Requiere LOOP OFF", "Requires LOOP OFF"),
                            theme::BG_CARD,
                            theme::ACCENT_AMBER,
                        );
                    }
                });

                ui.add_enabled_ui(!is_looping, |ui| {
                    ui.add_space(3.0);
                    let current_kind_lbl = match pad.next_on_end {
                        PadNextAction::None => tr(lang, "Ninguno", "None").to_string(),
                        PadNextAction::PlayPad { .. } => {
                            tr(lang, "Reproducir otro Pad", "Play another Pad").to_string()
                        }
                        PadNextAction::PlayPlaylist(0) => {
                            format!("{} {}", tr(lang, "Reproducir", "Play"), playlist_names[0])
                        }
                        PadNextAction::PlayPlaylist(_) => {
                            format!("{} {}", tr(lang, "Reproducir", "Play"), playlist_names[1])
                        }
                    };
                    ui.horizontal(|ui| {
                        ui.label(
                            RichText::new(tr(lang, "Acción:", "Action:"))
                                .size(11.0)
                                .color(theme::TEXT_MUTED),
                        );
                        egui::ComboBox::from_id_salt("sp_next_on_end_kind")
                            .selected_text(current_kind_lbl)
                            .width(210.0)
                            .show_ui(ui, |ui| {
                                if ui
                                    .selectable_label(
                                        matches!(pad.next_on_end, PadNextAction::None),
                                        tr(lang, "Ninguno", "None"),
                                    )
                                    .clicked()
                                {
                                    pad.next_on_end = PadNextAction::None;
                                }
                                if ui
                                    .selectable_label(
                                        matches!(pad.next_on_end, PadNextAction::PlayPad { .. }),
                                        tr(lang, "Reproducir otro Pad", "Play another Pad"),
                                    )
                                    .clicked()
                                {
                                    if !matches!(pad.next_on_end, PadNextAction::PlayPad { .. }) {
                                        let def_page = self_pad_coords
                                            .map(|(p, _)| p)
                                            .unwrap_or(0)
                                            .min(pages_summary.len().saturating_sub(1));
                                        let def_slot = pages_summary
                                            .get(def_page)
                                            .and_then(|(_, pads)| {
                                                pads.iter()
                                                    .find(|(s, _, loaded)| {
                                                        *loaded
                                                            && self_pad_coords
                                                                != Some((def_page, *s))
                                                    })
                                                    .or_else(|| {
                                                        pads.iter().find(|(s, _, _)| {
                                                            self_pad_coords != Some((def_page, *s))
                                                        })
                                                    })
                                                    .map(|(s, _, _)| *s)
                                            })
                                            .unwrap_or(0);
                                        pad.next_on_end = PadNextAction::PlayPad {
                                            page: def_page,
                                            slot: def_slot,
                                        };
                                    }
                                }
                                for pl_i in 0..2 {
                                    if ui
                                        .selectable_label(
                                            pad.next_on_end == PadNextAction::PlayPlaylist(pl_i),
                                            format!(
                                                "{} {}",
                                                tr(lang, "Reproducir", "Play"),
                                                playlist_names[pl_i]
                                            ),
                                        )
                                        .clicked()
                                    {
                                        pad.next_on_end = PadNextAction::PlayPlaylist(pl_i);
                                    }
                                }
                            });
                    });

                    if let PadNextAction::PlayPad { mut page, mut slot } = pad.next_on_end {
                        if page >= pages_summary.len() {
                            page = 0;
                        }
                        let max_slot = pages_summary
                            .get(page)
                            .map(|(_, pads)| pads.len().saturating_sub(1))
                            .unwrap_or(0);
                        if slot > max_slot {
                            slot = 0;
                        }
                        ui.add_space(4.0);
                        ui.horizontal(|ui| {
                            ui.label(
                                RichText::new(tr(lang, "Página:", "Page:"))
                                    .size(11.0)
                                    .color(theme::TEXT_MUTED),
                            );
                            let page_name = pages_summary
                                .get(page)
                                .map(|(n, _)| n.as_str())
                                .unwrap_or("Page A");
                            egui::ComboBox::from_id_salt("sp_next_pad_page")
                                .selected_text(page_name)
                                .width(96.0)
                                .show_ui(ui, |ui| {
                                    for (pi, (pn, pads)) in pages_summary.iter().enumerate() {
                                        if ui.selectable_label(pi == page, pn).clicked() {
                                            page = pi;
                                            slot = pads
                                                .iter()
                                                .find(|(s, _, loaded)| {
                                                    *loaded && self_pad_coords != Some((pi, *s))
                                                })
                                                .map(|(s, _, _)| *s)
                                                .unwrap_or(0);
                                        }
                                    }
                                });

                            ui.label(RichText::new("Pad:").size(11.0).color(theme::TEXT_MUTED));
                            let empty_lbl = tr(lang, "Vacío", "Empty");
                            let cur_pad_label = pages_summary
                                .get(page)
                                .and_then(|(_, pads)| pads.get(slot))
                                .map(|(s, title, loaded)| {
                                    if *loaded {
                                        let short: String = title.chars().take(18).collect();
                                        format!("#{} {}", s + 1, short)
                                    } else {
                                        format!("#{} ({})", s + 1, empty_lbl)
                                    }
                                })
                                .unwrap_or_else(|| format!("#{}", slot + 1));
                            egui::ComboBox::from_id_salt("sp_next_pad_slot")
                                .selected_text(cur_pad_label)
                                .width(145.0)
                                .show_ui(ui, |ui| {
                                    if let Some((_, pads)) = pages_summary.get(page) {
                                        for (si, title, loaded) in pads {
                                            let is_self = self_pad_coords == Some((page, *si));
                                            let lbl = if is_self {
                                                format!(
                                                    "#{} ({})",
                                                    si + 1,
                                                    tr(lang, "Este mismo pad", "This pad")
                                                )
                                            } else if *loaded {
                                                let short: String =
                                                    title.chars().take(22).collect();
                                                format!("#{} — {}", si + 1, short)
                                            } else {
                                                format!("#{} — ({})", si + 1, empty_lbl)
                                            };
                                            ui.add_enabled_ui(!is_self, |ui| {
                                                if ui
                                                    .selectable_label(*si == slot, lbl)
                                                    .clicked()
                                                {
                                                    slot = *si;
                                                }
                                            });
                                        }
                                    }
                                });
                        });
                        pad.next_on_end = PadNextAction::PlayPad { page, slot };
                    }
                });
            },
        );

        cols[1].add_space(6.0);

        section_card(
            &mut cols[1],
            tr(
                lang,
                "Apariencia (Texto, Imagen y Color)",
                "Display Mode (Text, Image & Color)",
            ),
            |ui| {
                ui.horizontal(|ui| {
                    ui.checkbox(
                        &mut pad.big_display,
                        RichText::new(tr(lang, "TEXTO GRANDE", "BIG DISPLAY")).strong(),
                    );
                    ui.separator();
                    ui.label(
                        RichText::new(tr(lang, "Texto:", "Size:"))
                            .size(11.5)
                            .color(theme::TEXT_MUTED),
                    );
                    let mut custom_sz = pad.effective_font_size();
                    if ui
                        .add(
                            egui::DragValue::new(&mut custom_sz)
                                .range(10.0..=40.0)
                                .speed(0.5)
                                .suffix(" px"),
                        )
                        .changed()
                    {
                        pad.font_size = custom_sz;
                    }
                    if pad.font_size > 0.0 && ui.small_button("Auto").clicked() {
                        pad.font_size = 0.0;
                    }
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        let mut rgb = pad.color;
                        if ui.color_edit_button_srgb(&mut rgb).changed() {
                            pad.color = rgb;
                        }
                        ui.label(
                            RichText::new("Color:")
                                .size(11.5)
                                .color(theme::TEXT_MUTED),
                        );
                    });
                });
                ui.add_space(4.0);
                ui.horizontal(|ui| {
                    for c in PAD_PALETTE {
                        let selected = pad.color == c;
                        let (r, resp) =
                            ui.allocate_exact_size(Vec2::new(22.0, 18.0), Sense::click());
                        ui.painter()
                            .rect_filled(r, CornerRadius::same(4), theme::rgb(c));
                        if selected {
                            ui.painter().rect_stroke(
                                r,
                                CornerRadius::same(4),
                                Stroke::new(2.0_f32, Color32::WHITE),
                                StrokeKind::Inside,
                            );
                        }
                        if resp.clicked() {
                            pad.color = c;
                        }
                    }
                });
                ui.add_space(4.0);
                ui.horizontal(|ui| {
                    if icons::icon_label_btn(
                        ui,
                        Icon::Image,
                        tr(lang, "Imagen...", "Image..."),
                        theme::BG_CARD,
                        Color32::WHITE,
                    )
                    .clicked()
                    {
                        if let Some(img) = rfd::FileDialog::new()
                            .add_filter(
                                tr(lang, "Imágenes", "Images"),
                                &["png", "jpg", "jpeg", "webp"],
                            )
                            .pick_file()
                        {
                            pad.image_path = Some(img);
                        }
                    }
                    if let Some(p) = &pad.image_path {
                        let full_name = p
                            .file_name()
                            .and_then(|s| s.to_str())
                            .unwrap_or("imagen")
                            .to_string();
                        let short_name = if full_name.chars().count() > 24 {
                            format!("{}...", full_name.chars().take(21).collect::<String>())
                        } else {
                            full_name.clone()
                        };
                        ui.label(
                            RichText::new(short_name)
                                .size(11.0)
                                .color(theme::ACCENT_CYAN),
                        )
                        .on_hover_text(full_name);
                        if ui.small_button(tr(lang, "Quitar", "Remove")).clicked() {
                            pad.image_path = None;
                        }
                    }
                });
            },
        );

        cols[1].add_space(6.0);

        section_card(
            &mut cols[1],
            tr(
                lang,
                "Salida de Audio de este Pad (Ruteo)",
                "Pad Audio Output (Routing)",
            ),
            |ui| {
                ui.horizontal(|ui| {
                    ui.label(tr(lang, "Salida directa:", "Direct output:"));
                    let use_bus_lbl = tr(
                        lang,
                        "Usar Bus (Principal / Monitor / Aux)",
                        "Use Bus (Main / Monitor / Aux)",
                    );
                    let sel_dev = pad.output_device.as_deref().unwrap_or(use_bus_lbl);
                    egui::ComboBox::from_id_salt("sp_track_device")
                        .selected_text(sel_dev)
                        .width(220.0)
                        .show_ui(ui, |ui| {
                            if ui
                                .selectable_label(pad.output_device.is_none(), use_bus_lbl)
                                .clicked()
                            {
                                pad.output_device = None;
                            }
                            for dev in outputs {
                                if ui
                                    .selectable_label(
                                        pad.output_device.as_deref() == Some(dev.as_str()),
                                        dev,
                                    )
                                    .clicked()
                                {
                                    pad.output_device = Some(dev.clone());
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
                            "Refrescar salidas de audio",
                            "Refresh audio outputs",
                        ),
                    )
                    .clicked()
                    {
                        *refresh_audio_devices = true;
                    }
                });

                ui.horizontal(|ui| {
                    ui.add_enabled_ui(pad.output_device.is_none(), |ui| {
                        ui.label("Bus:");
                        egui::ComboBox::from_id_salt("sp_bus_route")
                            .selected_text(output_routing_label(lang, pad.routing))
                            .width(135.0)
                            .show_ui(ui, |ui| {
                                for r in OutputRouting::ALL {
                                    ui.selectable_value(
                                        &mut pad.routing,
                                        r,
                                        output_routing_label(lang, r),
                                    );
                                }
                            });
                    });

                    ui.label(tr(lang, "Canales:", "Channels:"));
                    let pair_label = |p: u8| match p {
                        0 => "Ch 1-2",
                        1 => "Ch 3-4",
                        2 => "Ch 5-6",
                        _ => "Ch 7-8",
                    };
                    egui::ComboBox::from_id_salt("sp_ch_pair")
                        .selected_text(pair_label(pad.output_channel_pair))
                        .width(82.0)
                        .show_ui(ui, |ui| {
                            for p in 0u8..4 {
                                ui.selectable_value(
                                    &mut pad.output_channel_pair,
                                    p,
                                    pair_label(p),
                                );
                            }
                        });
                });

                ui.checkbox(
                    &mut pad.monitoring_enabled,
                    tr(
                        lang,
                        "Enviar copia a Monitor (Cue)",
                        "Send copy to Monitor (Cue)",
                    ),
                );
            },
        );

        cols[1].add_space(6.0);

        section_card(
            &mut cols[1],
            tr(
                lang,
                "Streamer.bot (Disparar Acciones)",
                "Streamer.bot (Trigger Actions)",
            ),
            |ui| {
                let none_lbl = tr(lang, "Ninguna", "None");
                for (salt, row_lbl, field) in [
                    (
                        "sp_sb_start",
                        tr(lang, "Al iniciar pad:", "On pad start:"),
                        &mut pad.sb_action_on_start,
                    ),
                    (
                        "sp_sb_end",
                        tr(lang, "Al terminar pad:", "On pad end:"),
                        &mut pad.sb_action_on_end,
                    ),
                ] {
                    ui.horizontal(|ui| {
                        ui.label(
                            RichText::new(row_lbl)
                                .size(11.0)
                                .color(theme::TEXT_MUTED),
                        );
                        if !sb_actions.is_empty() {
                            let sel = field.as_deref().unwrap_or(none_lbl);
                            egui::ComboBox::from_id_salt(salt)
                                .selected_text(sel)
                                .width(210.0)
                                .show_ui(ui, |ui| {
                                    if ui.selectable_label(field.is_none(), none_lbl).clicked() {
                                        *field = None;
                                    }
                                    for act in sb_actions {
                                        if ui
                                            .selectable_label(
                                                field.as_deref() == Some(act.as_str()),
                                                act,
                                            )
                                            .clicked()
                                        {
                                            *field = Some(act.clone());
                                        }
                                    }
                                });
                        } else {
                            let mut txt = field.clone().unwrap_or_default();
                            if ui
                                .add(
                                    egui::TextEdit::singleline(&mut txt)
                                        .hint_text(tr(
                                            lang,
                                            "Nombre de acción en Streamer.bot",
                                            "Streamer.bot Action name",
                                        ))
                                        .desired_width(215.0),
                                )
                                .changed()
                            {
                                let trimmed = txt.trim().to_string();
                                *field = if trimmed.is_empty() {
                                    None
                                } else {
                                    Some(trimmed)
                                };
                            }
                        }
                        if field.is_some() && ui.small_button("x").clicked() {
                            *field = None;
                        }
                    });
                }
            },
        );
    });
}

#[allow(dead_code)]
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
    pub timer_start_text: String,
    pub timer_end_enabled: bool,
    pub timer_end_text: String,
}

impl SoundPropertiesState {
    #[allow(dead_code)]
    pub fn new(origin: PropertiesOrigin, mut pad: PadConfig) -> Self {
        if pad.next_on_end == PadNextAction::None && pad.timeline_play && pad.playlist_play_on_end {
            pad.next_on_end =
                PadNextAction::PlayPlaylist((pad.playlist_play_target as usize).min(1));
        }
        let now = chrono::Local::now();
        let default_start = (now.hour() * 3600 + now.minute() * 60 + 60) % 86_400;
        let timer_start_text = pad
            .timer_start_secs
            .map(format_clock_hms)
            .unwrap_or_else(|| format_clock_hms(default_start));
        let timer_end_enabled = pad.timer_end_secs.is_some();
        let timer_end_text = pad
            .timer_end_secs
            .map(format_clock_hms)
            .unwrap_or_else(|| format_clock_hms((default_start + 300) % 86_400));
        Self {
            origin,
            pad,
            midi_learning: false,
            timer_start_text,
            timer_end_enabled,
            timer_end_text,
        }
    }
}

pub fn show_sound_properties_modal(app: &mut SoundPadApp, ctx: &egui::Context) {
    let Some(mut state) = app.sound_properties.take() else {
        return;
    };

    let lang = app.lang();
    let is_playlist = state.origin.is_playlist();
    let outputs = app.audio.available_outputs.clone();
    let sb_actions: Vec<String> = app
        .streamerbot
        .actions
        .iter()
        .map(|a| a.name.clone())
        .collect();
    let playlist_names: [String; 2] = [
        app.project.playlists[0].name.clone(),
        app.project.playlists[1].name.clone(),
    ];
    let pages_summary: Vec<(String, Vec<(usize, String, bool)>)> = app
        .project
        .pages
        .iter()
        .map(|pg| {
            let pads = pg
                .pads
                .iter()
                .enumerate()
                .map(|(idx, p)| (idx, p.display_title(), !p.is_empty()))
                .collect();
            (pg.name.clone(), pads)
        })
        .collect();
    let self_pad_coords: Option<(usize, usize)> = match state.origin {
        PropertiesOrigin::Direct(EditorTarget::Pad { page, slot }) => Some((page, slot)),
        PropertiesOrigin::FromPadEditor { is_playlist: false } => {
            app.pad_editor.as_ref().and_then(|ed| match ed.target {
                EditorTarget::Pad { page, slot } => Some((page, slot)),
                _ => None,
            })
        }
        _ => None,
    };

    let mut save_clicked = false;
    let mut cancel_clicked = false;
    let mut refresh_audio_devices = false;

    let kind_lbl = if is_playlist {
        tr(lang, "Propiedades del Track", "Track Properties")
    } else {
        tr(lang, "Propiedades del Sonido", "Sound Properties")
    };
    let viewport_id = egui::ViewportId::from_hash_of("sound_properties_viewport");
    // Sized so ALL options fit cleanly on screen without scrolling on desktop displays,
    // and auto-clamped gracefully on smaller monitors!
    let (ideal, min_sz) = if is_playlist {
        ([520.0, 380.0], [440.0, 320.0])
    } else {
        ([900.0, 745.0], [740.0, 520.0])
    };
    let size = theme::compute_fit_popup_size(ctx, ideal, min_sz);
    let mut builder = egui::ViewportBuilder::default()
        .with_title(format!("{} — {}", kind_lbl, state.pad.display_title()))
        .with_icon(theme::app_icon())
        .with_inner_size(size)
        .with_min_inner_size(min_sz);
    if let Some(init_pos) = app.take_initial_popup_pos(ctx, "sound_properties", size) {
        builder = builder.with_position(init_pos);
    }

    let mut new_pos: Option<[f32; 2]> = None;
    ctx.show_viewport_immediate(viewport_id, builder, |vp_ctx, _class| {
        if let Some(r) = vp_ctx.input(|i| i.viewport().outer_rect) {
            new_pos = Some([r.left(), r.top()]);
        }
        if vp_ctx.input(|i| i.viewport().close_requested()) {
            cancel_clicked = true;
        }
        // Keyboard shortcuts: Esc = Cancel, Enter = Ok (Apply Properties!)
        if vp_ctx.input(|i| i.key_pressed(egui::Key::Escape)) {
            cancel_clicked = true;
        }
        if vp_ctx.input(|i| i.key_pressed(egui::Key::Enter)) {
            save_clicked = true;
        }

        // Fixed, ALWAYS-VISIBLE centered footer with Ok and Cancel!
        egui::TopBottomPanel::bottom("sp_footer_panel")
            .exact_height(50.0)
            .frame(
                egui::Frame::NONE
                    .fill(theme::BG_DARK)
                    .inner_margin(egui::Margin::symmetric(14, 9))
                    .stroke(Stroke::new(1.0_f32, theme::BORDER_SUBTLE)),
            )
            .show(vp_ctx, |ui| {
                ui.vertical_centered(|ui| {
                    ui.horizontal(|ui| {
                        let total_btns_w = 320.0;
                        let left_pad = ((ui.available_width() - total_btns_w) * 0.5).max(0.0);
                        ui.add_space(left_pad);

                        if ui
                            .add(
                                egui::Button::new(
                                    icons::bold_text(
                                        tr(lang, "Aceptar — Aplicar", "Ok — Apply Properties"),
                                        13.0,
                                    )
                                    .color(Color32::WHITE),
                                )
                                .fill(theme::ACCENT_EMERALD)
                                .min_size(Vec2::new(190.0, 32.0)),
                            )
                            .clicked()
                        {
                            save_clicked = true;
                        }
                        ui.add_space(10.0);
                        if ui
                            .add(
                                egui::Button::new(tr(lang, "Cancelar", "Cancel"))
                                    .min_size(Vec2::new(120.0, 32.0)),
                            )
                            .clicked()
                        {
                            cancel_clicked = true;
                        }
                    });
                });
            });

        egui::CentralPanel::default()
            .frame(
                egui::Frame::NONE
                    .fill(theme::BG_PANEL)
                    .inner_margin(egui::Margin::same(12)),
            )
            .show(vp_ctx, |ui| {
                egui::ScrollArea::vertical().show(ui, |ui| {
                    if is_playlist {
                        // SLIM NON-REDUNDANT TRACK PROPERTIES FOR PLAYLIST ITEMS
                        // (Gain, Pitch & Fades -> Waveform Editor; Output, Attack/Release, Crossfade & MIDI -> Master Playlist Properties)
                        ui.label(
                            RichText::new(tr(
                                lang,
                                "Ganancia, Tono y Fundidos se editan en el Editor de Onda. Salida, Ataque/Release, Cross-Fade y MIDI se configuran en Propiedades Maestras de la Playlist.",
                                "Gain, Pitch & Fades live in the Waveform Editor. Output, Attack/Release, Cross-Fade & MIDI are configured in Master Playlist Properties.",
                            ))
                            .size(11.2)
                            .color(theme::TEXT_MUTED),
                        );
                        ui.add_space(6.0);

                        // 1. Display Mode
                        section_card(
                            ui,
                            tr(lang, "Apariencia (Texto y Color)", "Display Mode (Text & Color)"),
                            |ui| {
                                ui.horizontal(|ui| {
                                    ui.checkbox(
                                        &mut state.pad.big_display,
                                        RichText::new(tr(lang, "TEXTO GRANDE", "BIG DISPLAY"))
                                            .strong(),
                                    );
                                    ui.separator();
                                    ui.label(tr(lang, "Tamaño:", "Size:"));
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
                                    if state.pad.font_size > 0.0
                                        && ui.small_button("Auto").clicked()
                                    {
                                        state.pad.font_size = 0.0;
                                    }
                                    ui.with_layout(
                                        egui::Layout::right_to_left(egui::Align::Center),
                                        |ui| {
                                            let mut rgb = state.pad.color;
                                            if ui.color_edit_button_srgb(&mut rgb).changed() {
                                                state.pad.color = rgb;
                                            }
                                            ui.label(tr(lang, "Color:", "Color:"));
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
                                        ui.painter()
                                            .rect_filled(r, CornerRadius::same(4), theme::rgb(c));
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
                            },
                        );

                        ui.add_space(6.0);

                        // 2. Per-track block cue markers
                        section_card(
                            ui,
                            tr(lang, "Marcadores de Fin de Bloque (Opcional)", "End-of-Block Markers (Optional)"),
                            |ui| {
                                playlist_control_toggle(
                                    ui,
                                    &mut state.pad.playlist_stop_at_end,
                                    tr(
                                        lang,
                                        "DETENER PLAYLIST AL TERMINAR ESTE TRACK",
                                        "STOP PLAYLIST AT END OF TRACK",
                                    ),
                                    tr(
                                        lang,
                                        "Pausa la secuencia al finalizar este tema específico",
                                        "Pauses playlist sequence when this track finishes",
                                    ),
                                    "STOP",
                                    theme::ACCENT_RED,
                                    Color32::WHITE,
                                );
                                ui.add_space(4.0);
                                playlist_control_toggle(
                                    ui,
                                    &mut state.pad.playlist_loop_at_end,
                                    tr(
                                        lang,
                                        "REINICIAR BLOQUE AL TERMINAR ESTE TRACK",
                                        "LOOP BLOCK AT END OF TRACK",
                                    ),
                                    tr(
                                        lang,
                                        "Vuelve al primer tema del bloque actual al finalizar",
                                        "Restarts from the first track of the current block",
                                    ),
                                    "LOOP",
                                    theme::ACCENT_AMBER,
                                    Color32::BLACK,
                                );
                            },
                        );
                    } else {
                        // FULL DEDUPLICATED PAD PROPERTIES (2 balanced columns — ZERO Gain/Pitch/Fades/Ch1-8!)
                        ui.columns(2, |cols| {
                            // ==================== LEFT COLUMN ====================
                            section_card(
                                &mut cols[0],
                                tr(lang, "Tiempo de Ataque / Release", "Attack / Release Time"),
                                |ui| {
                                    ui.columns(2, |c| {
                                        c[0].vertical_centered_justified(|ui| {
                                            ui.label(
                                                RichText::new(tr(lang, "Ataque", "Attack"))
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
                                },
                            );

                            cols[0].add_space(6.0);

                            section_card(
                                &mut cols[0],
                                tr(lang, "Control MIDI", "MIDI Control"),
                                |ui| {
                                    ui.horizontal(|ui| {
                                        ui.checkbox(
                                            &mut state.pad.midi_enabled,
                                            RichText::new(tr(
                                                lang,
                                                "Activar control MIDI",
                                                "Enable MIDI Control",
                                            ))
                                            .strong(),
                                        );
                                        ui.with_layout(
                                            egui::Layout::right_to_left(egui::Align::Center),
                                            |ui| {
                                                egui::ComboBox::from_id_salt("sp_midi_ch_mode")
                                                    .selected_text(midi_channel_label(
                                                        lang,
                                                        state.pad.midi_channel_mode,
                                                    ))
                                                    .width(115.0)
                                                    .show_ui(ui, |ui| {
                                                        ui.selectable_value(
                                                            &mut state.pad.midi_channel_mode,
                                                            MidiChannelMode::Omni,
                                                            midi_channel_label(
                                                                lang,
                                                                MidiChannelMode::Omni,
                                                            ),
                                                        );
                                                        for ch in 0u8..16 {
                                                            let m = MidiChannelMode::Channel(ch);
                                                            ui.selectable_value(
                                                                &mut state.pad.midi_channel_mode,
                                                                m,
                                                                midi_channel_label(lang, m),
                                                            );
                                                        }
                                                    });
                                                ui.label(
                                                    RichText::new(tr(lang, "Canal:", "Channel:"))
                                                        .size(11.5)
                                                        .color(theme::TEXT_MUTED),
                                                );
                                            },
                                        );
                                    });

                                    ui.add_space(4.0);
                                    ui.horizontal(|ui| {
                                        let code_txt = state.pad.midi.map(|m| m.display()).unwrap_or_else(
                                            || {
                                                tr(
                                                    lang,
                                                    "Sin asignar (pulsa Aprender)",
                                                    "Unassigned (click Learn)",
                                                )
                                                .to_string()
                                            },
                                        );
                                        theme::badge(
                                            ui,
                                            &code_txt,
                                            theme::BG_DARK,
                                            theme::ACCENT_CYAN,
                                        );

                                        let learn_btn = egui::Button::new(
                                            RichText::new(if state.midi_learning {
                                                tr(lang, "Esperando MIDI...", "Waiting MIDI...")
                                            } else {
                                                tr(lang, "Aprender", "Learn")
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
                                                .small_button("x")
                                                .on_hover_text(tr(
                                                    lang,
                                                    "Borrar código MIDI",
                                                    "Clear MIDI binding",
                                                ))
                                                .clicked()
                                        {
                                            state.pad.midi = None;
                                        }
                                    });

                                    ui.add_space(4.0);
                                    ui.horizontal(|ui| {
                                        ui.checkbox(
                                            &mut state.pad.midi_need_armed,
                                            tr(
                                                lang,
                                                "Requiere armado para disparar por MIDI",
                                                "Require armed state for MIDI trigger",
                                            ),
                                        );
                                        if state.pad.midi_need_armed {
                                            ui.checkbox(
                                                &mut state.pad.armed,
                                                tr(lang, "Armado", "Armed"),
                                            );
                                        }
                                    });
                                },
                            );

                            cols[0].add_space(6.0);

                            section_card(
                                &mut cols[0],
                                tr(lang, "Interacciones de Sonido", "Sound Interactions"),
                                |ui| {
                                    ui.columns(2, |c| {
                                        interaction_toggle(
                                            &mut c[0],
                                            &mut state.pad.solo_mode,
                                            tr(lang, "MODO SOLO", "SOLO MODE"),
                                            tr(
                                                lang,
                                                "Detiene otros pads (Release)",
                                                "Stops other pads (Release)",
                                            ),
                                            "SOLO",
                                            theme::ACCENT_AMBER,
                                            Color32::BLACK,
                                        );
                                        interaction_toggle(
                                            &mut c[1],
                                            &mut state.pad.solo_safe,
                                            tr(lang, "PROTEGIDO", "SOLO SAFE"),
                                            tr(
                                                lang,
                                                "No se detiene con Solo",
                                                "Ignored by Solo Mode",
                                            ),
                                            "SAFE",
                                            theme::ACCENT_BLUE,
                                            Color32::WHITE,
                                        );
                                    });
                                },
                            );

                            cols[0].add_space(6.0);

                            // Clock Timer (Schedule by Time of Day)
                            section_card(
                                &mut cols[0],
                                tr(lang, "Temporizador Programado (Reloj)", "Scheduled Clock Timer"),
                                |ui| {
                                    ui.horizontal(|ui| {
                                        ui.checkbox(
                                            &mut state.pad.timer_enabled,
                                            RichText::new(tr(
                                                lang,
                                                "Activar disparo programado por hora",
                                                "Enable scheduled playback by clock time",
                                            ))
                                            .strong(),
                                        );
                                        if state.pad.timer_enabled {
                                            theme::badge(
                                                ui,
                                                "TMR",
                                                theme::ACCENT_EMERALD,
                                                Color32::BLACK,
                                            );
                                        }
                                    });

                                    ui.add_enabled_ui(state.pad.timer_enabled, |ui| {
                                        ui.add_space(4.0);
                                        ui.horizontal(|ui| {
                                            ui.label(tr(
                                                lang,
                                                "Inicio (HH:MM:SS):",
                                                "Start (HH:MM:SS):",
                                            ));
                                            let valid_start =
                                                parse_clock_hms(&state.timer_start_text).is_some();
                                            ui.add(
                                                egui::TextEdit::singleline(
                                                    &mut state.timer_start_text,
                                                )
                                                .desired_width(78.0)
                                                .font(egui::TextStyle::Monospace)
                                                .text_color(if valid_start {
                                                    theme::ACCENT_EMERALD
                                                } else {
                                                    theme::ACCENT_RED
                                                }),
                                            );
                                            if ui
                                                .small_button("+1 min")
                                                .on_hover_text(tr(
                                                    lang,
                                                    "Programar 1 minuto desde la hora actual",
                                                    "Schedule 1 minute from current time",
                                                ))
                                                .clicked()
                                            {
                                                let now = chrono::Local::now();
                                                let s = (now.hour() * 3600
                                                    + now.minute() * 60
                                                    + now.second()
                                                    + 60)
                                                    % 86_400;
                                                state.timer_start_text = format_clock_hms(s);
                                            }
                                        });

                                        ui.horizontal(|ui| {
                                            ui.checkbox(
                                                &mut state.timer_end_enabled,
                                                tr(lang, "Fin (HH:MM:SS):", "End (HH:MM:SS):"),
                                            );
                                            ui.add_enabled_ui(state.timer_end_enabled, |ui| {
                                                let valid_end =
                                                    parse_clock_hms(&state.timer_end_text)
                                                        .is_some();
                                                ui.add(
                                                    egui::TextEdit::singleline(
                                                        &mut state.timer_end_text,
                                                    )
                                                    .desired_width(78.0)
                                                    .font(egui::TextStyle::Monospace)
                                                    .text_color(if valid_end {
                                                        theme::ACCENT_AMBER
                                                    } else {
                                                        theme::ACCENT_RED
                                                    }),
                                                );
                                            });
                                        });

                                        ui.checkbox(
                                            &mut state.pad.timer_stop_others,
                                            tr(
                                                lang,
                                                "Detener pads y playlists activos al iniciar (con Release)",
                                                "Stop active pads & playlists on start (with Release)",
                                            ),
                                        );
                                    });
                                },
                            );

                            // ==================== RIGHT COLUMN ====================
                            section_card(
                                &mut cols[1],
                                tr(lang, "Modo de Reproducción y Loop", "Playback & Loop Mode"),
                                |ui| {
                                    ui.horizontal(|ui| {
                                        let mut is_loop = state.pad.loop_mode != LoopMode::Off;
                                        if ui
                                            .checkbox(
                                                &mut is_loop,
                                                tr(lang, "MODO LOOP", "LOOP MODE"),
                                            )
                                            .changed()
                                        {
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
                                                    .selected_text(playback_mode_label(
                                                        lang,
                                                        state.pad.playback_mode,
                                                    ))
                                                    .width(175.0)
                                                    .show_ui(ui, |ui| {
                                                        for m in PlaybackMode::ALL {
                                                            ui.selectable_value(
                                                                &mut state.pad.playback_mode,
                                                                m,
                                                                playback_mode_label(lang, m),
                                                            );
                                                        }
                                                    });
                                            },
                                        );
                                    });
                                },
                            );

                            cols[1].add_space(6.0);

                            // Playlist Interactions + Next-on-End ("A continuación")
                            section_card(
                                &mut cols[1],
                                tr(
                                    lang,
                                    "Playlists y Siguiente (A Continuación)",
                                    "Playlists & Next Action",
                                ),
                                |ui| {
                                    ui.columns(2, |c| {
                                        interaction_toggle(
                                            &mut c[0],
                                            &mut state.pad.timeline_play,
                                            tr(lang, "INICIAR PLAYLIST", "PLAYLIST PLAY"),
                                            if state.pad.playlist_play_on_end {
                                                tr(
                                                    lang,
                                                    "Inicia al terminar pad",
                                                    "Starts when pad ends",
                                                )
                                            } else {
                                                tr(
                                                    lang,
                                                    "Inicia al disparar pad",
                                                    "Starts on pad trigger",
                                                )
                                            },
                                            "PLAY",
                                            theme::ACCENT_EMERALD,
                                            Color32::WHITE,
                                        );
                                        interaction_toggle(
                                            &mut c[1],
                                            &mut state.pad.timeline_stop,
                                            tr(lang, "DETENER PLAYLIST", "PLAYLIST STOP"),
                                            tr(
                                                lang,
                                                "Detiene playlists (Release)",
                                                "Stops playlists (Release)",
                                            ),
                                            "STOP",
                                            theme::ACCENT_RED,
                                            Color32::WHITE,
                                        );
                                    });

                                    if state.pad.timeline_play {
                                        ui.add_space(4.0);
                                        ui.horizontal(|ui| {
                                            ui.label(
                                                RichText::new(tr(lang, "Destino:", "Target:"))
                                                    .size(11.0)
                                                    .color(theme::TEXT_MUTED),
                                            );
                                            egui::ComboBox::from_id_salt("sp_pl_play_target")
                                                .selected_text(
                                                    &playlist_names
                                                        [(state.pad.playlist_play_target as usize)
                                                            .min(1)],
                                                )
                                                .width(105.0)
                                                .show_ui(ui, |ui| {
                                                    ui.selectable_value(
                                                        &mut state.pad.playlist_play_target,
                                                        0,
                                                        &playlist_names[0],
                                                    );
                                                    ui.selectable_value(
                                                        &mut state.pad.playlist_play_target,
                                                        1,
                                                        &playlist_names[1],
                                                    );
                                                });

                                            ui.label(
                                                RichText::new(tr(lang, "Cuándo:", "When:"))
                                                    .size(11.0)
                                                    .color(theme::TEXT_MUTED),
                                            );
                                            egui::ComboBox::from_id_salt("sp_pl_play_when")
                                                .selected_text(if state.pad.playlist_play_on_end {
                                                    tr(lang, "Al terminar pad", "When pad ends")
                                                } else {
                                                    tr(lang, "Al iniciar pad", "When pad starts")
                                                })
                                                .width(115.0)
                                                .show_ui(ui, |ui| {
                                                    ui.selectable_value(
                                                        &mut state.pad.playlist_play_on_end,
                                                        true,
                                                        tr(lang, "Al terminar pad", "When pad ends"),
                                                    );
                                                    ui.selectable_value(
                                                        &mut state.pad.playlist_play_on_end,
                                                        false,
                                                        tr(
                                                            lang,
                                                            "Al iniciar pad",
                                                            "When pad starts",
                                                        ),
                                                    );
                                                });
                                        });
                                    }

                                    ui.add_space(5.0);
                                    ui.separator();
                                    ui.add_space(4.0);

                                    let is_looping = state.pad.loop_mode != LoopMode::Off;
                                    ui.horizontal(|ui| {
                                        ui.label(
                                            RichText::new(tr(
                                                lang,
                                                "A continuación (al terminar este pad):",
                                                "Next action (when this pad ends):",
                                            ))
                                            .size(11.5)
                                            .strong()
                                            .color(if is_looping {
                                                theme::TEXT_MUTED
                                            } else {
                                                theme::ACCENT_CYAN
                                            }),
                                        );
                                        if is_looping {
                                            theme::badge(
                                                ui,
                                                tr(lang, "Requiere LOOP OFF", "Requires LOOP OFF"),
                                                theme::BG_CARD,
                                                theme::ACCENT_AMBER,
                                            );
                                        }
                                    });

                                    ui.add_enabled_ui(!is_looping, |ui| {
                                        ui.add_space(3.0);
                                        let current_kind_lbl = match state.pad.next_on_end {
                                            PadNextAction::None => {
                                                tr(lang, "Ninguno", "None").to_string()
                                            }
                                            PadNextAction::PlayPad { .. } => tr(
                                                lang,
                                                "Reproducir otro Pad",
                                                "Play another Pad",
                                            )
                                            .to_string(),
                                            PadNextAction::PlayPlaylist(0) => format!(
                                                "{} {}",
                                                tr(lang, "Reproducir", "Play"),
                                                playlist_names[0]
                                            ),
                                            PadNextAction::PlayPlaylist(_) => format!(
                                                "{} {}",
                                                tr(lang, "Reproducir", "Play"),
                                                playlist_names[1]
                                            ),
                                        };
                                        ui.horizontal(|ui| {
                                            ui.label(
                                                RichText::new(tr(lang, "Acción:", "Action:"))
                                                    .size(11.0)
                                                    .color(theme::TEXT_MUTED),
                                            );
                                            egui::ComboBox::from_id_salt("sp_next_on_end_kind")
                                                .selected_text(current_kind_lbl)
                                                .width(210.0)
                                                .show_ui(ui, |ui| {
                                                    if ui
                                                        .selectable_label(
                                                            matches!(
                                                                state.pad.next_on_end,
                                                                PadNextAction::None
                                                            ),
                                                            tr(lang, "Ninguno", "None"),
                                                        )
                                                        .clicked()
                                                    {
                                                        state.pad.next_on_end = PadNextAction::None;
                                                    }
                                                    if ui
                                                        .selectable_label(
                                                            matches!(
                                                                state.pad.next_on_end,
                                                                PadNextAction::PlayPad { .. }
                                                            ),
                                                            tr(
                                                                lang,
                                                                "Reproducir otro Pad",
                                                                "Play another Pad",
                                                            ),
                                                        )
                                                        .clicked()
                                                    {
                                                        if !matches!(
                                                            state.pad.next_on_end,
                                                            PadNextAction::PlayPad { .. }
                                                        ) {
                                                            let def_page = self_pad_coords
                                                                .map(|(p, _)| p)
                                                                .unwrap_or(0)
                                                                .min(
                                                                    pages_summary
                                                                        .len()
                                                                        .saturating_sub(1),
                                                                );
                                                            let def_slot = pages_summary
                                                                .get(def_page)
                                                                .and_then(|(_, pads)| {
                                                                    pads.iter()
                                                                        .find(|(s, _, loaded)| {
                                                                            *loaded
                                                                                && self_pad_coords
                                                                                    != Some((
                                                                                        def_page, *s,
                                                                                    ))
                                                                        })
                                                                        .or_else(|| {
                                                                            pads.iter().find(
                                                                                |(s, _, _)| {
                                                                                    self_pad_coords
                                                                                        != Some((
                                                                                            def_page,
                                                                                            *s,
                                                                                        ))
                                                                                },
                                                                            )
                                                                        })
                                                                        .map(|(s, _, _)| *s)
                                                                })
                                                                .unwrap_or(0);
                                                            state.pad.next_on_end =
                                                                PadNextAction::PlayPad {
                                                                    page: def_page,
                                                                    slot: def_slot,
                                                                };
                                                        }
                                                    }
                                                    for pl_i in 0..2 {
                                                        if ui
                                                            .selectable_label(
                                                                state.pad.next_on_end
                                                                    == PadNextAction::PlayPlaylist(
                                                                        pl_i,
                                                                    ),
                                                                format!(
                                                                    "{} {}",
                                                                    tr(lang, "Reproducir", "Play"),
                                                                    playlist_names[pl_i]
                                                                ),
                                                            )
                                                            .clicked()
                                                        {
                                                            state.pad.next_on_end =
                                                                PadNextAction::PlayPlaylist(pl_i);
                                                        }
                                                    }
                                                });
                                        });

                                        if let PadNextAction::PlayPad {
                                            mut page,
                                            mut slot,
                                        } = state.pad.next_on_end
                                        {
                                            if page >= pages_summary.len() {
                                                page = 0;
                                            }
                                            let max_slot = pages_summary
                                                .get(page)
                                                .map(|(_, pads)| pads.len().saturating_sub(1))
                                                .unwrap_or(0);
                                            if slot > max_slot {
                                                slot = 0;
                                            }
                                            ui.add_space(4.0);
                                            ui.horizontal(|ui| {
                                                ui.label(
                                                    RichText::new(tr(lang, "Página:", "Page:"))
                                                        .size(11.0)
                                                        .color(theme::TEXT_MUTED),
                                                );
                                                let page_name = pages_summary
                                                    .get(page)
                                                    .map(|(n, _)| n.as_str())
                                                    .unwrap_or("Page A");
                                                egui::ComboBox::from_id_salt("sp_next_pad_page")
                                                    .selected_text(page_name)
                                                    .width(96.0)
                                                    .show_ui(ui, |ui| {
                                                        for (pi, (pn, pads)) in
                                                            pages_summary.iter().enumerate()
                                                        {
                                                            if ui
                                                                .selectable_label(pi == page, pn)
                                                                .clicked()
                                                            {
                                                                page = pi;
                                                                slot = pads
                                                                    .iter()
                                                                    .find(|(s, _, loaded)| {
                                                                        *loaded
                                                                            && self_pad_coords
                                                                                != Some((pi, *s))
                                                                    })
                                                                    .map(|(s, _, _)| *s)
                                                                    .unwrap_or(0);
                                                            }
                                                        }
                                                    });

                                                ui.label(
                                                    RichText::new("Pad:")
                                                        .size(11.0)
                                                        .color(theme::TEXT_MUTED),
                                                );
                                                let empty_lbl = tr(lang, "Vacío", "Empty");
                                                let cur_pad_label = pages_summary
                                                    .get(page)
                                                    .and_then(|(_, pads)| pads.get(slot))
                                                    .map(|(s, title, loaded)| {
                                                        if *loaded {
                                                            let short: String =
                                                                title.chars().take(18).collect();
                                                            format!("#{} {}", s + 1, short)
                                                        } else {
                                                            format!("#{} ({})", s + 1, empty_lbl)
                                                        }
                                                    })
                                                    .unwrap_or_else(|| format!("#{}", slot + 1));
                                                egui::ComboBox::from_id_salt("sp_next_pad_slot")
                                                    .selected_text(cur_pad_label)
                                                    .width(145.0)
                                                    .show_ui(ui, |ui| {
                                                        if let Some((_, pads)) =
                                                            pages_summary.get(page)
                                                        {
                                                            for (si, title, loaded) in pads {
                                                                let is_self = self_pad_coords
                                                                    == Some((page, *si));
                                                                let lbl = if is_self {
                                                                    format!(
                                                                        "#{} ({})",
                                                                        si + 1,
                                                                        tr(
                                                                            lang,
                                                                            "Este mismo pad",
                                                                            "This pad"
                                                                        )
                                                                    )
                                                                } else if *loaded {
                                                                    let short: String = title
                                                                        .chars()
                                                                        .take(22)
                                                                        .collect();
                                                                    format!("#{} — {}", si + 1, short)
                                                                } else {
                                                                    format!(
                                                                        "#{} — ({})",
                                                                        si + 1,
                                                                        empty_lbl
                                                                    )
                                                                };
                                                                ui.add_enabled_ui(!is_self, |ui| {
                                                                    if ui
                                                                        .selectable_label(
                                                                            *si == slot,
                                                                            lbl,
                                                                        )
                                                                        .clicked()
                                                                    {
                                                                        slot = *si;
                                                                    }
                                                                });
                                                            }
                                                        }
                                                    });
                                            });
                                            state.pad.next_on_end =
                                                PadNextAction::PlayPad { page, slot };

                                            let target_loaded = pages_summary
                                                .get(page)
                                                .and_then(|(_, pads)| pads.get(slot))
                                                .map(|(_, _, loaded)| *loaded)
                                                .unwrap_or(false);
                                            if !target_loaded {
                                                ui.label(
                                                    RichText::new(tr(
                                                        lang,
                                                        "Nota: el pad seleccionado aún no tiene audio cargado.",
                                                        "Note: the selected pad has no audio loaded yet.",
                                                    ))
                                                    .size(10.5)
                                                    .color(theme::ACCENT_AMBER),
                                                );
                                            }
                                        }
                                    });
                                },
                            );

                            cols[1].add_space(6.0);

                            section_card(
                                &mut cols[1],
                                tr(
                                    lang,
                                    "Apariencia (Texto, Imagen y Color)",
                                    "Display Mode (Text, Image & Color)",
                                ),
                                |ui| {
                                    ui.horizontal(|ui| {
                                        ui.checkbox(
                                            &mut state.pad.big_display,
                                            RichText::new(tr(lang, "TEXTO GRANDE", "BIG DISPLAY"))
                                                .strong(),
                                        );
                                        ui.separator();
                                        ui.label(
                                            RichText::new(tr(lang, "Texto:", "Size:"))
                                                .size(11.5)
                                                .color(theme::TEXT_MUTED),
                                        );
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
                                        if state.pad.font_size > 0.0
                                            && ui.small_button("Auto").clicked()
                                        {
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
                                    ui.horizontal(|ui| {
                                        if icons::icon_label_btn(
                                            ui,
                                            Icon::Image,
                                            tr(lang, "Imagen...", "Image..."),
                                            theme::BG_CARD,
                                            Color32::WHITE,
                                        )
                                        .clicked()
                                        {
                                            if let Some(img) = rfd::FileDialog::new()
                                                .add_filter(
                                                    tr(lang, "Imágenes", "Images"),
                                                    &["png", "jpg", "jpeg", "webp"],
                                                )
                                                .pick_file()
                                            {
                                                state.pad.image_path = Some(img);
                                            }
                                        }
                                        if let Some(p) = &state.pad.image_path {
                                            let full_name = p
                                                .file_name()
                                                .and_then(|s| s.to_str())
                                                .unwrap_or("imagen")
                                                .to_string();
                                            let short_name = if full_name.chars().count() > 24 {
                                                format!(
                                                    "{}...",
                                                    full_name.chars().take(21).collect::<String>()
                                                )
                                            } else {
                                                full_name.clone()
                                            };
                                            ui.label(
                                                RichText::new(short_name)
                                                    .size(11.0)
                                                    .color(theme::ACCENT_CYAN),
                                            )
                                            .on_hover_text(full_name);
                                            if ui
                                                .small_button(tr(lang, "Quitar", "Remove"))
                                                .clicked()
                                            {
                                                state.pad.image_path = None;
                                            }
                                        }
                                    });
                                },
                            );

                            cols[1].add_space(6.0);

                            section_card(
                                &mut cols[1],
                                tr(
                                    lang,
                                    "Salida de Audio de este Pad (Ruteo)",
                                    "Pad Audio Output (Routing)",
                                ),
                                |ui| {
                                    ui.horizontal(|ui| {
                                        ui.label(tr(lang, "Salida directa:", "Direct output:"));
                                        let use_bus_lbl = tr(
                                            lang,
                                            "Usar Bus (Principal / Monitor / Aux)",
                                            "Use Bus (Main / Monitor / Aux)",
                                        );
                                        let sel_dev = state
                                            .pad
                                            .output_device
                                            .as_deref()
                                            .unwrap_or(use_bus_lbl);
                                        egui::ComboBox::from_id_salt("sp_track_device")
                                            .selected_text(sel_dev)
                                            .width(220.0)
                                            .show_ui(ui, |ui| {
                                                if ui
                                                    .selectable_label(
                                                        state.pad.output_device.is_none(),
                                                        use_bus_lbl,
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
                                            tr(
                                                lang,
                                                "Refrescar salidas de Windows",
                                                "Refresh Windows audio outputs",
                                            ),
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
                                                    .selected_text(output_routing_label(
                                                        lang,
                                                        state.pad.routing,
                                                    ))
                                                    .width(135.0)
                                                    .show_ui(ui, |ui| {
                                                        for r in OutputRouting::ALL {
                                                            ui.selectable_value(
                                                                &mut state.pad.routing,
                                                                r,
                                                                output_routing_label(lang, r),
                                                            );
                                                        }
                                                    });
                                            },
                                        );

                                        ui.label(tr(lang, "Canales:", "Channels:"));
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
                                            .width(82.0)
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
                                            tr(
                                                lang,
                                                "Enviar copia a Monitor (Cue)",
                                                "Send copy to Monitor (Cue)",
                                            ),
                                        );
                                    });
                                },
                            );

                            cols[1].add_space(6.0);

                            // Streamer.bot Action Triggers on Pad Start / End
                            section_card(
                                &mut cols[1],
                                tr(
                                    lang,
                                    "Streamer.bot (Disparar Acciones)",
                                    "Streamer.bot (Trigger Actions)",
                                ),
                                |ui| {
                                    let none_lbl = tr(lang, "Ninguna", "None");
                                    for (salt, row_lbl, field) in [
                                        (
                                            "sp_sb_start",
                                            tr(lang, "Al iniciar pad:", "On pad start:"),
                                            &mut state.pad.sb_action_on_start,
                                        ),
                                        (
                                            "sp_sb_end",
                                            tr(lang, "Al terminar pad:", "On pad end:"),
                                            &mut state.pad.sb_action_on_end,
                                        ),
                                    ] {
                                        ui.horizontal(|ui| {
                                            ui.label(
                                                RichText::new(row_lbl)
                                                    .size(11.0)
                                                    .color(theme::TEXT_MUTED),
                                            );
                                            if !sb_actions.is_empty() {
                                                let sel = field.as_deref().unwrap_or(none_lbl);
                                                egui::ComboBox::from_id_salt(salt)
                                                    .selected_text(sel)
                                                    .width(210.0)
                                                    .show_ui(ui, |ui| {
                                                        if ui
                                                            .selectable_label(
                                                                field.is_none(),
                                                                none_lbl,
                                                            )
                                                            .clicked()
                                                        {
                                                            *field = None;
                                                        }
                                                        for act in &sb_actions {
                                                            if ui
                                                                .selectable_label(
                                                                    field.as_deref()
                                                                        == Some(act.as_str()),
                                                                    act,
                                                                )
                                                                .clicked()
                                                            {
                                                                *field = Some(act.clone());
                                                            }
                                                        }
                                                    });
                                            } else {
                                                let mut txt = field.clone().unwrap_or_default();
                                                if ui
                                                    .add(
                                                        egui::TextEdit::singleline(&mut txt)
                                                            .hint_text(tr(
                                                                lang,
                                                                "Nombre de acción en Streamer.bot",
                                                                "Streamer.bot Action name",
                                                            ))
                                                            .desired_width(215.0),
                                                    )
                                                    .changed()
                                                {
                                                    let trimmed = txt.trim().to_string();
                                                    *field = if trimmed.is_empty() {
                                                        None
                                                    } else {
                                                        Some(trimmed)
                                                    };
                                                }
                                            }
                                            if field.is_some() && ui.small_button("x").clicked() {
                                                *field = None;
                                            }
                                        });
                                    }
                                },
                            );
                        });
                    }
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
        state.pad.timer_start_secs = parse_clock_hms(&state.timer_start_text);
        state.pad.timer_end_secs = if state.timer_end_enabled {
            parse_clock_hms(&state.timer_end_text)
        } else {
            None
        };

        app.mark_popup_closed("sound_properties");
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
        app.mark_popup_closed("sound_properties");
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
    let border = if *value {
        badge_bg
    } else {
        theme::BORDER_SUBTLE
    };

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
                        ui.label(
                            RichText::new(title)
                                .size(11.5)
                                .strong()
                                .color(Color32::WHITE),
                        );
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
    let border = if *value {
        badge_bg
    } else {
        theme::BORDER_SUBTLE
    };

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
                    ui.label(
                        RichText::new(title)
                            .size(12.0)
                            .strong()
                            .color(Color32::WHITE),
                    );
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
