//! Look of the window: petrol and cream like the icon, few hand-drawn lines, light or dark like the system.
use eframe::egui::epaint::PathShape;
use eframe::egui::{
    self, Color32, CornerRadius, FontFamily, FontId, Margin, Pos2, Rect, RichText, Shape, Stroke, TextStyle,
    TextureHandle, TextureOptions, Theme, Vec2,
};

/// Every colour of the window. The tests keep each text readable on what is behind it.
struct Palette {
    page: Color32,
    card: Color32,
    text: Color32,
    weak: Color32,
    error: Color32,
    /// The main button and the progress, with the text on the button.
    accent: Color32,
    accent_hovered: Color32,
    on_accent: Color32,
    /// Buttons and checkboxes, with their outline.
    control: Color32,
    control_hovered: Color32,
    outline: Color32,
    /// Behind a progress bar and in a text field.
    hollow: Color32,
    selected: Color32,
    /// The row of a table under the mouse: not to be taken for the selected one.
    row_hovered: Color32,
}

const PETROL: Color32 = Color32::from_rgb(0, 102, 109);
const NIGHT: Color32 = Color32::from_rgb(2, 49, 53);
const DEEP: Color32 = Color32::from_rgb(4, 70, 75);
const TEAL: Color32 = Color32::from_rgb(61, 189, 184);
const MIST: Color32 = Color32::from_rgb(185, 220, 218);
const CREAM: Color32 = Color32::from_rgb(255, 245, 230);

const LIGHT: Palette = Palette {
    page: CREAM,
    card: Color32::from_rgb(255, 253, 249),
    text: NIGHT,
    weak: Color32::from_rgb(61, 97, 100),
    error: Color32::from_rgb(179, 38, 30),
    accent: PETROL,
    accent_hovered: DEEP,
    on_accent: CREAM,
    control: Color32::from_rgb(220, 235, 232),
    control_hovered: MIST,
    outline: Color32::from_rgb(80, 142, 146),
    hollow: Color32::from_rgb(220, 235, 232),
    selected: MIST,
    row_hovered: Color32::from_rgb(232, 241, 234),
};

const DARK: Palette = Palette {
    page: NIGHT,
    card: DEEP,
    text: CREAM,
    weak: MIST,
    error: Color32::from_rgb(255, 180, 169),
    accent: TEAL,
    accent_hovered: MIST,
    on_accent: NIGHT,
    control: PETROL,
    control_hovered: Color32::from_rgb(10, 116, 123),
    outline: Color32::from_rgb(61, 169, 166),
    hollow: NIGHT,
    selected: Color32::from_rgb(10, 116, 123),
    row_hovered: Color32::from_rgb(4, 82, 88),
};

const LINE: f32 = 1.5;
const BUTTON_CORNER: f32 = 9.0;

fn palette(ui: &egui::Ui) -> &'static Palette {
    if ui.visuals().dark_mode { &DARK } else { &LIGHT }
}

pub fn apply(ctx: &egui::Context) {
    ctx.all_styles_mut(|style| {
        let font = |size| FontId::new(size, FontFamily::Proportional);
        style.text_styles.insert(TextStyle::Heading, font(24.0));
        style.text_styles.insert(TextStyle::Body, font(15.0));
        style.text_styles.insert(TextStyle::Button, font(15.0));
        style.text_styles.insert(TextStyle::Small, font(13.0));
        style.spacing.item_spacing = Vec2::new(12.0, 10.0);
        style.spacing.button_padding = Vec2::new(16.0, 8.0);
    });
    ctx.style_mut_of(Theme::Light, |style| color(&mut style.visuals, &LIGHT));
    ctx.style_mut_of(Theme::Dark, |style| color(&mut style.visuals, &DARK));
}

fn color(visuals: &mut egui::Visuals, palette: &Palette) {
    visuals.panel_fill = palette.page;
    visuals.window_fill = palette.card;
    visuals.window_stroke = Stroke::new(1.0, palette.outline);
    visuals.faint_bg_color = palette.card;
    visuals.extreme_bg_color = palette.hollow;
    visuals.override_text_color = Some(palette.text);
    visuals.weak_text_color = Some(palette.weak);
    visuals.error_fg_color = palette.error;
    // the text of a selected item keeps its usual colour, so what is behind it must suit that one
    visuals.selection.bg_fill = palette.selected;
    visuals.selection.stroke = Stroke::new(1.0, palette.text);
    visuals.table.hovered_row_fill = Some(palette.row_hovered);
    let widgets = &mut visuals.widgets;
    // whole widths: egui rounds the room it leaves for them, and a button would change size under the mouse
    for (widget, fill, line) in [
        (&mut widgets.inactive, palette.control, Stroke::new(1.0, palette.outline)),
        (&mut widgets.hovered, palette.control_hovered, Stroke::new(1.0, palette.accent)),
        // also what the keyboard is on: the strongest outline
        (&mut widgets.active, palette.control_hovered, Stroke::new(2.0, palette.text)),
        (&mut widgets.open, palette.control_hovered, Stroke::new(1.0, palette.outline)),
    ] {
        widget.bg_fill = fill;
        widget.weak_bg_fill = fill;
        widget.bg_stroke = line;
        widget.fg_stroke = Stroke::new(LINE, palette.text);
        widget.corner_radius = CornerRadius::same(8);
    }
    widgets.noninteractive.corner_radius = CornerRadius::same(8);
    widgets.noninteractive.bg_stroke = Stroke::new(1.0, palette.outline);
}

/// The one button that matters on the page, as if cut out of paper by hand.
pub fn primary(ui: &mut egui::Ui, enabled: bool, text: &str) -> bool {
    let palette = palette(ui);
    ui.add_enabled_ui(enabled, |ui| {
        let behind = ui.painter().add(Shape::Noop);
        // here and not with `Button::stroke`, for which egui still leaves room: the button would shrink
        let widgets = &mut ui.visuals_mut().widgets;
        for widget in [&mut widgets.inactive, &mut widgets.hovered, &mut widgets.active] {
            widget.bg_stroke = Stroke::NONE;
        }
        let text = RichText::new(text).color(palette.on_accent).strong();
        let button = ui.add(egui::Button::new(text).fill(Color32::TRANSPARENT));
        let fill = if button.hovered() { palette.accent_hovered } else { palette.accent };
        let line = if button.has_focus() { Stroke::new(2.0, palette.text) } else { Stroke::NONE };
        ui.painter().set(behind, PathShape::convex_polygon(cut_by_hand(button.rect), fill, line));
        button.clicked()
    })
    .inner
}

/// A rectangle with round corners, each a little out of place; it stays convex, as egui needs to fill it.
fn cut_by_hand(rect: Rect) -> Vec<Pos2> {
    const STEPS: u8 = 6;
    let inside = rect.shrink(BUTTON_CORNER);
    let corners = [
        (inside.right_bottom(), Vec2::new(0.5, 1.5)),
        (inside.left_bottom(), Vec2::new(-1.5, 0.0)),
        (inside.left_top(), Vec2::new(0.5, -1.0)),
        (inside.right_top(), Vec2::new(1.5, 0.5)),
    ];
    let quarter = std::f32::consts::FRAC_PI_2;
    (0u8..)
        .zip(corners)
        .flat_map(|(corner, (center, moved))| {
            (0..=STEPS).map(move |step| {
                let angle = quarter * (f32::from(corner) + f32::from(step) / f32::from(STEPS));
                center + moved + Vec2::angled(angle) * BUTTON_CORNER
            })
        })
        .collect()
}

/// A line drawn by hand, ending in the hatching of the icon. Always the same: it must not tremble.
pub fn separator(ui: &mut egui::Ui) {
    const HEIGHT: f32 = 10.0;
    const POINT_EVERY: f32 = 9.0;
    const HATCHES: u8 = 5;
    const HATCH_WIDTH: f32 = 7.0;
    let (rect, _) = ui.allocate_exact_size(Vec2::new(ui.available_width(), HEIGHT), egui::Sense::hover());
    let stroke = Stroke::new(LINE, palette(ui).outline);
    let end = rect.right() - f32::from(HATCHES) * HATCH_WIDTH - 6.0;
    let mut points = Vec::new();
    let mut x = rect.left();
    while x < end {
        let along = x - rect.left();
        points
            .push(Pos2::new(x, rect.center().y + (along * 0.031).sin() * 0.9 + (along * 0.083).sin() * 0.5));
        x += POINT_EVERY;
    }
    ui.painter().add(Shape::line(points, stroke));
    for hatch in 0..HATCHES {
        let left = end + f32::from(hatch) * HATCH_WIDTH;
        let uneven = f32::from(hatch % 2) * 1.5;
        ui.painter().line_segment(
            [Pos2::new(left, rect.bottom() - uneven), Pos2::new(left + HATCH_WIDTH, rect.top() + uneven)],
            stroke,
        );
    }
}

/// Prepares a square drawing, to be done once and not at every frame.
pub fn picture(ctx: &egui::Context, name: &str, icon: &egui::IconData) -> TextureHandle {
    let size = [icon.width as usize, icon.height as usize];
    let image = egui::ColorImage::from_rgba_unmultiplied(size, &icon.rgba);
    // shown much smaller than it is: without the steps in between its lines would be jagged
    let options = TextureOptions::LINEAR.with_mipmap_mode(Some(egui::TextureFilter::Linear));
    ctx.load_texture(name, image, options)
}

pub fn show_picture(ui: &mut egui::Ui, picture: &TextureHandle, side: f32) {
    ui.add(egui::Image::new((picture.id(), Vec2::splat(side))));
}

pub fn progress(ui: &mut egui::Ui, done: f32) {
    let fill = palette(ui).accent;
    ui.add(egui::ProgressBar::new(done).desired_height(8.0).fill(fill));
}

pub fn card<T>(ui: &mut egui::Ui, content: impl FnOnce(&mut egui::Ui) -> T) -> T {
    let fill = palette(ui).card;
    let frame =
        egui::Frame::new().fill(fill).stroke(Stroke::NONE).corner_radius(12).inner_margin(Margin::same(18));
    frame
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            content(ui)
        })
        .inner
}

pub fn weak(ui: &mut egui::Ui, text: impl Into<String>) {
    ui.label(RichText::new(text).weak());
}

pub fn error(ui: &mut egui::Ui, text: impl Into<String>) {
    let color = palette(ui).error;
    ui.label(RichText::new(text).color(color));
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Contrast as WCAG defines it, from 1 to 21.
    fn contrast(a: Color32, b: Color32) -> f32 {
        let light = |color: Color32| {
            let [r, g, b, _] = egui::Rgba::from(color).to_array();
            0.2126 * r + 0.7152 * g + 0.0722 * b + 0.05
        };
        let (a, b) = (light(a), light(b));
        a.max(b) / a.min(b)
    }

    #[test]
    fn every_text_can_be_read() {
        for (name, p) in [("light", LIGHT), ("dark", DARK)] {
            for (what, text, behind) in [
                ("text on the page", p.text, p.page),
                ("text on a card", p.text, p.card),
                ("weak text on the page", p.weak, p.page),
                ("weak text on a card", p.weak, p.card),
                ("error on the page", p.error, p.page),
                ("error on a card", p.error, p.card),
                ("main button", p.on_accent, p.accent),
                ("main button under the mouse", p.on_accent, p.accent_hovered),
                ("button", p.text, p.control),
                ("button under the mouse", p.text, p.control_hovered),
                ("text field", p.text, p.hollow),
                ("selected item", p.text, p.selected),
                ("row under the mouse", p.text, p.row_hovered),
            ] {
                let found = contrast(text, behind);
                assert!(found >= 4.5, "{name}, {what}: {found:.1}");
            }
            // a checkbox without its mark is only an outline: 3 is the minimum for what is not text
            for behind in [p.page, p.card] {
                let found = contrast(p.outline, behind);
                assert!(found >= 3.0, "{name}, outline: {found:.1}");
            }
        }
    }

    /// Two rows that look chosen would leave a doubt about which one the details describe.
    #[test]
    fn the_selected_row_is_the_one_that_stands_out() {
        for (name, p) in [("light", LIGHT), ("dark", DARK)] {
            for behind in [p.page, p.card] {
                let (selected, hovered) = (contrast(p.selected, behind), contrast(p.row_hovered, behind));
                assert!(selected > hovered * 1.15, "{name}: {selected:.2} against {hovered:.2}");
            }
        }
    }

    #[test]
    fn a_button_keeps_its_size_under_the_mouse() {
        let ctx = egui::Context::default();
        apply(&ctx);
        for theme in [Theme::Light, Theme::Dark] {
            let widgets = &ctx.style_of(theme).visuals.widgets;
            for widget in [&widgets.inactive, &widgets.hovered, &widgets.active, &widgets.open] {
                assert_eq!(widget.bg_stroke.width.fract(), 0.0);
            }
        }
    }

    #[test]
    fn the_main_button_can_be_filled() {
        let points = cut_by_hand(Rect::from_min_size(Pos2::ZERO, Vec2::new(90.0, 34.0)));
        let turns = |i: usize| {
            let at = |i: usize| points[i % points.len()];
            let (a, b) = (at(i + 1) - at(i), at(i + 2) - at(i + 1));
            a.x * b.y - a.y * b.x
        };
        assert!((0..points.len()).all(|i| turns(i) >= -0.01), "not convex");
    }
}
