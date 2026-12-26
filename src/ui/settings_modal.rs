use crate::control::hotkeys::AVAILABLE_HOTKEY_KEYS;
use crate::control::streamerbot::SbConnectionState;
use crate::model::config::{Language, RamMode};
use crate::model::pad::HotkeyBinding;
use crate::ui::app::{SettingsTab, SoundPadApp};
use crate::ui::i18n::tr;
use crate::ui::icons::{self, Icon};
use crate::ui::theme;
use egui::{Color32, CornerRadius, RichText, Stroke, Vec2};

pub fn show_settings_modal(app: &mut SoundPadApp, ctx: &egui::Context) {
    if !app.settings_open {
        return;
    }

    let lang = app.lang();
    let mut open = app.settings_open;
    let mut apply_audio = false;
    let mut reconnect_midi = false;
    let mut rebuild_hotkeys = false;
    let mut toggle_record = false;
    let mut ram_mode_changed = false;
    let mut free_cache_now = false;
    let mut sb_connect_now = false;
    let mut sb_disconnect_now = false;
    let mut sb_fetch_actions = false;
    let mut sb_apply_http = false;
    let mut copy_url_toast: Option<String> = None;

    let viewport_id = egui::ViewportId::from_hash_of("settings_viewport");
    let min_size = [540.0, 420.0];
    // Clean, compact tabbed window that fits 100% on screen with ZERO scrolling on desktop displays!
    let size = theme::compute_fit_popup_size(ctx, [680.0, 520.0], min_size);
    let mut builder = egui::ViewportBuilder::default()
        .with_title(format!(
            "SoundPad RS — {}",
            tr(lang, "Configuración", "Settings")
        ))
        .with_icon(theme::app_icon())
        .with_inner_size(size)
        .with_min_inner_size(min_size);
    if let Some(init_pos) = app.take_initial_popup_pos(ctx, "settings", size) {
        builder = builder.with_position(init_pos);
    }

    let mut new_pos: Option<[f32; 2]> = None;
    ctx.show_viewport_immediate(viewport_id, builder, |vp_ctx, _class| {
        if let Some(r) = vp_ctx.input(|i| i.viewport().outer_rect) {
            new_pos = Some([r.left(), r.top()]);
        }
        if vp_ctx.input(|i| i.viewport().close_requested())
            || vp_ctx.input(|i| i.key_pressed(egui::Key::Escape))
        {
            open = false;
        }

        // Top Category Tabs Bar
        egui::TopBottomPanel::top("settings_tabs_bar")
            .exact_height(46.0)
            .frame(
                egui::Frame::NONE
                    .fill(theme::BG_DARK)
                    .inner_margin(egui::Margin::symmetric(14, 8))
                    .stroke(Stroke::new(1.0_f32, theme::BORDER_SUBTLE)),
            )
            .show(vp_ctx, |ui| {
                ui.horizontal_centered(|ui| {
                    ui.spacing_mut().item_spacing.x = 6.0;
                    for (tab, lbl, accent) in [
                        (
                            SettingsTab::Audio,
                            tr(lang, "Audio E/S", "Audio I/O"),
                            theme::ACCENT_CYAN,
                        ),
                        (
                            SettingsTab::ControlUi,
                            tr(lang, "Control e Interfaz", "Control & UI"),
                            theme::ACCENT_BLUE,
                        ),
                        (
                            SettingsTab::Integrations,
                            tr(lang, "Integraciones", "Integrations"),
                            theme::ACCENT_VIOLET,
                        ),
                        (
                            SettingsTab::Advanced,
                            tr(lang, "Avanzado (RAM)", "Advanced (RAM)"),
                            theme::ACCENT_EMERALD,
                        ),
                    ] {
                        let active = app.settings_tab == tab;
                        let fg = if active {
                            if tab == SettingsTab::Audio || tab == SettingsTab::Advanced {
                                Color32::BLACK
                            } else {
                                Color32::WHITE
                            }
                        } else {
                            theme::TEXT_SECONDARY
                        };
                        if ui
                            .add(
                                egui::Button::new(icons::bold_text(lbl, 12.5).color(fg))
                                    .fill(if active { accent } else { theme::BG_CARD })
                                    .min_size(Vec2::new(124.0, 28.0)),
                            )
                            .clicked()
                        {
                            app.settings_tab = tab;
                        }
                    }
                });
            });

        // Bottom credit & version bar ("SoundPad RS vX.Y.Z — by jncam2")
        egui::TopBottomPanel::bottom("settings_footer")
            .exact_height(38.0)
            .frame(
                egui::Frame::NONE
                    .fill(theme::BG_DARK)
                    .inner_margin(egui::Margin::symmetric(14, 7))
                    .stroke(Stroke::new(1.0_f32, theme::BORDER_SUBTLE)),
            )
            .show(vp_ctx, |ui| {
                ui.horizontal_centered(|ui| {
                    ui.label(
                        icons::bold_text(
                            format!("SoundPad RS v{}", env!("CARGO_PKG_VERSION")),
                            12.5,
                        )
                        .color(theme::ACCENT_CYAN),
                    );
                    ui.label(
                        RichText::new("by jncam2")
                            .size(12.0)
                            .color(theme::TEXT_SECONDARY),
                    );
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if ui.button(tr(lang, "Cerrar", "Close")).clicked() {
                            open = false;
                        }
                    });
                });
            });

        egui::CentralPanel::default()
            .frame(
                egui::Frame::NONE
                    .fill(theme::BG_PANEL)
                    .inner_margin(egui::Margin::same(14)),
            )
            .show(vp_ctx, |ui| {
                egui::ScrollArea::vertical().show(ui, |ui| match app.settings_tab {
                    // ==================== TAB 1: AUDIO I/O ====================
                    SettingsTab::Audio => {
                        settings_card(
                            ui,
                            tr(
                                lang,
                                "SALIDAS DE AUDIO SIMULTÁNEAS (WASAPI)",
                                "SIMULTANEOUS AUDIO OUTPUTS (WASAPI)",
                            ),
                            theme::ACCENT_CYAN,
                            |ui| {
                                ui.label(
                                    RichText::new(tr(
                                        lang,
                                        "Envía la Salida Principal (Aire) y el Monitoreo (Audífonos/Cue) a tarjetas o cables virtuales (Voicemeeter / VB-Cable) distintos al mismo tiempo.",
                                        "Route Main Output (On Air) and Monitor Output (Headphones/Cue) to separate sound cards or virtual cables simultaneously.",
                                    ))
                                    .size(11.5)
                                    .color(theme::TEXT_MUTED),
                                );
                                ui.add_space(6.0);

                                let outputs = app.audio.available_outputs.clone();
                                device_combo(
                                    ui,
                                    tr(lang, "Salida Principal (Main / Aire):", "Main Output (On Air):"),
                                    "cfg_main_out",
                                    &mut app.config.audio.main_output,
                                    &outputs,
                                    tr(lang, "Predeterminado de Windows", "Windows Default"),
                                );
                                device_combo(
                                    ui,
                                    tr(lang, "Salida de Monitoreo (Monitor / Cue):", "Monitor Output (Cue):"),
                                    "cfg_mon_out",
                                    &mut app.config.audio.monitor_output,
                                    &outputs,
                                    tr(lang, "Desactivado (usar Principal)", "Disabled (use Main)"),
                                );
                                device_combo(
                                    ui,
                                    tr(lang, "Salida Auxiliar 1 (Aux 1):", "Auxiliary Output 1 (Aux 1):"),
                                    "cfg_aux1_out",
                                    &mut app.config.audio.aux1_output,
                                    &outputs,
                                    tr(lang, "Desactivado", "Disabled"),
                                );
                                device_combo(
                                    ui,
                                    tr(lang, "Salida Auxiliar 2 (Aux 2):", "Auxiliary Output 2 (Aux 2):"),
                                    "cfg_aux2_out",
                                    &mut app.config.audio.aux2_output,
                                    &outputs,
                                    tr(lang, "Desactivado", "Disabled"),
                                );

                                ui.add_space(6.0);
                                ui.horizontal(|ui| {
                                    if icons::icon_label_btn(
                                        ui,
                                        Icon::Check,
                                        tr(lang, "Aplicar Audio", "Apply Audio"),
                                        theme::ACCENT_EMERALD,
                                        Color32::WHITE,
                                    )
                                    .clicked()
                                    {
                                        apply_audio = true;
                                    }
                                    if icons::icon_label_btn(
                                        ui,
                                        Icon::Refresh,
                                        tr(lang, "Refrescar Dispositivos", "Refresh Devices"),
                                        theme::BG_CARD,
                                        Color32::WHITE,
                                    )
                                    .clicked()
                                    {
                                        app.audio.refresh_devices();
                                        app.midi.refresh_ports();
                                    }
                                });

                                if let Some(err) = &app.audio.last_error {
                                    ui.label(
                                        RichText::new(format!("Error: {}", err))
                                            .color(theme::ACCENT_RED),
                                    );
                                }
                            },
                        );

                        ui.add_space(8.0);

                        settings_card(
                            ui,
                            tr(
                                lang,
                                "ENTRADA DE AUDIO Y GRABACIÓN RÁPIDA A PAD",
                                "AUDIO INPUT & QUICK PAD RECORDING",
                            ),
                            theme::ACCENT_AMBER,
                            |ui| {
                                let inputs = app.audio.available_inputs.clone();
                                device_combo(
                                    ui,
                                    tr(lang, "Dispositivo de Entrada:", "Input Device:"),
                                    "cfg_in_dev",
                                    &mut app.config.audio.input_device,
                                    &inputs,
                                    tr(lang, "Ninguno", "None"),
                                );

                                if ui
                                    .checkbox(
                                        &mut app.config.audio.input_monitor_enabled,
                                        tr(
                                            lang,
                                            "Monitorear señal de entrada (Passthrough a Cue)",
                                            "Monitor input signal (Passthrough to Cue)",
                                        ),
                                    )
                                    .changed()
                                {
                                    app.audio
                                        .recorder
                                        .set_monitor_enabled(app.config.audio.input_monitor_enabled);
                                    app.config.save();
                                }

                                ui.add_space(4.0);
                                ui.horizontal(|ui| {
                                    let (il, ir) = app.audio.recorder.meters.load();
                                    ui.label(tr(lang, "Nivel Entrada:", "Input Level:"));
                                    let (r, _) = ui.allocate_exact_size(
                                        Vec2::new(200.0, 14.0),
                                        egui::Sense::hover(),
                                    );
                                    theme::draw_vu_horizontal(ui.painter(), r, il, ir);

                                    let is_rec = app.audio.recorder.is_recording();
                                    let has_input = app.audio.recorder.device_name.is_some();
                                    ui.add_enabled_ui(has_input, |ui| {
                                        if icons::icon_label_btn(
                                            ui,
                                            if is_rec { Icon::Stop } else { Icon::Record },
                                            if is_rec {
                                                tr(lang, "Detener y Guardar en Pad", "Stop & Save to Pad")
                                            } else {
                                                tr(lang, "Grabar Clip WAV", "Record WAV Clip")
                                            },
                                            if is_rec {
                                                theme::ACCENT_RED
                                            } else {
                                                theme::BG_ELEVATED
                                            },
                                            Color32::WHITE,
                                        )
                                        .clicked()
                                        {
                                            toggle_record = true;
                                        }
                                    });
                                });
                            },
                        );
                    }

                    // ==================== TAB 2: CONTROL & UI ====================
                    SettingsTab::ControlUi => {
                        settings_card(
                            ui,
                            tr(lang, "IDIOMA Y GRILLA DEL SOUNDPAD", "LANGUAGE & SOUNDPAD GRID"),
                            theme::ACCENT_EMERALD,
                            |ui| {
                                ui.horizontal(|ui| {
                                    ui.label(tr(lang, "Idioma de la interfaz:", "Interface language:"));
                                    for (choice, lbl) in
                                        [(Language::Es, "Español"), (Language::En, "English")]
                                    {
                                        let active = app.config.language == choice;
                                        if ui
                                            .add(
                                                egui::Button::new(icons::bold_text(lbl, 12.5).color(
                                                    if active {
                                                        Color32::WHITE
                                                    } else {
                                                        theme::TEXT_SECONDARY
                                                    },
                                                ))
                                                .fill(if active {
                                                    theme::ACCENT_BLUE
                                                } else {
                                                    theme::BG_CARD
                                                })
                                                .min_size(Vec2::new(92.0, 26.0)),
                                            )
                                            .clicked()
                                        {
                                            app.config.language = choice;
                                            app.config.save();
                                        }
                                    }
                                });

                                ui.add_space(6.0);
                                ui.horizontal(|ui| {
                                    ui.label(tr(lang, "Tamaño de grilla SoundPad:", "SoundPad grid size:"));
                                    for (cols, rows, lbl) in [
                                        (4, 4, "4×4 (16)"),
                                        (5, 4, "5×4 (20)"),
                                        (4, 3, "4×3 (12)"),
                                    ] {
                                        let active = app.project.grid_cols == cols
                                            && app.project.grid_rows == rows;
                                        if ui
                                            .add(
                                                egui::Button::new(lbl).fill(if active {
                                                    theme::ACCENT_BLUE
                                                } else {
                                                    theme::BG_CARD
                                                }),
                                            )
                                            .clicked()
                                        {
                                            app.resize_grid(cols, rows);
                                        }
                                    }
                                });
                            },
                        );

                        ui.add_space(8.0);

                        settings_card(
                            ui,
                            tr(lang, "CONTROLADOR MIDI", "MIDI CONTROLLER"),
                            theme::ACCENT_VIOLET,
                            |ui| {
                                let midi_ports = app.midi.available_ports.clone();
                                let disc_lbl = tr(lang, "Desconectado", "Disconnected");
                                ui.horizontal(|ui| {
                                    ui.label(tr(lang, "Puerto de Entrada MIDI:", "MIDI Input Port:"));
                                    let selected = app
                                        .config
                                        .midi_input_port
                                        .as_deref()
                                        .unwrap_or(disc_lbl);
                                    egui::ComboBox::from_id_salt("cfg_midi_port")
                                        .selected_text(selected)
                                        .width(300.0)
                                        .show_ui(ui, |ui| {
                                            if ui
                                                .selectable_label(
                                                    app.config.midi_input_port.is_none(),
                                                    disc_lbl,
                                                )
                                                .clicked()
                                            {
                                                app.config.midi_input_port = None;
                                                reconnect_midi = true;
                                            }
                                            for port in &midi_ports {
                                                if ui
                                                    .selectable_label(
                                                        app.config.midi_input_port.as_deref()
                                                            == Some(port.as_str()),
                                                        port,
                                                    )
                                                    .clicked()
                                                {
                                                    app.config.midi_input_port =
                                                        Some(port.clone());
                                                    reconnect_midi = true;
                                                }
                                            }
                                        });
                                    if icons::icon_btn(
                                        ui,
                                        Icon::Refresh,
                                        Vec2::splat(24.0),
                                        theme::BG_CARD,
                                        theme::TEXT_PRIMARY,
                                        tr(lang, "Refrescar puertos MIDI", "Refresh MIDI ports"),
                                    )
                                    .clicked()
                                    {
                                        app.midi.refresh_ports();
                                    }
                                });
                                if let Some(p) = &app.midi.connected_port {
                                    ui.label(
                                        RichText::new(format!(
                                            "{} '{}'. {}",
                                            tr(lang, "Conectado a", "Connected to"),
                                            p,
                                            tr(
                                                lang,
                                                "Usa 'Aprender' en Propiedades de cualquier pad o playlist.",
                                                "Use 'Learn' in any pad or playlist Properties."
                                            )
                                        ))
                                        .size(11.5)
                                        .color(theme::ACCENT_EMERALD),
                                    );
                                } else if let Some(err) = &app.midi.last_error {
                                    ui.label(
                                        RichText::new(format!("Error: {}", err))
                                            .color(theme::ACCENT_RED),
                                    );
                                }
                            },
                        );

                        ui.add_space(8.0);

                        settings_card(
                            ui,
                            tr(lang, "ATAJOS GLOBALES DE TECLADO", "GLOBAL KEYBOARD HOTKEYS"),
                            theme::ACCENT_BLUE,
                            |ui| {
                                if ui
                                    .checkbox(
                                        &mut app.config.global_hotkeys_enabled,
                                        tr(
                                            lang,
                                            "Habilitar atajos de teclado globales (funcionan incluso en segundo plano)",
                                            "Enable global keyboard hotkeys (work even in background)",
                                        ),
                                    )
                                    .changed()
                                {
                                    rebuild_hotkeys = true;
                                    app.config.save();
                                }
                                ui.add_space(4.0);
                                if hotkey_row(
                                    ui,
                                    tr(lang, "Atajo Detener Pads:", "Stop All Pads Hotkey:"),
                                    "hk_stop_pads",
                                    &mut app.project.stop_all_hotkey,
                                    tr(lang, "Ninguno", "None"),
                                ) {
                                    app.project_dirty = true;
                                    rebuild_hotkeys = true;
                                }
                                if hotkey_row(
                                    ui,
                                    tr(lang, "Atajo Detener Playlists:", "Stop Playlists Hotkey:"),
                                    "hk_stop_pls",
                                    &mut app.project.stop_playlists_hotkey,
                                    tr(lang, "Ninguno", "None"),
                                ) {
                                    app.project_dirty = true;
                                    rebuild_hotkeys = true;
                                }
                            },
                        );
                    }

                    // ==================== TAB 3: INTEGRATIONS (STREAMER.BOT) ====================
                    SettingsTab::Integrations => {
                        settings_card(
                            ui,
                            tr(
                                lang,
                                "1. SOUNDPAD RS -> STREAMER.BOT (CLIENTE WEBSOCKET)",
                                "1. SOUNDPAD RS -> STREAMER.BOT (WEBSOCKET CLIENT)",
                            ),
                            theme::ACCENT_VIOLET,
                            |ui| {
                                ui.horizontal(|ui| {
                                    ui.label(
                                        RichText::new(tr(
                                            lang,
                                            "Dispara acciones de Streamer.bot (OBS, alertas, chat) al iniciar o terminar un Pad.",
                                            "Trigger Streamer.bot actions (OBS, alerts, chat) when a Pad starts or ends.",
                                        ))
                                        .size(11.3)
                                        .color(theme::TEXT_MUTED),
                                    );
                                    ui.with_layout(
                                        egui::Layout::right_to_left(egui::Align::Center),
                                        |ui| {
                                            let (sb_badge, sb_bg, sb_fg) =
                                                match &app.streamerbot.ws_state {
                                                    SbConnectionState::Connected => (
                                                        format!(
                                                            "{} ({})",
                                                            tr(lang, "Conectado", "Connected"),
                                                            app.streamerbot.actions.len()
                                                        ),
                                                        theme::ACCENT_EMERALD,
                                                        Color32::BLACK,
                                                    ),
                                                    SbConnectionState::Connecting => (
                                                        tr(lang, "Conectando...", "Connecting...")
                                                            .to_string(),
                                                        theme::ACCENT_AMBER,
                                                        Color32::BLACK,
                                                    ),
                                                    SbConnectionState::Disconnected => (
                                                        tr(lang, "Desconectado", "Disconnected")
                                                            .to_string(),
                                                        theme::BG_PANEL,
                                                        theme::TEXT_MUTED,
                                                    ),
                                                    SbConnectionState::Error(_) => (
                                                        "Error".to_string(),
                                                        theme::ACCENT_RED,
                                                        Color32::WHITE,
                                                    ),
                                                };
                                            theme::badge(ui, &sb_badge, sb_bg, sb_fg);
                                        },
                                    );
                                });
                                ui.add_space(6.0);
                                ui.horizontal(|ui| {
                                    if ui
                                        .checkbox(
                                            &mut app.config.streamerbot.ws_enabled,
                                            tr(lang, "Auto-conectar", "Auto-connect"),
                                        )
                                        .changed()
                                    {
                                        app.config.save();
                                        if app.config.streamerbot.ws_enabled {
                                            sb_connect_now = true;
                                        } else {
                                            sb_disconnect_now = true;
                                        }
                                    }
                                    ui.label("Host:");
                                    if ui
                                        .add(
                                            egui::TextEdit::singleline(
                                                &mut app.config.streamerbot.ws_host,
                                            )
                                            .desired_width(115.0),
                                        )
                                        .changed()
                                    {
                                        app.config.save();
                                    }
                                    ui.label(tr(lang, "Puerto:", "Port:"));
                                    let mut ws_port_u32 = app.config.streamerbot.ws_port as u32;
                                    if ui
                                        .add(
                                            egui::DragValue::new(&mut ws_port_u32)
                                                .range(1..=65535)
                                                .speed(1),
                                        )
                                        .changed()
                                    {
                                        app.config.streamerbot.ws_port = ws_port_u32 as u16;
                                        app.config.save();
                                    }
                                    ui.label(tr(lang, "Clave:", "Pass:"));
                                    if ui
                                        .add(
                                            egui::TextEdit::singleline(
                                                &mut app.config.streamerbot.ws_password,
                                            )
                                            .password(true)
                                            .hint_text(tr(lang, "Opcional", "Optional"))
                                            .desired_width(92.0),
                                        )
                                        .changed()
                                    {
                                        app.config.save();
                                    }
                                });

                                ui.add_space(5.0);
                                ui.horizontal(|ui| {
                                    let is_conn =
                                        app.streamerbot.ws_state == SbConnectionState::Connected;
                                    if ui
                                        .add(
                                            egui::Button::new(if is_conn {
                                                tr(lang, "Reconectar", "Reconnect")
                                            } else {
                                                tr(lang, "Conectar / Probar", "Connect / Test")
                                            })
                                            .fill(theme::ACCENT_VIOLET),
                                        )
                                        .clicked()
                                    {
                                        sb_connect_now = true;
                                    }
                                    if is_conn {
                                        if ui
                                            .button(tr(lang, "Desconectar", "Disconnect"))
                                            .clicked()
                                        {
                                            sb_disconnect_now = true;
                                        }
                                        if ui
                                            .button(tr(lang, "Cargar Acciones", "Refresh Actions"))
                                            .clicked()
                                        {
                                            sb_fetch_actions = true;
                                        }
                                    }
                                });
                                if let SbConnectionState::Error(err) = &app.streamerbot.ws_state {
                                    ui.label(
                                        RichText::new(err).size(11.0).color(theme::ACCENT_RED),
                                    );
                                }
                            },
                        );

                        ui.add_space(8.0);

                        settings_card(
                            ui,
                            tr(
                                lang,
                                "2. STREAMER.BOT -> SOUNDPAD RS (API HTTP LOCAL)",
                                "2. STREAMER.BOT -> SOUNDPAD RS (LOCAL HTTP API)",
                            ),
                            theme::ACCENT_CYAN,
                            |ui| {
                                ui.label(
                                    RichText::new(tr(
                                        lang,
                                        "Permite que Streamer.bot dispare pads, playlists o ajuste volumen usando la sub-acción 'Fetch URL'.",
                                        "Lets Streamer.bot trigger pads, playlists, or volume changes using its 'Fetch URL' sub-action.",
                                    ))
                                    .size(11.3)
                                    .color(theme::TEXT_MUTED),
                                );
                                ui.add_space(5.0);
                                ui.horizontal(|ui| {
                                    if ui
                                        .checkbox(
                                            &mut app.config.streamerbot.http_api_enabled,
                                            tr(lang, "Activar API HTTP local", "Enable Local HTTP API"),
                                        )
                                        .changed()
                                    {
                                        sb_apply_http = true;
                                    }
                                    ui.label(tr(lang, "Puerto:", "Port:"));
                                    let mut api_port = app.config.streamerbot.http_api_port as u32;
                                    if ui
                                        .add(
                                            egui::DragValue::new(&mut api_port)
                                                .range(1024..=65535)
                                                .speed(1),
                                        )
                                        .changed()
                                    {
                                        app.config.streamerbot.http_api_port = api_port as u16;
                                    }
                                    if ui
                                        .small_button(tr(lang, "Aplicar puerto", "Apply Port"))
                                        .clicked()
                                    {
                                        sb_apply_http = true;
                                    }
                                    if app.streamerbot.http_running {
                                        theme::badge(
                                            ui,
                                            &format!(
                                                "http://127.0.0.1:{}",
                                                app.streamerbot.http_bound_port
                                            ),
                                            theme::BG_PANEL,
                                            theme::ACCENT_EMERALD,
                                        );
                                    }
                                });
                                if let Some(err) = &app.streamerbot.http_error {
                                    ui.label(
                                        RichText::new(err).size(11.0).color(theme::ACCENT_RED),
                                    );
                                }

                                ui.add_space(6.0);
                                let p = app.config.streamerbot.http_api_port;
                                ui.horizontal_wrapped(|ui| {
                                    ui.label(
                                        RichText::new(tr(lang, "Copiar URL rápida:", "Quick copy URL:"))
                                            .size(11.0)
                                            .color(theme::TEXT_MUTED),
                                    );
                                    for (lbl, ep) in [
                                        (
                                            tr(lang, "Pad 1 (Pág 1)", "Pad 1 (Pg 1)"),
                                            format!("http://127.0.0.1:{}/api/pad/1/1/trigger", p),
                                        ),
                                        (
                                            tr(lang, "Detener Pads", "Stop Pads"),
                                            format!("http://127.0.0.1:{}/api/stop/pads", p),
                                        ),
                                        (
                                            "PL1 Play",
                                            format!("http://127.0.0.1:{}/api/playlist/1/play", p),
                                        ),
                                        (
                                            "PL1 Next",
                                            format!("http://127.0.0.1:{}/api/playlist/1/next", p),
                                        ),
                                        (
                                            "Vol -12dB",
                                            format!("http://127.0.0.1:{}/api/volume/main/-12", p),
                                        ),
                                        (
                                            "Vol 0dB",
                                            format!("http://127.0.0.1:{}/api/volume/main/0", p),
                                        ),
                                    ] {
                                        if ui.small_button(lbl).on_hover_text(&ep).clicked() {
                                            vp_ctx.copy_text(ep.clone());
                                            copy_url_toast = Some(ep);
                                        }
                                    }
                                });
                            },
                        );
                    }

                    // ==================== TAB 4: ADVANCED (EXPERIMENTAL RAM) ====================
                    SettingsTab::Advanced => {
                        settings_card(
                            ui,
                            tr(
                                lang,
                                "EXPERIMENTAL — GESTIÓN DE MEMORIA RAM",
                                "EXPERIMENTAL — RAM MEMORY MANAGEMENT",
                            ),
                            theme::ACCENT_EMERALD,
                            |ui| {
                                ui.horizontal(|ui| {
                                    theme::badge(ui, "EXPERIMENTAL", theme::ACCENT_AMBER, Color32::BLACK);
                                    ui.label(
                                        RichText::new(tr(
                                            lang,
                                            "Optimiza la RAM sin perder calidad de audio (0% impacto en GPU, uso mínimo de CPU).",
                                            "Optimize RAM usage with zero audio quality loss (0% GPU impact, minimal CPU).",
                                        ))
                                        .size(11.3)
                                        .color(theme::TEXT_MUTED),
                                    );
                                });
                                ui.add_space(8.0);

                                ui.horizontal(|ui| {
                                    for (mode, lbl) in [
                                        (
                                            RamMode::Standard,
                                            tr(lang, "Estándar (Full RAM)", "Standard (Full RAM)"),
                                        ),
                                        (
                                            RamMode::AutoCacheCleanup,
                                            tr(lang, "Limpieza Caché (LRU)", "Auto Cache (LRU)"),
                                        ),
                                        (
                                            RamMode::HybridStreaming,
                                            tr(lang, "Híbrido (Streaming)", "Hybrid (Streaming)"),
                                        ),
                                    ] {
                                        let active = app.config.ram_mode == mode;
                                        if ui
                                            .add(
                                                egui::Button::new(
                                                    icons::bold_text(lbl, 12.2).color(if active {
                                                        Color32::BLACK
                                                    } else {
                                                        theme::TEXT_SECONDARY
                                                    }),
                                                )
                                                .fill(if active {
                                                    theme::ACCENT_EMERALD
                                                } else {
                                                    theme::BG_CARD
                                                })
                                                .min_size(Vec2::new(165.0, 28.0)),
                                            )
                                            .clicked()
                                            && !active
                                        {
                                            app.config.ram_mode = mode;
                                            ram_mode_changed = true;
                                        }
                                    }
                                });

                                ui.add_space(8.0);
                                match app.config.ram_mode {
                                    RamMode::Standard => {
                                        ui.label(
                                            RichText::new(tr(
                                                lang,
                                                "Modo Estándar: mantiene los audios decodificados en RAM durante la sesión. Máxima seguridad en discos lentos o USB.",
                                                "Standard Mode: keeps decoded audio in RAM for the session. Maximum safety on slow or USB drives.",
                                            ))
                                            .size(11.5)
                                            .color(theme::TEXT_SECONDARY),
                                        );
                                    }
                                    RamMode::AutoCacheCleanup => {
                                        ui.label(
                                            RichText::new(tr(
                                                lang,
                                                "Limpieza Automática (LRU): conserva la página visible y pads activos; libera automáticamente pistas ya reproducidas y páginas inactivas al superar el límite.",
                                                "Auto Cache Cleanup (LRU): keeps visible page and active pads; automatically evicts played tracks and inactive pages above the limit.",
                                            ))
                                            .size(11.5)
                                            .color(theme::TEXT_SECONDARY),
                                        );
                                        ui.add_space(4.0);
                                        ui.horizontal(|ui| {
                                            ui.label(tr(lang, "Límite de caché RAM:", "RAM cache limit:"));
                                            for mb in [128u32, 200, 300, 512] {
                                                let active = app.config.ram_budget_mb == mb;
                                                if ui
                                                    .add(
                                                        egui::Button::new(format!("{} MB", mb))
                                                            .fill(if active {
                                                                theme::ACCENT_BLUE
                                                            } else {
                                                                theme::BG_CARD
                                                            }),
                                                    )
                                                    .clicked()
                                                {
                                                    app.config.ram_budget_mb = mb;
                                                    ram_mode_changed = true;
                                                }
                                            }
                                        });
                                    }
                                    RamMode::HybridStreaming => {
                                        ui.label(
                                            RichText::new(tr(
                                                lang,
                                                "Arquitectura Híbrida: audios cortos se cargan 100% en RAM; pistas largas solo precargan 4 s de cabecera (~0.75 MB) para disparo en 0 ms + forma de onda completa (4096 pts), y leen el resto desde disco al sonar, liberándolo al terminar.",
                                                "Hybrid Streaming: short clips stay 100% in RAM; long tracks preload only a 4s head buffer (~0.75 MB) for 0 ms trigger latency + full 4096-pt waveform, streaming the tail from disk and freeing it on stop.",
                                            ))
                                            .size(11.5)
                                            .color(theme::TEXT_SECONDARY),
                                        );
                                        ui.add_space(4.0);
                                        ui.horizontal(|ui| {
                                            ui.label(tr(
                                                lang,
                                                "Usar streaming en pistas mayores a:",
                                                "Stream tracks longer than:",
                                            ));
                                            for secs in [15u32, 30, 60] {
                                                let active = app.config.hybrid_threshold_secs == secs;
                                                if ui
                                                    .add(
                                                        egui::Button::new(format!("{} s", secs))
                                                            .fill(if active {
                                                                theme::ACCENT_BLUE
                                                            } else {
                                                                theme::BG_CARD
                                                            }),
                                                    )
                                                    .clicked()
                                                {
                                                    app.config.hybrid_threshold_secs = secs;
                                                    ram_mode_changed = true;
                                                }
                                            }
                                        });
                                    }
                                }

                                ui.add_space(10.0);
                                let ram_mb =
                                    app.clips.total_memory_bytes() as f64 / (1024.0 * 1024.0);
                                let (total_c, full_c, hyb_c) = app.clips.stats();
                                ui.horizontal(|ui| {
                                    theme::badge(
                                        ui,
                                        &format!(
                                            "RAM: {:.1} MB  |  {} clips ({} Full / {} {})",
                                            ram_mb,
                                            total_c,
                                            full_c,
                                            hyb_c,
                                            tr(lang, "Híbrido", "Hybrid")
                                        ),
                                        theme::BG_PANEL,
                                        theme::ACCENT_CYAN,
                                    );
                                    if ui
                                        .add(
                                            egui::Button::new(tr(
                                                lang,
                                                "Liberar caché ahora",
                                                "Free Unused Cache",
                                            ))
                                            .fill(theme::BG_CARD),
                                        )
                                        .clicked()
                                    {
                                        free_cache_now = true;
                                    }
                                });
                            },
                        );
                    }
                });
            });
    });

    if let Some(p) = new_pos {
        app.remember_popup_pos("settings", p);
    }
    if !open && app.settings_open {
        app.mark_popup_closed("settings");
        app.config.save();
    }
    app.settings_open = open;

    if apply_audio {
        app.audio.apply_config(&app.config.audio);
        app.config.save();
        app.show_toast(tr(
            app.lang(),
            "Configuración de audio aplicada",
            "Audio configuration applied",
        ));
    }
    if reconnect_midi {
        app.midi.connect(app.config.midi_input_port.as_deref());
        app.config.save();
    }
    if rebuild_hotkeys {
        app.hotkeys
            .rebuild_from_project(&app.project, app.config.global_hotkeys_enabled);
    }
    if toggle_record {
        app.toggle_input_recording();
    }
    if ram_mode_changed {
        app.apply_ram_mode_change();
        let lbl = match app.config.ram_mode {
            RamMode::Standard => tr(app.lang(), "Modo RAM: Estándar", "RAM Mode: Standard"),
            RamMode::AutoCacheCleanup => tr(
                app.lang(),
                "Modo RAM: Limpieza Caché (LRU)",
                "RAM Mode: Auto Cache (LRU)",
            ),
            RamMode::HybridStreaming => tr(
                app.lang(),
                "Modo RAM: Híbrido (Streaming)",
                "RAM Mode: Hybrid (Streaming)",
            ),
        };
        app.show_toast(lbl);
    }
    if free_cache_now {
        app.free_unused_ram_cache();
    }
    if sb_connect_now {
        let cfg = app.config.streamerbot.clone();
        app.config.save();
        app.streamerbot
            .connect_ws(&cfg.ws_host, cfg.ws_port, &cfg.ws_password);
    }
    if sb_disconnect_now {
        app.streamerbot.disconnect_ws();
    }
    if sb_fetch_actions {
        app.streamerbot.fetch_actions();
    }
    if sb_apply_http {
        app.config.save();
        if app.config.streamerbot.http_api_enabled {
            app.streamerbot
                .start_http_server(app.config.streamerbot.http_api_port);
        } else {
            app.streamerbot.stop_http_server();
        }
    }
    if let Some(url) = copy_url_toast {
        app.show_toast(format!(
            "{}: {}",
            tr(app.lang(), "URL copiada", "URL copied"),
            url
        ));
    }
}

fn settings_card(
    ui: &mut egui::Ui,
    title: &str,
    accent: Color32,
    body: impl FnOnce(&mut egui::Ui),
) {
    egui::Frame::NONE
        .fill(theme::BG_DARK)
        .corner_radius(CornerRadius::same(8))
        .stroke(Stroke::new(1.0_f32, theme::BORDER_SUBTLE))
        .inner_margin(egui::Margin::same(12))
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.label(icons::bold_text(title, 13.5).color(accent));
            ui.add_space(6.0);
            body(ui);
        });
}

fn device_combo(
    ui: &mut egui::Ui,
    label: &str,
    id: &str,
    value: &mut Option<String>,
    devices: &[String],
    none_label: &str,
) {
    ui.horizontal(|ui| {
        ui.label(RichText::new(label).color(Color32::WHITE));
        let sel = value.as_deref().unwrap_or(none_label);
        egui::ComboBox::from_id_salt(id)
            .selected_text(sel)
            .width(340.0)
            .show_ui(ui, |ui| {
                if ui.selectable_label(value.is_none(), none_label).clicked() {
                    *value = None;
                }
                for dev in devices {
                    if ui
                        .selectable_label(value.as_deref() == Some(dev.as_str()), dev)
                        .clicked()
                    {
                        *value = Some(dev.clone());
                    }
                }
            });
    });
}

fn hotkey_row(
    ui: &mut egui::Ui,
    label: &str,
    id: &str,
    binding: &mut Option<HotkeyBinding>,
    none_lbl: &str,
) -> bool {
    let mut changed = false;
    ui.horizontal(|ui| {
        ui.label(label);
        let current = binding
            .as_ref()
            .map(|b| b.display())
            .unwrap_or_else(|| none_lbl.to_string());
        egui::ComboBox::from_id_salt(id)
            .selected_text(current)
            .width(130.0)
            .show_ui(ui, |ui| {
                if ui.selectable_label(binding.is_none(), none_lbl).clicked() {
                    *binding = None;
                    changed = true;
                }
                for &k in AVAILABLE_HOTKEY_KEYS {
                    let is_sel = binding.as_ref().map(|b| b.key == k).unwrap_or(false);
                    if ui
                        .selectable_label(is_sel, format!("Ctrl+Shift+{}", k))
                        .clicked()
                    {
                        *binding = Some(HotkeyBinding {
                            ctrl: true,
                            alt: false,
                            shift: true,
                            key: k.to_string(),
                        });
                        changed = true;
                    }
                }
            });
    });
    changed
}
