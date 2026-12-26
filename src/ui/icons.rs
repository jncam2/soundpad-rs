use egui::{Color32, CornerRadius, Pos2, Rect, Response, RichText, Sense, Stroke, StrokeKind, Ui, Vec2};
use std::f32::consts::TAU;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Icon {
    Play,
    Stop,
    Pause,
    Next,
    Prev,
    Gear,
    Folder,
    Save,
    Lock,
    Unlock,
    Edit,
    Copy,
    Move,
    Trash,
    Plus,
    Minus,
    Refresh,
    ChevronLeft,
    ChevronUp,
    ChevronDown,
    Grid,
    Playlist,
    Crossfade,
    Image,
    Check,
    Close,
    Record,
    Undo,
    Shuffle,
}

pub fn paint_icon(painter: &egui::Painter, rect: Rect, icon: Icon, color: Color32) {
    let c = rect.center();
    let s = rect.width().min(rect.height());
    let r = s * 0.42;
    let stroke = Stroke::new((s * 0.11).clamp(1.2, 2.2), color);

    match icon {
        Icon::Play => {
            let pts = vec![
                Pos2::new(c.x - r * 0.55, c.y - r * 0.85),
                Pos2::new(c.x + r * 0.85, c.y),
                Pos2::new(c.x - r * 0.55, c.y + r * 0.85),
            ];
            painter.add(egui::Shape::convex_polygon(pts, color, Stroke::NONE));
        }
        Icon::Stop => {
            let b = Rect::from_center_size(c, Vec2::splat(r * 1.45));
            painter.rect_filled(b, CornerRadius::same(2), color);
        }
        Icon::Pause => {
            let w = r * 0.46;
            let h = r * 1.55;
            let l = Rect::from_center_size(Pos2::new(c.x - r * 0.42, c.y), Vec2::new(w, h));
            let rt = Rect::from_center_size(Pos2::new(c.x + r * 0.42, c.y), Vec2::new(w, h));
            painter.rect_filled(l, CornerRadius::same(1), color);
            painter.rect_filled(rt, CornerRadius::same(1), color);
        }
        Icon::Next => {
            let pts = vec![
                Pos2::new(c.x - r * 0.8, c.y - r * 0.75),
                Pos2::new(c.x + r * 0.35, c.y),
                Pos2::new(c.x - r * 0.8, c.y + r * 0.75),
            ];
            painter.add(egui::Shape::convex_polygon(pts, color, Stroke::NONE));
            let bar = Rect::from_center_size(
                Pos2::new(c.x + r * 0.65, c.y),
                Vec2::new(r * 0.34, r * 1.5),
            );
            painter.rect_filled(bar, CornerRadius::same(1), color);
        }
        Icon::Prev => {
            let bar = Rect::from_center_size(
                Pos2::new(c.x - r * 0.65, c.y),
                Vec2::new(r * 0.34, r * 1.5),
            );
            painter.rect_filled(bar, CornerRadius::same(1), color);
            let pts = vec![
                Pos2::new(c.x + r * 0.8, c.y - r * 0.75),
                Pos2::new(c.x - r * 0.35, c.y),
                Pos2::new(c.x + r * 0.8, c.y + r * 0.75),
            ];
            painter.add(egui::Shape::convex_polygon(pts, color, Stroke::NONE));
        }
        Icon::Gear => {
            painter.circle_stroke(c, r * 0.56, stroke);
            painter.circle_filled(c, r * 0.18, color);
            for i in 0..8 {
                let ang = (i as f32 / 8.0) * TAU;
                let p0 = Pos2::new(c.x + ang.cos() * r * 0.62, c.y + ang.sin() * r * 0.62);
                let p1 = Pos2::new(c.x + ang.cos() * r * 0.98, c.y + ang.sin() * r * 0.98);
                painter.line_segment([p0, p1], Stroke::new((s * 0.14).clamp(1.5, 2.5), color));
            }
        }
        Icon::Folder => {
            let body = Rect::from_min_max(
                Pos2::new(c.x - r, c.y - r * 0.45),
                Pos2::new(c.x + r, c.y + r * 0.82),
            );
            let tab = Rect::from_min_max(
                Pos2::new(c.x - r, c.y - r * 0.82),
                Pos2::new(c.x - r * 0.1, c.y - r * 0.38),
            );
            painter.rect_filled(tab, CornerRadius::same(2), color);
            painter.rect_stroke(body, CornerRadius::same(2), stroke, StrokeKind::Inside);
        }
        Icon::Save => {
            let box_r = Rect::from_center_size(c, Vec2::splat(r * 1.75));
            painter.rect_stroke(box_r, CornerRadius::same(2), stroke, StrokeKind::Inside);
            let top = Rect::from_min_max(
                Pos2::new(box_r.left() + r * 0.35, box_r.top() + 1.0),
                Pos2::new(box_r.right() - r * 0.35, box_r.top() + r * 0.65),
            );
            painter.rect_filled(top, CornerRadius::same(1), color);
            let bot = Rect::from_min_max(
                Pos2::new(box_r.left() + r * 0.4, box_r.bottom() - r * 0.62),
                Pos2::new(box_r.right() - r * 0.4, box_r.bottom() - 1.0),
            );
            painter.rect_stroke(bot, CornerRadius::same(1), stroke, StrokeKind::Inside);
        }
        Icon::Lock | Icon::Unlock => {
            let body = Rect::from_min_max(
                Pos2::new(c.x - r * 0.72, c.y - r * 0.05),
                Pos2::new(c.x + r * 0.72, c.y + r * 0.88),
            );
            painter.rect_filled(body, CornerRadius::same(2), color);
            let shackle_x_off = if icon == Icon::Unlock { r * 0.28 } else { 0.0 };
            let pts: Vec<Pos2> = (0..=10)
                .map(|i| {
                    let ang = std::f32::consts::PI + (i as f32 / 10.0) * std::f32::consts::PI;
                    Pos2::new(
                        c.x + shackle_x_off + ang.cos() * r * 0.45,
                        c.y - r * 0.1 + ang.sin() * r * 0.62,
                    )
                })
                .collect();
            painter.add(egui::Shape::line(pts, stroke));
        }
        Icon::Edit => {
            painter.line_segment(
                [Pos2::new(c.x - r * 0.75, c.y + r * 0.75), Pos2::new(c.x + r * 0.65, c.y - r * 0.65)],
                Stroke::new((s * 0.16).clamp(1.6, 2.8), color),
            );
            painter.line_segment(
                [Pos2::new(c.x - r * 0.85, c.y + r * 0.85), Pos2::new(c.x - r * 0.25, c.y + r * 0.85)],
                stroke,
            );
        }
        Icon::Copy => {
            let back = Rect::from_min_max(
                Pos2::new(c.x - r * 0.85, c.y - r * 0.85),
                Pos2::new(c.x + r * 0.35, c.y + r * 0.35),
            );
            let front = Rect::from_min_max(
                Pos2::new(c.x - r * 0.3, c.y - r * 0.3),
                Pos2::new(c.x + r * 0.85, c.y + r * 0.85),
            );
            painter.rect_stroke(back, CornerRadius::same(2), stroke, StrokeKind::Inside);
            painter.rect_stroke(front, CornerRadius::same(2), stroke, StrokeKind::Inside);
        }
        Icon::Move => {
            painter.line_segment([Pos2::new(c.x - r, c.y), Pos2::new(c.x + r, c.y)], stroke);
            painter.line_segment([Pos2::new(c.x, c.y - r), Pos2::new(c.x, c.y + r)], stroke);
            painter.line_segment([Pos2::new(c.x - r, c.y), Pos2::new(c.x - r * 0.55, c.y - r * 0.4)], stroke);
            painter.line_segment([Pos2::new(c.x - r, c.y), Pos2::new(c.x - r * 0.55, c.y + r * 0.4)], stroke);
            painter.line_segment([Pos2::new(c.x + r, c.y), Pos2::new(c.x + r * 0.55, c.y - r * 0.4)], stroke);
            painter.line_segment([Pos2::new(c.x + r, c.y), Pos2::new(c.x + r * 0.55, c.y + r * 0.4)], stroke);
        }
        Icon::Trash => {
            painter.line_segment(
                [Pos2::new(c.x - r * 0.8, c.y - r * 0.55), Pos2::new(c.x + r * 0.8, c.y - r * 0.55)],
                stroke,
            );
            let bin = Rect::from_min_max(
                Pos2::new(c.x - r * 0.58, c.y - r * 0.48),
                Pos2::new(c.x + r * 0.58, c.y + r * 0.85),
            );
            painter.rect_stroke(bin, CornerRadius::same(2), stroke, StrokeKind::Inside);
            painter.line_segment(
                [Pos2::new(c.x - r * 0.25, c.y - r * 0.82), Pos2::new(c.x + r * 0.25, c.y - r * 0.82)],
                stroke,
            );
        }
        Icon::Plus => {
            painter.line_segment([Pos2::new(c.x - r * 0.75, c.y), Pos2::new(c.x + r * 0.75, c.y)], stroke);
            painter.line_segment([Pos2::new(c.x, c.y - r * 0.75), Pos2::new(c.x, c.y + r * 0.75)], stroke);
        }
        Icon::Minus => {
            painter.line_segment([Pos2::new(c.x - r * 0.75, c.y), Pos2::new(c.x + r * 0.75, c.y)], stroke);
        }
        Icon::Refresh => {
            let pts: Vec<Pos2> = (0..=14)
                .map(|i| {
                    let ang = -0.3 + (i as f32 / 14.0) * (TAU * 0.78);
                    Pos2::new(c.x + ang.cos() * r * 0.72, c.y + ang.sin() * r * 0.72)
                })
                .collect();
            if let Some(&end) = pts.last() {
                painter.add(egui::Shape::line(pts, stroke));
                painter.circle_filled(end, r * 0.22, color);
            }
        }
        Icon::ChevronLeft => {
            let pts = vec![
                Pos2::new(c.x + r * 0.35, c.y - r * 0.7),
                Pos2::new(c.x - r * 0.45, c.y),
                Pos2::new(c.x + r * 0.35, c.y + r * 0.7),
            ];
            painter.add(egui::Shape::line(pts, stroke));
        }
        Icon::ChevronUp => {
            let pts = vec![
                Pos2::new(c.x - r * 0.65, c.y + r * 0.3),
                Pos2::new(c.x, c.y - r * 0.45),
                Pos2::new(c.x + r * 0.65, c.y + r * 0.3),
            ];
            painter.add(egui::Shape::line(pts, stroke));
        }
        Icon::ChevronDown => {
            let pts = vec![
                Pos2::new(c.x - r * 0.65, c.y - r * 0.3),
                Pos2::new(c.x, c.y + r * 0.45),
                Pos2::new(c.x + r * 0.65, c.y - r * 0.3),
            ];
            painter.add(egui::Shape::line(pts, stroke));
        }
        Icon::Grid => {
            let d = r * 0.72;
            let sz = Vec2::splat(r * 0.68);
            for (dx, dy) in [(-d * 0.55, -d * 0.55), (d * 0.55, -d * 0.55), (-d * 0.55, d * 0.55), (d * 0.55, d * 0.55)] {
                painter.rect_filled(Rect::from_center_size(Pos2::new(c.x + dx, c.y + dy), sz), CornerRadius::same(1), color);
            }
        }
        Icon::Playlist => {
            for dy in [-r * 0.58, 0.0, r * 0.58] {
                painter.line_segment(
                    [Pos2::new(c.x - r * 0.8, c.y + dy), Pos2::new(c.x + r * 0.8, c.y + dy)],
                    stroke,
                );
            }
        }
        Icon::Crossfade => {
            painter.line_segment([Pos2::new(c.x - r * 0.8, c.y + r * 0.6), Pos2::new(c.x + r * 0.8, c.y - r * 0.6)], stroke);
            painter.line_segment([Pos2::new(c.x - r * 0.8, c.y - r * 0.6), Pos2::new(c.x + r * 0.8, c.y + r * 0.6)], stroke);
        }
        Icon::Image => {
            let box_r = Rect::from_center_size(c, Vec2::new(r * 1.7, r * 1.4));
            painter.rect_stroke(box_r, CornerRadius::same(2), stroke, StrokeKind::Inside);
            painter.circle_filled(Pos2::new(box_r.left() + r * 0.45, box_r.top() + r * 0.42), r * 0.18, color);
            let pts = vec![
                Pos2::new(box_r.left() + 2.0, box_r.bottom() - 2.0),
                Pos2::new(c.x - r * 0.1, c.y + r * 0.05),
                Pos2::new(box_r.right() - 2.0, box_r.bottom() - 2.0),
            ];
            painter.add(egui::Shape::convex_polygon(pts, color, Stroke::NONE));
        }
        Icon::Check => {
            let pts = vec![
                Pos2::new(c.x - r * 0.75, c.y + r * 0.05),
                Pos2::new(c.x - r * 0.15, c.y + r * 0.65),
                Pos2::new(c.x + r * 0.8, c.y - r * 0.6),
            ];
            painter.add(egui::Shape::line(pts, stroke));
        }
        Icon::Close => {
            painter.line_segment([Pos2::new(c.x - r * 0.65, c.y - r * 0.65), Pos2::new(c.x + r * 0.65, c.y + r * 0.65)], stroke);
            painter.line_segment([Pos2::new(c.x + r * 0.65, c.y - r * 0.65), Pos2::new(c.x - r * 0.65, c.y + r * 0.65)], stroke);
        }
        Icon::Record => {
            painter.circle_filled(c, r * 0.65, color);
        }
        Icon::Undo => {
            // Crisp curved undo arrow pointing left
            let pts = vec![
                Pos2::new(c.x - r * 0.72, c.y - r * 0.2),
                Pos2::new(c.x + r * 0.25, c.y - r * 0.2),
                Pos2::new(c.x + r * 0.68, c.y + r * 0.05),
                Pos2::new(c.x + r * 0.68, c.y + r * 0.55),
                Pos2::new(c.x + r * 0.2, c.y + r * 0.75),
                Pos2::new(c.x - r * 0.35, c.y + r * 0.75),
            ];
            painter.add(egui::Shape::line(pts, stroke));
            let head = vec![
                Pos2::new(c.x - r * 0.32, c.y - r * 0.68),
                Pos2::new(c.x - r * 0.85, c.y - r * 0.2),
                Pos2::new(c.x - r * 0.32, c.y + r * 0.28),
            ];
            painter.add(egui::Shape::line(head, stroke));
        }
        Icon::Shuffle => {
            // Crossing shuffle arrows
            painter.line_segment(
                [
                    Pos2::new(c.x - r * 0.82, c.y + r * 0.52),
                    Pos2::new(c.x + r * 0.72, c.y - r * 0.52),
                ],
                stroke,
            );
            painter.line_segment(
                [
                    Pos2::new(c.x - r * 0.82, c.y - r * 0.52),
                    Pos2::new(c.x + r * 0.72, c.y + r * 0.52),
                ],
                stroke,
            );
            // Right arrow tips
            painter.line_segment(
                [
                    Pos2::new(c.x + r * 0.38, c.y - r * 0.62),
                    Pos2::new(c.x + r * 0.82, c.y - r * 0.52),
                ],
                stroke,
            );
            painter.line_segment(
                [
                    Pos2::new(c.x + r * 0.52, c.y - r * 0.14),
                    Pos2::new(c.x + r * 0.82, c.y - r * 0.52),
                ],
                stroke,
            );
            painter.line_segment(
                [
                    Pos2::new(c.x + r * 0.38, c.y + r * 0.62),
                    Pos2::new(c.x + r * 0.82, c.y + r * 0.52),
                ],
                stroke,
            );
            painter.line_segment(
                [
                    Pos2::new(c.x + r * 0.52, c.y + r * 0.14),
                    Pos2::new(c.x + r * 0.82, c.y + r * 0.52),
                ],
                stroke,
            );
        }
    }
}

/// Compact square icon-only button with smooth 300ms hover fade.
pub fn icon_btn(
    ui: &mut Ui,
    icon: Icon,
    size: Vec2,
    fill: Color32,
    fg: Color32,
    tooltip: &str,
) -> Response {
    let (rect, resp) = ui.allocate_exact_size(size, Sense::click());
    let hov_t = ui
        .ctx()
        .animate_bool_with_time(resp.id, resp.hovered(), crate::ui::theme::ANIM_FADE_SECS);
    let hover_fill = Color32::from_rgb(
        fill.r().saturating_add(22),
        fill.g().saturating_add(22),
        fill.b().saturating_add(26),
    );
    let bg = if resp.is_pointer_button_down_on() {
        fill.linear_multiply(1.25)
    } else {
        crate::ui::theme::lerp_color(fill, hover_fill, hov_t)
    };
    let border = crate::ui::theme::lerp_color(
        Color32::from_rgb(48, 56, 74),
        Color32::from_rgb(96, 130, 190),
        hov_t,
    );
    let painter = ui.painter();
    painter.rect_filled(rect, CornerRadius::same(6), bg);
    painter.rect_stroke(
        rect,
        CornerRadius::same(6),
        Stroke::new(1.0_f32, border),
        StrokeKind::Inside,
    );
    let icon_rect = Rect::from_center_size(rect.center(), Vec2::splat(size.y.min(size.x) * 0.56));
    paint_icon(painter, icon_rect, icon, fg);

    if resp.hovered() {
        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
    }
    if !tooltip.is_empty() {
        resp.on_hover_text(tooltip)
    } else {
        resp
    }
}

/// Vector icon + crisp text label button with smooth 300ms hover fade.
pub fn icon_label_btn(
    ui: &mut Ui,
    icon: Icon,
    label: &str,
    fill: Color32,
    fg: Color32,
) -> Response {
    let font = egui::FontId::proportional(12.5);
    let galley = ui.painter().layout_no_wrap(label.to_string(), font, fg);
    let pad_x = 10.0;
    let icon_sz = 13.0;
    let gap = if label.is_empty() { 0.0 } else { 6.0 };
    let w = pad_x * 2.0 + icon_sz + gap + galley.size().x;
    let h = 26.0;

    let (rect, resp) = ui.allocate_exact_size(Vec2::new(w, h), Sense::click());
    let hov_t = ui
        .ctx()
        .animate_bool_with_time(resp.id, resp.hovered(), crate::ui::theme::ANIM_FADE_SECS);
    let hover_fill = Color32::from_rgb(
        fill.r().saturating_add(18),
        fill.g().saturating_add(18),
        fill.b().saturating_add(24),
    );
    let bg = crate::ui::theme::lerp_color(fill, hover_fill, hov_t);
    let border = crate::ui::theme::lerp_color(
        Color32::from_rgb(52, 62, 82),
        Color32::from_rgb(100, 138, 200),
        hov_t,
    );
    let painter = ui.painter();
    painter.rect_filled(rect, CornerRadius::same(6), bg);
    painter.rect_stroke(
        rect,
        CornerRadius::same(6),
        Stroke::new(1.0_f32, border),
        StrokeKind::Inside,
    );

    let icon_rect = Rect::from_center_size(
        Pos2::new(rect.left() + pad_x + icon_sz * 0.5, rect.center().y),
        Vec2::splat(icon_sz),
    );
    paint_icon(painter, icon_rect, icon, fg);
    painter.galley(
        Pos2::new(
            icon_rect.right() + gap,
            rect.center().y - galley.size().y * 0.5,
        ),
        galley,
        fg,
    );

    if resp.hovered() {
        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
    }
    resp
}

pub fn bold_text(text: impl Into<String>, size: f32) -> RichText {
    RichText::new(text)
        .font(egui::FontId::new(size, egui::FontFamily::Name("bold".into())))
}
