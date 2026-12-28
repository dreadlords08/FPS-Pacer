//! Appearance settings: what they are, where they are saved and their popup.

use crate::theme::{bold, faint, regular, ACCENTS, MUTED, WHITE};
use crate::{popup, App, Popup};
use eframe::egui::{self, pos2, vec2, Align2, Rect, Sense};
use std::path::PathBuf;

#[derive(Clone, Copy, PartialEq)]
pub struct Settings {
    pub glass: bool,
    /// How strongly the glass is coloured with the accent, 0 to 1.
    pub tint: f32,
    /// Index into `ACCENTS`.
    pub accent: usize,
}

impl Default for Settings {
    fn default() -> Self {
        Self { glass: true, tint: 0.25, accent: 0 }
    }
}

fn file() -> Option<PathBuf> {
    Some(PathBuf::from(std::env::var_os("APPDATA")?).join("FPS Pacer").join("settings.txt"))
}

impl Settings {
    pub fn load() -> Self {
        let mut settings = Self::default();
        let text = file().and_then(|f| std::fs::read_to_string(f).ok()).unwrap_or_default();
        for (key, value) in text.lines().filter_map(|line| line.split_once('=')) {
            match key {
                "glass" => settings.glass = value == "1",
                "tint" => settings.tint = value.parse::<f32>().map_or(settings.tint, |v| v.clamp(0.0, 1.0)),
                "accent" => settings.accent = value.parse().ok().filter(|&i| i < ACCENTS.len()).unwrap_or(0),
                _ => {}
            }
        }
        settings
    }

    /// Losing the settings file only means going back to the defaults, so errors are ignored.
    pub fn save(&self) {
        let Some(file) = file() else { return };
        if let Some(folder) = file.parent() {
            let _ = std::fs::create_dir_all(folder);
        }
        let _ = std::fs::write(file, format!("glass={}\ntint={:.2}\naccent={}\n", u8::from(self.glass), self.tint, self.accent));
    }
}

impl App {
    pub(crate) fn show_settings(&mut self, ctx: &egui::Context) {
        let mut settings = self.settings;
        let theme_accent = self.theme.accent_on_dark();
        let blur_failed = settings.glass && !self.blur_ok;
        let closed = popup::show(ctx, "Appearance", vec2(460.0, 330.0), |ui, body| {
            let accent = ACCENTS[settings.accent];
            let row = |i: f32| Rect::from_min_size(body.min + vec2(0.0, i * 84.0), vec2(body.width(), 74.0));
            let title = |ui: &egui::Ui, rect: Rect, name: &str, hint: &str| {
                let painter = ui.painter();
                painter.rect_filled(rect, 11.0, faint(255, 255, 255, 12));
                painter.text(rect.min + vec2(14.0, 10.0), Align2::LEFT_TOP, name, bold(13.0), WHITE);
                painter.text(rect.min + vec2(14.0, 30.0), Align2::LEFT_TOP, hint, regular(11.0), MUTED);
            };

            let background = row(0.0);
            let hint = if blur_failed { "Blur is not available on this PC" } else { "Glass blurs what is behind" };
            title(ui, background, "Background", hint);
            for (i, (name, glass)) in [("Glass", true), ("Solid", false)].into_iter().enumerate() {
                let rect = Rect::from_min_size(
                    pos2(background.right() - 158.0 + i as f32 * 74.0, background.top() + 12.0), vec2(70.0, 30.0));
                let response = ui.interact(rect, ui.id().with(("background", i)), Sense::click());
                let fill = if settings.glass == glass { accent } else if response.hovered() { faint(255, 255, 255, 30) } else { faint(255, 255, 255, 12) };
                ui.painter().rect_filled(rect, 15.0, fill);
                ui.painter().text(rect.center(), Align2::CENTER_CENTER, name, regular(12.0), if settings.glass == glass { crate::theme::on(accent) } else { WHITE });
                if response.clicked() {
                    settings.glass = glass;
                }
            }

            let tint = row(1.0);
            title(ui, tint, "Tint", "How strongly the glass takes the accent colour");
            let track = Rect::from_min_max(pos2(tint.left() + 14.0, tint.bottom() - 22.0), pos2(tint.right() - 14.0, tint.bottom() - 10.0));
            let response = ui.interact(track.expand(6.0), ui.id().with("tint"), Sense::click_and_drag());
            if let Some(pointer) = response.interact_pointer_pos() {
                settings.tint = ((pointer.x - track.left() - 9.0) / (track.width() - 18.0)).clamp(0.0, 1.0);
            }
            let knob = pos2(track.left() + 9.0 + settings.tint * (track.width() - 18.0), track.center().y);
            let line = track.shrink2(vec2(0.0, 4.0));
            ui.painter().rect_filled(line, 2.0, faint(255, 255, 255, 30));
            ui.painter().rect_filled(Rect::from_min_max(line.min, pos2(knob.x, line.bottom())), 2.0, theme_accent);
            ui.painter().circle_filled(knob, 9.0, WHITE);
            ui.painter().text(pos2(tint.right() - 14.0, tint.top() + 10.0), Align2::RIGHT_TOP,
                format!("{:.0}%", settings.tint * 100.0), bold(12.0), WHITE);

            let swatches = row(2.0);
            title(ui, swatches, "Accent", "");
            for (i, color) in ACCENTS.into_iter().enumerate() {
                let step = ((swatches.width() - 48.0) / 8.0).min(38.0);
                let at = pos2(swatches.left() + 24.0 + i as f32 * step, swatches.bottom() - 24.0);
                let response = ui.interact(Rect::from_center_size(at, vec2(30.0, 30.0)), ui.id().with(("accent", i)), Sense::click());
                ui.painter().circle_filled(at, if response.hovered() { 13.0 } else { 11.0 }, color);
                if i == settings.accent {
                    ui.painter().circle_stroke(at, 15.0, egui::Stroke::new(2.0_f32, WHITE));
                }
                if response.clicked() {
                    settings.accent = i;
                }
            }
        });

        if settings != self.settings {
            if settings.glass != self.settings.glass {
                self.set_glass(settings.glass);
            }
            self.settings = settings;
            self.theme.apply(&settings);
            self.settings_dirty = true;
        }
        // Written once the slider is let go, not on every frame of a drag.
        if self.settings_dirty && !ctx.input(|i| i.pointer.any_down()) {
            self.settings.save();
            self.settings_dirty = false;
        }
        if closed {
            self.popup = Popup::None;
        }
    }
}
