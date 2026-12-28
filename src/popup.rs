//! A box in the middle of the window that blocks everything behind it.

use crate::theme::{bold, faint, INK, WHITE};
use eframe::egui::{self, pos2, vec2, Align2, Rect, Sense};

/// Draws the box and lets `content` fill its body. Returns true when it should close:
/// the X, Escape or a click outside.
pub fn show(ctx: &egui::Context, title: &str, size: egui::Vec2, content: impl FnOnce(&mut egui::Ui, Rect)) -> bool {
    let screen = ctx.screen_rect();
    let size = size.min(screen.size() - vec2(24.0, 24.0));
    let rect = Rect::from_center_size(screen.center(), size);
    let mut closed = ctx.input(|i| i.key_pressed(egui::Key::Escape));

    egui::Area::new(egui::Id::new("popup")).order(egui::Order::Middle).fixed_pos(screen.min)
        .show(ctx, |ui| {
            let outside = ui.allocate_rect(screen, Sense::click_and_drag());
            ui.painter().rect_filled(screen, 0.0, faint(0, 0, 0, 120));
            if outside.clicked() && outside.interact_pointer_pos().is_some_and(|p| !rect.contains(p)) {
                closed = true;
            }
            ui.painter().rect(rect, 18.0, INK, egui::Stroke::new(1.0_f32, faint(255, 255, 255, 30)));
            ui.painter().text(rect.min + vec2(20.0, 28.0), Align2::LEFT_CENTER, title, bold(18.0), WHITE);

            let close = Rect::from_center_size(pos2(rect.right() - 28.0, rect.top() + 28.0), vec2(30.0, 30.0));
            let response = ui.interact(close, ui.id().with("close"), Sense::click());
            if response.hovered() {
                ui.painter().rect_filled(close, 8.0, faint(255, 255, 255, 26));
            }
            let c = close.center();
            let stroke = egui::Stroke::new(1.5_f32, WHITE);
            ui.painter().line_segment([c + vec2(-5.0, -5.0), c + vec2(5.0, 5.0)], stroke);
            ui.painter().line_segment([c + vec2(-5.0, 5.0), c + vec2(5.0, -5.0)], stroke);
            closed |= response.clicked();

            let body = Rect::from_min_max(rect.min + vec2(16.0, 56.0), rect.max - vec2(16.0, 14.0));
            ui.allocate_new_ui(egui::UiBuilder::new().max_rect(body), |ui| {
                ui.set_clip_rect(body);
                content(ui, body);
            });
        });
    closed
}
