//! Layout of the full window and the pop-out window.

use crate::theme::{bold, faint, headline, regular, Theme, BODY_MUTED, MUTED, WARNING, WHITE};
use crate::{titlebar, App};
use eframe::egui::{self, pos2, vec2, Align2, Rect, Sense};
use std::path::{Path, PathBuf};

/// The official RTSS download page, the same one the README points to.
const RTSS_DOWNLOAD: &str = "https://www.guru3d.com/download/rtss-rivatuner-statistics-server-download";
const MARGIN: f32 = 22.0;
const GAP: f32 = 16.0;
const USAGE_HEIGHT: f32 = 76.0;
const CARD_GAP: f32 = 14.0;
const CARD_MIN: egui::Vec2 = egui::Vec2 { x: 150.0, y: 164.0 };
const CARD_MAX_HEIGHT: f32 = 460.0;

/// Columns and card size that make `count` cards fill `space`; the list scrolls if they cannot.
fn grid(space: egui::Vec2, count: usize) -> (usize, egui::Vec2) {
    let most = (((space.x + CARD_GAP) / (CARD_MIN.x + CARD_GAP)) as usize).max(1);
    let card = |columns: usize| {
        let rows = count.max(1).div_ceil(columns) as f32;
        vec2(
            (space.x - CARD_GAP * (columns - 1) as f32) / columns as f32,
            (space.y - CARD_GAP * (rows - 1.0)) / rows,
        )
    };
    // Prefer everything visible with cards a bit taller than wide; fewer empty cells breaks ties.
    let score = |columns: usize| {
        let size = card(columns);
        let empty = count.max(1).div_ceil(columns) * columns - count.max(1);
        let scroll = if size.y < CARD_MIN.y { 100.0 } else { 0.0 };
        scroll + (size.y / size.x - 1.15).abs() + empty as f32 * 0.08
    };
    let columns = (1..=most).min_by(|&a, &b| score(a).total_cmp(&score(b))).unwrap_or(1);
    let size = card(columns);
    (columns, vec2(size.x, size.y.clamp(CARD_MIN.y, CARD_MAX_HEIGHT)))
}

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
        let target = Rect::from_min_max(inner.min, pos2(left_right, columns_bottom));

        self.show_target(ui, target);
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
        self.theme.panel(ui.painter(), rect);
        let painter = ui.painter_at(rect);
        let x = rect.center().x;
        let graph_height = (rect.height() * 0.36).clamp(160.0, 320.0);
        let graph = Rect::from_min_max(
            pos2(rect.left() + 20.0, rect.bottom() - graph_height - 20.0),
            rect.max - vec2(20.0, 20.0),
        );
        let title = if self.mini { self.game_name() } else { None };
        painter.text(pos2(x, rect.top() + 36.0), Align2::CENTER_CENTER, title.unwrap_or("Live FPS".into()), bold(17.0), BODY_MUTED);

        let space = graph.top() - rect.top() - 56.0;
        let big = (space * 0.52).clamp(56.0, 170.0).min(rect.width() * 0.42);
        let (value, detail, size) = match &self.live {
            Ok(Some(s)) => (format!("{:.0}", s.fps), format!("{:.2} ms  •  {}", s.frametime_ms, s.api), 21.0),
            Ok(None) => ("--".into(), "No frame data. Select a game that is rendering.".into(), 13.0),
            Err(e) => ("--".into(), e.clone(), 13.0),
        };
        let center = pos2(x, rect.top() + 56.0 + space * 0.36);
        let (number_size, color) = if value == "--" { (big * 0.4, MUTED) } else { (big, WHITE) };
        let number = headline(&painter, &value, number_size, color, rect.width());
        painter.galley(center - number.size() / 2.0, number, color);
        let text = painter.layout(detail, regular(size), BODY_MUTED, rect.width() - 40.0);
        // Without RTSS the message moves up to make room for the download button.
        let missing = self.live.is_err();
        let middle = if missing { 0.66 } else { 0.82 };
        let at = pos2(x - text.size().x / 2.0, rect.top() + 56.0 + space * middle - text.size().y / 2.0);
        let below = at.y + text.size().y + 8.0;
        painter.galley(at, text, BODY_MUTED);
        if missing {
            let button = Rect::from_center_size(pos2(x, (below + 13.0).min(graph.top() - 17.0)), vec2(142.0, 26.0));
            if self.theme.download_button(ui, button, "Download RTSS").on_hover_text(RTSS_DOWNLOAD).clicked() {
                ui.ctx().open_url(egui::OpenUrl::new_tab(RTSS_DOWNLOAD));
            }
        }

        self.show_frametime(ui, graph);
    }

    fn show_frametime(&mut self, ui: &mut egui::Ui, rect: Rect) {
        let response = ui.interact(rect, ui.id().with("frametime"), Sense::hover());
        let hover = Theme::hover(ui, &response);
        self.theme.inset(ui.painter(), rect, hover * 0.4);
        let inner = rect.shrink2(vec2(14.0, 12.0));
        let painter = ui.painter_at(rect);

        let title = match &self.live {
            Ok(Some(s)) => format!("Frametime  •  {:.2} ms", s.frametime_ms),
            _ => "Frametime".into(),
        };
        painter.text(pos2(inner.left(), inner.top() + 10.0), Align2::LEFT_CENTER, title, bold(13.0), WHITE);

        // Reading RTSS shared memory worked, so RTSS is there even if no game is drawing yet.
        let (badge, color) = match &self.live {
            Ok(_) => ("RTSS Connected", self.theme.accent_on_dark()),
            Err(_) => ("RTSS not connected", WARNING),
        };
        let badge = if self.live.is_ok() && inner.width() > 340.0 { format!("Ready — {badge}") } else { badge.into() };
        let text = painter.layout_no_wrap(badge, regular(11.0), BODY_MUTED);
        let size = vec2(text.size().x + 30.0, 22.0);
        let pill = Rect::from_min_size(pos2(inner.right() - size.x, inner.top()), size);
        painter.rect_filled(pill, 11.0, faint(255, 255, 255, 16));
        painter.circle_filled(pos2(pill.left() + 12.0, pill.center().y), 3.0, color);
        painter.galley(pos2(pill.left() + 21.0, pill.center().y - text.size().y / 2.0), text, BODY_MUTED);

        let plot = Rect::from_min_max(pos2(inner.left(), inner.top() + 42.0), inner.max);
        // The scale stops at 100 ms so one loading stall does not flatten everything else.
        let top = self.history.iter().copied().fold(33.4_f32, f32::max).min(100.0);
        painter.text(pos2(inner.left(), inner.top() + 32.0), Align2::LEFT_CENTER, format!("{top:.0} ms"), regular(10.0), MUTED);
        let grid = egui::Stroke::new(1.0_f32, faint(255, 255, 255, 18));
        for i in 0..4 {
            painter.hline(plot.x_range(), plot.top() + plot.height() * i as f32 / 4.0, grid);
        }
        let step = plot.width() / 199.0;
        let first = plot.right() - step * self.history.len().saturating_sub(1) as f32;
        let points: Vec<egui::Pos2> = self.history.iter().enumerate()
            .map(|(i, ms)| pos2(first + i as f32 * step, plot.bottom() - (ms / top).min(0.98) * plot.height()))
            .collect();
        painter.add(egui::Shape::line(points, egui::Stroke::new(1.5_f32, self.theme.accent_on_dark())));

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

    /// CPU and GPU (with their power and temperature) and RAM in one strip.
    fn show_usage(&self, ui: &mut egui::Ui, rect: Rect) {
        const GB: f64 = 1024.0 * 1024.0 * 1024.0;
        self.theme.panel(ui.painter(), rect);
        let u = &self.usage;
        let ram = if u.ram_total == 0 { 0.0 } else { u.ram_used as f32 / u.ram_total as f32 };
        // Readings the PC does not offer are left out of the title.
        let separator = if self.mini { " " } else { "  •  " };
        let title = |name: &str, temp: Option<f32>, watts: Option<f32>| {
            [Some(name.to_string()), temp.map(|t| format!("{t:.0} °C")), watts.map(|w| format!("{w:.0} W"))]
                .into_iter().flatten().collect::<Vec<_>>().join(separator)
        };
        let cpu_title = title("CPU", None, u.cpu_watts);
        let gpu_title = title("GPU", u.temps.gpu, u.gpu_watts);
        let items = [
            (cpu_title, format!("{:.0}%", u.cpu), u.cpu / 100.0),
            (gpu_title, u.gpu.map_or("N/A".into(), |g| format!("{g:.0}%")), u.gpu.unwrap_or(0.0) / 100.0),
            ("RAM".to_string(), format!("{:.1} / {:.1} GB", u.ram_used as f64 / GB, u.ram_total as f64 / GB), ram),
        ];
        let inner = rect.shrink2(vec2(18.0, 8.0));
        let gap = if self.mini { 14.0 } else { 36.0 };
        let width = (inner.width() - gap * 2.0) / 3.0;
        for (i, (title, value, fill)) in items.into_iter().enumerate() {
            let x = inner.left() + i as f32 * (width + gap);
            let painter = ui.painter_at(rect);
            painter.text(pos2(x, inner.top()), Align2::LEFT_TOP, title, regular(if self.mini { 11.0 } else { 12.0 }), MUTED);
            let size = if self.mini { 13.0 } else { 17.0 };
            painter.text(pos2(x, inner.center().y + 1.0), Align2::LEFT_CENTER, value, regular(size), WHITE);
            let bar = Rect::from_min_size(pos2(x, inner.bottom() - 9.0), vec2(width, 8.0));
            self.theme.bar(&painter, bar, fill);
        }
    }

    fn show_target(&mut self, ui: &mut egui::Ui, rect: Rect) {
        self.theme.panel(ui.painter(), rect);
        let inner = rect.shrink2(vec2(20.0, 18.0));
        let browse = Rect::from_min_size(pos2(inner.right() - 213.0, inner.top()), vec2(124.0, 34.0));
        let refresh = Rect::from_min_size(pos2(inner.right() - 79.0, inner.top()), vec2(79.0, 34.0));
        let search = Rect::from_min_size(pos2(browse.left() - 110.0, inner.top()), vec2(100.0, 34.0));
        let show_all = Rect::from_min_size(pos2(search.left() - 104.0, inner.top()), vec2(90.0, 34.0));

        // The heading becomes the name of the selected game.
        let heading = self.game_name().unwrap_or_else(|| "Target game".into());
        let heading = headline(ui.painter(), &heading, 21.0, WHITE, show_all.left() - inner.left() - 16.0);
        ui.painter().galley(pos2(inner.left(), inner.top() + 2.0), heading, WHITE);
        // The result of the last action, or a hint before there is one.
        let (line, color) = if self.status.is_empty() {
            ("Pick or type an FPS on an app, then press Apply".to_string(), MUTED)
        } else if self.status.starts_with("Saved") || self.status.starts_with("Removed") {
            (self.status.clone(), self.theme.accent_on_dark())
        } else {
            (self.status.clone(), WARNING)
        };
        let space = Rect::from_min_max(pos2(inner.left(), inner.top() + 38.0), pos2(inner.right(), inner.top() + 56.0));
        let mut job = egui::text::LayoutJob::simple_singleline(line.clone(), regular(12.0), color);
        job.wrap = egui::text::TextWrapping::truncate_at_width(space.width());
        let text = ui.painter().layout_job(job);
        ui.painter().galley(space.min, text, color);
        ui.interact(space, ui.id().with("status"), Sense::hover()).on_hover_text(line);

        if self.theme.search_button(ui, search).on_hover_text("Find a running app").clicked() {
            self.open_search();
        }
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

        // Extra room around the grid so the glow of the outer cards is not cut off.
        let list = Rect::from_min_max(pos2(rect.left() + 4.0, inner.top() + 58.0), rect.max - vec2(4.0, 6.0));
        ui.allocate_new_ui(egui::UiBuilder::new().max_rect(list), |ui| {
            ui.set_clip_rect(list);
            egui::ScrollArea::vertical().id_salt("apps").auto_shrink([false, false]).show(ui, |ui| {
                let mut apps: Vec<(String, PathBuf, String)> = self.processes.iter().map(|a| (
                    a.name.clone(),
                    a.path.clone(),
                    format!("PID {} · {} MB", a.pid, a.memory / (1024 * 1024)),
                )).collect();
                // The app picked with Search or Browse goes first, also if it is not in the list.
                if let Some(path) = &self.featured {
                    let card = match apps.iter().position(|a| &a.1 == path) {
                        Some(i) => apps.remove(i),
                        None => {
                            let name = path.file_name().unwrap_or_default().to_string_lossy().to_string();
                            (name, path.clone(), "Picked by you".into())
                        }
                    };
                    apps.insert(0, card);
                }
                let room = vec2(inner.width(), inner.bottom() - list.top() - 16.0);
                let (columns, size) = grid(room, apps.len());
                let count = apps.len();
                let rows = count.div_ceil(columns) as f32;
                let (space, _) = ui.allocate_exact_size(vec2(list.width(), rows * (size.y + CARD_GAP) + 6.0), Sense::hover());
                let origin = pos2(inner.left(), space.top() + 8.0);
                for (i, (name, path, detail)) in apps.into_iter().enumerate() {
                    // The last row's cards widen to fill it, so the grid has no holes.
                    let row = i / columns;
                    let in_row = (count - row * columns).min(columns);
                    let width = (room.x - CARD_GAP * (in_row - 1) as f32) / in_row as f32;
                    let at = origin + vec2((i % columns) as f32 * (width + CARD_GAP), row as f32 * (size.y + CARD_GAP));
                    ui.push_id(&path, |ui| self.app_card(ui, Rect::from_min_size(at, vec2(width, size.y)), &name, &path, &detail));
                }
            });
        });
    }

    /// One app: icon, name, its own FPS box, and Apply / Disable once there is something to do.
    fn app_card(&mut self, ui: &mut egui::Ui, card: Rect, name: &str, path: &Path, detail: &str) {
        if !ui.is_rect_visible(card) {
            return;
        }
        let response = ui.interact(card, ui.id().with("card"), Sense::click());
        // Stay lit while the pointer is on the box or buttons inside the card.
        let over = ui.rect_contains_pointer(card);
        let hover = ui.ctx().animate_bool_with_time(response.id.with("hover"), over, 0.18);
        let selected = self.selected_exe.as_deref() == Some(path);
        self.theme.tile(ui.painter(), card, selected, hover);

        // Load icons only for cards that are on screen.
        let texture = self.icon(ui.ctx(), path);
        // Icon, name, FPS box and buttons form one block in the middle of the card.
        let icon_size = (card.height() - 124.0).clamp(36.0, 96.0);
        let top = card.center().y - (icon_size + 100.0) / 2.0;
        let name_y = top + icon_size + 19.0;
        let field_top = name_y + 15.0;
        let buttons_top = field_top + 34.0;
        let icon = Rect::from_center_size(
            pos2(card.center().x, top + icon_size / 2.0),
            vec2(icon_size, icon_size) * (1.0 + 0.08 * hover),
        );
        if let Some(texture) = texture {
            egui::Image::new(&texture).rounding(10.0).paint_at(ui, icon);
        } else {
            let letter = name.chars().next().unwrap_or('?').to_uppercase().to_string();
            ui.painter().text(icon.center(), Align2::CENTER_CENTER, letter, regular(icon_size * 0.6), WHITE);
        }

        let stem = name.strip_suffix(".exe").unwrap_or(name);
        let mut job = egui::text::LayoutJob::simple_singleline(stem.into(), regular(13.0), WHITE);
        job.wrap = egui::text::TextWrapping::truncate_at_width(card.width() - 16.0);
        let label = ui.painter().layout_job(job);
        ui.painter().galley(pos2(card.center().x - label.size().x / 2.0, name_y - label.size().y / 2.0), label, WHITE);

        let key = name.to_lowercase();
        let applied = self.limits.applied.get(&key).copied();
        let mut text = self.limits.drafts.get(&key).cloned()
            .unwrap_or_else(|| applied.map(|v| v.to_string()).unwrap_or_default());
        let field = Rect::from_min_size(pos2(card.center().x - 40.0, field_top), vec2(80.0, 26.0));
        let (input, picked) = self.fps_box(ui, field, egui::Id::new(("fps", path)), &mut text);
        if let Some(v) = picked {
            text = v.to_string();
        }
        if input.changed() || picked.is_some() {
            self.limits.drafts.insert(key, text.clone());
            self.selected_exe = Some(path.to_path_buf());
        }
        let typed = text.parse::<u32>().ok();
        if typed.is_some() && typed == applied {
            ui.painter().rect_stroke(field, 13.0, egui::Stroke::new(1.5_f32, self.theme.accent_on_dark()));
        }
        let entered = input.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter));
        let mut request = if entered { typed } else { None };

        // Disable is also offered on the selected app, for limits saved in an earlier run.
        if !text.is_empty() || applied.is_some() || selected {
            let width = ((card.width() - 22.0) / 2.0).min(84.0);
            let apply = Rect::from_min_size(pos2(card.center().x - width - 3.0, buttons_top), vec2(width, 28.0));
            if self.theme.apply_button(ui, apply, "Apply").clicked() {
                match typed {
                    Some(0) | None => self.status = format!("Type an FPS for {stem} first."),
                    Some(fps) => request = Some(fps),
                }
            }
            if self.theme.button(ui, apply.translate(vec2(width + 6.0, 0.0)), "Disable").clicked() {
                request = Some(0);
            }
        }

        if let Some(fps) = request {
            self.selected_exe = Some(path.to_path_buf());
            self.set_limit_for(path, fps);
        } else if response.on_hover_text(format!("{}\n{detail}", path.display())).clicked() {
            self.selected_exe = Some(path.to_path_buf());
        }
    }
}
