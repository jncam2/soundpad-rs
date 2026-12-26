#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod audio;
mod control;
mod model;
mod ui;

use ui::app::SoundPadApp;

const APP_ICON_RGBA: &[u8] = include_bytes!("../assets/icon_64.rgba");

fn main() -> eframe::Result<()> {
    env_logger::init();

    // Emergency panic hook: immediately flushes the latest project snapshot to `autosave_recovery.json`
    // and writes `crash_log.txt` so no show/project edits are ever lost!
    let prev_hook = std::panic::take_hook();
    std::panic::set_hook(Box::new(move |info| {
        model::config::flush_emergency_autosave();
        model::config::write_crash_log(&info.to_string());
        prev_hook(info);
    }));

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
