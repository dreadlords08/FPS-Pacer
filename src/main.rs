use eframe::egui;
use std::{path::{Path, PathBuf}, process::Command, time::{Duration, Instant}};
use sysinfo::System;

struct App {
    fps_text: String,
    selected_exe: Option<PathBuf>,
    rtss_cli: String,
    status: String,
    last_scan: Instant,
    processes: Vec<(String, PathBuf)>,
    system: System,
    pin: bool,
}

impl Default for App {
    fn default() -> Self {
        Self {
            fps_text: "60".into(),
            selected_exe: None,
            rtss_cli: "rtss-cli.exe".into(),
            status: "Ready — connect to RTSS to apply a real frame cap.".into(),
            last_scan: Instant::now() - Duration::from_secs(5),
            processes: Vec::new(),
            system: System::new_all(),
            pin: false,
        }
    }
}

impl App {
    fn scan_processes(&mut self) {
        self.system.refresh_processes(sysinfo::ProcessesToUpdate::All, true);
        let mut found = Vec::new();
        for (pid, process) in self.system.processes() {
            let name = process.name().to_string_lossy().to_string();
            if name.to_ascii_lowercase().ends_with(".exe") {
                if let Some(path) = process.exe() {
                    found.push((format!("{name}  (PID {})", pid), path.to_path_buf()));
                }
            }
        }
        found.sort_by(|a, b| a.0.to_lowercase().cmp(&b.0.to_lowercase()));
        found.dedup_by(|a, b| a.1 == b.1);
        self.processes = found;
    }

    fn apply(&mut self) {
        let fps: u32 = match self.fps_text.trim().parse() {
            Ok(v) if (10..=1000).contains(&v) => v,
            _ => {
                self.status = "Enter a whole-number FPS target from 10 to 1000.".into();
                return;
            }
        };
        let Some(exe) = self.selected_exe.as_ref() else {
            self.status = "Select a running game or browse to its .exe first.".into();
            return;
        };
        let exe_name = match exe.file_name().and_then(|s| s.to_str()) {
            Some(s) => s,
            None => {
                self.status = "Could not read the selected executable name.".into();
                return;
            }
        };

        // rtss-cli communicates with RTSS and updates the selected application's profile.
        let output = Command::new(&self.rtss_cli)
            .args(["profile:set", exe_name, "FramerateLimit", &fps.to_string()])
            .output();

        match output {
            Ok(out) if out.status.success() => {
                self.status = format!("Applied {fps} FPS to {exe_name}. Keep RTSS running while gaming.");
            }
            Ok(out) => {
                let detail = String::from_utf8_lossy(&out.stderr);
                self.status = format!("RTSS command failed ({}). Is RTSS running and rtss-cli installed? {}",
                    out.status, detail.trim());
            }
            Err(e) => {
                self.status = format!("Could not launch rtss-cli.exe: {e}. Put it beside this app or add it to PATH.");
            }
        }
    }

    fn clear_limit(&mut self) {
        let Some(exe) = self.selected_exe.as_ref() else {
            self.status = "Select a game first.".into();
            return;
        };
        let Some(name) = exe.file_name().and_then(|s| s.to_str()) else { return; };
        match Command::new(&self.rtss_cli)
            .args(["profile:set", name, "FramerateLimit", "0"])
            .output() {
            Ok(o) if o.status.success() => self.status = format!("Removed FPS cap for {name}."),
            Ok(o) => self.status = format!("RTSS returned an error: {}", String::from_utf8_lossy(&o.stderr)),
            Err(e) => self.status = format!("Could not launch rtss-cli.exe: {e}"),
        }
    }

    fn choose_exe(&mut self) {
        if let Some(path) = rfd::FileDialog::new().add_filter("Windows executable", &["exe"]).pick_file() {
            self.selected_exe = Some(path);
        }
    }
}

impl eframe::App for App {
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        if self.last_scan.elapsed() > Duration::from_secs(3) {
            self.scan_processes();
            self.last_scan = Instant::now();
        }

        let bg = egui::Color32::from_rgb(30, 30, 30);
        let panel = egui::Color32::from_rgb(39, 39, 39);
        let green = egui::Color32::from_rgb(38, 190, 130);
        let mut style = (*ctx.style()).clone();
        style.visuals.dark_mode = true;
        style.visuals.panel_fill = bg;
        style.visuals.window_fill = bg;
        style.visuals.widgets.inactive.bg_fill = panel;
        style.visuals.widgets.hovered.bg_fill = egui::Color32::from_rgb(57, 57, 57);
        style.visuals.selection.bg_fill = green;
        ctx.set_style(style);

        egui::CentralPanel::default().show(ctx, |ui| {
            ui.add_space(8.0);
            ui.horizontal(|ui| {
                ui.vertical(|ui| {
                    ui.heading(egui::RichText::new("RECELIX FPS PACER").size(25.0).strong());
                    ui.label(egui::RichText::new("Simple per-game FPS cap with frame-pacing handled by RTSS.")
                        .color(egui::Color32::LIGHT_GRAY));
                });
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if ui.button(if self.pin { "📌 Pinned" } else { "Pin (UI only)" }).clicked() {
                        self.pin = !self.pin;
                        ctx.send_viewport_cmd(egui::ViewportCommand::WindowLevel(
                            if self.pin { egui::WindowLevel::AlwaysOnTop } else { egui::WindowLevel::Normal }
                        ));
                    }
                });
            });

            ui.add_space(14.0);
            ui.group(|ui| {
                ui.label(egui::RichText::new("TARGET GAME").strong());
                ui.horizontal(|ui| {
                    let selected = self.selected_exe.as_ref()
                        .map(|p| p.file_name().unwrap_or_default().to_string_lossy().to_string())
                        .unwrap_or_else(|| "No game selected".into());
                    ui.label(selected);
                    if ui.button("Browse .exe").clicked() { self.choose_exe(); }
                });
                ui.horizontal(|ui| {
                    ui.label("Running process:");
                    let mut current = self.selected_exe.clone();
                    let label = current.as_ref().and_then(|p| p.file_name())
                        .map(|s| s.to_string_lossy().to_string()).unwrap_or_default();
                    egui::ComboBox::from_id_salt("process_picker")
                        .selected_text(if label.is_empty() { "Select process…" } else { &label })
                        .width(270.0)
                        .show_ui(ui, |ui| {
                            for (name, path) in &self.processes {
                                if ui.selectable_label(current.as_ref() == Some(path), name).clicked() {
                                    current = Some(path.clone());
                                }
                            }
                        });
                    self.selected_exe = current;
                    if ui.button("↻").on_hover_text("Refresh process list").clicked() {
                        self.scan_processes();
                    }
                });
            });

            ui.add_space(10.0);
            ui.group(|ui| {
                ui.label(egui::RichText::new("FRAME RATE LIMIT").strong());
                ui.horizontal(|ui| {
                    ui.add(egui::TextEdit::singleline(&mut self.fps_text).desired_width(90.0).font(egui::TextStyle::Heading));
                    ui.label("FPS");
                    for v in [30, 60, 90, 120, 144, 165, 240] {
                        if ui.small_button(v.to_string()).clicked() { self.fps_text = v.to_string(); }
                    }
                });
                ui.horizontal(|ui| {
                    if ui.add_sized([130.0, 38.0], egui::Button::new(egui::RichText::new("APPLY").strong().color(egui::Color32::WHITE).background_color(green))).clicked() {
                        self.apply();
                    }
                    if ui.add_sized([130.0, 38.0], egui::Button::new("DISABLE LIMIT")).clicked() {
                        self.clear_limit();
                    }
                });
            });

            ui.add_space(10.0);
            ui.group(|ui| {
                ui.label(egui::RichText::new("BACKEND").strong());
                ui.horizontal(|ui| {
                    ui.label("RTSS CLI:");
                    ui.add(egui::TextEdit::singleline(&mut self.rtss_cli).desired_width(300.0));
                });
                ui.label(egui::RichText::new("Requires RivaTuner Statistics Server + rtss-cli.exe.").color(egui::Color32::GRAY));
                ui.label(egui::RichText::new("The game profile is updated through RTSS; this app does not inject code into games.")
                    .color(egui::Color32::GRAY));
            });

            ui.add_space(10.0);
            ui.label(egui::RichText::new("STATUS").strong());
            ui.label(&self.status);
            ui.add_space(8.0);
            ui.separator();
            ui.label(egui::RichText::new("Frame-time target reference").strong());
            let fps: f32 = self.fps_text.parse().unwrap_or(60.0).max(1.0);
            ui.label(format!("{} FPS  ≈  {:.2} ms per frame", fps as u32, 1000.0 / fps));
            ui.label(egui::RichText::new("Live FPS / frame-time graph is not included in this first build.").italics().color(egui::Color32::GRAY));
        });
        ctx.request_repaint_after(Duration::from_millis(250));
    }
}

fn main() -> eframe::Result<()> {
    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_inner_size([760.0, 590.0])
            .with_min_inner_size([650.0, 500.0])
            .with_title("Recelix FPS Pacer"),
        ..Default::default()
    };
    eframe::run_native("Recelix FPS Pacer", options, Box::new(|_cc| Ok(Box::<App>::default())))
}
