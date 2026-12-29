//! Look of the window: few colours, much space, light or dark like the system.
use eframe::egui::{
    self, Color32, CornerRadius, FontFamily, FontId, Margin, RichText, Stroke, TextStyle, Theme, Vec2,
};

const ACCENT: Color32 = Color32::from_rgb(47, 95, 208);

pub fn apply(ctx: &egui::Context) {
    ctx.all_styles_mut(|style| {
        let font = |size| FontId::new(size, FontFamily::Proportional);
        style.text_styles.insert(TextStyle::Heading, font(24.0));
        style.text_styles.insert(TextStyle::Body, font(15.0));
        style.text_styles.insert(TextStyle::Button, font(15.0));
        style.text_styles.insert(TextStyle::Small, font(13.0));
        style.spacing.item_spacing = Vec2::new(12.0, 10.0);
        style.spacing.button_padding = Vec2::new(16.0, 8.0);
        style.visuals.selection.bg_fill = ACCENT;
        style.visuals.selection.stroke.color = Color32::WHITE;
        for widget in [
            &mut style.visuals.widgets.inactive,
            &mut style.visuals.widgets.hovered,
            &mut style.visuals.widgets.active,
            &mut style.visuals.widgets.open,
            &mut style.visuals.widgets.noninteractive,
        ] {
            widget.corner_radius = CornerRadius::same(8);
        }
    });
    ctx.style_mut_of(Theme::Light, |style| {
        style.visuals.panel_fill = Color32::WHITE;
        // checkboxes, scroll bars and progress bars, which otherwise melt into the background
        style.visuals.widgets.inactive.bg_fill = Color32::from_rgb(208, 213, 222);
        style.visuals.faint_bg_color = Color32::from_rgb(245, 246, 248);
        text_color(style, Color32::from_rgb(28, 31, 38));
        // the search would be white on white, and pure red is hard to read
        style.visuals.text_edit_bg_color = Some(Color32::from_rgb(232, 235, 241));
        style.visuals.error_fg_color = Color32::from_rgb(179, 38, 30);
        style.visuals.weak_text_color = Some(Color32::from_rgb(100, 107, 120));
    });
    ctx.style_mut_of(Theme::Dark, |style| {
        style.visuals.panel_fill = Color32::from_rgb(23, 25, 29);
        style.visuals.widgets.inactive.bg_fill = Color32::from_rgb(78, 84, 97);
        style.visuals.faint_bg_color = Color32::from_rgb(33, 36, 43);
        text_color(style, Color32::from_rgb(230, 232, 236));
        style.visuals.error_fg_color = Color32::from_rgb(255, 180, 169);
        style.visuals.weak_text_color = Some(Color32::from_rgb(154, 161, 173));
    });
}

/// Not `override_text_color`, which would also win over the white text of what is selected.
fn text_color(style: &mut egui::Style, color: Color32) {
    let widgets = &mut style.visuals.widgets;
    for widget in [
        &mut widgets.noninteractive,
        &mut widgets.inactive,
        &mut widgets.hovered,
        &mut widgets.active,
        &mut widgets.open,
    ] {
        widget.fg_stroke.color = color;
    }
}

/// The one button that matters on the page.
pub fn primary(ui: &mut egui::Ui, enabled: bool, text: &str) -> bool {
    let button = egui::Button::new(RichText::new(text).color(Color32::WHITE).strong()).fill(ACCENT);
    ui.add_enabled(enabled, button).clicked()
}

pub fn card<T>(ui: &mut egui::Ui, content: impl FnOnce(&mut egui::Ui) -> T) -> T {
    let fill = ui.visuals().faint_bg_color;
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
    let color = ui.visuals().error_fg_color;
    ui.label(RichText::new(text).color(color));
}
