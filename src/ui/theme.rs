use egui::{Color32, CornerRadius, Pos2, Rect, Stroke, StrokeKind, Vec2};

pub const BG_DARK: Color32 = Color32::from_rgb(15, 17, 23);
pub const BG_PANEL: Color32 = Color32::from_rgb(22, 26, 35);
pub const BG_CARD: Color32 = Color32::from_rgb(30, 35, 47);
pub const BG_CARD_EMPTY: Color32 = Color32::from_rgb(24, 28, 38);
pub const BG_ELEVATED: Color32 = Color32::from_rgb(38, 45, 60);
pub const BORDER_SUBTLE: Color32 = Color32::from_rgb(48, 56, 74);

pub const TEXT_PRIMARY: Color32 = Color32::from_rgb(241, 245, 249);
pub const TEXT_SECONDARY: Color32 = Color32::from_rgb(148, 163, 184);
pub const TEXT_MUTED: Color32 = Color32::from_rgb(100, 116, 139);

pub const ACCENT_BLUE: Color32 = Color32::from_rgb(59, 130, 246);
pub const ACCENT_EMERALD: Color32 = Color32::from_rgb(16, 185, 129);
pub const ACCENT_AMBER: Color32 = Color32::from_rgb(245, 158, 11);
pub const ACCENT_RED: Color32 = Color32::from_rgb(239, 68, 68);
pub const ACCENT_CYAN: Color32 = Color32::from_rgb(6, 182, 212);
pub const ACCENT_VIOLET: Color32 = Color32::from_rgb(168, 85, 247);

const APP_ICON_RGBA: &[u8] = include_bytes!("../../assets/icon_64.rgba");

pub fn app_icon() -> std::sync::Arc<egui::IconData> {
    std::sync::Arc::new(egui::IconData {
        rgba: APP_ICON_RGBA.to_vec(),
        width: 64,
        height: 64,
    })
}

pub fn apply_studio_theme(ctx: &egui::Context) {
    let mut visuals = egui::Visuals::dark();
    visuals.window_fill = BG_PANEL;
    visuals.panel_fill = BG_DARK;
    visuals.faint_bg_color = BG_CARD;
    visuals.extreme_bg_color = Color32::from_rgb(10, 12, 17);
    visuals.window_stroke = Stroke::new(1.0_f32, BORDER_SUBTLE);
    visuals.window_corner_radius = CornerRadius::same(10);

    visuals.widgets.noninteractive.bg_fill = BG_PANEL;
    visuals.widgets.noninteractive.fg_stroke = Stroke::new(1.0_f32, TEXT_PRIMARY);
    visuals.widgets.noninteractive.bg_stroke = Stroke::new(1.0_f32, BORDER_SUBTLE);
    visuals.widgets.noninteractive.corner_radius = CornerRadius::same(6);

    visuals.widgets.inactive.bg_fill = BG_CARD;
    visuals.widgets.inactive.weak_bg_fill = BG_CARD;
    visuals.widgets.inactive.fg_stroke = Stroke::new(1.0_f32, TEXT_PRIMARY);
    visuals.widgets.inactive.bg_stroke = Stroke::new(1.0_f32, BORDER_SUBTLE);
    visuals.widgets.inactive.corner_radius = CornerRadius::same(6);

    visuals.widgets.hovered.bg_fill = BG_ELEVATED;
    visuals.widgets.hovered.weak_bg_fill = BG_ELEVATED;
    visuals.widgets.hovered.fg_stroke = Stroke::new(1.0_f32, Color32::WHITE);
    visuals.widgets.hovered.bg_stroke = Stroke::new(1.0_f32, ACCENT_BLUE);
    visuals.widgets.hovered.corner_radius = CornerRadius::same(6);

    visuals.widgets.active.bg_fill = ACCENT_BLUE;
    visuals.widgets.active.weak_bg_fill = ACCENT_BLUE;
    visuals.widgets.active.fg_stroke = Stroke::new(1.5_f32, Color32::WHITE);
    visuals.widgets.active.bg_stroke = Stroke::new(1.0_f32, ACCENT_CYAN);
    visuals.widgets.active.corner_radius = CornerRadius::same(6);

    visuals.selection.bg_fill = ACCENT_BLUE.linear_multiply(0.45);
    visuals.selection.stroke = Stroke::new(1.0_f32, ACCENT_BLUE);

    let mut style = (*ctx.style()).clone();
    style.visuals = visuals;
    style.spacing.item_spacing = Vec2::new(8.0, 6.0);
    style.spacing.button_padding = Vec2::new(10.0, 5.0);
    ctx.set_style(style);
}

pub fn rgb(c: [u8; 3]) -> Color32 {
    Color32::from_rgb(c[0], c[1], c[2])
}

pub fn rgba(c: [u8; 3], a: u8) -> Color32 {
    Color32::from_rgba_unmultiplied(c[0], c[1], c[2], a)
}

/// Draw a sleek vertical stereo L/R VU meter inside `rect`.
pub fn draw_vu_vertical(painter: &egui::Painter, rect: Rect, peak_l: f32, peak_r: f32) {
    painter.rect_filled(rect, CornerRadius::same(3), Color32::from_rgb(12, 14, 20));
    let gap = 2.0;
    let bar_w = ((rect.width() - gap * 3.0) * 0.5).max(2.0);
    let levels = [vu_scale(peak_l), vu_scale(peak_r)];

    for (i, lvl) in levels.iter().enumerate() {
        let x0 = rect.left() + gap + (i as f32) * (bar_w + gap);
        let x1 = x0 + bar_w;
        let inner_h = (rect.height() - 4.0).max(1.0);
        let segments = 14usize;
        let seg_h = (inner_h / segments as f32).max(1.0);

        for s in 0..segments {
            let frac = (s as f32 + 0.5) / segments as f32;
            let active = *lvl >= frac;
            let color = if frac > 0.85 {
                if active {
                    ACCENT_RED
                } else {
                    Color32::from_rgb(45, 22, 26)
                }
            } else if frac > 0.65 {
                if active {
                    ACCENT_AMBER
                } else {
                    Color32::from_rgb(46, 36, 18)
                }
            } else if active {
                ACCENT_EMERALD
            } else {
                Color32::from_rgb(18, 38, 32)
            };

            let y1 = rect.bottom() - 2.0 - (s as f32) * seg_h;
            let y0 = (y1 - seg_h + 1.2).max(rect.top() + 2.0);
            painter.rect_filled(
                Rect::from_min_max(Pos2::new(x0, y0), Pos2::new(x1, y1)),
                CornerRadius::same(1),
                color,
            );
        }
    }
}

/// Draw a compact horizontal stereo L/R VU meter inside `rect`.
pub fn draw_vu_horizontal(painter: &egui::Painter, rect: Rect, peak_l: f32, peak_r: f32) {
    painter.rect_filled(rect, CornerRadius::same(3), Color32::from_rgb(12, 14, 20));
    let gap = 2.0;
    let bar_h = ((rect.height() - gap * 3.0) * 0.5).max(2.0);
    let levels = [vu_scale(peak_l), vu_scale(peak_r)];

    for (i, lvl) in levels.iter().enumerate() {
        let y0 = rect.top() + gap + (i as f32) * (bar_h + gap);
        let y1 = y0 + bar_h;
        let max_w = (rect.width() - 4.0).max(1.0);
        let fill_w = max_w * lvl.clamp(0.0, 1.0);
        if fill_w > 0.5 {
            let color = if *lvl > 0.85 {
                ACCENT_RED
            } else if *lvl > 0.65 {
                ACCENT_AMBER
            } else {
                ACCENT_EMERALD
            };
            painter.rect_filled(
                Rect::from_min_max(
                    Pos2::new(rect.left() + 2.0, y0),
                    Pos2::new(rect.left() + 2.0 + fill_w, y1),
                ),
                CornerRadius::same(2),
                color,
            );
        }
    }
    painter.rect_stroke(
        rect,
        CornerRadius::same(3),
        Stroke::new(1.0_f32, BORDER_SUBTLE),
        StrokeKind::Inside,
    );
}

/// Map linear amplitude [0..1+] to logarithmic visual VU scale [0..1].
fn vu_scale(amp: f32) -> f32 {
    if amp <= 1e-4 {
        return 0.0;
    }
    let db = 20.0 * amp.log10();
    ((db + 54.0) / 54.0).clamp(0.0, 1.0)
}

pub fn badge(ui: &mut egui::Ui, text: &str, bg: Color32, fg: Color32) {
    egui::Frame::NONE
        .fill(bg)
        .corner_radius(CornerRadius::same(4))
        .inner_margin(egui::Margin::symmetric(6, 2))
        .show(ui, |ui| {
            ui.label(egui::RichText::new(text).size(10.5).strong().color(fg));
        });
}
