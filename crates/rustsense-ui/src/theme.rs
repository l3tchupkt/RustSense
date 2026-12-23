use egui::{Color32, CornerRadius, Margin, RichText, Stroke, Vec2};
use rustsense_core::FeatureStatus;

pub const BG_CANVAS: Color32 = Color32::from_rgb(12, 14, 20);
pub const BG_SIDEBAR: Color32 = Color32::from_rgb(16, 19, 27);
pub const BG_CARD: Color32 = Color32::from_rgb(22, 26, 36);
pub const BG_ELEVATED: Color32 = Color32::from_rgb(31, 36, 49);
pub const BORDER_SUBTLE: Color32 = Color32::from_rgb(44, 51, 68);
pub const ACCENT_RED: Color32 = Color32::from_rgb(230, 46, 45);
pub const ACCENT_RED_SOFT: Color32 = Color32::from_rgb(72, 24, 28);
pub const ACCENT_BLUE: Color32 = Color32::from_rgb(59, 130, 246);
pub const ACCENT_GREEN: Color32 = Color32::from_rgb(16, 185, 129);
pub const ACCENT_AMBER: Color32 = Color32::from_rgb(245, 158, 11);
pub const TEXT_PRIMARY: Color32 = Color32::from_rgb(241, 245, 249);
pub const TEXT_MUTED: Color32 = Color32::from_rgb(148, 163, 184);

pub fn apply_theme(ctx: &egui::Context) {
    let mut visuals = egui::Visuals::dark();
    visuals.panel_fill = BG_CANVAS;
    visuals.window_fill = BG_CARD;
    visuals.faint_bg_color = BG_SIDEBAR;
    visuals.extreme_bg_color = Color32::from_rgb(9, 11, 16);
    visuals.override_text_color = Some(TEXT_PRIMARY);
    visuals.widgets.noninteractive.bg_fill = BG_CARD;
    visuals.widgets.noninteractive.bg_stroke = Stroke::new(1.0_f32, BORDER_SUBTLE);
    visuals.widgets.inactive.bg_fill = BG_ELEVATED;
    visuals.widgets.inactive.bg_stroke = Stroke::new(1.0_f32, BORDER_SUBTLE);
    visuals.widgets.inactive.corner_radius = CornerRadius::same(8);
    visuals.widgets.hovered.bg_fill = Color32::from_rgb(44, 51, 69);
    visuals.widgets.hovered.bg_stroke = Stroke::new(1.0_f32, ACCENT_RED);
    visuals.widgets.hovered.corner_radius = CornerRadius::same(8);
    visuals.widgets.active.bg_fill = ACCENT_RED_SOFT;
    visuals.widgets.active.bg_stroke = Stroke::new(1.0_f32, ACCENT_RED);
    visuals.widgets.active.corner_radius = CornerRadius::same(8);
    visuals.selection.bg_fill = ACCENT_RED;
    visuals.selection.stroke = Stroke::new(1.0_f32, TEXT_PRIMARY);
    ctx.set_visuals(visuals);

    let mut style = (*ctx.style()).clone();
    style.spacing.item_spacing = Vec2::new(10.0, 10.0);
    style.spacing.button_padding = Vec2::new(12.0, 7.0);
    ctx.set_style(style);
}

pub fn card_frame() -> egui::Frame {
    egui::Frame::new()
        .fill(BG_CARD)
        .stroke(Stroke::new(1.0_f32, BORDER_SUBTLE))
        .corner_radius(CornerRadius::same(12))
        .inner_margin(Margin::same(16))
}

pub fn status_badge(ui: &mut egui::Ui, status: FeatureStatus) {
    let (bg, fg) = match status {
        FeatureStatus::HardwareVerified => (Color32::from_rgb(16, 62, 48), ACCENT_GREEN),
        FeatureStatus::Supported => (Color32::from_rgb(24, 51, 86), ACCENT_BLUE),
        FeatureStatus::SoftwareManaged => (Color32::from_rgb(56, 48, 22), ACCENT_AMBER),
        FeatureStatus::Simulated => (Color32::from_rgb(58, 32, 82), Color32::from_rgb(192, 132, 252)),
        FeatureStatus::Unsupported => (Color32::from_rgb(66, 26, 30), Color32::from_rgb(248, 113, 113)),
        FeatureStatus::Unknown => (BG_ELEVATED, TEXT_MUTED),
    };
    egui::Frame::new()
        .fill(bg)
        .corner_radius(CornerRadius::same(6))
        .inner_margin(Margin::symmetric(8, 3))
        .show(ui, |ui| {
            ui.label(RichText::new(status.label()).size(11.0).strong().color(fg));
        });
}

pub fn temp_color(temp_c: f32) -> Color32 {
    if temp_c >= 88.0 {
        ACCENT_RED
    } else if temp_c >= 75.0 {
        ACCENT_AMBER
    } else {
        ACCENT_GREEN
    }
}

pub fn metric_card(
    ui: &mut egui::Ui,
    title: &str,
    value: &str,
    subtitle: &str,
    accent: Color32,
    progress: Option<f32>,
) {
    card_frame().show(ui, |ui| {
        ui.set_min_height(98.0);
        ui.horizontal(|ui| {
            ui.label(RichText::new(title.to_uppercase()).size(11.0).strong().color(TEXT_MUTED));
        });
        ui.add_space(4.0);
        ui.label(RichText::new(value).size(26.0).strong().color(accent));
        ui.add_space(2.0);
        ui.label(RichText::new(subtitle).size(11.5).color(TEXT_MUTED));
        if let Some(p) = progress {
            ui.add_space(6.0);
            let frac = p.clamp(0.0, 1.0);
            let (rect, _) = ui.allocate_exact_size(Vec2::new(ui.available_width(), 6.0), egui::Sense::hover());
            ui.painter().rect_filled(rect, CornerRadius::same(3), BG_ELEVATED);
            let fill_rect = egui::Rect::from_min_size(
                rect.min,
                Vec2::new(rect.width() * frac, rect.height()),
            );
            ui.painter().rect_filled(fill_rect, CornerRadius::same(3), accent);
        }
    });
}

