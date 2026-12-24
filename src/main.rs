#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod audio;
mod control;
mod model;
mod ui;

use ui::app::SoundPadApp;

const APP_ICON_RGBA: &[u8] = include_bytes!("../assets/icon_64.rgba");

fn main() -> eframe::Result<()> {
    env_logger::init();

    let icon = std::sync::Arc::new(egui::IconData {
        rgba: APP_ICON_RGBA.to_vec(),
        width: 64,
        height: 64,
    });

    let native_options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_title(format!(
                "SoundPad RS v{} — Broadcast Audio Workstation",
                env!("CARGO_PKG_VERSION")
            ))
            .with_icon(icon)
            .with_inner_size([1360.0, 840.0])
            .with_min_inner_size([1024.0, 680.0])
            .with_drag_and_drop(true),
        ..Default::default()
    };

    eframe::run_native(
        "SoundPad RS",
        native_options,
        Box::new(|cc| Ok(Box::new(SoundPadApp::new(cc)))),
    )
}
