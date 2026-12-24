#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

use egui::{Color32, CornerRadius, RichText, Stroke, Vec2};
use std::fs;
use std::os::windows::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::Command;

const APP_BYTES: &[u8] = include_bytes!("../../target/release/soundpad-rs.exe");
const APP_ICON_RGBA: &[u8] = include_bytes!("../../assets/icon_64.rgba");
const ROBOTO_REG: &[u8] = include_bytes!("../../assets/fonts/RobotoCondensed-Regular.ttf");
const APP_VERSION: &str = "0.0.5";
const CREATE_NO_WINDOW: u32 = 0x08000000;

enum InstallStage {
    Configure,
    Done(PathBuf),
    Error(String),
}

struct InstallerApp {
    install_dir: String,
    create_desktop_shortcut: bool,
    create_start_menu_shortcut: bool,
    register_uninstaller: bool,
    launch_after: bool,
    stage: InstallStage,
}

impl InstallerApp {
    fn new(cc: &eframe::CreationContext<'_>) -> Self {
        let mut fonts = egui::FontDefinitions::default();
        fonts.font_data.insert(
            "roboto_condensed".to_owned(),
            egui::FontData::from_static(ROBOTO_REG).into(),
        );
        fonts
            .families
            .entry(egui::FontFamily::Proportional)
            .or_default()
            .insert(0, "roboto_condensed".to_owned());
        cc.egui_ctx.set_fonts(fonts);

        let mut visuals = egui::Visuals::dark();
        visuals.panel_fill = Color32::from_rgb(15, 17, 23);
        visuals.window_fill = Color32::from_rgb(22, 26, 35);
        visuals.widgets.inactive.bg_fill = Color32::from_rgb(30, 35, 47);
        visuals.widgets.hovered.bg_fill = Color32::from_rgb(42, 50, 66);
        cc.egui_ctx.set_visuals(visuals);

        let default_dir = std::env::var("LOCALAPPDATA")
            .map(|d| PathBuf::from(d).join("Programs").join("SoundPad RS"))
            .unwrap_or_else(|_| PathBuf::from(r"C:\SoundPad RS"));

        Self {
            install_dir: default_dir.to_string_lossy().to_string(),
            create_desktop_shortcut: true,
            create_start_menu_shortcut: true,
            register_uninstaller: true,
            launch_after: true,
            stage: InstallStage::Configure,
        }
    }

    fn run_install(&mut self) {
        let dest = PathBuf::from(self.install_dir.trim());
        if dest.as_os_str().is_empty() {
            self.stage = InstallStage::Error("Selecciona una carpeta de instalación válida.".into());
            return;
        }

        if let Err(e) = fs::create_dir_all(&dest) {
            self.stage = InstallStage::Error(format!(
                "No se pudo crear la carpeta {:?}: {} (prueba con otra carpeta o ejecuta como Administrador)",
                dest, e
            ));
            return;
        }

        let exe_path = dest.join("soundpad-rs.exe");
        if let Err(e) = fs::write(&exe_path, APP_BYTES) {
            self.stage = InstallStage::Error(format!(
                "No se pudo copiar soundpad-rs.exe (cierra la aplicación si está abierta): {}",
                e
            ));
            return;
        }

        // Write clean uninstaller script
        let uninstall_cmd = dest.join("uninstall.cmd");
        let uninstall_content = format!(
            "@echo off\r\n\
             echo Desinstalando SoundPad RS...\r\n\
             taskkill /F /IM soundpad-rs.exe >nul 2>&1\r\n\
             del /F /Q \"%USERPROFILE%\\Desktop\\SoundPad RS.lnk\" >nul 2>&1\r\n\
             rmdir /S /Q \"%APPDATA%\\Microsoft\\Windows\\Start Menu\\Programs\\SoundPad RS\" >nul 2>&1\r\n\
             reg delete \"HKCU\\Software\\Microsoft\\Windows\\CurrentVersion\\Uninstall\\SoundPadRS\" /f >nul 2>&1\r\n\
             echo SoundPad RS desinstalado.\r\n\
             start /b \"\" cmd /c \"timeout /t 1 /nobreak >nul & rmdir /S /Q \\\"{}\\\"\"\r\n",
            dest.display()
        );
        let _ = fs::write(&uninstall_cmd, uninstall_content);

        // Create shortcuts & register in Windows Apps via hidden PowerShell
        let ps_exe = escape_ps(&exe_path);
        let ps_dir = escape_ps(&dest);
        let ps_uninst = escape_ps(&uninstall_cmd);

        let mut ps_lines: Vec<String> = Vec::new();
        ps_lines.push("$ws = New-Object -ComObject WScript.Shell".to_string());

        if self.create_desktop_shortcut {
            ps_lines.push(format!(
                "$desk = [Environment]::GetFolderPath('Desktop'); \
                 $s = $ws.CreateShortcut((Join-Path $desk 'SoundPad RS.lnk')); \
                 $s.TargetPath = '{exe}'; $s.WorkingDirectory = '{dir}'; \
                 $s.Description = 'SoundPad RS - Broadcast Audio Workstation'; $s.Save()",
                exe = ps_exe,
                dir = ps_dir
            ));
        }

        if self.create_start_menu_shortcut {
            ps_lines.push(format!(
                "$sm = Join-Path ([Environment]::GetFolderPath('Programs')) 'SoundPad RS'; \
                 New-Item -ItemType Directory -Force -Path $sm | Out-Null; \
                 $s1 = $ws.CreateShortcut((Join-Path $sm 'SoundPad RS.lnk')); \
                 $s1.TargetPath = '{exe}'; $s1.WorkingDirectory = '{dir}'; $s1.Save(); \
                 $s2 = $ws.CreateShortcut((Join-Path $sm 'Desinstalar SoundPad RS.lnk')); \
                 $s2.TargetPath = '{uninst}'; $s2.WorkingDirectory = '{dir}'; $s2.Save()",
                exe = ps_exe,
                dir = ps_dir,
                uninst = ps_uninst
            ));
        }

        if self.register_uninstaller {
            let kb_size = (APP_BYTES.len() / 1024).max(1);
            ps_lines.push(format!(
                "$k = 'HKCU:\\Software\\Microsoft\\Windows\\CurrentVersion\\Uninstall\\SoundPadRS'; \
                 New-Item -Path $k -Force | Out-Null; \
                 Set-ItemProperty -Path $k -Name 'DisplayName' -Value 'SoundPad RS'; \
                 Set-ItemProperty -Path $k -Name 'DisplayVersion' -Value '{ver}'; \
                 Set-ItemProperty -Path $k -Name 'Publisher' -Value 'SoundPad RS'; \
                 Set-ItemProperty -Path $k -Name 'InstallLocation' -Value '{dir}'; \
                 Set-ItemProperty -Path $k -Name 'DisplayIcon' -Value '{exe}'; \
                 Set-ItemProperty -Path $k -Name 'UninstallString' -Value '\"{uninst}\"'; \
                 Set-ItemProperty -Path $k -Name 'EstimatedSize' -Type DWord -Value {kb}",
                ver = APP_VERSION,
                dir = ps_dir,
                exe = ps_exe,
                uninst = ps_uninst,
                kb = kb_size
            ));
        }

        let script = ps_lines.join("; ");
        let _ = Command::new("powershell.exe")
            .args(["-NoProfile", "-WindowStyle", "Hidden", "-Command", &script])
            .creation_flags(CREATE_NO_WINDOW)
            .status();

        if self.launch_after {
            let _ = Command::new(&exe_path).current_dir(&dest).spawn();
        }

        self.stage = InstallStage::Done(exe_path);
    }
}

fn escape_ps(path: &Path) -> String {
    path.to_string_lossy().replace('\'', "''")
}

impl eframe::App for InstallerApp {
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        egui::CentralPanel::default()
            .frame(
                egui::Frame::NONE
                    .fill(Color32::from_rgb(15, 17, 23))
                    .inner_margin(egui::Margin::same(22)),
            )
            .show(ctx, |ui| {
                // Header
                ui.horizontal(|ui| {
                    ui.vertical(|ui| {
                        ui.label(
                            RichText::new(format!("Instalador de SoundPad RS v{}", APP_VERSION))
                                .size(21.0)
                                .strong()
                                .color(Color32::WHITE),
                        );
                        ui.label(
                            RichText::new("Estación de Audio Broadcast • Botonera, Editor de Onda y Doble Playlist (100% Rust)")
                                .size(12.0)
                                .color(Color32::from_rgb(148, 163, 184)),
                        );
                    });
                });

                ui.add_space(12.0);
                ui.separator();
                ui.add_space(12.0);

                match &self.stage {
                    InstallStage::Configure => {
                        ui.label(
                            RichText::new("Carpeta de instalación:")
                                .size(13.0)
                                .strong()
                                .color(Color32::WHITE),
                        );
                        ui.add_space(4.0);
                        ui.horizontal(|ui| {
                            ui.add(
                                egui::TextEdit::singleline(&mut self.install_dir)
                                    .desired_width(ui.available_width() - 104.0),
                            );
                            if ui.button("Explorar...").clicked() {
                                if let Some(folder) = rfd::FileDialog::new().pick_folder() {
                                    self.install_dir =
                                        folder.join("SoundPad RS").to_string_lossy().to_string();
                                }
                            }
                        });

                        ui.add_space(14.0);

                        egui::Frame::NONE
                            .fill(Color32::from_rgb(22, 26, 35))
                            .corner_radius(CornerRadius::same(8))
                            .stroke(Stroke::new(1.0_f32, Color32::from_rgb(48, 56, 74)))
                            .inner_margin(egui::Margin::same(12))
                            .show(ui, |ui| {
                                ui.set_width(ui.available_width());
                                ui.checkbox(
                                    &mut self.create_desktop_shortcut,
                                    "Crear acceso directo en el Escritorio",
                                );
                                ui.checkbox(
                                    &mut self.create_start_menu_shortcut,
                                    "Crear acceso directo en el Menú Inicio",
                                );
                                ui.checkbox(
                                    &mut self.register_uninstaller,
                                    "Registrar en Aplicaciones de Windows (con desinstalador)",
                                );
                                ui.checkbox(
                                    &mut self.launch_after,
                                    "Abrir SoundPad RS al terminar la instalación",
                                );
                            });

                        ui.add_space(12.0);
                        let mb = APP_BYTES.len() as f64 / (1024.0 * 1024.0);
                        ui.label(
                            RichText::new(format!(
                                "Espacio requerido: {:.1} MB • Sin dependencias externas",
                                mb
                            ))
                            .size(11.5)
                            .color(Color32::from_rgb(148, 163, 184)),
                        );

                        ui.with_layout(egui::Layout::bottom_up(egui::Align::RIGHT), |ui| {
                            ui.horizontal(|ui| {
                                if ui
                                    .add(
                                        egui::Button::new(
                                            RichText::new("Instalar SoundPad RS")
                                                .size(14.0)
                                                .strong()
                                                .color(Color32::WHITE),
                                        )
                                        .fill(Color32::from_rgb(16, 185, 129))
                                        .min_size(Vec2::new(200.0, 38.0)),
                                    )
                                    .clicked()
                                {
                                    self.run_install();
                                }
                                if ui
                                    .add(egui::Button::new("Cancelar").min_size(Vec2::new(96.0, 38.0)))
                                    .clicked()
                                {
                                    ctx.send_viewport_cmd(egui::ViewportCommand::Close);
                                }
                            });
                        });
                    }
                    InstallStage::Done(exe_path) => {
                        let exe_clone = exe_path.clone();
                        egui::Frame::NONE
                            .fill(Color32::from_rgba_unmultiplied(16, 185, 129, 32))
                            .corner_radius(CornerRadius::same(8))
                            .stroke(Stroke::new(1.5_f32, Color32::from_rgb(16, 185, 129)))
                            .inner_margin(egui::Margin::same(16))
                            .show(ui, |ui| {
                                ui.set_width(ui.available_width());
                                ui.label(
                                    RichText::new("Instalación completada con éxito")
                                        .size(16.0)
                                        .strong()
                                        .color(Color32::from_rgb(52, 211, 153)),
                                );
                                ui.add_space(6.0);
                                ui.label(format!("Instalado en: {}", exe_clone.display()));
                            });

                        ui.with_layout(egui::Layout::bottom_up(egui::Align::RIGHT), |ui| {
                            ui.horizontal(|ui| {
                                if ui
                                    .add(
                                        egui::Button::new(
                                            RichText::new("Finalizar")
                                                .size(13.5)
                                                .strong()
                                                .color(Color32::WHITE),
                                        )
                                        .fill(Color32::from_rgb(59, 130, 246))
                                        .min_size(Vec2::new(120.0, 36.0)),
                                    )
                                    .clicked()
                                {
                                    ctx.send_viewport_cmd(egui::ViewportCommand::Close);
                                }
                                if ui
                                    .add(
                                        egui::Button::new("Abrir SoundPad RS")
                                            .min_size(Vec2::new(150.0, 36.0)),
                                    )
                                    .clicked()
                                {
                                    let _ = Command::new(&exe_clone).spawn();
                                }
                            });
                        });
                    }
                    InstallStage::Error(err) => {
                        let msg = err.clone();
                        egui::Frame::NONE
                            .fill(Color32::from_rgba_unmultiplied(239, 68, 68, 32))
                            .corner_radius(CornerRadius::same(8))
                            .stroke(Stroke::new(1.5_f32, Color32::from_rgb(239, 68, 68)))
                            .inner_margin(egui::Margin::same(16))
                            .show(ui, |ui| {
                                ui.set_width(ui.available_width());
                                ui.label(
                                    RichText::new("Error durante la instalación")
                                        .size(15.0)
                                        .strong()
                                        .color(Color32::from_rgb(248, 113, 113)),
                                );
                                ui.add_space(6.0);
                                ui.label(msg);
                            });

                        ui.with_layout(egui::Layout::bottom_up(egui::Align::RIGHT), |ui| {
                            if ui.button("Volver").clicked() {
                                self.stage = InstallStage::Configure;
                            }
                        });
                    }
                }
            });
    }
}

fn main() -> eframe::Result<()> {
    let icon = std::sync::Arc::new(egui::IconData {
        rgba: APP_ICON_RGBA.to_vec(),
        width: 64,
        height: 64,
    });
    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_title(format!("Instalador — SoundPad RS v{}", APP_VERSION))
            .with_icon(icon)
            .with_inner_size([560.0, 360.0])
            .with_resizable(false),
        ..Default::default()
    };

    eframe::run_native(
        "SoundPad RS Setup",
        options,
        Box::new(|cc| Ok(Box::new(InstallerApp::new(cc)))),
    )
}
