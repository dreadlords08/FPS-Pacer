//! Applying FPS limits, for the selected game or for any app tile, and the typing suggestions.

use crate::theme::bold;
use crate::{rtss, App};
use eframe::egui::{self, pos2, vec2, Rect};
use std::{collections::HashMap, path::Path};

const PRESETS: [u32; 7] = [30, 60, 90, 120, 144, 165, 240];

/// What was set or typed during this run. RTSS keeps the real values in its profiles.
#[derive(Default)]
pub struct Limits {
    /// Limit saved per exe name (lower case).
    pub applied: HashMap<String, u32>,
    /// Text being typed in an app's FPS box.
    pub drafts: HashMap<String, String>,
    /// The FPS box whose suggestions are open, and where the list was drawn.
    open: Option<(egui::Id, Rect)>,
}

impl App {
    /// Saves a limit to the exe's RTSS profile; 0 removes it.
    pub(crate) fn set_limit_for(&mut self, exe: &Path, fps: u32) {
        let Some(name) = exe.file_name().and_then(|s| s.to_str()) else {
            self.status = "Could not read the selected executable name.".into();
            return;
        };
        if fps != 0 && !(10..=1000).contains(&fps) {
            self.status = "Enter a whole-number FPS target from 10 to 1000.".into();
            return;
        }
        // Without RTSS, rtss-cli reads back 0, which would look like a successful disable.
        if !self.rtss_running() {
            self.status = "RTSS is not running. Start RivaTuner Statistics Server first.".into();
            return;
        }
        let stem = name.strip_suffix(".exe").unwrap_or(name);
        match rtss::set_limit(&self.rtss_cli, name, fps) {
            Ok(()) if fps == 0 => {
                self.limits.applied.remove(&name.to_lowercase());
                self.status = format!("Removed the FPS cap for {stem}.");
            }
            Ok(()) => {
                self.limits.applied.insert(name.to_lowercase(), fps);
                self.status = format!("Saved {fps} FPS for {stem}. Keep RTSS running while gaming.");
            }
            Err(e) => self.status = e,
        }
        self.limits.drafts.remove(&name.to_lowercase());
    }

    /// The Apply button: the preset or custom value, for the selected game.
    pub(crate) fn apply(&mut self) {
        let Ok(fps) = self.fps_text.trim().parse::<u32>() else {
            self.status = "Enter a whole-number FPS target from 10 to 1000.".into();
            return;
        };
        match self.selected_exe.clone() {
            Some(_) if fps == 0 => self.status = "Use Disable limit to remove the cap.".into(),
            Some(exe) => self.set_limit_for(&exe, fps),
            None => self.status = "Select a running game or browse to its .exe first.".into(),
        }
    }

    pub(crate) fn clear_limit(&mut self) {
        match self.selected_exe.clone() {
            Some(exe) => self.set_limit_for(&exe, 0),
            None => self.status = "Select a game first.".into(),
        }
    }

    /// A number box that lists common FPS values beside it while it is being used.
    /// Returns the response and the suggestion that was clicked, if any.
    pub(crate) fn fps_box(&mut self, ui: &mut egui::Ui, rect: Rect, id: egui::Id, text: &mut String)
        -> (egui::Response, Option<u32>)
    {
        let response = ui.put(rect, egui::TextEdit::singleline(text).id(id).font(bold(13.0))
            .hint_text("FPS").char_limit(4)
            .horizontal_align(egui::Align::Center).vertical_align(egui::Align::Center));
        text.retain(|c| c.is_ascii_digit());
        if response.has_focus() && self.limits.open.map_or(true, |(open, _)| open != id) {
            self.limits.open = Some((id, Rect::NOTHING));
        }
        let Some((open, last)) = self.limits.open else { return (response, None) };
        if open != id {
            return (response, None);
        }
        // Keep the list open while the pointer is on it, although that takes focus from the box.
        let over_list = ui.input(|i| i.pointer.interact_pos().is_some_and(|p| last.expand(4.0).contains(p)));
        if !response.has_focus() && !over_list {
            self.limits.open = None;
            return (response, None);
        }

        let mut matches: Vec<u32> = PRESETS.into_iter().filter(|v| v.to_string().starts_with(text.as_str())).collect();
        if matches.is_empty() {
            matches = PRESETS.to_vec();
        }
        let size = vec2(64.0, matches.len() as f32 * 26.0 + 12.0);
        let screen = ui.ctx().screen_rect();
        let x = if rect.right() + 8.0 + size.x <= screen.right() { rect.right() + 8.0 } else { rect.left() - 8.0 - size.x };
        let y = (rect.center().y - size.y / 2.0).clamp(screen.top() + 4.0, screen.bottom() - size.y - 4.0);

        let mut picked = None;
        let area = egui::Area::new(egui::Id::new("fps_suggestions")).order(egui::Order::Foreground)
            .fixed_pos(pos2(x, y))
            .show(ui.ctx(), |ui| {
                egui::Frame::popup(ui.style()).inner_margin(6.0).show(ui, |ui| {
                    ui.spacing_mut().item_spacing.y = 2.0;
                    for v in matches {
                        let label = egui::RichText::new(v.to_string()).font(bold(13.0));
                        if ui.add_sized([52.0, 24.0], egui::Button::new(label).frame(false)).clicked() {
                            picked = Some(v);
                        }
                    }
                });
            });
        self.limits.open = if picked.is_some() { None } else { Some((id, area.response.rect)) };
        (response, picked)
    }
}
