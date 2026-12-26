//! Look of the app: fonts, image assets and the few custom widgets built from them.

use eframe::egui::{self, pos2, vec2, Align2, Color32, FontFamily, FontId, Rect, Sense, TextureHandle};

pub const WHITE: Color32 = Color32::WHITE;
pub const MUTED: Color32 = Color32::from_rgb(178, 176, 205);
pub const CYAN: Color32 = Color32::from_rgb(64, 214, 232);
pub const MINT: Color32 = Color32::from_rgb(134, 232, 190);

/// A see-through colour that is as faint as its numbers say. egui's `*_alpha` and
/// `from_rgba_unmultiplied` helpers convert in linear space and come out much brighter.
pub fn faint(r: u8, g: u8, b: u8, a: u8) -> Color32 {
    let scale = |c: u8| (u16::from(c) * u16::from(a) / 255) as u8;
    Color32::from_rgba_premultiplied(scale(r), scale(g), scale(b), a)
}

pub fn regular(size: f32) -> FontId { FontId::new(size, FontFamily::Proportional) }
pub fn bold(size: f32) -> FontId { FontId::new(size, FontFamily::Name("bold".into())) }
pub fn light(size: f32) -> FontId { FontId::new(size, FontFamily::Name("light".into())) }

/// Call once at startup.
pub fn install(ctx: &egui::Context) {
    let mut fonts = egui::FontDefinitions::default();
    // egui's own fonts stay as fallbacks for symbols Poppins does not have.
    let fallback = fonts.families[&FontFamily::Proportional].clone();
    for (name, family, data) in [
        ("poppins", FontFamily::Proportional, &include_bytes!("../assets/fonts/Poppins-Regular.ttf")[..]),
        ("poppins-bold", FontFamily::Name("bold".into()), &include_bytes!("../assets/fonts/Poppins-SemiBold.ttf")[..]),
        ("poppins-light", FontFamily::Name("light".into()), &include_bytes!("../assets/fonts/Poppins-Light.ttf")[..]),
    ] {
        fonts.font_data.insert(name.into(), egui::FontData::from_static(data));
        let mut list = vec![name.to_string()];
        list.extend(fallback.iter().cloned());
        fonts.families.insert(family, list);
    }
    ctx.set_fonts(fonts);

    let mut visuals = egui::Visuals::dark();
    visuals.panel_fill = Color32::from_rgb(36, 35, 64);
    visuals.window_fill = visuals.panel_fill;
    visuals.extreme_bg_color = Color32::from_black_alpha(70);
    visuals.selection.bg_fill = Color32::from_rgb(150, 112, 214);
    visuals.selection.stroke.color = WHITE;
    ctx.set_visuals(visuals);
}

pub struct Theme {
    pub logo: TextureHandle,
    background: TextureHandle,
    panel: TextureHandle,
    hero: TextureHandle,
    tile: TextureHandle,
    tile_selected: TextureHandle,
    chip: TextureHandle,
    chip_active: TextureHandle,
    button_primary: TextureHandle,
    button_secondary: TextureHandle,
    bar_track: TextureHandle,
    bar_fill: TextureHandle,
}

macro_rules! texture {
    ($ctx:expr, $path:literal) => {{
        let png = eframe::icon_data::from_png_bytes(include_bytes!($path)).expect(concat!($path, " is a valid PNG"));
        let pixels = png.rgba.chunks_exact(4).map(|p| faint(p[0], p[1], p[2], p[3])).collect();
        let image = egui::ColorImage { size: [png.width as usize, png.height as usize], pixels };
        $ctx.load_texture($path, image, egui::TextureOptions::LINEAR)
    }};
}

/// Draws an image stretched to `rect` while its rounded corners keep their shape:
/// `source` pixels at each edge of the image are drawn `corner` points wide.
fn nine_slice(painter: &egui::Painter, texture: &TextureHandle, rect: Rect, source: f32, corner: f32) {
    let [w, h] = texture.size().map(|v| v as f32);
    let (sx, sy) = (source.min(w / 2.0), source.min(h / 2.0));
    let corner = corner.min(rect.width() / 2.0).min(rect.height() / 2.0);
    let xs = [rect.left(), rect.left() + corner, rect.right() - corner, rect.right()];
    let ys = [rect.top(), rect.top() + corner, rect.bottom() - corner, rect.bottom()];
    let us = [0.0, sx / w, 1.0 - sx / w, 1.0];
    let vs = [0.0, sy / h, 1.0 - sy / h, 1.0];
    let mut mesh = egui::Mesh::with_texture(texture.id());
    for y in 0..3 {
        for x in 0..3 {
            mesh.add_rect_with_uv(
                Rect::from_min_max(pos2(xs[x], ys[y]), pos2(xs[x + 1], ys[y + 1])),
                Rect::from_min_max(pos2(us[x], vs[y]), pos2(us[x + 1], vs[y + 1])),
                WHITE,
            );
        }
    }
    painter.add(mesh);
}

impl Theme {
    pub fn new(ctx: &egui::Context) -> Self {
        Self {
            logo: texture!(ctx, "../assets/icon.png"),
            background: texture!(ctx, "../assets/ui/background.png"),
            panel: texture!(ctx, "../assets/ui/panel.png"),
            hero: texture!(ctx, "../assets/ui/panel_hero.png"),
            tile: texture!(ctx, "../assets/ui/tile.png"),
            tile_selected: texture!(ctx, "../assets/ui/tile_selected.png"),
            chip: texture!(ctx, "../assets/ui/chip.png"),
            chip_active: texture!(ctx, "../assets/ui/chip_active.png"),
            button_primary: texture!(ctx, "../assets/ui/button_primary.png"),
            button_secondary: texture!(ctx, "../assets/ui/button_secondary.png"),
            bar_track: texture!(ctx, "../assets/ui/bar_track.png"),
            bar_fill: texture!(ctx, "../assets/ui/bar_fill.png"),
        }
    }

    pub fn background(&self, painter: &egui::Painter, rect: Rect) {
        painter.image(self.background.id(), rect, Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0)), WHITE);
    }

    pub fn panel(&self, painter: &egui::Painter, rect: Rect) {
        nine_slice(painter, &self.panel, rect, 32.0, 24.0);
    }

    /// The big gradient card with two soft waves along the bottom.
    pub fn hero(&self, painter: &egui::Painter, rect: Rect) {
        nine_slice(painter, &self.hero, rect, 32.0, 26.0);
        let inner = rect.shrink(2.0);
        for (level, height, phase, alpha) in [(0.24, 0.09, 0.4_f32, 22), (0.15, 0.07, 3.4, 30)] {
            let mut mesh = egui::Mesh::default();
            let color = faint(255, 255, 255, alpha);
            const STEPS: u32 = 64;
            for i in 0..=STEPS {
                let t = i as f32 / STEPS as f32;
                let x = inner.left() + t * inner.width();
                let wave = (t * std::f32::consts::TAU * 1.3 + phase).sin() * height;
                let y = inner.bottom() - (level + wave) * inner.height();
                // Follow the rounded bottom corners of the card.
                let edge = (x - inner.left()).min(inner.right() - x).clamp(0.0, 24.0);
                let bottom = inner.bottom() - (24.0 - (24.0_f32.powi(2) - (24.0 - edge).powi(2)).sqrt());
                mesh.colored_vertex(pos2(x, y.min(bottom)), color);
                mesh.colored_vertex(pos2(x, bottom), color);
                if i > 0 {
                    let v = i * 2;
                    mesh.add_triangle(v - 2, v - 1, v);
                    mesh.add_triangle(v - 1, v + 1, v);
                }
            }
            painter.add(mesh);
        }
    }

    pub fn tile(&self, painter: &egui::Painter, rect: Rect, selected: bool) {
        let texture = if selected { &self.tile_selected } else { &self.tile };
        nine_slice(painter, texture, rect, 32.0, 20.0);
    }

    pub fn bar(&self, painter: &egui::Painter, rect: Rect, fraction: f32) {
        nine_slice(painter, &self.bar_track, rect, 5.0, rect.height() / 2.0);
        let width = rect.width() * fraction.clamp(0.0, 1.0);
        if width >= 1.0 {
            let fill = Rect::from_min_size(rect.min, vec2(width.max(rect.height()), rect.height()));
            nine_slice(painter, &self.bar_fill, fill, 5.0, rect.height() / 2.0);
        }
    }

    fn button(&self, ui: &mut egui::Ui, rect: Rect, label: &str, font: FontId, texture: &TextureHandle) -> egui::Response {
        let response = ui.interact(rect, ui.id().with(("button", label)), Sense::click());
        let source = texture.size()[1] as f32 / 2.0;
        nine_slice(ui.painter(), texture, rect, source, rect.height() / 2.0);
        if response.hovered() {
            ui.painter().rect_filled(rect, rect.height() / 2.0, faint(255, 255, 255, 18));
            ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
        }
        ui.painter().text(rect.center(), Align2::CENTER_CENTER, label, font, WHITE);
        response
    }

    /// Small rounded button; `active` gives it the gradient.
    pub fn chip(&self, ui: &mut egui::Ui, rect: Rect, label: &str, active: bool) -> egui::Response {
        let texture = if active { &self.chip_active } else { &self.chip };
        self.button(ui, rect, label, bold(14.0), texture)
    }

    /// Large action button.
    pub fn action(&self, ui: &mut egui::Ui, rect: Rect, label: &str, primary: bool) -> egui::Response {
        let texture = if primary { &self.button_primary } else { &self.button_secondary };
        self.button(ui, rect, label, bold(15.0), texture)
    }
}
