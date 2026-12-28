// No console window in release builds; debug builds keep it for error messages.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod glass;
mod icons;
mod limits;
mod popup;
mod search;
mod settings;
mod rtss;
mod titlebar;
mod view;
mod shm;
mod telemetry;
mod temps;
mod theme;
mod usage;

use eframe::egui;
use raw_window_handle::{HasWindowHandle, RawWindowHandle};
use std::{collections::{HashMap, VecDeque}, path::PathBuf, time::{Duration, Instant}};
use sysinfo::System;
use theme::Theme;

const FULL_SIZE: [f32; 2] = [1248.0, 832.0];
const FULL_MIN: [f32; 2] = [1040.0, 700.0];
const MINI_SIZE: [f32; 2] = [400.0, 600.0];
const MINI_MIN: [f32; 2] = [360.0, 520.0];

struct Running {
    name: String,
    path: PathBuf,
    pid: u32,
    memory: u64,
}

#[derive(Clone, Copy, PartialEq)]
enum Popup { None, Search, Settings }

struct App {
    settings: settings::Settings,
    settings_dirty: bool,
    /// The Windows handle of our window, for the blur effect.
    window: Option<isize>,
    blur_ok: bool,
    popup: Popup,
    query: String,
    search_list: Vec<(String, PathBuf)>,
    /// The app picked with Search or Browse; its card is shown first.
    featured: Option<PathBuf>,
    theme: Theme,
    selected_exe: Option<PathBuf>,
    status: String,
    limits: limits::Limits,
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
    fn new(ctx: &egui::Context, window: Option<isize>) -> Self {
        theme::install(ctx);
        let settings = settings::Settings::load();
        let mut theme = Theme::new(ctx);
        theme.apply(&settings);
        let mut app = Self {
            settings,
            settings_dirty: false,
            window,
            blur_ok: false,
            popup: Popup::None,
            query: String::new(),
            search_list: Vec::new(),
            featured: None,
            theme,
            selected_exe: None,
            status: String::new(),
            limits: limits::Limits::default(),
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
            before_mini: (FULL_SIZE.into(), false, false),
            live: Ok(None),
            history: VecDeque::new(),
            monitored: None,
            last_sample: Instant::now(),
        };
        app.set_glass(settings.glass);
        if let Some(window) = window {
            glass::round_corners(window);
        }
        app
    }

    fn set_glass(&mut self, on: bool) {
        let done = self.window.is_some_and(|w| glass::set_blur(w, on));
        self.blur_ok = on && done;
    }

    fn choose(&mut self, path: PathBuf) {
        self.featured = Some(path.clone());
        self.selected_exe = Some(path);
    }

    fn icon(&mut self, ctx: &egui::Context, path: &std::path::Path) -> Option<egui::TextureHandle> {
        self.icons.entry(path.to_path_buf()).or_insert_with(|| {
            icons::load(path).map(|image| ctx.load_texture(path.to_string_lossy(), image, egui::TextureOptions::LINEAR))
        }).clone()
    }

    fn scan_processes(&mut self) {
        self.processes = self.running(self.show_all);
    }

    /// Running programs sorted by name; without `all` only those that have a window.
    fn running(&mut self, all: bool) -> Vec<Running> {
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
            if !all && !windowed.contains(&pid) {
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
        found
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
        // With no game selected the empty name matches nothing, but still tells us whether RTSS is there.
        let name = self.monitored.as_ref().and_then(|p| p.file_name()).and_then(|s| s.to_str()).unwrap_or("");
        self.live = telemetry::read(name);
        if let Ok(Some(sample)) = &self.live {
            self.history.push_back(sample.frametime_ms);
            if self.history.len() > 200 {
                self.history.pop_front();
            }
        }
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

    fn toggle_pin(&mut self, ctx: &egui::Context) {
        self.pin = !self.pin;
        self.send_window_level(ctx);
    }

    fn game_name(&self) -> Option<String> {
        self.selected_exe.as_ref().and_then(|p| p.file_stem()).map(|n| n.to_string_lossy().to_string())
    }

    fn sample_usage(&mut self) {
        if self.last_usage.elapsed() >= Duration::from_secs(1) {
            self.usage = self.monitor.sample();
            self.last_usage = Instant::now();
        }
    }

    fn choose_exe(&mut self) {
        if let Some(path) = rfd::FileDialog::new().add_filter("Windows executable", &["exe"]).pick_file() {
            self.choose(path);
        }
    }
}

impl eframe::App for App {
    // Nothing behind our own painting, so the glass can show through.
    fn clear_color(&self, _visuals: &egui::Visuals) -> [f32; 4] {
        [0.0; 4]
    }

    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        if self.last_scan.elapsed() > Duration::from_secs(3) {
            self.scan_processes();
            self.last_scan = Instant::now();
        }

        self.sample_telemetry();
        self.sample_usage();

        egui::CentralPanel::default().frame(egui::Frame::none()).show(ctx, |ui| {
            let area = ui.max_rect();
            self.theme.background(ui.painter(), area);
            self.show_title_bar(ui);
            // Right after leaving pop-out the window is still small for a frame, and Windows
            // snapping can also shrink it, so the full layout is only drawn when it fits.
            if self.mini || area.width() < 900.0 || area.height() < 600.0 {
                self.show_mini(ui, area);
            } else {
                self.show_full(ui, area);
            }
            titlebar::resize_edges(ui, area);
        });
        match self.popup {
            Popup::None => {}
            Popup::Search => self.show_search(ctx),
            Popup::Settings => self.show_settings(ctx),
        }
        ctx.request_repaint_after(Duration::from_millis(100));
    }
}

fn main() -> eframe::Result<()> {
    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_inner_size(FULL_SIZE)
            // The app draws its own title bar.
            .with_decorations(false)
            .with_transparent(true)
            .with_min_inner_size(FULL_MIN)
            .with_title("FPS Pacer")
            .with_icon(eframe::icon_data::from_png_bytes(include_bytes!("../assets/icon.png"))
                .expect("assets/icon.png is a valid PNG")),
        ..Default::default()
    };
    eframe::run_native("FPS Pacer", options, Box::new(|cc| {
        let window = match cc.window_handle().map(|h| h.as_raw()) {
            Ok(RawWindowHandle::Win32(handle)) => Some(handle.hwnd.get()),
            _ => None,
        };
        Ok(Box::new(App::new(&cc.egui_ctx, window)))
    }))
}
