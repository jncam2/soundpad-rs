use egui::{Color32, CornerRadius, Pos2, Rect, Stroke, StrokeKind, Vec2};

pub const BG_DARK: Color32 = Color32::from_rgb(13, 16, 23);
pub const BG_PANEL: Color32 = Color32::from_rgb(20, 24, 34);
pub const BG_CARD: Color32 = Color32::from_rgb(29, 35, 48);
pub const BG_CARD_EMPTY: Color32 = Color32::from_rgb(22, 26, 37);
pub const BG_ELEVATED: Color32 = Color32::from_rgb(38, 46, 63);
pub const BORDER_SUBTLE: Color32 = Color32::from_rgb(50, 59, 78);

pub const TEXT_PRIMARY: Color32 = Color32::from_rgb(242, 246, 252);
pub const TEXT_SECONDARY: Color32 = Color32::from_rgb(154, 169, 191);
pub const TEXT_MUTED: Color32 = Color32::from_rgb(106, 121, 144);

pub const ACCENT_BLUE: Color32 = Color32::from_rgb(59, 130, 246);
pub const ACCENT_EMERALD: Color32 = Color32::from_rgb(16, 185, 129);
pub const ACCENT_AMBER: Color32 = Color32::from_rgb(245, 158, 11);
pub const ACCENT_RED: Color32 = Color32::from_rgb(239, 68, 68);
pub const ACCENT_CYAN: Color32 = Color32::from_rgb(6, 182, 212);
pub const ACCENT_VIOLET: Color32 = Color32::from_rgb(168, 85, 247);

const APP_ICON_RGBA: &[u8] = include_bytes!("../../assets/icon_64.rgba");
const ROBOTO_CONDENSED_REGULAR: &[u8] = include_bytes!("../../assets/fonts/RobotoCondensed-Regular.ttf");
const ROBOTO_CONDENSED_BOLD: &[u8] = include_bytes!("../../assets/fonts/RobotoCondensed-Bold.ttf");

pub fn app_icon() -> std::sync::Arc<egui::IconData> {
    std::sync::Arc::new(egui::IconData {
        rgba: APP_ICON_RGBA.to_vec(),
        width: 64,
        height: 64,
    })
}

pub fn apply_studio_theme(ctx: &egui::Context) {
    // Load embedded Roboto Condensed (Regular + Bold)
    let mut fonts = egui::FontDefinitions::default();
    fonts.font_data.insert(
        "roboto_condensed".to_owned(),
        egui::FontData::from_static(ROBOTO_CONDENSED_REGULAR).into(),
    );
    fonts.font_data.insert(
        "roboto_condensed_bold".to_owned(),
        egui::FontData::from_static(ROBOTO_CONDENSED_BOLD).into(),
    );
    fonts
        .families
        .entry(egui::FontFamily::Proportional)
        .or_default()
        .insert(0, "roboto_condensed".to_owned());
    fonts
        .families
        .entry(egui::FontFamily::Name("bold".into()))
        .or_default()
        .push("roboto_condensed_bold".to_owned());
    ctx.set_fonts(fonts);

    let mut visuals = egui::Visuals::dark();
    visuals.window_fill = BG_PANEL;
    visuals.panel_fill = BG_DARK;
    visuals.faint_bg_color = BG_CARD;
    visuals.extreme_bg_color = Color32::from_rgb(9, 11, 16);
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
    style.spacing.item_spacing = Vec2::new(7.0, 5.0);
    style.spacing.button_padding = Vec2::new(9.0, 4.5);
    ctx.set_style(style);
}

pub fn rgb(c: [u8; 3]) -> Color32 {
    Color32::from_rgb(c[0], c[1], c[2])
}

pub fn rgba(c: [u8; 3], a: u8) -> Color32 {
    Color32::from_rgba_unmultiplied(c[0], c[1], c[2], a)
}

pub fn lerp_color(a: Color32, b: Color32, t: f32) -> Color32 {
    let t = t.clamp(0.0, 1.0);
    let mix = |x: u8, y: u8| -> u8 { ((x as f32) * (1.0 - t) + (y as f32) * t).round() as u8 };
    Color32::from_rgba_unmultiplied(
        mix(a.r(), b.r()),
        mix(a.g(), b.g()),
        mix(a.b(), b.b()),
        mix(a.a(), b.a()),
    )
}

/// Paint a smooth vertical gradient inside a rounded rectangle using layered bands + clipped mesh.
pub fn paint_rounded_gradient(
    painter: &egui::Painter,
    rect: Rect,
    radius: u8,
    top_col: Color32,
    bot_col: Color32,
) {
    // Base fill ensures clean antialiased rounded corners
    painter.rect_filled(rect, CornerRadius::same(radius), bot_col);

    // Inner smooth gradient mesh inset by 1px so rounded corners stay crisp
    let inner = rect.shrink(1.0);
    if inner.width() <= 2.0 || inner.height() <= 2.0 {
        return;
    }
    let steps = 10usize;
    let step_h = inner.height() / steps as f32;
    for i in 0..steps {
        let t = (i as f32 + 0.5) / steps as f32;
        let col = lerp_color(top_col, bot_col, t);
        let y0 = inner.top() + i as f32 * step_h;
        let y1 = (y0 + step_h + 0.6).min(inner.bottom());
        let cr = if i == 0 {
            CornerRadius {
                nw: radius.saturating_sub(1),
                ne: radius.saturating_sub(1),
                sw: 0,
                se: 0,
            }
        } else if i + 1 == steps {
            CornerRadius {
                nw: 0,
                ne: 0,
                sw: radius.saturating_sub(1),
                se: radius.saturating_sub(1),
            }
        } else {
            CornerRadius::ZERO
        };
        painter.rect_filled(
            Rect::from_min_max(Pos2::new(inner.left(), y0), Pos2::new(inner.right(), y1)),
            cr,
            col,
        );
    }
}

/// Paint a soft, blurred, breathing glow halo around an active playing pad or track.
pub fn paint_soft_pulse_glow(
    painter: &egui::Painter,
    rect: Rect,
    radius: u8,
    accent: [u8; 3],
    pulse_0_to_1: f32,
) {
    let intensity = 0.45 + 0.55 * pulse_0_to_1.clamp(0.0, 1.0);
    // Concentric translucent soft halo layers (outer + inner bloom)
    let outer_layers: [(f32, f32); 4] = [
        (5.5, 16.0),
        (3.5, 28.0),
        (2.0, 44.0),
        (0.5, 68.0),
    ];
    for (expand, base_a) in outer_layers {
        let a = (base_a * intensity).clamp(4.0, 140.0) as u8;
        let r = rect.expand(expand);
        painter.rect_stroke(
            r,
            CornerRadius::same(radius.saturating_add(expand as u8)),
            Stroke::new(2.2_f32, rgba(accent, a)),
            StrokeKind::Middle,
        );
    }
    // Subtle inner radial-like breathing wash
    let inner_a = (26.0 * intensity) as u8;
    painter.rect_filled(rect.shrink(1.0), CornerRadius::same(radius), rgba(accent, inner_a));
}

/// Draw a sleek vertical stereo L/R VU meter inside `rect`.
pub fn draw_vu_vertical(painter: &egui::Painter, rect: Rect, peak_l: f32, peak_r: f32) {
    painter.rect_filled(rect, CornerRadius::same(3), Color32::from_rgb(10, 12, 18));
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
    painter.rect_filled(rect, CornerRadius::same(3), Color32::from_rgb(10, 12, 18));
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
