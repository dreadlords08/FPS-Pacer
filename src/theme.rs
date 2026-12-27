//! Look of the app: fonts, image assets and the few custom widgets built from them.

use eframe::egui::{self, pos2, vec2, Align2, Color32, FontFamily, FontId, Rect, Sense, TextureHandle};

pub const WHITE: Color32 = Color32::WHITE;
pub const MUTED: Color32 = Color32::from_rgb(178, 176, 205);
pub const CYAN: Color32 = Color32::from_rgb(64, 214, 232);
pub const MINT: Color32 = Color32::from_rgb(134, 232, 190);
pub const VIOLET: Color32 = Color32::from_rgb(139, 124, 246);
pub const INK: Color32 = Color32::from_rgb(24, 22, 34);
/// How far the glow images reach outside the thing they surround.
const GLOW: f32 = 24.0;

/// A see-through colour that is as faint as its numbers say. egui's `*_alpha` and
/// `from_rgba_unmultiplied` helpers convert in linear space and come out much brighter.
pub fn faint(r: u8, g: u8, b: u8, a: u8) -> Color32 {
    let scale = |c: u8| (u16::from(c) * u16::from(a) / 255) as u8;
    Color32::from_rgba_premultiplied(scale(r), scale(g), scale(b), a)
}

pub fn regular(size: f32) -> FontId { FontId::new(size, FontFamily::Proportional) }
pub fn bold(size: f32) -> FontId { FontId::new(size, FontFamily::Name("bold".into())) }

/// Call once at startup.
pub fn install(ctx: &egui::Context) {
    let mut fonts = egui::FontDefinitions::default();
    // egui's own fonts stay as fallbacks for symbols Poppins does not have.
    let fallback = fonts.families[&FontFamily::Proportional].clone();
    for (name, family, data) in [
        ("poppins", FontFamily::Proportional, &include_bytes!("../assets/fonts/Poppins-Regular.ttf")[..]),
        ("poppins-bold", FontFamily::Name("bold".into()), &include_bytes!("../assets/fonts/Poppins-SemiBold.ttf")[..]),
    ] {
        fonts.font_data.insert(name.into(), egui::FontData::from_static(data));
        let mut list = vec![name.to_string()];
        list.extend(fallback.iter().cloned());
        fonts.families.insert(family, list);
    }
    ctx.set_fonts(fonts);

    let mut visuals = egui::Visuals::dark();
    visuals.panel_fill = INK;
    visuals.window_fill = Color32::from_rgb(44, 42, 62);
    visuals.extreme_bg_color = Color32::from_rgb(17, 15, 25);
    visuals.selection.bg_fill = VIOLET;
    visuals.selection.stroke.color = WHITE;
    ctx.set_visuals(visuals);
}

pub struct Theme {
    pub logo: TextureHandle,
    background: TextureHandle,
    panel: TextureHandle,
    panel_fps: TextureHandle,
    panel_graph: TextureHandle,
    panel_graph_hover_glow: TextureHandle,
    tile: TextureHandle,
    tile_selected: TextureHandle,
    tile_hover_glow: TextureHandle,
    chip: TextureHandle,
    chip_active: TextureHandle,
    chip_hover_glow: TextureHandle,
    button_apply: TextureHandle,
    button_apply_hover_glow: TextureHandle,
    button_secondary: TextureHandle,
    apply_iridescent_strip: TextureHandle,
    status_banner: TextureHandle,
    tooltip: TextureHandle,
    checkbox: TextureHandle,
    icon_pin: TextureHandle,
    icon_popout: TextureHandle,
    bar_track: TextureHandle,
    bar_fill: TextureHandle,
}

macro_rules! texture {
    ($ctx:expr, $path:literal) => {
        texture!($ctx, $path, egui::TextureOptions::LINEAR)
    };
    ($ctx:expr, $path:literal, $options:expr) => {{
        let png = eframe::icon_data::from_png_bytes(include_bytes!($path)).expect(concat!($path, " is a valid PNG"));
        let pixels = png.rgba.chunks_exact(4).map(|p| faint(p[0], p[1], p[2], p[3])).collect();
        let image = egui::ColorImage { size: [png.width as usize, png.height as usize], pixels };
        $ctx.load_texture($path, image, $options)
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
            // Repeats sideways so it can scroll forever under the Apply button.
            apply_iridescent_strip: texture!(ctx, "../assets/ui/apply_iridescent_strip.png", egui::TextureOptions::LINEAR_REPEAT),
            background: texture!(ctx, "../assets/ui/background.png"),
            panel: texture!(ctx, "../assets/ui/panel.png"),
            panel_fps: texture!(ctx, "../assets/ui/panel_fps.png"),
            panel_graph: texture!(ctx, "../assets/ui/panel_graph.png"),
            panel_graph_hover_glow: texture!(ctx, "../assets/ui/panel_graph_hover_glow.png"),
            tile: texture!(ctx, "../assets/ui/tile.png"),
            tile_selected: texture!(ctx, "../assets/ui/tile_selected.png"),
            tile_hover_glow: texture!(ctx, "../assets/ui/tile_hover_glow.png"),
            chip: texture!(ctx, "../assets/ui/chip.png"),
            chip_active: texture!(ctx, "../assets/ui/chip_active.png"),
            chip_hover_glow: texture!(ctx, "../assets/ui/chip_hover_glow.png"),
            button_apply: texture!(ctx, "../assets/ui/button_apply.png"),
            button_apply_hover_glow: texture!(ctx, "../assets/ui/button_apply_hover_glow.png"),
            button_secondary: texture!(ctx, "../assets/ui/button_secondary.png"),
            status_banner: texture!(ctx, "../assets/ui/status_banner.png"),
            tooltip: texture!(ctx, "../assets/ui/tooltip.png"),
            checkbox: texture!(ctx, "../assets/ui/checkbox.png"),
            icon_pin: texture!(ctx, "../assets/ui/icon_pin.png"),
            icon_popout: texture!(ctx, "../assets/ui/icon_popout.png"),
            bar_track: texture!(ctx, "../assets/ui/bar_track.png"),
            bar_fill: texture!(ctx, "../assets/ui/bar_fill.png"),
        }
    }

    pub fn background(&self, painter: &egui::Painter, rect: Rect) {
        image(painter, &self.background, rect);
    }

    pub fn panel(&self, painter: &egui::Painter, rect: Rect) {
        nine_slice(painter, &self.panel, rect, 20.0, 20.0);
    }

    pub fn panel_fps(&self, painter: &egui::Painter, rect: Rect) {
        nine_slice(painter, &self.panel_fps, rect, 20.0, 20.0);
    }

    /// The frametime card; `hover` (0 to 1) fades its glow in.
    pub fn panel_graph(&self, painter: &egui::Painter, rect: Rect, hover: f32) {
        nine_slice(painter, &self.panel_graph, rect, 18.0, 18.0);
        glow(painter, &self.panel_graph_hover_glow, rect, hover);
    }

    pub fn tile(&self, painter: &egui::Painter, rect: Rect, selected: bool, hover: f32) {
        if selected {
            nine_slice(painter, &self.tile_selected, rect.expand(GLOW), GLOW + 18.0, GLOW + 18.0);
        } else {
            nine_slice(painter, &self.tile, rect, 18.0, 18.0);
            glow(painter, &self.tile_hover_glow, rect, hover);
        }
    }

    pub fn banner(&self, painter: &egui::Painter, rect: Rect) {
        nine_slice(painter, &self.status_banner, rect, 8.0, 8.0);
    }

    pub fn tooltip(&self, painter: &egui::Painter, rect: Rect) {
        nine_slice(painter, &self.tooltip, rect, 14.0, 12.0);
    }

    pub fn bar(&self, painter: &egui::Painter, rect: Rect, fraction: f32) {
        nine_slice(painter, &self.bar_track, rect, 4.0, rect.height() / 2.0);
        let width = rect.width() * fraction.clamp(0.0, 1.0);
        if width >= 1.0 {
            let fill = Rect::from_min_size(rect.min, vec2(width.max(rect.height()), rect.height()));
            nine_slice(painter, &self.bar_fill, fill, 4.0, rect.height() / 2.0);
        }
    }

    /// Hover amount (0 to 1), eased over the time the animation spec asks for.
    pub fn hover(ui: &egui::Ui, response: &egui::Response) -> f32 {
        ui.ctx().animate_bool_with_time(response.id.with("hover"), response.hovered(), 0.18)
    }

    fn clickable(ui: &mut egui::Ui, rect: Rect, id: &str) -> (egui::Response, f32) {
        let response = ui.interact(rect, ui.id().with(("button", id)), Sense::click());
        if response.hovered() {
            ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
        }
        let hover = Self::hover(ui, &response);
        (response, hover)
    }

    /// Small button used for the presets; grows and glows under the cursor.
    pub fn chip(&self, ui: &mut egui::Ui, rect: Rect, label: &str, active: bool) -> egui::Response {
        let (response, hover) = Self::clickable(ui, rect, label);
        let rect = rect.expand(hover * 1.5);
        glow(ui.painter(), &self.chip_hover_glow, rect, hover);
        let texture = if active { &self.chip_active } else { &self.chip };
        nine_slice(ui.painter(), texture, rect, 12.0, 10.0);
        let color = if active && hover < 0.5 { INK } else { WHITE };
        ui.painter().text(rect.center(), Align2::CENTER_CENTER, label, bold(13.0), color);
        response
    }

    /// Plain secondary button.
    pub fn button(&self, ui: &mut egui::Ui, rect: Rect, label: &str) -> egui::Response {
        let (response, hover) = Self::clickable(ui, rect, label);
        nine_slice(ui.painter(), &self.button_secondary, rect, 12.0, 10.0);
        ui.painter().rect_filled(rect, 10.0, faint(255, 255, 255, (hover * 16.0) as u8));
        ui.painter().text(rect.center(), Align2::CENTER_CENTER, label, bold(13.0), WHITE);
        response
    }

    /// The main button: a moving iridescent strip and a glow while hovered.
    pub fn apply_button(&self, ui: &mut egui::Ui, rect: Rect, label: &str) -> egui::Response {
        let (response, hover) = Self::clickable(ui, rect, label);
        let rect = rect.expand(hover * 1.5);
        let time = ui.input(|i| i.time);
        let pulse = 0.75 + 0.25 * (time * std::f64::consts::TAU / 1.6).sin() as f32;
        glow(ui.painter(), &self.button_apply_hover_glow, rect, hover * pulse);
        nine_slice(ui.painter(), &self.button_apply, rect, 12.0, 10.0);
        if hover > 0.0 {
            let shift = (time / 1.6).fract() as f32;
            let mut strip = egui::epaint::RectShape::filled(rect, 10.0, faint(255, 255, 255, (hover * 255.0) as u8));
            strip.fill_texture_id = self.apply_iridescent_strip.id();
            strip.uv = Rect::from_min_max(pos2(shift, 0.0), pos2(shift + 0.5, 1.0));
            ui.painter().add(strip);
            // Animate only while hovered, so an idle window stays cheap.
            ui.ctx().request_repaint();
        }
        ui.painter().text(rect.center(), Align2::CENTER_CENTER, label, bold(13.0), INK);
        response
    }

    pub fn checkbox(&self, ui: &mut egui::Ui, rect: Rect, label: &str, on: bool) -> egui::Response {
        let (response, _) = Self::clickable(ui, rect, label);
        let square = Rect::from_min_size(pos2(rect.left(), rect.center().y - 9.0), vec2(18.0, 18.0));
        image(ui.painter(), &self.checkbox, square);
        if on {
            ui.painter().rect_filled(square.shrink(4.0), 2.0, VIOLET);
        }
        ui.painter().text(pos2(square.right() + 8.0, rect.center().y), Align2::LEFT_CENTER, label, regular(13.0), MUTED);
        response
    }

    fn icon_button(&self, ui: &mut egui::Ui, rect: Rect, id: &str, icon: &TextureHandle, active: bool) -> egui::Response {
        let (response, hover) = Self::clickable(ui, rect, id);
        let texture = if active { &self.chip_active } else { &self.chip };
        nine_slice(ui.painter(), texture, rect, 12.0, 8.0);
        ui.painter().rect_filled(rect, 8.0, faint(255, 255, 255, (hover * 20.0) as u8));
        image(ui.painter(), icon, Rect::from_center_size(rect.center(), vec2(16.0, 16.0)));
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

fn glow(painter: &egui::Painter, texture: &TextureHandle, rect: Rect, amount: f32) {
    if amount > 0.01 {
        let mut faded = painter.clone();
        faded.multiply_opacity(amount);
        nine_slice(&faded, texture, rect.expand(GLOW), GLOW + 18.0, GLOW + 18.0);
    }
}
