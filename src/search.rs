//! The popup that lists running apps and filters them as you type.

use crate::theme::{bold, faint, regular, MUTED, WHITE};
use crate::{popup, App, Popup};
use eframe::egui::{self, pos2, vec2, Align2, Rect, Sense};
use std::path::PathBuf;

impl App {
    pub(crate) fn open_search(&mut self) {
        // Every running program, also the ones hidden from the grid because they have no window.
        self.search_list = self.running(true).into_iter().map(|a| (a.name, a.path)).collect();
        self.query.clear();
        self.popup = Popup::Search;
    }

    pub(crate) fn show_search(&mut self, ctx: &egui::Context) {
        let needle = self.query.to_lowercase();
        let found: Vec<(String, PathBuf)> = self.search_list.iter()
            .filter(|(name, _)| name.to_lowercase().contains(&needle))
            .cloned().collect();
        let mut picked = None;
        let mut query = std::mem::take(&mut self.query);

        let closed = popup::show(ctx, "Search apps", vec2(480.0, 500.0), |ui, body| {
            let field = Rect::from_min_size(body.min + vec2(2.0, 2.0), vec2(body.width() - 4.0, 34.0));
            let input = ui.put(field, egui::TextEdit::singleline(&mut query).hint_text("Type an app name")
                .font(regular(14.0)).vertical_align(egui::Align::Center).margin(vec2(16.0, 8.0)));
            // Enter takes the first match.
            if input.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter)) {
                picked = found.first().map(|(_, path)| path.clone());
            } else {
                input.request_focus();
            }

            let list = Rect::from_min_max(pos2(body.left(), field.bottom() + 10.0), body.max);
            ui.allocate_new_ui(egui::UiBuilder::new().max_rect(list), |ui| {
                ui.set_clip_rect(list);
                if found.is_empty() {
                    ui.painter().text(list.center_top() + vec2(0.0, 30.0), Align2::CENTER_CENTER,
                        "No running app matches. Use Browse .exe instead.", regular(12.0), MUTED);
                }
                egui::ScrollArea::vertical().id_salt("search").auto_shrink([false, false])
                    .show_rows(ui, 46.0, found.len(), |ui, range| {
                        for (name, path) in &found[range] {
                            let (row, response) = ui.allocate_exact_size(vec2(ui.available_width(), 46.0), Sense::click());
                            if response.hovered() {
                                ui.painter().rect_filled(row, 10.0, faint(255, 255, 255, 22));
                                ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
                            }
                            let icon = Rect::from_center_size(pos2(row.left() + 24.0, row.center().y), vec2(28.0, 28.0));
                            if let Some(texture) = self.icon(ui.ctx(), path) {
                                egui::Image::new(&texture).paint_at(ui, icon);
                            } else {
                                let letter = name.chars().next().unwrap_or('?').to_uppercase().to_string();
                                ui.painter().text(icon.center(), Align2::CENTER_CENTER, letter, bold(16.0), WHITE);
                            }
                            let painter = ui.painter().with_clip_rect(row.intersect(list));
                            painter.text(pos2(row.left() + 48.0, row.center().y - 8.0), Align2::LEFT_CENTER, name, regular(13.0), WHITE);
                            painter.text(pos2(row.left() + 48.0, row.center().y + 10.0), Align2::LEFT_CENTER,
                                path.display().to_string(), regular(10.0), MUTED);
                            if response.clicked() {
                                picked = Some(path.clone());
                            }
                        }
                    });
            });
        });

        self.query = query;
        if let Some(path) = picked {
            self.choose(path);
            self.popup = Popup::None;
        } else if closed {
            self.popup = Popup::None;
        }
    }
}
