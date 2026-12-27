//! Layout of the full window and the pop-out window.

use crate::theme::{bold, faint, regular, Theme, CYAN, MINT, MUTED, WHITE};
use crate::{icons, titlebar, App};
use eframe::egui::{self, pos2, vec2, Align2, Rect, Sense};
use std::path::{Path, PathBuf};

const MARGIN: f32 = 22.0;
const GAP: f32 = 16.0;
const USAGE_HEIGHT: f32 = 76.0;
const LIMIT_HEIGHT: f32 = 126.0;
const TILE: egui::Vec2 = egui::Vec2 { x: 138.0, y: 95.0 };
/// Tile, name and FPS box.
const CELL: egui::Vec2 = egui::Vec2 { x: 138.0, y: 152.0 };

impl App {
    pub(crate) fn show_full(&mut self, ui: &mut egui::Ui, area: Rect) {
        let inner = Rect::from_min_max(
            pos2(area.left() + MARGIN, area.top() + titlebar::HEIGHT + 10.0),
            area.max - vec2(MARGIN, MARGIN),
        );
        let usage = Rect::from_min_max(pos2(inner.left(), inner.bottom() - USAGE_HEIGHT), inner.max);
        let side = (inner.width() * 0.33).clamp(340.0, 560.0);
        let columns_bottom = usage.top() - GAP;
        let fps = Rect::from_min_max(pos2(inner.right() - side, inner.top()), pos2(inner.right(), columns_bottom));
        let left_right = fps.left() - GAP;
        let limit = Rect::from_min_max(pos2(inner.left(), columns_bottom - LIMIT_HEIGHT), pos2(left_right, columns_bottom));
        let target = Rect::from_min_max(inner.min, pos2(left_right, limit.top() - GAP));

        self.show_target(ui, target);
        self.show_limit(ui, limit);
        self.show_live(ui, fps);
        self.show_usage(ui, usage);
    }

    pub(crate) fn show_mini(&mut self, ui: &mut egui::Ui, area: Rect) {
        let inner = Rect::from_min_max(
            pos2(area.left() + 14.0, area.top() + titlebar::HEIGHT + 4.0),
            area.max - vec2(14.0, 14.0),
        );
        let usage = Rect::from_min_max(pos2(inner.left(), inner.bottom() - USAGE_HEIGHT), inner.max);
        self.show_live(ui, Rect::from_min_max(inner.min, pos2(inner.right(), usage.top() - 12.0)));
        self.show_usage(ui, usage);
    }

    /// Live FPS with the frametime graph under it.
    fn show_live(&mut self, ui: &mut egui::Ui, rect: Rect) {
        self.theme.panel_fps(ui.painter(), rect);
        let painter = ui.painter_at(rect);
        let x = rect.center().x;
        let graph_height = (rect.height() * 0.36).clamp(160.0, 320.0);
        let graph = Rect::from_min_max(
            pos2(rect.left() + 20.0, rect.bottom() - graph_height - 20.0),
            rect.max - vec2(20.0, 20.0),
        );
        let title = if self.mini { self.game_name() } else { None };
        painter.text(pos2(x, rect.top() + 36.0), Align2::CENTER_CENTER, title.unwrap_or("LIVE FPS".into()), regular(14.0), MUTED);

        let space = graph.top() - rect.top() - 56.0;
        let big = (space * 0.52).clamp(56.0, 170.0).min(rect.width() * 0.42);
        let (value, detail, size) = match &self.live {
            Ok(Some(s)) => (format!("{:.0}", s.fps), format!("{:.2} ms  •  {}", s.frametime_ms, s.api), 24.0),
            Ok(None) => ("--".into(), "No frame data. Select a game that is rendering.".into(), 13.0),
            Err(e) => ("--".into(), e.clone(), 13.0),
        };
        let center = pos2(x, rect.top() + 56.0 + space * 0.36);
        // A soft glow: faint copies of the number around the real one.
        for radius in [3.0_f32, 6.0, 9.0] {
            for step in 0..12 {
                let angle = step as f32 / 12.0 * std::f32::consts::TAU;
                let at = center + vec2(angle.cos(), angle.sin()) * radius;
                painter.text(at, Align2::CENTER_CENTER, &value, bold(big), faint(110, 150, 255, 9));
            }
        }
        painter.text(center, Align2::CENTER_CENTER, &value, bold(big), WHITE);
        let text = painter.layout(detail, regular(size), WHITE, rect.width() - 40.0);
        let at = pos2(x - text.size().x / 2.0, rect.top() + 56.0 + space * 0.82 - text.size().y / 2.0);
        painter.galley(at, text, WHITE);

        self.show_frametime(ui, graph);
    }

    fn show_frametime(&mut self, ui: &mut egui::Ui, rect: Rect) {
        let response = ui.interact(rect, ui.id().with("frametime"), Sense::hover());
        let hover = Theme::hover(ui, &response);
        // The card lifts a little under the cursor.
        let rect = rect.translate(vec2(0.0, -3.0 * hover));
        self.theme.panel_graph(ui.painter(), rect, hover);
        let inner = rect.shrink2(vec2(14.0, 12.0));
        let painter = ui.painter_at(rect);

        let title = match &self.live {
            Ok(Some(s)) => format!("Frametime  •  {:.2} ms", s.frametime_ms),
            _ => "Frametime".into(),
        };
        painter.text(pos2(inner.left(), inner.top() + 10.0), Align2::LEFT_CENTER, title, bold(13.0), WHITE);

        // Reading RTSS shared memory worked, so RTSS is there even if no game is drawing yet.
        let (badge, color) = match &self.live {
            Ok(_) => ("RTSS Connected", MINT),
            Err(_) => ("RTSS not connected", egui::Color32::from_rgb(240, 180, 120)),
        };
        let badge = if self.live.is_ok() && inner.width() > 300.0 { format!("Ready — {badge}") } else { badge.into() };
        let text = painter.layout_no_wrap(badge, regular(10.0), color);
        let pill = Rect::from_min_size(pos2(inner.right() - text.size().x - 20.0, inner.top()), vec2(text.size().x + 20.0, 22.0));
        if self.live.is_ok() {
            self.theme.banner(&painter, pill);
        }
        painter.galley(pill.center() - text.size() / 2.0, text, color);

        let plot = Rect::from_min_max(pos2(inner.left(), inner.top() + 42.0), inner.max);
        // The scale stops at 100 ms so one loading stall does not flatten everything else.
        let top = self.history.iter().copied().fold(33.4_f32, f32::max).min(100.0);
        painter.text(pos2(inner.left(), inner.top() + 32.0), Align2::LEFT_CENTER, format!("{top:.0} ms"), regular(10.0), MUTED);
        let grid = egui::Stroke::new(1.0_f32, faint(255, 255, 255, 18));
        for i in 0..4 {
            painter.hline(plot.x_range(), plot.top() + plot.height() * i as f32 / 4.0, grid);
        }
        for i in 1..10 {
            painter.vline(plot.left() + plot.width() * i as f32 / 10.0, plot.y_range(), grid);
        }

        let step = plot.width() / 199.0;
        let first = plot.right() - step * self.history.len().saturating_sub(1) as f32;
        let points: Vec<egui::Pos2> = self.history.iter().enumerate()
            .map(|(i, ms)| pos2(first + i as f32 * step, plot.bottom() - (ms / top).min(0.98) * plot.height()))
            .collect();
        let mut fill = egui::Mesh::default();
        for (i, p) in points.iter().enumerate() {
            fill.colored_vertex(*p, faint(64, 214, 232, 60));
            fill.colored_vertex(pos2(p.x, plot.bottom()), faint(64, 214, 232, 45));
            if i > 0 {
                let v = i as u32 * 2;
                fill.add_triangle(v - 2, v - 1, v);
                fill.add_triangle(v - 1, v + 1, v);
            }
        }
        painter.add(fill);
        painter.add(egui::Shape::line(points, egui::Stroke::new(2.0_f32, CYAN)));

        // Value under the cursor.
        if let Some(pointer) = response.hover_pos().filter(|p| plot.x_range().contains(p.x)) {
            let index = ((pointer.x - first) / step).round();
            if let Some(ms) = (index >= 0.0).then(|| self.history.get(index as usize)).flatten() {
                painter.vline(pointer.x, plot.y_range(), egui::Stroke::new(1.0_f32, faint(255, 255, 255, 90)));
                let x = pointer.x.clamp(plot.left() + 45.0, plot.right() - 45.0);
                let tip = Rect::from_center_size(pos2(x, plot.top() + 16.0), vec2(90.0, 28.0));
                self.theme.tooltip(&painter, tip);
                painter.text(tip.center(), Align2::CENTER_CENTER, format!("{ms:.2} ms"), bold(12.0), WHITE);
            }
        }
    }

    /// CPU, GPU (with its temperature) and RAM in one strip.
    fn show_usage(&self, ui: &mut egui::Ui, rect: Rect) {
        const GB: f64 = 1024.0 * 1024.0 * 1024.0;
        self.theme.panel(ui.painter(), rect);
        let u = &self.usage;
        let ram = if u.ram_total == 0 { 0.0 } else { u.ram_used as f32 / u.ram_total as f32 };
        let gpu_title = u.temps.gpu.map_or("GPU".into(), |t| format!("GPU  •  {t:.0} °C"));
        let items = [
            ("CPU".to_string(), format!("{:.0}%", u.cpu), u.cpu / 100.0),
            (gpu_title, u.gpu.map_or("N/A".into(), |g| format!("{g:.0}%")), u.gpu.unwrap_or(0.0) / 100.0),
            ("RAM".to_string(), format!("{:.1} / {:.1} GB", u.ram_used as f64 / GB, u.ram_total as f64 / GB), ram),
        ];
        let inner = rect.shrink2(vec2(18.0, 8.0));
        let gap = if self.mini { 14.0 } else { 36.0 };
        let width = (inner.width() - gap * 2.0) / 3.0;
        for (i, (title, value, fill)) in items.into_iter().enumerate() {
            let x = inner.left() + i as f32 * (width + gap);
            let painter = ui.painter_at(rect);
            painter.text(pos2(x, inner.top()), Align2::LEFT_TOP, title, regular(12.0), MUTED);
            let size = if self.mini { 13.0 } else { 17.0 };
            painter.text(pos2(x, inner.center().y + 1.0), Align2::LEFT_CENTER, value, regular(size), WHITE);
            let bar = Rect::from_min_size(pos2(x, inner.bottom() - 9.0), vec2(width, 8.0));
            self.theme.bar(&painter, bar, fill);
        }
    }

    fn show_limit(&mut self, ui: &mut egui::Ui, rect: Rect) {
        self.theme.panel(ui.painter(), rect);
        let inner = rect.shrink2(vec2(20.0, 16.0));
        ui.painter().text(pos2(inner.left(), inner.top() + 14.0), Align2::LEFT_CENTER, "Frame rate limit", bold(15.0), WHITE);

        let input = Rect::from_min_size(pos2(inner.right() - 88.0, inner.top()), vec2(88.0, 28.0));
        let mut text = std::mem::take(&mut self.fps_text);
        let (_, picked) = self.fps_box(ui, input, egui::Id::new("custom_fps"), &mut text);
        self.fps_text = picked.map_or(text, |v| v.to_string());
        ui.painter().text(pos2(input.left() - 10.0, input.center().y), Align2::RIGHT_CENTER, "Custom FPS:", regular(13.0), MUTED);

        // Result of the last action, between the heading and the custom box.
        let space = Rect::from_min_max(pos2(inner.left() + 150.0, inner.top()), pos2(input.left() - 110.0, inner.top() + 28.0));
        if space.width() > 60.0 {
            let mut job = egui::text::LayoutJob::simple_singleline(self.status.clone(), regular(12.0), MINT);
            job.wrap = egui::text::TextWrapping::truncate_at_width(space.width());
            let status = ui.painter().layout_job(job);
            ui.painter().galley(pos2(space.left(), space.center().y - status.size().y / 2.0), status, MINT);
            ui.interact(space, ui.id().with("status"), Sense::hover()).on_hover_text(&self.status);
        }

        const PRESETS: [u32; 7] = [30, 60, 90, 120, 144, 165, 240];
        let action = (inner.width() * 0.2).clamp(104.0, 153.0);
        let width = ((inner.width() - action * 2.0 - 10.0 - 20.0 - 6.0 * 7.0) / 7.0).min(52.0);
        let row = inner.bottom() - 38.0;
        for (i, v) in PRESETS.into_iter().enumerate() {
            let chip = Rect::from_min_size(pos2(inner.left() + i as f32 * (width + 7.0), row), vec2(width, 38.0));
            if self.theme.chip(ui, chip, &v.to_string(), self.fps_text == v.to_string()).clicked() {
                self.fps_text = v.to_string();
            }
        }
        let disable = Rect::from_min_size(pos2(inner.right() - action, row), vec2(action, 38.0));
        let apply = disable.translate(vec2(-action - 10.0, 0.0));
        if self.theme.apply_button(ui, apply, "APPLY").clicked() {
            self.apply();
        }
        if self.theme.button(ui, disable, "DISABLE LIMIT").clicked() {
            self.clear_limit();
        }
    }

    fn show_target(&mut self, ui: &mut egui::Ui, rect: Rect) {
        self.theme.panel(ui.painter(), rect);
        let inner = rect.shrink2(vec2(20.0, 18.0));
        let browse = Rect::from_min_size(pos2(inner.right() - 213.0, inner.top()), vec2(124.0, 34.0));
        let refresh = Rect::from_min_size(pos2(inner.right() - 79.0, inner.top()), vec2(79.0, 34.0));
        let show_all = Rect::from_min_size(pos2(browse.left() - 110.0, inner.top()), vec2(90.0, 34.0));

        // The heading becomes the name of the selected game.
        let heading = self.game_name().unwrap_or_else(|| "Target game".into());
        let mut job = egui::text::LayoutJob::simple_singleline(heading, bold(20.0), WHITE);
        job.wrap = egui::text::TextWrapping::truncate_at_width(show_all.left() - inner.left() - 16.0);
        let heading = ui.painter().layout_job(job);
        ui.painter().galley(pos2(inner.left(), inner.top()), heading, WHITE);
        ui.painter().text(pos2(inner.left(), inner.top() + 40.0), Align2::LEFT_CENTER,
            "Type FPS under an app and press Enter (0 removes the cap)", regular(12.0), MUTED);

        if self.theme.button(ui, browse, "Browse .exe").clicked() {
            self.choose_exe();
        }
        let refreshed = self.theme.button(ui, refresh, "Refresh").clicked();
        let toggled = self.theme.checkbox(ui, show_all, "Show all", self.show_all)
            .on_hover_text("Also list processes without a window").clicked();
        if toggled {
            self.show_all = !self.show_all;
        }
        if toggled || refreshed {
            self.scan_processes();
        }

        // Extra room around the grid so the glow of the outer tiles is not cut off.
        let list = Rect::from_min_max(pos2(rect.left() + 4.0, inner.top() + 54.0), rect.max - vec2(4.0, 8.0));
        ui.allocate_new_ui(egui::UiBuilder::new().max_rect(list), |ui| {
            ui.set_clip_rect(list);
            egui::ScrollArea::vertical().id_salt("apps").auto_shrink([false, false]).show(ui, |ui| {
                let apps: Vec<(String, PathBuf, String)> = self.processes.iter().map(|a| (
                    a.name.clone(),
                    a.path.clone(),
                    format!("PID {} · {} MB", a.pid, a.memory / (1024 * 1024)),
                )).collect();
                let columns = (((inner.width() + 14.0) / (CELL.x + 14.0)) as usize).max(1);
                let step = vec2((inner.width() - CELL.x) / (columns.max(2) - 1) as f32, CELL.y + 12.0);
                let height = apps.len().div_ceil(columns) as f32 * step.y + 16.0;
                let (space, _) = ui.allocate_exact_size(vec2(list.width(), height), Sense::hover());
                let origin = pos2(inner.left(), space.top() + 12.0);
                for (i, (name, path, detail)) in apps.into_iter().enumerate() {
                    let at = origin + vec2((i % columns) as f32 * step.x, (i / columns) as f32 * step.y);
                    self.app_tile(ui, Rect::from_min_size(at, CELL), &name, &path, &detail);
                }
            });
        });
    }

    /// One app: icon tile, name, and its own FPS box.
    fn app_tile(&mut self, ui: &mut egui::Ui, cell: Rect, name: &str, path: &Path, detail: &str) {
        if !ui.is_rect_visible(cell) {
            return;
        }
        let back = Rect::from_min_size(cell.min, TILE);
        let response = ui.interact(back, ui.id().with(("tile", path)), Sense::click());
        let hover = Theme::hover(ui, &response);
        let selected = self.selected_exe.as_deref() == Some(path);
        let grown = Rect::from_center_size(back.center(), back.size() * (1.0 + 0.04 * hover));
        self.theme.tile(ui.painter(), grown, selected, hover);

        // Load icons only for tiles that are on screen.
        let ctx = ui.ctx().clone();
        let texture = self.icons.entry(path.to_path_buf()).or_insert_with(|| {
            icons::load(path).map(|image| ctx.load_texture(path.to_string_lossy(), image, egui::TextureOptions::LINEAR))
        });
        let icon = Rect::from_center_size(back.center(), vec2(52.0, 52.0) * (1.0 + 0.08 * hover));
        if let Some(texture) = texture {
            egui::Image::new(&*texture).rounding(10.0).paint_at(ui, icon);
        } else {
            let letter = name.chars().next().unwrap_or('?').to_uppercase().to_string();
            ui.painter().text(back.center(), Align2::CENTER_CENTER, letter, regular(30.0), WHITE);
        }

        let stem = name.strip_suffix(".exe").unwrap_or(name);
        let mut job = egui::text::LayoutJob::simple_singleline(stem.into(), regular(13.0), WHITE);
        job.wrap = egui::text::TextWrapping::truncate_at_width(CELL.x);
        let label = ui.painter().layout_job(job);
        ui.painter().galley(pos2(cell.center().x - label.size().x / 2.0, cell.top() + TILE.y + 6.0), label, WHITE);

        let key = name.to_lowercase();
        let applied = self.limits.applied.get(&key).copied();
        let mut text = self.limits.drafts.get(&key).cloned()
            .unwrap_or_else(|| applied.map(|v| v.to_string()).unwrap_or_default());
        let field = Rect::from_min_size(pos2(cell.center().x - 34.0, cell.bottom() - 24.0), vec2(68.0, 24.0));
        let (input, picked) = self.fps_box(ui, field, egui::Id::new(("fps", path)), &mut text);
        if applied.is_some() {
            ui.painter().rect_stroke(field, 4.0, egui::Stroke::new(1.0_f32, MINT));
        }
        if input.changed() {
            self.limits.drafts.insert(key.clone(), text.clone());
        }
        let entered = input.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter));
        let typed = if entered { text.parse().ok() } else { None };

        if let Some(fps) = picked.or(typed) {
            self.selected_exe = Some(path.to_path_buf());
            self.set_limit_for(path, fps);
        } else if response.on_hover_text(format!("{}\n{detail}", path.display())).clicked() {
            self.selected_exe = Some(path.to_path_buf());
        }
    }
}
