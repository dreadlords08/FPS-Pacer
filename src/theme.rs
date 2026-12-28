//! Look of the app, after Apple's design language: dark surface steps instead of shadows,
//! one blue for everything that can be clicked, pill buttons, no gradients or glows.

use eframe::egui::{self, pos2, vec2, Align2, Color32, FontFamily, FontId, Rect, Sense, Stroke, TextureHandle};

pub const WHITE: Color32 = Color32::WHITE;
/// Secondary text on dark surfaces.
pub const MUTED: Color32 = Color32::from_rgb(160, 160, 166);
pub const BODY_MUTED: Color32 = Color32::from_rgb(204, 204, 204);
pub const WARNING: Color32 = Color32::from_rgb(255, 159, 10);
/// Action Blue for filled buttons.
pub const BLUE: Color32 = Color32::from_rgb(0, 102, 204);
/// The brighter blue for lines and text on dark surfaces.
pub const SKY: Color32 = Color32::from_rgb(41, 151, 255);
pub const INK: Color32 = Color32::from_rgb(29, 29, 31);
const PAGE: Color32 = Color32::from_rgb(22, 22, 23);
const TILE: Color32 = Color32::from_rgb(39, 39, 41);
const TILE_RAISED: Color32 = Color32::from_rgb(50, 50, 52);
/// Colours to choose from in the settings; the first is the default.
pub const ACCENTS: [Color32; 9] = [
    BLUE, Color32::from_rgb(94, 92, 230), Color32::from_rgb(175, 82, 222),
    Color32::from_rgb(214, 51, 108), Color32::from_rgb(215, 0, 21), Color32::from_rgb(201, 82, 0),
    Color32::from_rgb(255, 204, 0), Color32::from_rgb(36, 138, 61), Color32::from_rgb(0, 130, 153),
];

/// A see-through colour that is as faint as its numbers say. egui's `*_alpha` and
/// `from_rgba_unmultiplied` helpers convert in linear space and come out much brighter.
pub fn faint(r: u8, g: u8, b: u8, a: u8) -> Color32 {
    let scale = |c: u8| (u16::from(c) * u16::from(a) / 255) as u8;
    Color32::from_rgba_premultiplied(scale(r), scale(g), scale(b), a)
}

pub fn regular(size: f32) -> FontId { FontId::new(size, FontFamily::Proportional) }
pub fn bold(size: f32) -> FontId { FontId::new(size, FontFamily::Name("bold".into())) }

/// One line of semi-bold text with tight letter spacing, cut off with "…" at `width`.
pub fn headline(painter: &egui::Painter, text: &str, size: f32, color: Color32, width: f32) -> std::sync::Arc<egui::Galley> {
    let format = egui::TextFormat { font_id: bold(size), color, extra_letter_spacing: -size * 0.016, ..Default::default() };
    let mut job = egui::text::LayoutJob::single_section(text.to_string(), format);
    job.wrap = egui::text::TextWrapping::truncate_at_width(width);
    painter.layout_job(job)
}

/// Call once at startup.
pub fn install(ctx: &egui::Context) {
    let mut fonts = egui::FontDefinitions::default();
    // egui's own fonts stay as fallbacks for symbols Inter does not have.
    let fallback = fonts.families[&FontFamily::Proportional].clone();
    // Inter stands in for Apple's SF Pro, which may not be shipped with an app.
    for (name, family, data) in [
        ("inter", FontFamily::Proportional, &include_bytes!("../assets/fonts/Inter-Regular.ttf")[..]),
        ("inter-bold", FontFamily::Name("bold".into()), &include_bytes!("../assets/fonts/Inter-SemiBold.ttf")[..]),
    ] {
        fonts.font_data.insert(name.into(), egui::FontData::from_static(data));
        let mut list = vec![name.to_string()];
        list.extend(fallback.iter().cloned());
        fonts.families.insert(family, list);
    }
    ctx.set_fonts(fonts);

    let mut visuals = egui::Visuals::dark();
    visuals.panel_fill = PAGE;
    visuals.window_fill = TILE;
    visuals.extreme_bg_color = Color32::from_rgb(18, 18, 20);
    visuals.selection.bg_fill = BLUE;
    visuals.selection.stroke = Stroke::new(1.5_f32, SKY);
    for widget in [&mut visuals.widgets.inactive, &mut visuals.widgets.hovered, &mut visuals.widgets.active] {
        widget.rounding = egui::Rounding::same(13.0);
    }
    visuals.widgets.inactive.bg_stroke = Stroke::new(1.0_f32, faint(255, 255, 255, 24));
    visuals.widgets.hovered.bg_stroke = Stroke::new(1.0_f32, faint(255, 255, 255, 56));
    ctx.set_visuals(visuals);
}

/// Text colour that stays readable on a filled accent.
pub fn on(color: Color32) -> Color32 {
    let light = 0.299 * f32::from(color.r()) + 0.587 * f32::from(color.g()) + 0.114 * f32::from(color.b());
    if light > 160.0 { INK } else { WHITE }
}

fn mix(a: Color32, b: Color32, t: f32) -> Color32 {
    let m = |x: u8, y: u8| (f32::from(x) + (f32::from(y) - f32::from(x)) * t) as u8;
    Color32::from_rgb(m(a.r(), b.r()), m(a.g(), b.g()), m(a.b(), b.b()))
}

/// The same radius Windows 11 uses for its windows.
fn corner(painter: &egui::Painter) -> f32 {
    if painter.ctx().input(|i| i.viewport().maximized.unwrap_or(false)) { 0.0 } else { 8.0 }
}

pub struct Theme {
    glass: bool,
    tint: f32,
    accent: Color32,
    pub logo: TextureHandle,
    icon_pin: TextureHandle,
    icon_popout: TextureHandle,
}

macro_rules! texture {
    ($ctx:expr, $path:literal) => {{
        let png = eframe::icon_data::from_png_bytes(include_bytes!($path)).expect(concat!($path, " is a valid PNG"));
        let pixels = png.rgba.chunks_exact(4).map(|p| faint(p[0], p[1], p[2], p[3])).collect();
        let image = egui::ColorImage { size: [png.width as usize, png.height as usize], pixels };
        $ctx.load_texture($path, image, egui::TextureOptions::LINEAR)
    }};
}

impl Theme {
    pub fn new(ctx: &egui::Context) -> Self {
        Self {
            glass: false,
            tint: 0.0,
            accent: BLUE,
            logo: texture!(ctx, "../assets/icon.png"),
            icon_pin: texture!(ctx, "../assets/ui/icon_pin.png"),
            icon_popout: texture!(ctx, "../assets/ui/icon_popout.png"),
        }
    }

    pub fn apply(&mut self, settings: &crate::settings::Settings) {
        self.glass = settings.glass;
        self.tint = settings.tint;
        self.accent = ACCENTS[settings.accent];
    }


    /// The accent brightened for thin lines and text on dark surfaces.
    pub fn accent_on_dark(&self) -> Color32 {
        if self.accent == BLUE { SKY } else { mix(self.accent, WHITE, 0.25) }
    }

    pub fn accent_faint(&self, alpha: u8) -> Color32 {
        faint(self.accent.r(), self.accent.g(), self.accent.b(), alpha)
    }

    pub fn background(&self, painter: &egui::Painter, rect: Rect) {
        if !self.glass {
            painter.rect_filled(rect, corner(painter), mix(PAGE, self.accent, self.tint * 0.35));
            return;
        }
        // From dark smoked glass to glass in the accent colour, darkened so text stays readable.
        let color = mix(PAGE, mix(Color32::BLACK, self.accent, 0.72), self.tint);
        let alpha = (165.0 + 50.0 * self.tint) as u8;
        painter.rect_filled(rect, corner(painter), faint(color.r(), color.g(), color.b(), alpha));
    }

    /// Strip behind the window title: true black, or a darker sheet of glass.
    pub fn nav(&self, painter: &egui::Painter, rect: Rect) {
        let fill = if self.glass { faint(0, 0, 0, 90) } else { Color32::BLACK };
        let radius = corner(painter);
        painter.rect_filled(rect, egui::Rounding { nw: radius, ne: radius, sw: 0.0, se: 0.0 }, fill);
    }

    /// A surface with a hairline edge. `level` 0 is a panel, 1 a tile on a panel.
    fn surface(&self, painter: &egui::Painter, rect: Rect, radius: f32, level: u8, hover: f32) {
        let fill = match (self.glass, level) {
            (true, 0) => faint(255, 255, 255, 10),
            (true, _) => faint(255, 255, 255, 16 + (hover * 14.0) as u8),
            (false, 0) => INK,
            (false, _) => mix(TILE, TILE_RAISED, hover),
        };
        painter.rect(rect, radius, fill, Stroke::new(1.0_f32, faint(255, 255, 255, 20)));
    }

    pub fn panel(&self, painter: &egui::Painter, rect: Rect) {
        self.surface(painter, rect, 18.0, 0, 0.0);
    }

    /// A tile on top of a panel, such as the frametime card or a settings row.
    pub fn inset(&self, painter: &egui::Painter, rect: Rect, hover: f32) {
        self.surface(painter, rect, 11.0, 1, hover);
    }

    pub fn tile(&self, painter: &egui::Painter, rect: Rect, selected: bool, hover: f32) {
        self.surface(painter, rect, 18.0, 1, hover);
        if selected {
            painter.rect_stroke(rect, 18.0, Stroke::new(2.0_f32, self.accent_on_dark()));
        }
    }

    pub fn tooltip(&self, painter: &egui::Painter, rect: Rect) {
        painter.rect(rect, 8.0, Color32::BLACK, Stroke::new(1.0_f32, faint(255, 255, 255, 36)));
    }

    pub fn bar(&self, painter: &egui::Painter, rect: Rect, fraction: f32) {
        let rect = Rect::from_center_size(rect.center(), vec2(rect.width(), 4.0));
        painter.rect_filled(rect, 2.0, faint(255, 255, 255, 30));
        let width = rect.width() * fraction.clamp(0.0, 1.0);
        if width >= 1.0 {
            let fill = Rect::from_min_size(rect.min, vec2(width.max(rect.height()), rect.height()));
            painter.rect_filled(fill, 2.0, self.accent_on_dark());
        }
    }

    /// Hover amount (0 to 1), eased.
    pub fn hover(ui: &egui::Ui, response: &egui::Response) -> f32 {
        ui.ctx().animate_bool_with_time(response.id.with("hover"), response.hovered(), 0.18)
    }

    /// Returns the response, the hover amount and the rect to draw, which shrinks while pressed.
    fn clickable(ui: &mut egui::Ui, rect: Rect, id: &str) -> (egui::Response, f32, Rect) {
        let response = ui.interact(rect, ui.id().with(("button", id)), Sense::click());
        if response.hovered() {
            ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
        }
        let hover = Self::hover(ui, &response);
        let drawn = if response.is_pointer_button_down_on() {
            Rect::from_center_size(rect.center(), rect.size() * 0.95)
        } else {
            rect
        };
        (response, hover, drawn)
    }

    /// Secondary button: an outlined pill.
    pub fn button(&self, ui: &mut egui::Ui, rect: Rect, label: &str) -> egui::Response {
        let (response, hover, rect) = Self::clickable(ui, rect, label);
        let color = self.accent_on_dark();
        ui.painter().rect(rect, rect.height() / 2.0, self.accent_faint((hover * 50.0) as u8), Stroke::new(1.0_f32, color));
        ui.painter().text(rect.center(), Align2::CENTER_CENTER, label, regular(12.5), color);
        response
    }

    /// The main button: a filled pill.
    pub fn apply_button(&self, ui: &mut egui::Ui, rect: Rect, label: &str) -> egui::Response {
        let (response, hover, rect) = Self::clickable(ui, rect, label);
        ui.painter().rect_filled(rect, rect.height() / 2.0, mix(self.accent, WHITE, hover * 0.12));
        ui.painter().text(rect.center(), Align2::CENTER_CENTER, label, regular(12.5), on(self.accent));
        response
    }

    /// A small filled pill with a download arrow.
    pub fn download_button(&self, ui: &mut egui::Ui, rect: Rect, label: &str) -> egui::Response {
        let (response, hover, rect) = Self::clickable(ui, rect, label);
        let color = on(self.accent);
        let painter = ui.painter();
        painter.rect_filled(rect, rect.height() / 2.0, mix(self.accent, WHITE, hover * 0.12));
        let c = pos2(rect.left() + 18.0, rect.center().y);
        let stroke = Stroke::new(1.5_f32, color);
        painter.line_segment([c + vec2(0.0, -5.5), c + vec2(0.0, 2.0)], stroke);
        painter.add(egui::Shape::line(vec![c + vec2(-3.5, -1.5), c + vec2(0.0, 2.0), c + vec2(3.5, -1.5)], stroke));
        painter.line_segment([c + vec2(-5.0, 5.5), c + vec2(5.0, 5.5)], stroke);
        painter.text(pos2(rect.left() + 30.0, rect.center().y), Align2::LEFT_CENTER, label, regular(12.0), color);
        response
    }

    pub fn checkbox(&self, ui: &mut egui::Ui, rect: Rect, label: &str, checked: bool) -> egui::Response {
        let (response, hover, _) = Self::clickable(ui, rect, label);
        let square = Rect::from_min_size(pos2(rect.left(), rect.center().y - 9.0), vec2(18.0, 18.0));
        if checked {
            ui.painter().rect_filled(square, 5.0, self.accent);
            let c = square.center();
            ui.painter().add(egui::Shape::line(
                vec![c + vec2(-4.5, 0.0), c + vec2(-1.5, 3.0), c + vec2(4.5, -3.5)],
                Stroke::new(2.0_f32, on(self.accent))));
        } else {
            let edge = faint(255, 255, 255, 70 + (hover * 60.0) as u8);
            ui.painter().rect_stroke(square, 5.0, Stroke::new(1.0_f32, edge));
        }
        ui.painter().text(pos2(square.right() + 8.0, rect.center().y), Align2::LEFT_CENTER, label, regular(13.0), BODY_MUTED);
        response
    }

    /// Looks like a search field; typing happens in the popup it opens.
    pub fn search_button(&self, ui: &mut egui::Ui, rect: Rect) -> egui::Response {
        let (response, hover, rect) = Self::clickable(ui, rect, "search");
        ui.painter().rect(rect, rect.height() / 2.0, faint(255, 255, 255, 14 + (hover * 14.0) as u8),
            Stroke::new(1.0_f32, faint(255, 255, 255, 24)));
        let lens = pos2(rect.left() + 18.0, rect.center().y - 1.0);
        let stroke = Stroke::new(1.5_f32, MUTED);
        ui.painter().circle_stroke(lens, 4.5, stroke);
        ui.painter().line_segment([lens + vec2(3.3, 3.3), lens + vec2(7.0, 7.0)], stroke);
        ui.painter().text(pos2(rect.left() + 32.0, rect.center().y), Align2::LEFT_CENTER, "Search", regular(12.5), MUTED);
        response
    }

    /// Round chip in the title bar, filled with the accent while active.
    fn chip(&self, ui: &mut egui::Ui, rect: Rect, id: &str, active: bool) -> (egui::Response, Rect) {
        let (response, hover, rect) = Self::clickable(ui, rect, id);
        let fill = if active { self.accent } else { faint(255, 255, 255, 18 + (hover * 24.0) as u8) };
        ui.painter().circle_filled(rect.center(), rect.width() / 2.0, fill);
        (response, rect)
    }

    fn icon_button(&self, ui: &mut egui::Ui, rect: Rect, id: &str, icon: &TextureHandle, active: bool) -> egui::Response {
        let (response, rect) = self.chip(ui, rect, id, active);
        image(ui.painter(), icon, Rect::from_center_size(rect.center(), vec2(15.0, 15.0)));
        response
    }

    pub fn gear_button(&self, ui: &mut egui::Ui, rect: Rect, active: bool) -> egui::Response {
        let (response, rect) = self.chip(ui, rect, "gear", active);
        let c = rect.center();
        ui.painter().circle_stroke(c, 3.8, Stroke::new(2.0_f32, WHITE));
        for i in 0..8 {
            let angle = i as f32 / 8.0 * std::f32::consts::TAU;
            let out = vec2(angle.cos(), angle.sin());
            ui.painter().line_segment([c + out * 4.5, c + out * 7.5], Stroke::new(2.2_f32, WHITE));
        }
        response
    }

    pub fn pin_button(&self, ui: &mut egui::Ui, rect: Rect, active: bool) -> egui::Response {
        self.icon_button(ui, rect, "pin", &self.icon_pin, active)
    }

    pub fn popout_button(&self, ui: &mut egui::Ui, rect: Rect, active: bool) -> egui::Response {
        self.icon_button(ui, rect, "popout", &self.icon_popout, active)
    }
}

fn image(painter: &egui::Painter, texture: &TextureHandle, rect: Rect) {
    painter.image(texture.id(), rect, Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0)), WHITE);
}
