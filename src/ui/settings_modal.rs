use crate::audio::mixer::BusId;
use crate::control::hotkeys::AVAILABLE_HOTKEY_KEYS;
use crate::model::pad::HotkeyBinding;
use crate::ui::app::SoundPadApp;
use crate::ui::icons::{self, Icon};
use crate::ui::theme;
use egui::{Color32, RichText, Vec2};

pub fn show_settings_modal(app: &mut SoundPadApp, ctx: &egui::Context) {
    if !app.settings_open {
        return;
    }

    let mut open = app.settings_open;
    let mut apply_audio = false;
    let mut reconnect_midi = false;
    let mut rebuild_hotkeys = false;
    let mut toggle_record = false;

    let viewport_id = egui::ViewportId::from_hash_of("settings_viewport");
    let builder = egui::ViewportBuilder::default()
        .with_title("SoundPad RS — Configuración de Audio, Entradas/Salidas, MIDI y Atajos")
        .with_icon(theme::app_icon())
        .with_inner_size([660.0, 600.0])
        .with_min_inner_size([560.0, 480.0]);

    ctx.show_viewport_immediate(viewport_id, builder, |vp_ctx, _class| {
        if vp_ctx.input(|i| i.viewport().close_requested()) {
            open = false;
        }
        egui::CentralPanel::default()
            .frame(
                egui::Frame::NONE
                    .fill(theme::BG_PANEL)
                    .inner_margin(egui::Margin::same(14)),
            )
            .show(vp_ctx, |ui| {
                egui::ScrollArea::vertical().show(ui, |ui| {
                // 1. Multi-Output Audio Devices
                ui.label(icons::bold_text("SALIDAS DE AUDIO SIMULTÁNEAS (WASAPI)", 15.0).color(theme::ACCENT_CYAN));
                ui.label(
                    RichText::new("Puedes enviar la Salida Principal (Aire) y el Monitoreo (Audífonos/Cue) a dos tarjetas o cables virtuales (Voicemeeter / VB-Cable) distintos al mismo tiempo.")
                        .size(11.5)
                        .color(theme::TEXT_MUTED),
                );
                ui.add_space(6.0);

                let outputs = app.audio.available_outputs.clone();

                device_combo(
                    ui,
                    "Salida Principal (Main / Aire):",
                    "cfg_main_out",
                    &mut app.config.audio.main_output,
                    &outputs,
                    "Predeterminado de Windows",
                );
                device_combo(
                    ui,
                    "Salida de Monitoreo (Monitor / Cue):",
                    "cfg_mon_out",
                    &mut app.config.audio.monitor_output,
                    &outputs,
                    "Desactivado (usar Main)",
                );
                device_combo(
                    ui,
                    "Salida Auxiliar 1 (Aux 1):",
                    "cfg_aux1_out",
                    &mut app.config.audio.aux1_output,
                    &outputs,
                    "Desactivado",
                );
                device_combo(
                    ui,
                    "Salida Auxiliar 2 (Aux 2):",
                    "cfg_aux2_out",
                    &mut app.config.audio.aux2_output,
                    &outputs,
                    "Desactivado",
                );

                ui.add_space(6.0);
                ui.horizontal(|ui| {
                    if icons::icon_label_btn(
                        ui,
                        Icon::Check,
                        "Aplicar Audio",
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
                        "Refrescar Dispositivos",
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
                    ui.label(RichText::new(format!("Error: {}", err)).color(theme::ACCENT_RED));
                }

                // Active Bus status summary
                ui.add_space(4.0);
                ui.horizontal_wrapped(|ui| {
                    for bus in BusId::ALL {
                        if let Some(dev) = app.audio.bus_device_name(bus) {
                            theme::badge(
                                ui,
                                &format!("{}: {}", bus.label(), dev),
                                theme::BG_DARK,
                                theme::ACCENT_EMERALD,
                            );
                        }
                    }
                });

                ui.add_space(10.0);
                ui.separator();

                // 2. Audio Input & Quick Clip Recording
                ui.label(icons::bold_text("ENTRADA DE AUDIO Y GRABACIÓN RÁPIDA A PAD", 15.0).color(theme::ACCENT_AMBER));
                let inputs = app.audio.available_inputs.clone();
                device_combo(
                    ui,
                    "Dispositivo de Entrada:",
                    "cfg_in_dev",
                    &mut app.config.audio.input_device,
                    &inputs,
                    "Ninguno",
                );

                ui.horizontal(|ui| {
                    if ui
                        .checkbox(
                            &mut app.config.audio.input_monitor_enabled,
                            "Monitorear señal de entrada (Passthrough a Cue)",
                        )
                        .changed()
                    {
                        app.audio
                            .recorder
                            .set_monitor_enabled(app.config.audio.input_monitor_enabled);
                        app.config.save();
                    }
                });

                ui.horizontal(|ui| {
                    let (il, ir) = app.audio.recorder.meters.load();
                    ui.label("Nivel Entrada:");
                    let (r, _) = ui.allocate_exact_size(Vec2::new(200.0, 14.0), egui::Sense::hover());
                    theme::draw_vu_horizontal(ui.painter(), r, il, ir);

                    let is_rec = app.audio.recorder.is_recording();
                    let has_input = app.audio.recorder.device_name.is_some();
                    ui.add_enabled_ui(has_input, |ui| {
                        if icons::icon_label_btn(
                            ui,
                            if is_rec { Icon::Stop } else { Icon::Record },
                            if is_rec {
                                "Detener y Guardar en Pad"
                            } else {
                                "Grabar Clip WAV"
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

                ui.add_space(10.0);
                ui.separator();

                // 3. MIDI Controller
                ui.label(icons::bold_text("CONTROLADOR MIDI", 15.0).color(theme::ACCENT_VIOLET));
                let midi_ports = app.midi.available_ports.clone();
                ui.horizontal(|ui| {
                    ui.label("Puerto de Entrada MIDI:");
                    let selected = app
                        .config
                        .midi_input_port
                        .as_deref()
                        .unwrap_or("Desconectado");
                    egui::ComboBox::from_id_salt("cfg_midi_port")
                        .selected_text(selected)
                        .width(300.0)
                        .show_ui(ui, |ui| {
                            if ui
                                .selectable_label(app.config.midi_input_port.is_none(), "Desconectado")
                                .clicked()
                            {
                                app.config.midi_input_port = None;
                                reconnect_midi = true;
                            }
                            for port in &midi_ports {
                                if ui
                                    .selectable_label(
                                        app.config.midi_input_port.as_deref() == Some(port.as_str()),
                                        port,
                                    )
                                    .clicked()
                                {
                                    app.config.midi_input_port = Some(port.clone());
                                    reconnect_midi = true;
                                }
                            }
                        });
                });
                if let Some(p) = &app.midi.connected_port {
                    ui.label(
                        RichText::new(format!("Conectado a '{}'. Usa 'MIDI Learn' en el editor de cualquier pad.", p))
                            .size(11.5)
                            .color(theme::ACCENT_EMERALD),
                    );
                } else if let Some(err) = &app.midi.last_error {
                    ui.label(RichText::new(format!("Error: {}", err)).color(theme::ACCENT_RED));
                }

                ui.add_space(10.0);
                ui.separator();

                // 4. Global Hotkeys & Stop All Fade
                ui.label(icons::bold_text("ATAJOS GLOBALES Y GRILLA", 15.0).color(theme::ACCENT_BLUE));
                if ui
                    .checkbox(
                        &mut app.config.global_hotkeys_enabled,
                        "Habilitar atajos de teclado globales (funcionan incluso en segundo plano)",
                    )
                    .changed()
                {
                    rebuild_hotkeys = true;
                    app.config.save();
                }

                ui.horizontal(|ui| {
                    ui.label("Fade-out de Stop All:");
                    if ui
                        .add(
                            egui::DragValue::new(&mut app.project.stop_all_fade_ms)
                                .range(5.0..=5000.0)
                                .speed(10.0)
                                .suffix(" ms"),
                        )
                        .changed()
                    {
                        app.project_dirty = true;
                    }
                });

                // Stop All Pads Global Hotkey
                if hotkey_row(
                    ui,
                    "Atajo Stop All Pads:",
                    "hk_stop_pads",
                    &mut app.project.stop_all_hotkey,
                ) {
                    app.project_dirty = true;
                    rebuild_hotkeys = true;
                }

                // Stop All Playlists Global Hotkey
                if hotkey_row(
                    ui,
                    "Atajo Stop Playlists:",
                    "hk_stop_pls",
                    &mut app.project.stop_playlists_hotkey,
                ) {
                    app.project_dirty = true;
                    rebuild_hotkeys = true;
                }

                ui.add_space(8.0);
                // Grid size selector
                ui.horizontal(|ui| {
                    ui.label("Tamaño de grilla SoundPad:");
                    for (cols, rows, lbl) in [(4, 4, "4×4 (16)"), (5, 4, "5×4 (20)"), (4, 3, "4×3 (12)")] {
                        let active = app.project.grid_cols == cols && app.project.grid_rows == rows;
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
            });
        });
    });

    app.settings_open = open;

    if apply_audio {
        app.audio.apply_config(&app.config.audio);
        app.config.save();
        app.show_toast("Configuración de audio aplicada");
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
) -> bool {
    let mut changed = false;
    ui.horizontal(|ui| {
        ui.label(label);
        let current = binding
            .as_ref()
            .map(|b| b.display())
            .unwrap_or_else(|| "Ninguno".to_string());
        egui::ComboBox::from_id_salt(id)
            .selected_text(current)
            .width(130.0)
            .show_ui(ui, |ui| {
                if ui.selectable_label(binding.is_none(), "Ninguno").clicked() {
                    *binding = None;
                    changed = true;
                }
                for &k in AVAILABLE_HOTKEY_KEYS {
                    let is_sel = binding.as_ref().map(|b| b.key == k).unwrap_or(false);
                    if ui.selectable_label(is_sel, format!("Ctrl+Shift+{}", k)).clicked() {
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
