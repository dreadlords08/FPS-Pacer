// No console window in release builds; debug builds keep it for error messages.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod icons;
mod rtss;
mod shm;
mod telemetry;
mod temps;
mod theme;
mod usage;

use eframe::egui::{self, pos2, vec2, Align2, Rect, Sense};
use std::{collections::{HashMap, VecDeque}, path::{Path, PathBuf}, time::{Duration, Instant}};
use sysinfo::System;
use theme::{bold, faint, light, regular, Theme, CYAN, MINT, MUTED, WHITE};

const GAP: f32 = 20.0;
const FULL_MIN: [f32; 2] = [760.0, 560.0];
const MINI_SIZE: [f32; 2] = [480.0, 500.0];
const MINI_MIN: [f32; 2] = [420.0, 400.0];

struct Running {
    name: String,
    path: PathBuf,
    pid: u32,
    memory: u64,
}

struct App {
    theme: Theme,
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

impl App {
    fn new(ctx: &egui::Context) -> Self {
        theme::install(ctx);
        Self {
            theme: Theme::new(ctx),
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
            before_mini: (vec2(1280.0, 860.0), false, false),
            live: Ok(None),
            history: VecDeque::new(),
            monitored: None,
            last_sample: Instant::now(),
        }
    }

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

    fn graph(&self, painter: &egui::Painter, rect: Rect) {
        let painter = painter.with_clip_rect(rect);
        // The scale stops at 100 ms so one loading stall does not flatten everything else.
        let top = self.history.iter().copied().fold(33.4_f32, f32::max).min(100.0);
        painter.hline(rect.x_range(), rect.top() + 1.0, egui::Stroke::new(1.0_f32, faint(255, 255, 255, 25)));
        let step = rect.width() / 199.0;
        let first = rect.right() - step * self.history.len().saturating_sub(1) as f32;
        let points: Vec<egui::Pos2> = self.history.iter().enumerate()
            .map(|(i, ms)| pos2(first + i as f32 * step, rect.bottom() - (ms / top).min(0.98) * rect.height()))
            .collect();
        let mut area = egui::Mesh::default();
        for (i, p) in points.iter().enumerate() {
            area.colored_vertex(*p, faint(130, 110, 220, 70));
            area.colored_vertex(pos2(p.x, rect.bottom()), faint(130, 110, 220, 50));
            if i > 0 {
                let v = i as u32 * 2;
                area.add_triangle(v - 2, v - 1, v);
                area.add_triangle(v - 1, v + 1, v);
            }
        }
        painter.add(area);
        painter.add(egui::Shape::line(points, egui::Stroke::new(3.0_f32, CYAN)));
        painter.text(rect.left_top() + vec2(0.0, 6.0), Align2::LEFT_TOP, format!("{top:.0} ms"), regular(12.0), MUTED);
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
            ctx.send_viewport_cmd(Cmd::MinInnerSize(MINI_MIN.into()));
            ctx.send_viewport_cmd(Cmd::InnerSize(MINI_SIZE.into()));
        } else {
            let (size, maximized, pin) = self.before_mini;
            self.pin = pin;
            ctx.send_viewport_cmd(Cmd::MinInnerSize(FULL_MIN.into()));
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

    fn pin_button(&mut self, ui: &mut egui::Ui, rect: Rect) {
        let label = if self.pin { "Pinned" } else { "Pin" };
        if self.theme.chip(ui, rect, label, self.pin).on_hover_text("Keep this window on top").clicked() {
            self.pin = !self.pin;
            self.send_window_level(ui.ctx());
        }
    }

    fn game_name(&self) -> String {
        self.selected_exe.as_ref().and_then(|p| p.file_stem())
            .map_or("No game selected".into(), |n| n.to_string_lossy().to_string())
    }

    /// The gradient card with the live FPS.
    fn show_hero(&self, ui: &mut egui::Ui, rect: Rect, title: &str) {
        self.theme.hero(ui.painter(), rect);
        let painter = ui.painter_at(rect);
        let x = rect.center().x;
        let big = (rect.height() * 0.42).clamp(48.0, 144.0);
        painter.text(pos2(x, rect.top() + rect.height() * 0.13), Align2::CENTER_CENTER, title, regular(16.0), WHITE);
        let (value, detail) = match &self.live {
            Ok(Some(s)) => (format!("{:.0}", s.fps), format!("{:.2} ms  •  {}", s.frametime_ms, s.api)),
            Ok(None) => ("--".into(), "No frame data. Select a game that is rendering.".into()),
            Err(e) => ("--".into(), e.clone()),
        };
        painter.text(pos2(x, rect.top() + rect.height() * 0.45), Align2::CENTER_CENTER, value, light(big), WHITE);
        let size = if matches!(self.live, Ok(Some(_))) { 20.0 } else { 13.0 };
        let text = painter.layout(detail, regular(size), WHITE, rect.width() - 32.0);
        painter.galley(pos2(x - text.size().x / 2.0, rect.top() + rect.height() * 0.76 - text.size().y / 2.0), text, WHITE);
    }

    /// CPU, GPU (with its temperature) and RAM cards side by side.
    fn show_usage(&self, ui: &mut egui::Ui, rect: Rect) {
        const GB: f64 = 1024.0 * 1024.0 * 1024.0;
        let u = &self.usage;
        let ram = if u.ram_total == 0 { 0.0 } else { u.ram_used as f32 / u.ram_total as f32 };
        let gpu_title = u.temps.gpu.map_or("GPU".into(), |t| format!("GPU  •  {t:.0} °C"));
        let cards = [
            ("CPU".to_string(), format!("{:.0}%", u.cpu), u.cpu / 100.0),
            (gpu_title, u.gpu.map_or("N/A".into(), |g| format!("{g:.0}%")), u.gpu.unwrap_or(0.0) / 100.0),
            ("RAM".to_string(), format!("{:.1} / {:.1} GB", u.ram_used as f64 / GB, u.ram_total as f64 / GB), ram),
        ];
        let width = (rect.width() - 2.0 * GAP) / 3.0;
        for (i, (title, value, fill)) in cards.into_iter().enumerate() {
            let card = Rect::from_min_size(rect.min + vec2(i as f32 * (width + GAP), 0.0), vec2(width, rect.height()));
            self.theme.panel(ui.painter(), card);
            let painter = ui.painter_at(card);
            let size = (width * 0.105).clamp(14.0, 26.0);
            painter.text(card.min + vec2(16.0, 14.0), Align2::LEFT_TOP, title, regular(14.0), MUTED);
            painter.text(pos2(card.left() + 16.0, card.center().y), Align2::LEFT_CENTER, value, regular(size), WHITE);
            let bar = Rect::from_min_max(pos2(card.left() + 16.0, card.bottom() - 26.0), pos2(card.right() - 16.0, card.bottom() - 17.0));
            self.theme.bar(&painter, bar, fill);
        }
    }

    fn show_limit(&mut self, ui: &mut egui::Ui, rect: Rect) {
        self.theme.panel(ui.painter(), rect);
        let inner = rect.shrink2(vec2(24.0, 18.0));
        ui.painter().text(inner.min, Align2::LEFT_TOP, "Frame rate limit", bold(20.0), WHITE);

        // Typed value for anything that is not one of the presets.
        let input = Rect::from_min_size(pos2(inner.right() - 76.0, inner.top()), vec2(76.0, 30.0));
        ui.put(input, egui::TextEdit::singleline(&mut self.fps_text).font(bold(16.0))
            .horizontal_align(egui::Align::Center).vertical_align(egui::Align::Center));
        ui.painter().text(pos2(input.left() - 8.0, input.center().y), Align2::RIGHT_CENTER, "Custom FPS", regular(13.0), MUTED);

        const PRESETS: [u32; 7] = [30, 60, 90, 120, 144, 165, 240];
        let gap = 8.0;
        let width = (inner.width() - gap * 6.0) / 7.0;
        for (i, v) in PRESETS.into_iter().enumerate() {
            let chip = Rect::from_min_size(pos2(inner.left() + i as f32 * (width + gap), inner.top() + 48.0), vec2(width, 40.0));
            let active = self.fps_text.trim() == v.to_string();
            if self.theme.chip(ui, chip, &v.to_string(), active).clicked() {
                self.fps_text = v.to_string();
            }
        }

        let width = (inner.width() - GAP) / 2.0;
        let apply = Rect::from_min_size(pos2(inner.left(), inner.bottom() - 54.0), vec2(width, 54.0));
        if self.theme.action(ui, apply, "APPLY", true).clicked() {
            self.apply();
        }
        if self.theme.action(ui, apply.translate(vec2(width + GAP, 0.0)), "DISABLE LIMIT", false).clicked() {
            self.clear_limit();
        }
    }

    fn show_backend(&mut self, ui: &mut egui::Ui, rect: Rect) {
        self.theme.panel(ui.painter(), rect);
        let inner = rect.shrink2(vec2(24.0, 14.0));
        let painter = ui.painter_at(rect);
        painter.text(inner.min, Align2::LEFT_TOP, "Backend", bold(18.0), WHITE);
        painter.text(inner.min + vec2(0.0, 40.0), Align2::LEFT_CENTER, "RTSS CLI:", regular(14.0), WHITE);
        let input = Rect::from_min_max(inner.min + vec2(78.0, 28.0), pos2(inner.right(), inner.top() + 52.0));
        ui.put(input, egui::TextEdit::singleline(&mut self.rtss_cli).vertical_align(egui::Align::Center));
        painter.text(inner.min + vec2(0.0, 60.0), Align2::LEFT_TOP, "Requires RivaTuner Statistics Server + rtss-cli.exe.", regular(13.0), MUTED);
        painter.text(inner.min + vec2(0.0, 80.0), Align2::LEFT_TOP, "No code is injected into games.", regular(13.0), MUTED);
    }

    fn show_target(&mut self, ui: &mut egui::Ui, rect: Rect) {
        self.theme.panel(ui.painter(), rect);
        let inner = rect.shrink2(vec2(24.0, 20.0));
        ui.painter().text(inner.min, Align2::LEFT_TOP, "Target game", bold(20.0), WHITE);
        let buttons = inner.right() - 372.0;
        let name_area = Rect::from_min_max(inner.min, pos2(buttons - 12.0, inner.top() + 56.0));
        ui.painter_at(name_area).text(inner.min + vec2(0.0, 34.0), Align2::LEFT_TOP, self.game_name(), regular(14.0), MUTED);

        let button = |x: f32, width: f32| Rect::from_min_size(pos2(buttons + x, inner.top() + 4.0), vec2(width, 40.0));
        if self.theme.chip(ui, button(0.0, 130.0), "Browse .exe", false).clicked() {
            self.choose_exe();
        }
        let refresh = self.theme.chip(ui, button(140.0, 100.0), "Refresh", false).clicked();
        let toggle = self.theme.chip(ui, button(250.0, 122.0), "Show all", self.show_all)
            .on_hover_text("Also list processes without a window").clicked();
        if toggle {
            self.show_all = !self.show_all;
        }
        if toggle || refresh {
            self.scan_processes();
        }

        let list = Rect::from_min_max(pos2(inner.left(), inner.top() + 70.0), inner.max);
        ui.allocate_new_ui(egui::UiBuilder::new().max_rect(list), |ui| {
            ui.set_clip_rect(list.intersect(ui.clip_rect()));
            egui::ScrollArea::vertical().id_salt("apps").auto_shrink([false, false]).show(ui, |ui| {
                ui.horizontal_wrapped(|ui| {
                    ui.spacing_mut().item_spacing = vec2(14.0, 12.0);
                    let apps: Vec<(String, PathBuf, String)> = self.processes.iter().map(|a| (
                        a.name.clone(),
                        a.path.clone(),
                        format!("PID {} · {} MB", a.pid, a.memory / (1024 * 1024)),
                    )).collect();
                    for (name, path, detail) in apps {
                        if self.app_tile(ui, &name, &path, &detail) {
                            self.selected_exe = Some(path);
                        }
                    }
                });
            });
        });
    }

    fn show_frametime(&self, ui: &mut egui::Ui, rect: Rect) {
        self.theme.panel(ui.painter(), rect);
        let inner = rect.shrink2(vec2(24.0, 20.0));
        let painter = ui.painter_at(rect);
        painter.text(inner.min, Align2::LEFT_TOP, "Frametime", bold(20.0), WHITE);
        if let Ok(Some(s)) = &self.live {
            painter.text(inner.right_top(), Align2::RIGHT_TOP, format!("{:.2} ms", s.frametime_ms), regular(17.0), MUTED);
        }
        // Status message and the sampling note sit under the graph.
        let status = painter.layout(self.status.clone(), regular(14.0), MINT, inner.width());
        let status_top = inner.bottom() - status.size().y;
        painter.galley(pos2(inner.left(), status_top), status, MINT);
        painter.text(pos2(inner.left(), status_top - 8.0), Align2::LEFT_BOTTOM,
            "Sampled 10 times a second from RTSS; very short spikes can be missed.", regular(12.0), MUTED);
        self.graph(&painter, Rect::from_min_max(pos2(inner.left(), inner.top() + 48.0), pos2(inner.right(), status_top - 36.0)));
    }

    fn show_header(&mut self, ui: &mut egui::Ui, rect: Rect) {
        let logo = Rect::from_min_size(rect.min, vec2(72.0, 72.0));
        egui::Image::new(&self.theme.logo).paint_at(ui, logo);
        ui.painter().text(pos2(logo.right() + 16.0, rect.top() + 24.0), Align2::LEFT_CENTER, "FPS Pacer", bold(32.0), WHITE);
        ui.painter().text(pos2(logo.right() + 18.0, rect.top() + 55.0), Align2::LEFT_CENTER,
            "Per-game FPS cap, frame pacing by RTSS", regular(15.0), MUTED);
        // The selected game, in the free space between the title and the buttons.
        let space = Rect::from_min_max(
            pos2(logo.right() + 360.0, rect.top() + 10.0),
            pos2(rect.right() - 132.0 - 124.0 - 20.0, rect.top() + 62.0),
        );
        if self.selected_exe.is_some() && space.width() >= 140.0 {
            // One line; a name that does not fit ends in "…".
            let mut job = egui::text::LayoutJob::simple_singleline(self.game_name(), bold(20.0), WHITE);
            job.wrap = egui::text::TextWrapping::truncate_at_width(space.width() - 40.0);
            let text = ui.painter().layout_job(job);
            let pill = Rect::from_center_size(space.center(), vec2(text.size().x + 40.0, space.height()));
            self.theme.panel(ui.painter(), pill);
            ui.painter().galley(pill.center() - text.size() / 2.0, text, WHITE);
        }
        let pop = Rect::from_min_size(pos2(rect.right() - 132.0, rect.top() + 14.0), vec2(132.0, 44.0));
        if self.theme.chip(ui, pop, "Pop out", false).on_hover_text("Small floating window").clicked() {
            self.set_mini(ui.ctx(), true);
        }
        self.pin_button(ui, Rect::from_min_size(pos2(pop.left() - 124.0, pop.top()), vec2(110.0, 44.0)));
    }

    /// Two columns on a wide window, one scrolling column on a narrow one.
    fn show_full(&mut self, ui: &mut egui::Ui) {
        const MARGIN: f32 = 28.0;
        let view = ui.available_size();
        let wide = view.x >= 1100.0;
        let width = view.x - 2.0 * MARGIN;
        let height = if wide { view.y.max(880.0) } else { 1700.0 };
        egui::ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| {
            let (area, _) = ui.allocate_exact_size(vec2(view.x, height), Sense::hover());
            let origin = area.min + vec2(MARGIN, 22.0);
            self.show_header(ui, Rect::from_min_size(origin, vec2(width, 72.0)));
            let top = origin.y + 92.0;
            let bottom = area.bottom() - MARGIN;
            let block = |x: f32, y: f32, w: f32, h: f32| Rect::from_min_size(pos2(x, y), vec2(w, h));
            if wide {
                let left = (width * 0.39).clamp(500.0, 720.0);
                let x = origin.x;
                let hero = bottom - top - (230.0 + 130.0 + 140.0 + 3.0 * GAP);
                let mut y = top;
                self.show_hero(ui, block(x, y, left, hero), "LIVE FPS");
                y += hero + GAP;
                self.show_limit(ui, block(x, y, left, 230.0));
                y += 230.0 + GAP;
                self.show_usage(ui, block(x, y, left, 130.0));
                y += 130.0 + GAP;
                self.show_backend(ui, block(x, y, left, 140.0));

                let x = x + left + GAP;
                let right = width - left - GAP;
                let target = 430.0;
                self.show_target(ui, block(x, top, right, target));
                self.show_frametime(ui, block(x, top + target + GAP, right, bottom - top - target - GAP));
            } else {
                let mut y = top;
                for (i, h) in [260.0, 230.0, 130.0, 430.0, 300.0, 140.0].into_iter().enumerate() {
                    let rect = block(origin.x, y, width, h);
                    match i {
                        0 => self.show_hero(ui, rect, "LIVE FPS"),
                        1 => self.show_limit(ui, rect),
                        2 => self.show_usage(ui, rect),
                        3 => self.show_target(ui, rect),
                        4 => self.show_frametime(ui, rect),
                        _ => self.show_backend(ui, rect),
                    }
                    y += h + GAP;
                }
            }
        });
    }

    /// The small floating window: live numbers and graph only.
    fn show_mini(&mut self, ui: &mut egui::Ui) {
        let area = ui.max_rect().shrink(16.0);
        let width = (area.width() - GAP) / 2.0;
        let pin = Rect::from_min_size(area.min, vec2(width, 44.0));
        self.pin_button(ui, pin);
        if self.theme.chip(ui, pin.translate(vec2(width + GAP, 0.0)), "Full window", false).clicked() {
            self.set_mini(ui.ctx(), false);
        }
        let block = |y: f32, h: f32| Rect::from_min_size(pos2(area.left(), area.top() + y), vec2(area.width(), h));
        self.show_hero(ui, block(58.0, 170.0), &self.game_name());
        self.show_usage(ui, block(242.0, 108.0));
        let graph = Rect::from_min_max(pos2(area.left(), area.top() + 364.0), area.max);
        if graph.height() > 40.0 {
            self.theme.panel(ui.painter(), graph);
            self.graph(ui.painter(), graph.shrink(14.0));
        }
    }

    fn sample_usage(&mut self) {
        if self.last_usage.elapsed() >= Duration::from_secs(1) {
            self.usage = self.monitor.sample();
            self.last_usage = Instant::now();
        }
    }

    /// One app tile: the program's icon on a glass square, with its name underneath.
    fn app_tile(&mut self, ui: &mut egui::Ui, name: &str, path: &Path, detail: &str) -> bool {
        let (rect, response) = ui.allocate_exact_size(vec2(118.0, 138.0), Sense::click());
        if !ui.is_rect_visible(rect) {
            return false;
        }
        let selected = self.selected_exe.as_deref() == Some(path);
        let back = Rect::from_min_size(pos2(rect.center().x - 54.0, rect.top()), vec2(108.0, 108.0));
        self.theme.tile(ui.painter(), back, selected);
        if response.hovered() {
            ui.painter().rect_filled(back, 20.0, faint(255, 255, 255, 14));
        }
        // Load icons only for tiles that are on screen.
        let ctx = ui.ctx().clone();
        let texture = self.icons.entry(path.to_path_buf()).or_insert_with(|| {
            icons::load(path).map(|image| ctx.load_texture(path.to_string_lossy(), image, egui::TextureOptions::LINEAR))
        });
        if let Some(texture) = texture {
            egui::Image::new(&*texture).rounding(12.0).paint_at(ui, back.shrink(24.0));
        } else {
            let letter = name.chars().next().unwrap_or('?').to_uppercase().to_string();
            ui.painter().text(back.center(), Align2::CENTER_CENTER, letter, regular(40.0), WHITE);
        }
        let stem = name.strip_suffix(".exe").unwrap_or(name);
        let short = if stem.chars().count() > 12 {
            format!("{}…", stem.chars().take(11).collect::<String>())
        } else {
            stem.to_owned()
        };
        ui.painter().text(pos2(rect.center().x, rect.top() + 116.0), Align2::CENTER_TOP, short, regular(14.0), WHITE);
        response.on_hover_text(format!("{}\n{detail}", path.display())).clicked()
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

        egui::CentralPanel::default().frame(egui::Frame::none()).show(ctx, |ui| {
            self.theme.background(ui.painter(), ui.max_rect());
            if self.mini {
                self.show_mini(ui);
            } else {
                self.show_full(ui);
            }
        });
        ctx.request_repaint_after(Duration::from_millis(100));
    }
}

fn main() -> eframe::Result<()> {
    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_inner_size([1280.0, 860.0])
            .with_min_inner_size(FULL_MIN)
            .with_title("FPS Pacer")
            .with_icon(eframe::icon_data::from_png_bytes(include_bytes!("../assets/icon.png"))
                .expect("assets/icon.png is a valid PNG")),
        ..Default::default()
    };
    eframe::run_native("FPS Pacer", options, Box::new(|cc| Ok(Box::new(App::new(&cc.egui_ctx)))))
}
