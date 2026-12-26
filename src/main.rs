mod icons;
mod rtss;
mod shm;
mod telemetry;
mod temps;
mod usage;

use eframe::egui;
use std::{collections::{HashMap, VecDeque}, path::{Path, PathBuf}, time::{Duration, Instant}};
use sysinfo::System;

struct Running {
    name: String,
    path: PathBuf,
    pid: u32,
    memory: u64,
}

struct App {
    fps_text: String,
    selected_exe: Option<PathBuf>,
    rtss_cli: String,
    status: String,
    last_scan: Instant,
    processes: Vec<Running>,
    show_all: bool,
    icons: HashMap<PathBuf, Option<egui::TextureHandle>>,
    monitor: usage::Monitor,
    usage: usage::Usage,
    last_usage: Instant,
    system: System,
    pin: bool,
    mini: bool,
    /// Full window size, maximized state and pin state, restored when leaving pop-out.
    before_mini: (egui::Vec2, bool, bool),
    live: Result<Option<telemetry::Sample>, String>,
    history: VecDeque<f32>,
    monitored: Option<PathBuf>,
    last_sample: Instant,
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
            show_all: false,
            icons: HashMap::new(),
            monitor: usage::Monitor::new(),
            usage: usage::Usage::default(),
            last_usage: Instant::now() - Duration::from_secs(5),
            system: System::new_all(),
            pin: false,
            mini: false,
            before_mini: (egui::vec2(760.0, 800.0), false, false),
            live: Ok(None),
            history: VecDeque::new(),
            monitored: None,
            last_sample: Instant::now(),
        }
    }
}

impl App {
    fn scan_processes(&mut self) {
        self.system.refresh_processes(sysinfo::ProcessesToUpdate::All, true);
        // By default only list programs that have a window, so services stay hidden.
        let windowed = icons::windowed_pids();
        let mut found = Vec::new();
        for (pid, process) in self.system.processes() {
            let name = process.name().to_string_lossy().to_string();
            let pid = pid.as_u32();
            if !name.to_ascii_lowercase().ends_with(".exe") || pid == std::process::id() {
                continue;
            }
            if !self.show_all && !windowed.contains(&pid) {
                continue;
            }
            if let Some(path) = process.exe() {
                found.push(Running { name, path: path.to_path_buf(), pid, memory: process.memory() });
            }
        }
        // Same program several times: keep the one using the most memory.
        found.sort_by(|a, b| a.name.to_lowercase().cmp(&b.name.to_lowercase())
            .then_with(|| a.path.cmp(&b.path))
            .then(b.memory.cmp(&a.memory)));
        found.dedup_by(|a, b| a.path == b.path);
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
        let Some(exe) = self.selected_exe.clone() else {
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

        if !self.rtss_running() {
            self.status = "RTSS is not running. Start RivaTuner Statistics Server first.".into();
            return;
        }
        self.status = match rtss::set_limit(&self.rtss_cli, exe_name, fps) {
            Ok(()) => format!("Saved {fps} FPS to the RTSS profile for {exe_name}. Keep RTSS running while gaming."),
            Err(e) => e,
        };
    }

    fn clear_limit(&mut self) {
        let Some(exe) = self.selected_exe.clone() else {
            self.status = "Select a game first.".into();
            return;
        };
        let Some(name) = exe.file_name().and_then(|s| s.to_str()) else { return; };
        // Without RTSS, rtss-cli reads back 0, which would look like a successful disable.
        if !self.rtss_running() {
            self.status = "RTSS is not running. Start RivaTuner Statistics Server first.".into();
            return;
        }
        self.status = match rtss::set_limit(&self.rtss_cli, name, 0) {
            Ok(()) => format!("Removed the per-game FPS cap for {name}."),
            Err(e) => e,
        };
    }

    fn rtss_running(&mut self) -> bool {
        self.system.refresh_processes(sysinfo::ProcessesToUpdate::All, true);
        self.system.processes().values()
            .any(|p| p.name().to_string_lossy().eq_ignore_ascii_case("RTSS.exe"))
    }

    fn sample_telemetry(&mut self) {
        if self.monitored != self.selected_exe {
            self.monitored = self.selected_exe.clone();
            self.history.clear();
            self.live = Ok(None);
        } else if self.last_sample.elapsed() < Duration::from_millis(100) {
            return;
        }
        self.last_sample = Instant::now();
        let Some(name) = self.monitored.as_ref().and_then(|p| p.file_name()).and_then(|s| s.to_str()) else {
            return;
        };
        self.live = telemetry::read(name);
        if let Ok(Some(sample)) = &self.live {
            self.history.push_back(sample.frametime_ms);
            if self.history.len() > 200 {
                self.history.pop_front();
            }
        }
    }

    fn show_telemetry(&self, ui: &mut egui::Ui, green: egui::Color32) {
        ui.label(egui::RichText::new("LIVE FPS / FRAMETIME").strong());
        match &self.live {
            Ok(Some(s)) => {
                ui.label(egui::RichText::new(format!(
                    "FPS: {:.0}  |  Frametime: {:.2} ms  |  API: {}", s.fps, s.frametime_ms, s.api
                )).size(20.0));
            }
            Ok(None) => { ui.label("No frame data. Select a game that is running and rendering."); }
            Err(e) => { ui.label(e); }
        }
        ui.label(egui::RichText::new(self.temperature_text()).size(18.0))
            .on_hover_text("CPU temperature needs MSI Afterburner running.");
        self.graph(ui, 110.0, green);
        ui.label(egui::RichText::new("Sampled 10 times a second from RTSS; very short spikes can be missed.")
            .color(egui::Color32::GRAY));
    }

    fn temperature_text(&self) -> String {
        let show = |t: Option<f32>| t.map_or("N/A".to_string(), |t| format!("{t:.0} °C"));
        format!("CPU temp: {}  |  GPU temp: {}", show(self.usage.temps.cpu), show(self.usage.temps.gpu))
    }

    fn graph(&self, ui: &mut egui::Ui, height: f32, green: egui::Color32) {
        let (rect, _) = ui.allocate_exact_size(egui::vec2(ui.available_width(), height), egui::Sense::hover());
        let painter = ui.painter_at(rect);
        painter.rect_filled(rect, 6.0, egui::Color32::from_rgb(45, 45, 45));
        // The scale stops at 100 ms so one loading stall does not flatten everything else.
        let top = self.history.iter().copied().fold(33.4_f32, f32::max).min(100.0);
        let step = rect.width() / 199.0;
        let first = rect.right() - step * self.history.len().saturating_sub(1) as f32;
        let points: Vec<egui::Pos2> = self.history.iter().enumerate()
            .map(|(i, ms)| egui::pos2(first + i as f32 * step, rect.bottom() - (ms / top).min(0.98) * rect.height()))
            .collect();
        painter.add(egui::Shape::line(points, egui::Stroke::new(2.0_f32, green)));
        painter.text(rect.left_top() + egui::vec2(6.0, 4.0), egui::Align2::LEFT_TOP,
            format!("{top:.0} ms"), egui::FontId::proportional(12.0), egui::Color32::GRAY);
    }

    fn set_mini(&mut self, ctx: &egui::Context, mini: bool) {
        use egui::ViewportCommand as Cmd;
        self.mini = mini;
        if mini {
            let (size, maximized) = ctx.input(|i| {
                let v = i.viewport();
                (v.inner_rect.map(|r| r.size()), v.maximized.unwrap_or(false))
            });
            self.before_mini = (size.unwrap_or(self.before_mini.0), maximized, self.pin);
            self.pin = true;
            ctx.send_viewport_cmd(Cmd::Maximized(false));
            ctx.send_viewport_cmd(Cmd::MinInnerSize(egui::vec2(320.0, 230.0)));
            ctx.send_viewport_cmd(Cmd::InnerSize(egui::vec2(420.0, 260.0)));
        } else {
            let (size, maximized, pin) = self.before_mini;
            self.pin = pin;
            ctx.send_viewport_cmd(Cmd::MinInnerSize(egui::vec2(650.0, 500.0)));
            ctx.send_viewport_cmd(Cmd::InnerSize(size));
            ctx.send_viewport_cmd(Cmd::Maximized(maximized));
        }
        self.send_window_level(ctx);
    }

    fn send_window_level(&self, ctx: &egui::Context) {
        ctx.send_viewport_cmd(egui::ViewportCommand::WindowLevel(
            if self.pin { egui::WindowLevel::AlwaysOnTop } else { egui::WindowLevel::Normal }
        ));
    }

    /// The small floating window: live numbers and graph only.
    fn show_mini(&mut self, ctx: &egui::Context, green: egui::Color32) {
        egui::CentralPanel::default().show(ctx, |ui| {
            ui.horizontal(|ui| {
                if ui.button(if self.pin { "📌 Pinned" } else { "📌 Pin" }).clicked() {
                    self.pin = !self.pin;
                    self.send_window_level(ctx);
                }
                if ui.button("Full window").clicked() {
                    self.set_mini(ctx, false);
                }
            });
            let game = self.selected_exe.as_ref().and_then(|p| p.file_name())
                .map_or("No game selected".into(), |n| n.to_string_lossy().to_string());
            ui.label(egui::RichText::new(game).color(egui::Color32::GRAY));
            match &self.live {
                Ok(Some(s)) => ui.label(egui::RichText::new(format!(
                    "FPS: {:.0}  |  {:.2} ms  |  {}", s.fps, s.frametime_ms, s.api)).size(20.0)),
                Ok(None) => ui.label("No frame data yet."),
                Err(e) => ui.label(e),
            };
            ui.label(self.temperature_text());
            let u = &self.usage;
            ui.label(format!("CPU {:.0}%  |  GPU {}  |  RAM {:.1} GB", u.cpu,
                u.gpu.map_or("N/A".into(), |g| format!("{g:.0}%")),
                u.ram_used as f64 / (1024.0 * 1024.0 * 1024.0)));
            self.graph(ui, ui.available_height().max(60.0), green);
        });
    }

    fn sample_usage(&mut self) {
        if self.last_usage.elapsed() >= Duration::from_secs(1) {
            self.usage = self.monitor.sample();
            self.last_usage = Instant::now();
        }
    }

    fn show_usage(&self, ui: &mut egui::Ui, green: egui::Color32) {
        const GB: f64 = 1024.0 * 1024.0 * 1024.0;
        let u = &self.usage;
        let ram = if u.ram_total == 0 { 0.0 } else { u.ram_used as f32 / u.ram_total as f32 };
        ui.columns(3, |columns| {
            let cards = [
                ("CPU", format!("{:.0}%", u.cpu), u.cpu / 100.0),
                ("GPU", u.gpu.map_or("N/A".into(), |g| format!("{g:.0}%")), u.gpu.unwrap_or(0.0) / 100.0),
                ("RAM", format!("{:.1} / {:.1} GB", u.ram_used as f64 / GB, u.ram_total as f64 / GB), ram),
            ];
            for (column, (title, value, fill)) in columns.iter_mut().zip(cards) {
                column.group(|ui| {
                    ui.label(egui::RichText::new(title).color(egui::Color32::GRAY));
                    ui.label(egui::RichText::new(value).size(18.0).strong());
                    ui.add(egui::ProgressBar::new(fill.clamp(0.0, 1.0)).desired_height(5.0).fill(green));
                });
            }
        });
    }

    /// One iOS-style app tile: rounded-square icon with the .exe details underneath.
    fn app_tile(&mut self, ui: &mut egui::Ui, name: &str, path: &Path, detail: &str, green: egui::Color32) -> bool {
        let (rect, response) = ui.allocate_exact_size(egui::vec2(112.0, 118.0), egui::Sense::click());
        if !ui.is_rect_visible(rect) {
            return false;
        }
        let selected = self.selected_exe.as_deref() == Some(path);
        let back = egui::Rect::from_center_size(egui::pos2(rect.center().x, rect.top() + 38.0), egui::vec2(68.0, 68.0));
        let fill = if response.hovered() { 72 } else { 55 };
        ui.painter().rect_filled(back, 18.0, egui::Color32::from_gray(fill));
        if selected {
            ui.painter().rect_stroke(back.expand(2.0), 20.0, egui::Stroke::new(2.5_f32, green));
        }
        // Load icons only for tiles that are on screen.
        let ctx = ui.ctx().clone();
        let texture = self.icons.entry(path.to_path_buf()).or_insert_with(|| {
            icons::load(path).map(|image| ctx.load_texture(path.to_string_lossy(), image, egui::TextureOptions::LINEAR))
        });
        if let Some(texture) = texture {
            egui::Image::new(&*texture).rounding(12.0).paint_at(ui, back.shrink(8.0));
        } else {
            let letter = name.chars().next().unwrap_or('?').to_uppercase().to_string();
            ui.painter().text(back.center(), egui::Align2::CENTER_CENTER, letter,
                egui::FontId::proportional(28.0), egui::Color32::WHITE);
        }
        let short = if name.chars().count() > 16 {
            format!("{}…", name.chars().take(15).collect::<String>())
        } else {
            name.to_owned()
        };
        ui.painter().text(egui::pos2(rect.center().x, rect.top() + 80.0), egui::Align2::CENTER_TOP, short,
            egui::FontId::proportional(13.0), egui::Color32::WHITE);
        ui.painter().text(egui::pos2(rect.center().x, rect.top() + 98.0), egui::Align2::CENTER_TOP, detail,
            egui::FontId::proportional(11.0), egui::Color32::GRAY);
        response.on_hover_text(path.display().to_string()).clicked()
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

        self.sample_telemetry();
        self.sample_usage();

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

        if self.mini {
            self.show_mini(ctx, green);
            ctx.request_repaint_after(Duration::from_millis(100));
            return;
        }

        egui::CentralPanel::default().show(ctx, |ui| {
            egui::ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| {
            ui.add_space(8.0);
            ui.horizontal(|ui| {
                ui.vertical(|ui| {
                    ui.heading(egui::RichText::new("RECELIX FPS PACER").size(25.0).strong());
                    ui.label(egui::RichText::new("Simple per-game FPS cap with frame-pacing handled by RTSS.")
                        .color(egui::Color32::LIGHT_GRAY));
                });
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if ui.button("⧉ Pop out").on_hover_text("Small floating window").clicked() {
                        self.set_mini(ctx, true);
                    }
                    if ui.button(if self.pin { "📌 Pinned" } else { "📌 Pin" }).clicked() {
                        self.pin = !self.pin;
                        self.send_window_level(ctx);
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
                    let refresh = ui.button("↻").on_hover_text("Refresh app list").clicked();
                    if ui.checkbox(&mut self.show_all, "Show all processes").changed() || refresh {
                        self.scan_processes();
                    }
                });
                egui::ScrollArea::vertical().id_salt("apps").max_height(244.0).show(ui, |ui| {
                    ui.horizontal_wrapped(|ui| {
                        let apps: Vec<(String, PathBuf, String)> = self.processes.iter().map(|a| (
                            a.name.clone(),
                            a.path.clone(),
                            format!("PID {} · {} MB", a.pid, a.memory / (1024 * 1024)),
                        )).collect();
                        for (name, path, detail) in apps {
                            if self.app_tile(ui, &name, &path, &detail, green) {
                                self.selected_exe = Some(path);
                            }
                        }
                    });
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
            self.show_telemetry(ui, green);
            ui.add_space(10.0);
            self.show_usage(ui, green);
            });
        });
        ctx.request_repaint_after(Duration::from_millis(100));
    }
}

fn main() -> eframe::Result<()> {
    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_inner_size([760.0, 800.0])
            .with_min_inner_size([650.0, 500.0])
            .with_title("Recelix FPS Pacer")
            .with_icon(eframe::icon_data::from_png_bytes(include_bytes!("../assets/icon.png"))
                .expect("assets/icon.png is a valid PNG")),
        ..Default::default()
    };
    eframe::run_native("Recelix FPS Pacer", options, Box::new(|_cc| Ok(Box::<App>::default())))
}
