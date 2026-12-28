//! The app's own title bar and resize edges (the Windows frame is turned off).

use crate::theme::{bold, faint, headline, regular, MUTED, WHITE};
use crate::{App, Popup};
use eframe::egui::{self, pos2, vec2, Align2, CursorIcon, Rect, ResizeDirection, Sense, ViewportCommand};

pub const HEIGHT: f32 = 46.0;

#[derive(Clone, Copy)]
enum WindowButton { Minimize, Maximize, Close }

impl App {
    pub(crate) fn show_title_bar(&mut self, ui: &mut egui::Ui) {
        let ctx = ui.ctx().clone();
        let area = ui.max_rect();
        let bar = Rect::from_min_size(area.min, vec2(area.width(), HEIGHT));

        // Dragging empty space moves the window; buttons added afterwards take priority.
        let drag = ui.interact(bar, ui.id().with("titlebar"), Sense::click_and_drag());
        let maximized = ctx.input(|i| i.viewport().maximized.unwrap_or(false));
        if drag.drag_started_by(egui::PointerButton::Primary) {
            ctx.send_viewport_cmd(ViewportCommand::StartDrag);
        }
        if drag.double_clicked() && !self.mini {
            ctx.send_viewport_cmd(ViewportCommand::Maximized(!maximized));
        }

        self.theme.nav(ui.painter(), bar);
        let y = bar.center().y;
        egui::Image::new(&self.theme.logo).paint_at(ui, Rect::from_center_size(pos2(bar.left() + 28.0, y), vec2(28.0, 28.0)));
        ui.painter().text(pos2(bar.left() + 50.0, y), Align2::LEFT_CENTER, "FPS Pacer", bold(14.0), WHITE);

        let buttons: &[WindowButton] = if self.mini {
            &[WindowButton::Close, WindowButton::Minimize]
        } else {
            &[WindowButton::Close, WindowButton::Maximize, WindowButton::Minimize]
        };
        let mut right = bar.right() - 8.0;
        for &button in buttons {
            let rect = Rect::from_min_max(pos2(right - 32.0, y - 15.0), pos2(right, y + 15.0));
            right -= 32.0;
            let response = ui.interact(rect, ui.id().with(("window", button as u8)), Sense::click());
            if response.hovered() {
                let fill = if matches!(button, WindowButton::Close) { faint(232, 60, 70, 230) } else { faint(255, 255, 255, 26) };
                ui.painter().rect_filled(rect, 6.0, fill);
            }
            let c = rect.center();
            let stroke = egui::Stroke::new(1.5_f32, WHITE);
            match button {
                WindowButton::Minimize => { ui.painter().hline(c.x - 6.0..=c.x + 6.0, c.y + 1.0, stroke); }
                WindowButton::Maximize => { ui.painter().rect_stroke(Rect::from_center_size(c, vec2(11.0, 11.0)), 1.0, stroke); }
                WindowButton::Close => {
                    ui.painter().line_segment([c + vec2(-6.0, -6.0), c + vec2(6.0, 6.0)], stroke);
                    ui.painter().line_segment([c + vec2(-6.0, 6.0), c + vec2(6.0, -6.0)], stroke);
                }
            }
            if response.clicked() {
                ctx.send_viewport_cmd(match button {
                    WindowButton::Minimize => ViewportCommand::Minimized(true),
                    WindowButton::Maximize => ViewportCommand::Maximized(!maximized),
                    WindowButton::Close => ViewportCommand::Close,
                });
            }
        }

        let popout = Rect::from_min_size(pos2(right - 40.0, y - 15.0), vec2(30.0, 30.0));
        let pin = popout.translate(vec2(-38.0, 0.0));
        let gear = pin.translate(vec2(-38.0, 0.0));
        if self.theme.gear_button(ui, gear, self.popup == Popup::Settings).on_hover_text("Appearance").clicked() {
            self.popup = Popup::Settings;
        }
        let tip = if self.mini { "Back to the full window" } else { "Small floating window" };
        if self.theme.popout_button(ui, popout, self.mini).on_hover_text(tip).clicked() {
            self.set_mini(&ctx, !self.mini);
        }
        if self.theme.pin_button(ui, pin, self.pin).on_hover_text("Keep this window on top").clicked() {
            self.toggle_pin(&ctx);
        }

        if !self.mini {
            ui.painter().text(pos2(bar.left() + 140.0, y), Align2::LEFT_CENTER,
                "Per-game FPS cap, frame pacing by RTSS", regular(12.0), MUTED);
            // The selected game, centred in the bar.
            if let Some(name) = self.game_name() {
                let space = Rect::from_x_y_ranges(bar.left() + 440.0..=gear.left() - 16.0, y - 15.0..=y + 15.0);
                let text = headline(ui.painter(), &name, 13.0, WHITE, space.width() - 32.0);
                let width = text.size().x + 32.0;
                let x = bar.center().x.max(space.left() + width / 2.0).min(space.right() - width / 2.0);
                let pill = Rect::from_center_size(pos2(x, y), vec2(width, 30.0));
                ui.painter().rect_filled(pill, 15.0, faint(255, 255, 255, 18));
                ui.painter().galley(pill.center() - text.size() / 2.0, text, WHITE);
            }
        }
    }
}

/// Lets the borderless window still be resized by dragging its edges.
pub fn resize_edges(ui: &mut egui::Ui, area: Rect) {
    let ctx = ui.ctx().clone();
    if ctx.input(|i| i.viewport().maximized.unwrap_or(false)) {
        return;
    }
    const E: f32 = 5.0;
    let (l, t, r, b) = (area.left(), area.top(), area.right(), area.bottom());
    let zones = [
        (pos2(l, t), pos2(l + E, t + E), ResizeDirection::NorthWest, CursorIcon::ResizeNorthWest),
        (pos2(r - E, t), pos2(r, t + E), ResizeDirection::NorthEast, CursorIcon::ResizeNorthEast),
        (pos2(l, b - E), pos2(l + E, b), ResizeDirection::SouthWest, CursorIcon::ResizeSouthWest),
        (pos2(r - E, b - E), pos2(r, b), ResizeDirection::SouthEast, CursorIcon::ResizeSouthEast),
        (pos2(l + E, t), pos2(r - E, t + E), ResizeDirection::North, CursorIcon::ResizeNorth),
        (pos2(l + E, b - E), pos2(r - E, b), ResizeDirection::South, CursorIcon::ResizeSouth),
        (pos2(l, t + E), pos2(l + E, b - E), ResizeDirection::West, CursorIcon::ResizeWest),
        (pos2(r - E, t + E), pos2(r, b - E), ResizeDirection::East, CursorIcon::ResizeEast),
    ];
    for (i, (min, max, direction, cursor)) in zones.into_iter().enumerate() {
        let response = ui.interact(Rect::from_min_max(min, max), ui.id().with(("resize", i)), Sense::drag());
        if response.hovered() {
            ctx.set_cursor_icon(cursor);
        }
        if response.drag_started_by(egui::PointerButton::Primary) {
            ctx.send_viewport_cmd(ViewportCommand::BeginResize(direction));
        }
    }
}
