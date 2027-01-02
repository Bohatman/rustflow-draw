use egui::{Align2, Color32, CornerRadius, FontId, Frame, Margin, Painter, Pos2, Rect, Stroke, Style, Vec2, Visuals};
use rustflow_core::{ColorRgba, ShapeKind, SymbolIcon, ThemeMode};

pub const COLOR_SWATCHES: &[[u8; 3]] = &[
    [255, 255, 255],
    [241, 245, 249],
    [219, 234, 254],
    [220, 252, 231],
    [254, 249, 195],
    [254, 226, 226],
    [243, 232, 255],
    [224, 231, 255],
    [0, 0, 128],
    [37, 99, 235],
    [5, 150, 105],
    [217, 119, 6],
    [220, 38, 38],
    [124, 58, 237],
    [15, 23, 42],
    [100, 116, 139],
];

pub fn apply_theme(ctx: &egui::Context, mode: ThemeMode) {
    let mut style = Style::default();
    let mut visuals = match mode {
        ThemeMode::Dark => Visuals::dark(),
        ThemeMode::Light | ThemeMode::HighContrast => Visuals::light(),
    };

    match mode {
        ThemeMode::Light => {
            visuals.panel_fill = Color32::from_rgb(248, 250, 252);
            visuals.window_fill = Color32::WHITE;
            visuals.faint_bg_color = Color32::from_rgb(241, 245, 249);
            visuals.extreme_bg_color = Color32::WHITE;
            visuals.slider_trailing_fill = true;
            visuals.widgets.noninteractive.bg_fill = Color32::from_rgb(248, 250, 252);
            visuals.widgets.noninteractive.bg_stroke = Stroke::new(1.0_f32, Color32::from_rgb(226, 232, 240));
            visuals.widgets.noninteractive.fg_stroke = Stroke::new(1.0_f32, Color32::from_rgb(15, 23, 42));
            visuals.widgets.inactive.bg_fill = Color32::from_rgb(241, 245, 249);
            visuals.widgets.inactive.weak_bg_fill = Color32::from_rgb(248, 250, 252);
            visuals.widgets.inactive.bg_stroke = Stroke::new(1.0_f32, Color32::from_rgb(203, 213, 225));
            visuals.widgets.inactive.fg_stroke = Stroke::new(1.3_f32, Color32::from_rgb(30, 41, 59));
            visuals.widgets.hovered.bg_fill = Color32::from_rgb(239, 246, 255);
            visuals.widgets.hovered.weak_bg_fill = Color32::from_rgb(239, 246, 255);
            visuals.widgets.hovered.bg_stroke = Stroke::new(1.2_f32, Color32::from_rgb(37, 99, 235));
            visuals.widgets.hovered.fg_stroke = Stroke::new(1.4_f32, Color32::from_rgb(29, 78, 216));
            visuals.widgets.active.bg_fill = Color32::from_rgb(37, 99, 235);
            visuals.widgets.active.bg_stroke = Stroke::new(1.2_f32, Color32::from_rgb(29, 78, 216));
            visuals.widgets.active.fg_stroke = Stroke::new(1.5_f32, Color32::WHITE);
            visuals.selection.bg_fill = Color32::from_rgb(37, 99, 235);
            visuals.selection.stroke = Stroke::new(1.0_f32, Color32::WHITE);
            visuals.window_corner_radius = CornerRadius::same(8);
            visuals.widgets.noninteractive.corner_radius = CornerRadius::same(6);
            visuals.widgets.inactive.corner_radius = CornerRadius::same(6);
            visuals.widgets.hovered.corner_radius = CornerRadius::same(6);
            visuals.widgets.active.corner_radius = CornerRadius::same(6);
        }
        ThemeMode::Dark => {
            visuals.panel_fill = Color32::from_rgb(17, 21, 30);
            visuals.window_fill = Color32::from_rgb(23, 28, 40);
            visuals.extreme_bg_color = Color32::from_rgb(12, 15, 22);
            visuals.slider_trailing_fill = true;
            visuals.widgets.inactive.bg_fill = Color32::from_rgb(36, 43, 60);
            visuals.widgets.inactive.weak_bg_fill = Color32::from_rgb(30, 36, 50);
            visuals.widgets.inactive.bg_stroke = Stroke::new(1.0_f32, Color32::from_rgb(56, 68, 92));
            visuals.selection.bg_fill = Color32::from_rgb(59, 130, 246);
            visuals.window_corner_radius = CornerRadius::same(8);
            visuals.widgets.inactive.corner_radius = CornerRadius::same(6);
            visuals.widgets.hovered.corner_radius = CornerRadius::same(6);
            visuals.widgets.active.corner_radius = CornerRadius::same(6);
        }
        ThemeMode::HighContrast => {
            visuals.panel_fill = Color32::from_rgb(245, 245, 245);
            visuals.window_fill = Color32::WHITE;
            visuals.slider_trailing_fill = true;
            visuals.widgets.noninteractive.bg_stroke = Stroke::new(1.5_f32, Color32::BLACK);
            visuals.widgets.inactive.bg_fill = Color32::from_rgb(140, 140, 140);
            visuals.widgets.inactive.weak_bg_fill = Color32::from_rgb(235, 235, 235);
            visuals.widgets.inactive.bg_stroke = Stroke::new(1.5_f32, Color32::BLACK);
            visuals.selection.bg_fill = Color32::from_rgb(0, 0, 160);
        }
    }

    style.visuals = visuals;
    style.animation_time = 0.0;
    style.spacing.item_spacing = egui::vec2(5.0, 4.0);
    style.spacing.button_padding = egui::vec2(6.0, 2.5);
    style.spacing.slider_rail_height = 10.0;
    let mut scroll = egui::style::ScrollStyle::solid();
    scroll.bar_width = 5.0;
    scroll.bar_inner_margin = 2.0;
    scroll.bar_outer_margin = 1.0;
    scroll.handle_min_length = 24.0;
    scroll.foreground_color = false;
    style.spacing.scroll = scroll;
    ctx.set_style(style);
}

pub fn desktop_bg_color(mode: ThemeMode) -> Color32 {
    match mode {
        ThemeMode::Light => Color32::from_rgb(238, 242, 247),
        ThemeMode::Dark => Color32::from_rgb(11, 15, 25),
        ThemeMode::HighContrast => Color32::from_rgb(40, 40, 40),
    }
}

pub fn canvas_bg_color(mode: ThemeMode) -> Color32 {
    match mode {
        ThemeMode::Light => Color32::from_rgb(248, 250, 252),
        ThemeMode::Dark => Color32::from_rgb(15, 19, 28),
        ThemeMode::HighContrast => Color32::WHITE,
    }
}

pub fn canvas_clear_rgba(mode: ThemeMode) -> [u8; 4] {
    let c = canvas_bg_color(mode);
    [c.r(), c.g(), c.b(), 255]
}

pub fn platinum_window_frame(mode: ThemeMode) -> Frame {
    let (fill, border) = match mode {
        ThemeMode::Light => (Color32::WHITE, Color32::from_rgb(218, 224, 234)),
        ThemeMode::Dark => (Color32::from_rgb(21, 26, 37), Color32::from_rgb(48, 57, 78)),
        ThemeMode::HighContrast => (Color32::WHITE, Color32::BLACK),
    };
    Frame::new()
        .fill(fill)
        .stroke(Stroke::new(1.0_f32, border))
        .corner_radius(CornerRadius::same(8))
        .inner_margin(Margin::same(0))
}

pub fn draw_platinum_titlebar(
    ui: &mut egui::Ui,
    mode: ThemeMode,
    title: &str,
    right_badge: Option<&str>,
) -> bool {
    let h = 26.0_f32;
    let (rect, _) = ui.allocate_exact_size(Vec2::new(ui.available_width(), h), egui::Sense::hover());
    let box_rect = Rect::from_min_size(Pos2::new(rect.max.x - 20.0, rect.min.y + 6.0), Vec2::splat(14.0));
    let close_resp = ui.interact(box_rect.expand(3.0), ui.id().with(("titlebar_close", title)), egui::Sense::click());
    let painter = ui.painter();

    let (bg, text_col, border_col, badge_bg, badge_fg) = match mode {
        ThemeMode::Light => (
            Color32::from_rgb(248, 250, 252),
            Color32::from_rgb(15, 23, 42),
            Color32::from_rgb(226, 232, 240),
            Color32::from_rgb(239, 246, 255),
            Color32::from_rgb(29, 78, 216),
        ),
        ThemeMode::Dark => (
            Color32::from_rgb(26, 32, 46),
            Color32::from_rgb(236, 241, 250),
            Color32::from_rgb(48, 57, 78),
            Color32::from_rgb(30, 58, 138),
            Color32::from_rgb(191, 219, 254),
        ),
        ThemeMode::HighContrast => (
            Color32::from_rgb(242, 242, 242),
            Color32::BLACK,
            Color32::BLACK,
            Color32::WHITE,
            Color32::BLACK,
        ),
    };

    painter.rect_filled(
        rect,
        CornerRadius {
            nw: 8,
            ne: 8,
            sw: 0,
            se: 0,
        },
        bg,
    );
    painter.line_segment(
        [rect.left_bottom(), rect.right_bottom()],
        Stroke::new(1.0_f32, border_col),
    );

    // Clean left-aligned title
    painter.text(
        Pos2::new(rect.min.x + 10.0, rect.center().y),
        Align2::LEFT_CENTER,
        title,
        FontId::proportional(11.5),
        text_col,
    );

    // Optional compact pill badge next to close button
    if let Some(badge) = right_badge {
        let bw = badge.len() as f32 * 5.8 + 12.0;
        let title_w = title.len() as f32 * 6.5 + 18.0;
        if rect.width() > title_w + bw + 28.0 {
            let brect = Rect::from_min_size(
                Pos2::new(box_rect.min.x - bw - 6.0, rect.min.y + 4.0),
                Vec2::new(bw, h - 8.0),
            );
            painter.rect_filled(brect, 9.0, badge_bg);
            painter.text(
                brect.center(),
                Align2::CENTER_CENTER,
                badge,
                FontId::monospace(9.5),
                badge_fg,
            );
        }
    }

    // Modern subtle close icon on the right
    if close_resp.hovered() {
        painter.rect_filled(box_rect, 4.0, Color32::from_rgb(239, 68, 68));
    }
    let x_col = if close_resp.hovered() {
        Color32::WHITE
    } else if matches!(mode, ThemeMode::Dark) {
        Color32::from_rgb(148, 163, 184)
    } else {
        Color32::from_rgb(100, 116, 139)
    };
    let bc = box_rect.center();
    painter.line_segment([Pos2::new(bc.x - 3.0, bc.y - 3.0), Pos2::new(bc.x + 3.0, bc.y + 3.0)], Stroke::new(1.4_f32, x_col));
    painter.line_segment([Pos2::new(bc.x + 3.0, bc.y - 3.0), Pos2::new(bc.x - 3.0, bc.y + 3.0)], Stroke::new(1.4_f32, x_col));
    close_resp.clicked()
}

pub fn draw_prism_badge(ui: &mut egui::Ui) {
    // Render the actual high-res Bohat Draw brand logo texture (embedded 64x64 PNG, cached once per egui context)
    static LOGO_PNG: &[u8] = include_bytes!("../assets/logo-64.png");
    let tex_id = egui::Id::new("bohat_logo_tex_v3");
    let cached: Option<egui::TextureHandle> = ui.ctx().data(|d| d.get_temp(tex_id));
    let handle: Option<egui::TextureHandle> = if let Some(h) = cached {
        Some(h)
    } else if let Ok(img) = image::load_from_memory(LOGO_PNG) {
        let rgba = img.to_rgba8();
        let size = [rgba.width() as usize, rgba.height() as usize];
        let color_img = egui::ColorImage::from_rgba_unmultiplied(size, rgba.as_raw());
        let h = ui.ctx().load_texture(
            "bohat_brand_logo_v3",
            color_img,
            egui::TextureOptions::LINEAR,
        );
        ui.ctx().data_mut(|d| d.insert_temp(tex_id, h.clone()));
        Some(h)
    } else {
        None
    };

    let (rect, _) = ui.allocate_exact_size(Vec2::splat(22.0), egui::Sense::hover());
    if let Some(tex) = handle {
        ui.painter().image(
            tex.id(),
            rect,
            egui::Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0)),
            Color32::WHITE,
        );
    } else {
        ui.painter()
            .rect_filled(rect, 5.0, Color32::from_rgb(23, 37, 84));
    }
}

pub fn draw_eye_toggle(ui: &mut egui::Ui, visible: bool) -> egui::Response {
    let (rect, resp) = ui.allocate_exact_size(Vec2::new(20.0, 18.0), egui::Sense::click());
    let bg = if resp.hovered() {
        Color32::from_rgb(236, 240, 255)
    } else {
        Color32::from_rgb(228, 228, 232)
    };
    ui.painter().rect_filled(rect, 2.0, bg);
    ui.painter().rect_stroke(
        rect,
        2.0,
        Stroke::new(1.0_f32, Color32::from_rgb(60, 60, 70)),
        egui::StrokeKind::Inside,
    );
    let c = rect.center();
    let col = if visible {
        Color32::from_rgb(0, 0, 140)
    } else {
        Color32::from_rgb(130, 130, 140)
    };
    let s = Stroke::new(1.3_f32, col);
    ui.painter().line_segment([Pos2::new(c.x - 6.0, c.y), Pos2::new(c.x, c.y - 4.0)], s);
    ui.painter().line_segment([Pos2::new(c.x, c.y - 4.0), Pos2::new(c.x + 6.0, c.y)], s);
    ui.painter().line_segment([Pos2::new(c.x - 6.0, c.y), Pos2::new(c.x, c.y + 4.0)], s);
    ui.painter().line_segment([Pos2::new(c.x, c.y + 4.0), Pos2::new(c.x + 6.0, c.y)], s);
    if visible {
        ui.painter().circle_filled(c, 2.2, col);
    } else {
        ui.painter().line_segment(
            [Pos2::new(c.x - 5.0, c.y + 5.0), Pos2::new(c.x + 5.0, c.y - 5.0)],
            Stroke::new(1.5_f32, Color32::from_rgb(180, 40, 40)),
        );
    }
    resp
}

pub fn draw_lock_toggle(ui: &mut egui::Ui, locked: bool) -> egui::Response {
    let (rect, resp) = ui.allocate_exact_size(Vec2::new(20.0, 18.0), egui::Sense::click());
    let bg = if resp.hovered() {
        Color32::from_rgb(236, 240, 255)
    } else {
        Color32::from_rgb(228, 228, 232)
    };
    ui.painter().rect_filled(rect, 2.0, bg);
    ui.painter().rect_stroke(
        rect,
        2.0,
        Stroke::new(1.0_f32, Color32::from_rgb(60, 60, 70)),
        egui::StrokeKind::Inside,
    );
    let c = rect.center();
    let col = if locked {
        Color32::from_rgb(190, 40, 40)
    } else {
        Color32::from_rgb(70, 74, 86)
    };
    let body = Rect::from_min_size(Pos2::new(c.x - 4.5, c.y - 1.0), Vec2::new(9.0, 6.5));
    ui.painter().rect_filled(body, 1.0, if locked { col } else { Color32::TRANSPARENT });
    ui.painter().rect_stroke(body, 1.0, Stroke::new(1.2_f32, col), egui::StrokeKind::Inside);
    let shackle_x = if locked { c.x - 2.5 } else { c.x - 1.0 };
    let shackle = Rect::from_min_size(Pos2::new(shackle_x, c.y - 5.5), Vec2::new(5.0, 4.5));
    ui.painter().rect_stroke(shackle, 2.0, Stroke::new(1.2_f32, col), egui::StrokeKind::Inside);
    resp
}

pub fn draw_stencil_preview(painter: &Painter, rect: Rect, shape: &ShapeKind) {
    let fill = Color32::WHITE;
    let stroke = Stroke::new(1.25_f32, Color32::from_rgb(0, 0, 128));
    let r = rect.shrink(3.0);
    match shape {
        ShapeKind::Diamond | ShapeKind::GatewayXor | ShapeKind::GatewayParallel => {
            let c = r.center();
            let pts = vec![
                Pos2::new(c.x, r.min.y),
                Pos2::new(r.max.x, c.y),
                Pos2::new(c.x, r.max.y),
                Pos2::new(r.min.x, c.y),
            ];
            painter.add(egui::Shape::convex_polygon(pts, fill, stroke));
            if matches!(shape, ShapeKind::GatewayXor) {
                painter.line_segment([Pos2::new(c.x - 3.5, c.y - 3.5), Pos2::new(c.x + 3.5, c.y + 3.5)], stroke);
                painter.line_segment([Pos2::new(c.x + 3.5, c.y - 3.5), Pos2::new(c.x - 3.5, c.y + 3.5)], stroke);
            } else if matches!(shape, ShapeKind::GatewayParallel) {
                painter.line_segment([Pos2::new(c.x - 4.0, c.y), Pos2::new(c.x + 4.0, c.y)], stroke);
                painter.line_segment([Pos2::new(c.x, c.y - 4.0), Pos2::new(c.x, c.y + 4.0)], stroke);
            }
        }
        ShapeKind::Ellipse | ShapeKind::TimerEvent => {
            let rad = r.height() * 0.46;
            painter.circle_filled(r.center(), rad, fill);
            painter.circle_stroke(r.center(), rad, stroke);
            if matches!(shape, ShapeKind::TimerEvent) {
                painter.line_segment([r.center(), Pos2::new(r.center().x, r.center().y - rad * 0.65)], stroke);
                painter.line_segment([r.center(), Pos2::new(r.center().x + rad * 0.5, r.center().y)], stroke);
            }
        }
        ShapeKind::Cylinder => {
            let b = r.shrink2(Vec2::new(4.0, 1.0));
            let ry = (b.height() * 0.16).clamp(2.5, 4.5);
            let rx = b.width() * 0.5;
            let top_c = Pos2::new(b.center().x, b.min.y + ry);
            let bot_c = Pos2::new(b.center().x, b.max.y - ry);
            let body = Rect::from_min_max(
                Pos2::new(b.min.x, top_c.y),
                Pos2::new(b.max.x, bot_c.y),
            );
            painter.rect_filled(body, 0.0, fill);
            let segs = 16usize;
            let mut top_pts = Vec::with_capacity(segs + 1);
            let mut bot_arc = Vec::with_capacity(segs / 2 + 1);
            for i in 0..=segs {
                let a = (i as f32 / segs as f32) * std::f32::consts::TAU;
                top_pts.push(Pos2::new(top_c.x + a.cos() * rx, top_c.y + a.sin() * ry));
            }
            for i in 0..=(segs / 2) {
                let a = (i as f32 / (segs / 2) as f32) * std::f32::consts::PI;
                bot_arc.push(Pos2::new(bot_c.x + a.cos() * rx, bot_c.y + a.sin() * ry));
            }
            painter.add(egui::Shape::convex_polygon(top_pts[..segs].to_vec(), fill, Stroke::NONE));
            painter.add(egui::Shape::convex_polygon(bot_arc.clone(), fill, Stroke::NONE));
            painter.add(egui::Shape::line(top_pts, stroke));
            painter.add(egui::Shape::line(bot_arc, stroke));
            painter.line_segment([body.left_top(), body.left_bottom()], stroke);
            painter.line_segment([body.right_top(), body.right_bottom()], stroke);
        }
        ShapeKind::Hexagon => {
            let inset = r.width() * 0.2;
            let cy = r.center().y;
            let pts = vec![
                Pos2::new(r.min.x + inset, r.min.y),
                Pos2::new(r.max.x - inset, r.min.y),
                Pos2::new(r.max.x, cy),
                Pos2::new(r.max.x - inset, r.max.y),
                Pos2::new(r.min.x + inset, r.max.y),
                Pos2::new(r.min.x, cy),
            ];
            painter.add(egui::Shape::convex_polygon(pts, fill, stroke));
        }
        ShapeKind::Parallelogram => {
            let sk = r.width() * 0.18;
            let pts = vec![
                Pos2::new(r.min.x + sk, r.min.y),
                Pos2::new(r.max.x, r.min.y),
                Pos2::new(r.max.x - sk, r.max.y),
                Pos2::new(r.min.x, r.max.y),
            ];
            painter.add(egui::Shape::convex_polygon(pts, fill, stroke));
        }
        ShapeKind::Cloud => {
            let c = r.center();
            let r1 = r.height() * 0.34;
            let r2 = r.height() * 0.28;
            painter.circle_filled(Pos2::new(c.x - r.width() * 0.22, c.y + 1.5), r2, fill);
            painter.circle_filled(Pos2::new(c.x + r.width() * 0.22, c.y + 1.5), r2, fill);
            painter.circle_filled(Pos2::new(c.x, c.y - 1.5), r1, fill);
            painter.circle_stroke(Pos2::new(c.x - r.width() * 0.22, c.y + 1.5), r2, stroke);
            painter.circle_stroke(Pos2::new(c.x + r.width() * 0.22, c.y + 1.5), r2, stroke);
            painter.circle_stroke(Pos2::new(c.x, c.y - 1.5), r1, stroke);
            painter.rect_filled(
                Rect::from_center_size(Pos2::new(c.x, c.y + 1.5), Vec2::new(r.width() * 0.56, r1 * 1.1)),
                2.0,
                fill,
            );
        }
        ShapeKind::Actor => {
            let cx = r.center().x;
            let head_r = 3.2;
            let head_c = Pos2::new(cx, r.min.y + head_r + 1.0);
            painter.circle_filled(head_c, head_r, fill);
            painter.circle_stroke(head_c, head_r, stroke);
            let neck = head_c.y + head_r;
            let hip = r.max.y - 6.0;
            painter.line_segment([Pos2::new(cx, neck), Pos2::new(cx, hip)], stroke);
            let arm_y = neck + (hip - neck) * 0.35;
            painter.line_segment([Pos2::new(cx - 5.5, arm_y), Pos2::new(cx + 5.5, arm_y)], stroke);
            painter.line_segment([Pos2::new(cx, hip), Pos2::new(cx - 4.5, r.max.y)], stroke);
            painter.line_segment([Pos2::new(cx, hip), Pos2::new(cx + 4.5, r.max.y)], stroke);
        }
        ShapeKind::Document => {
            let wave = r.height() * 0.16;
            let pts = vec![
                r.left_top(),
                r.right_top(),
                Pos2::new(r.max.x, r.max.y - wave),
                Pos2::new(r.min.x + r.width() * 0.72, r.max.y - wave * 1.4),
                Pos2::new(r.min.x + r.width() * 0.3, r.max.y),
                Pos2::new(r.min.x, r.max.y - wave * 0.5),
            ];
            painter.add(egui::Shape::convex_polygon(pts.clone(), fill, Stroke::NONE));
            let mut closed = pts;
            closed.push(closed[0]);
            painter.add(egui::Shape::line(closed, stroke));
        }
        ShapeKind::Callout => {
            let tail_h = 5.0;
            let body = Rect::from_min_max(r.min, Pos2::new(r.max.x, r.max.y - tail_h));
            painter.rect_filled(body, 3.0, fill);
            painter.rect_stroke(body, 3.0, stroke, egui::StrokeKind::Inside);
            let tail = vec![
                Pos2::new(r.min.x + r.width() * 0.24, body.max.y - 0.8),
                Pos2::new(r.min.x + r.width() * 0.18, r.max.y),
                Pos2::new(r.min.x + r.width() * 0.42, body.max.y - 0.8),
            ];
            painter.add(egui::Shape::convex_polygon(tail.clone(), fill, Stroke::NONE));
            painter.line_segment([tail[0], tail[1]], stroke);
            painter.line_segment([tail[1], tail[2]], stroke);
        }
        ShapeKind::TextBox => {
            let dashed_col = Color32::from_rgb(100, 116, 139);
            painter.rect_stroke(r, 2.0, Stroke::new(1.0_f32, dashed_col), egui::StrokeKind::Inside);
            painter.text(
                r.center(),
                Align2::CENTER_CENTER,
                "T",
                FontId::proportional(13.0),
                Color32::from_rgb(30, 41, 59),
            );
        }
        ShapeKind::Note => {
            let fold = 5.5;
            let pts = vec![
                r.left_top(),
                Pos2::new(r.max.x - fold, r.min.y),
                Pos2::new(r.max.x, r.min.y + fold),
                r.right_bottom(),
                r.left_bottom(),
            ];
            painter.add(egui::Shape::convex_polygon(pts, fill, stroke));
            painter.line_segment([Pos2::new(r.max.x - fold, r.min.y), Pos2::new(r.max.x - fold, r.min.y + fold)], stroke);
            painter.line_segment([Pos2::new(r.max.x - fold, r.min.y + fold), Pos2::new(r.max.x, r.min.y + fold)], stroke);
        }
        ShapeKind::Package => {
            let tab = Rect::from_min_size(r.min, Vec2::new(r.width() * 0.42, 5.5));
            let body = Rect::from_min_max(Pos2::new(r.min.x, r.min.y + 4.8), r.max);
            painter.rect_filled(tab, 1.0, Color32::from_rgb(214, 222, 240));
            painter.rect_stroke(tab, 1.0, stroke, egui::StrokeKind::Inside);
            painter.rect_filled(body, 1.0, fill);
            painter.rect_stroke(body, 1.0, stroke, egui::StrokeKind::Inside);
        }
        ShapeKind::Component => {
            let body = Rect::from_min_max(Pos2::new(r.min.x + 3.5, r.min.y), r.max);
            painter.rect_filled(body, 1.0, fill);
            painter.rect_stroke(body, 1.0, stroke, egui::StrokeKind::Inside);
            for frac in [0.28, 0.68] {
                let ny = r.min.y + r.height() * frac - 2.2;
                let nub = Rect::from_min_size(Pos2::new(r.min.x, ny), Vec2::new(7.0, 4.4));
                painter.rect_filled(nub, 0.5, fill);
                painter.rect_stroke(nub, 0.5, stroke, egui::StrokeKind::Inside);
            }
        }
        ShapeKind::Interface => {
            let cy = r.center().y;
            let rad = 5.5;
            let cx = r.min.x + rad + 2.0;
            painter.circle_filled(Pos2::new(cx, cy), rad, fill);
            painter.circle_stroke(Pos2::new(cx, cy), rad, stroke);
            painter.line_segment([Pos2::new(cx + rad, cy), Pos2::new(r.max.x - 1.5, cy)], stroke);
        }
        ShapeKind::Queue => {
            let qr = r.shrink2(Vec2::new(0.5, 2.5));
            let cr = (qr.height() * 0.35).min(8.0);
            painter.rect_filled(qr, cr, fill);
            painter.rect_stroke(qr, cr, stroke, egui::StrokeKind::Inside);
            for t in [0.28, 0.52, 0.76] {
                let x = qr.min.x + qr.width() * t;
                painter.line_segment([Pos2::new(x, qr.min.y + 1.5), Pos2::new(x, qr.max.y - 1.5)], stroke);
            }
        }
        ShapeKind::Server => {
            painter.rect_filled(r, 2.0, fill);
            painter.rect_stroke(r, 2.0, stroke, egui::StrokeKind::Inside);
            for t in [0.33, 0.66] {
                let y = r.min.y + r.height() * t;
                painter.line_segment([Pos2::new(r.min.x, y), Pos2::new(r.max.x, y)], stroke);
            }
            for t in [0.16, 0.5, 0.83] {
                let y = r.min.y + r.height() * t;
                painter.circle_filled(Pos2::new(r.max.x - 4.5, y), 1.3, Color32::from_rgb(16, 185, 129));
            }
        }
        ShapeKind::Firewall => {
            painter.rect_filled(r, 1.0, fill);
            painter.rect_stroke(r, 1.0, stroke, egui::StrokeKind::Inside);
            for row in 1..3 {
                let y = r.min.y + r.height() * (row as f32 / 3.0);
                painter.line_segment([Pos2::new(r.min.x, y), Pos2::new(r.max.x, y)], stroke);
            }
            for row in 0..3 {
                let y0 = r.min.y + r.height() * (row as f32 / 3.0);
                let y1 = r.min.y + r.height() * ((row + 1) as f32 / 3.0);
                if row % 2 == 0 {
                    let x = r.center().x;
                    painter.line_segment([Pos2::new(x, y0), Pos2::new(x, y1)], stroke);
                } else {
                    painter.line_segment([Pos2::new(r.min.x + r.width() * 0.25, y0), Pos2::new(r.min.x + r.width() * 0.25, y1)], stroke);
                    painter.line_segment([Pos2::new(r.min.x + r.width() * 0.75, y0), Pos2::new(r.min.x + r.width() * 0.75, y1)], stroke);
                }
            }
        }
        ShapeKind::Shield => {
            let cx = r.center().x;
            let pts = vec![
                Pos2::new(cx, r.min.y),
                Pos2::new(r.max.x - 1.5, r.min.y + r.height() * 0.18),
                Pos2::new(r.max.x - 3.5, r.max.y - r.height() * 0.24),
                Pos2::new(cx, r.max.y),
                Pos2::new(r.min.x + 3.5, r.max.y - r.height() * 0.24),
                Pos2::new(r.min.x + 1.5, r.min.y + r.height() * 0.18),
            ];
            painter.add(egui::Shape::convex_polygon(pts, fill, stroke));
        }
        ShapeKind::BrowserWindow => {
            painter.rect_filled(r, 2.0, fill);
            let hh = 6.0;
            painter.rect_filled(Rect::from_min_size(r.min, Vec2::new(r.width(), hh)), 2.0, Color32::from_rgb(212, 218, 232));
            painter.rect_stroke(r, 2.0, stroke, egui::StrokeKind::Inside);
            painter.line_segment([Pos2::new(r.min.x, r.min.y + hh), Pos2::new(r.max.x, r.min.y + hh)], stroke);
            for (i, c) in [
                Color32::from_rgb(239, 68, 68),
                Color32::from_rgb(245, 158, 11),
                Color32::from_rgb(34, 197, 94),
            ]
            .iter()
            .enumerate()
            {
                painter.circle_filled(Pos2::new(r.min.x + 3.5 + i as f32 * 3.2, r.min.y + hh * 0.5), 1.1, *c);
            }
        }
        ShapeKind::MobileScreen => {
            let mr = Rect::from_center_size(r.center(), Vec2::new(14.0, r.height()));
            painter.rect_filled(mr, 3.0, fill);
            painter.rect_stroke(mr, 3.0, stroke, egui::StrokeKind::Inside);
            let notch = Rect::from_center_size(Pos2::new(mr.center().x, mr.min.y + 2.8), Vec2::new(5.0, 1.4));
            painter.rect_filled(notch, 0.5, Color32::from_rgb(0, 0, 128));
            painter.circle_stroke(Pos2::new(mr.center().x, mr.max.y - 3.0), 1.4, stroke);
        }
        ShapeKind::Section => {
            painter.rect_filled(r, 2.0, fill);
            painter.rect_filled(
                Rect::from_min_size(r.min, Vec2::new(r.width(), 6.0)),
                2.0,
                Color32::from_rgba_unmultiplied(185, 198, 224, 180),
            );
            painter.rect_stroke(r, 2.0, stroke, egui::StrokeKind::Inside);
        }
        ShapeKind::FolderTree => {
            painter.rect_filled(r, 2.0, fill);
            painter.rect_filled(Rect::from_min_size(r.min, Vec2::new(r.width(), 5.5)), 2.0, Color32::from_rgb(218, 224, 236));
            painter.rect_stroke(r, 2.0, stroke, egui::StrokeKind::Inside);
            for i in 0..3 {
                let y = r.min.y + 9.0 + i as f32 * 4.2;
                let ind = if i == 0 { 4.0 } else { 9.0 };
                painter.line_segment([Pos2::new(r.min.x + ind, y), Pos2::new(r.max.x - 4.0, y)], stroke);
            }
        }
        ShapeKind::ErTable => {
            painter.rect_filled(r, 2.0, fill);
            painter.rect_filled(
                Rect::from_min_size(r.min, Vec2::new(r.width(), 6.0)),
                2.0,
                Color32::from_rgb(30, 64, 175),
            );
            painter.rect_stroke(r, 2.0, stroke, egui::StrokeKind::Inside);
            let badge_cols = [
                Color32::from_rgb(217, 119, 6),  // PK gold
                Color32::from_rgb(79, 70, 229),  // FK indigo
                Color32::from_rgb(13, 148, 136), // IDX teal
            ];
            for (i, bc) in badge_cols.iter().enumerate() {
                let y = r.min.y + 9.2 + i as f32 * 4.2;
                painter.circle_filled(Pos2::new(r.min.x + 4.2, y), 1.6, *bc);
                painter.line_segment([Pos2::new(r.min.x + 7.5, y), Pos2::new(r.max.x - 3.5, y)], stroke);
            }
        }
        ShapeKind::Collapsible => {
            painter.rect_filled(r, 2.0, fill);
            painter.rect_filled(Rect::from_min_size(r.min, Vec2::new(r.width(), 7.0)), 2.0, Color32::from_rgb(220, 226, 238));
            painter.rect_stroke(r, 2.0, stroke, egui::StrokeKind::Inside);
            let cx = r.min.x + 4.5;
            let cy = r.min.y + 3.5;
            painter.line_segment([Pos2::new(cx - 1.8, cy - 1.0), Pos2::new(cx, cy + 1.2)], stroke);
            painter.line_segment([Pos2::new(cx, cy + 1.2), Pos2::new(cx + 1.8, cy - 1.0)], stroke);
        }
        ShapeKind::Subprocess => {
            painter.rect_filled(r, 1.0, fill);
            painter.rect_stroke(r, 1.0, stroke, egui::StrokeKind::Inside);
            painter.line_segment([Pos2::new(r.min.x + 4.5, r.min.y), Pos2::new(r.min.x + 4.5, r.max.y)], stroke);
            painter.line_segment([Pos2::new(r.max.x - 4.5, r.min.y), Pos2::new(r.max.x - 4.5, r.max.y)], stroke);
        }
        ShapeKind::ManualInput => {
            let pts = vec![
                Pos2::new(r.min.x, r.min.y + r.height() * 0.26),
                r.right_top(),
                r.right_bottom(),
                r.left_bottom(),
            ];
            painter.add(egui::Shape::convex_polygon(pts, fill, stroke));
        }
        ShapeKind::Delay => {
            let rad = r.height() * 0.5;
            let cx = (r.max.x - rad).max(r.min.x + 4.0);
            let cy = r.center().y;
            let mut pts = vec![r.left_top(), Pos2::new(cx, r.min.y)];
            let segs = 12usize;
            for i in 1..=segs {
                let a = -std::f32::consts::FRAC_PI_2 + (i as f32 / segs as f32) * std::f32::consts::PI;
                pts.push(Pos2::new(cx + a.cos() * rad, cy + a.sin() * rad));
            }
            pts.push(r.left_bottom());
            painter.add(egui::Shape::convex_polygon(pts.clone(), fill, Stroke::NONE));
            let mut closed = pts;
            closed.push(closed[0]);
            painter.add(egui::Shape::line(closed, stroke));
        }
        ShapeKind::OffPage => {
            let tip = r.height() * 0.28;
            let pts = vec![
                r.left_top(),
                r.right_top(),
                Pos2::new(r.max.x, r.max.y - tip),
                Pos2::new(r.center().x, r.max.y),
                Pos2::new(r.min.x, r.max.y - tip),
            ];
            painter.add(egui::Shape::convex_polygon(pts, fill, stroke));
        }
        ShapeKind::Triangle => {
            let pts = vec![
                Pos2::new(r.center().x, r.min.y),
                r.right_bottom(),
                r.left_bottom(),
            ];
            painter.add(egui::Shape::convex_polygon(pts, fill, stroke));
        }
        ShapeKind::IsoCube
        | ShapeKind::IsoServer
        | ShapeKind::IsoDatabase
        | ShapeKind::IsoPlatform
        | ShapeKind::IsoRouter
        | ShapeKind::IsoFirewall
        | ShapeKind::IsoLoadBalancer
        | ShapeKind::IsoDisk
        | ShapeKind::IsoLaptop
        | ShapeKind::IsoCloud => {
            let (top_c, left_c, right_c, rim_c) = match shape {
                ShapeKind::IsoServer => (
                    Color32::from_rgb(148, 163, 184),
                    Color32::from_rgb(71, 85, 105),
                    Color32::from_rgb(30, 41, 59),
                    Color32::from_rgb(15, 23, 42),
                ),
                ShapeKind::IsoDatabase => (
                    Color32::from_rgb(147, 197, 253),
                    Color32::from_rgb(59, 130, 246),
                    Color32::from_rgb(29, 78, 216),
                    Color32::from_rgb(30, 58, 138),
                ),
                ShapeKind::IsoPlatform => (
                    Color32::from_rgb(224, 231, 255),
                    Color32::from_rgb(165, 180, 252),
                    Color32::from_rgb(129, 140, 248),
                    Color32::from_rgb(79, 70, 229),
                ),
                ShapeKind::IsoRouter => (
                    Color32::from_rgb(125, 211, 252),
                    Color32::from_rgb(14, 165, 233),
                    Color32::from_rgb(3, 105, 161),
                    Color32::from_rgb(12, 74, 110),
                ),
                ShapeKind::IsoLoadBalancer => (
                    Color32::from_rgb(167, 243, 208),
                    Color32::from_rgb(16, 185, 129),
                    Color32::from_rgb(4, 120, 87),
                    Color32::from_rgb(6, 78, 59),
                ),
                ShapeKind::IsoFirewall => (
                    Color32::from_rgb(252, 165, 165),
                    Color32::from_rgb(239, 68, 68),
                    Color32::from_rgb(185, 28, 28),
                    Color32::from_rgb(127, 29, 29),
                ),
                ShapeKind::IsoDisk => (
                    Color32::from_rgb(203, 213, 225),
                    Color32::from_rgb(100, 116, 139),
                    Color32::from_rgb(51, 65, 85),
                    Color32::from_rgb(30, 41, 59),
                ),
                ShapeKind::IsoLaptop => (
                    Color32::from_rgb(191, 219, 254),
                    Color32::from_rgb(96, 165, 250),
                    Color32::from_rgb(37, 99, 235),
                    Color32::from_rgb(30, 58, 138),
                ),
                ShapeKind::IsoCloud => (
                    Color32::from_rgb(240, 249, 255),
                    Color32::from_rgb(186, 230, 253),
                    Color32::from_rgb(125, 211, 252),
                    Color32::from_rgb(2, 132, 199),
                ),
                _ => (
                    Color32::from_rgb(199, 210, 254),
                    Color32::from_rgb(129, 140, 248),
                    Color32::from_rgb(79, 70, 229),
                    Color32::from_rgb(49, 46, 129),
                ),
            };
            let cx = r.center().x;
            let cy = r.center().y;
            let s = Stroke::new(0.85_f32, rim_c);

            // Helper to build a horizontal ellipse polygon
            let ellipse_pts = |ecx: f32, ecy: f32, rx: f32, ry: f32, segs: usize| -> Vec<Pos2> {
                (0..segs)
                    .map(|i| {
                        let a = (i as f32) * std::f32::consts::TAU / (segs as f32);
                        Pos2::new(ecx + rx * a.cos(), ecy + ry * a.sin())
                    })
                    .collect()
            };

            match shape {
                ShapeKind::IsoDatabase | ShapeKind::IsoDisk | ShapeKind::IsoRouter => {
                    let rx = r.width() * 0.42;
                    let ry = r.height() * 0.19;
                    let body_h = match shape {
                        ShapeKind::IsoDatabase => r.height() * 0.46,
                        _ => r.height() * 0.24,
                    };
                    let top_cy = cy - body_h * 0.45 + if matches!(shape, ShapeKind::IsoRouter) { 2.0 } else { 0.0 };
                    let bot_cy = top_cy + body_h;
                    // Bottom cap + cylindrical side body
                    let bot_ell = ellipse_pts(cx, bot_cy, rx, ry, 16);
                    painter.add(egui::Shape::convex_polygon(bot_ell, right_c, s));
                    let side_rect = Rect::from_min_max(
                        Pos2::new(cx - rx, top_cy),
                        Pos2::new(cx + rx, bot_cy),
                    );
                    painter.rect_filled(side_rect, 0.0, left_c);
                    // Right-half darker shading for 3D cylindrical volume
                    painter.rect_filled(
                        Rect::from_min_max(Pos2::new(cx, top_cy), Pos2::new(cx + rx, bot_cy)),
                        0.0,
                        right_c,
                    );
                    painter.line_segment([Pos2::new(cx - rx, top_cy), Pos2::new(cx - rx, bot_cy)], s);
                    painter.line_segment([Pos2::new(cx + rx, top_cy), Pos2::new(cx + rx, bot_cy)], s);
                    if matches!(shape, ShapeKind::IsoDatabase) {
                        for frac in [0.35_f32, 0.68] {
                            let y = top_cy + body_h * frac;
                            painter.line_segment(
                                [Pos2::new(cx - rx + 1.0, y), Pos2::new(cx + rx - 1.0, y)],
                                Stroke::new(0.8_f32, Color32::from_rgba_unmultiplied(255, 255, 255, 165)),
                            );
                        }
                    }
                    // Top cap ellipse
                    let top_ell = ellipse_pts(cx, top_cy, rx, ry, 16);
                    painter.add(egui::Shape::convex_polygon(top_ell, top_c, s));
                    if matches!(shape, ShapeKind::IsoDisk) {
                        painter.circle_stroke(Pos2::new(cx, top_cy), (rx * 0.34).max(2.0), Stroke::new(1.0_f32, Color32::WHITE));
                        painter.circle_filled(Pos2::new(cx, top_cy), 1.3, Color32::WHITE);
                    } else if matches!(shape, ShapeKind::IsoRouter) {
                        let ar = rx * 0.48;
                        let ast = Stroke::new(1.1_f32, Color32::WHITE);
                        painter.line_segment([Pos2::new(cx - ar, top_cy), Pos2::new(cx + ar, top_cy)], ast);
                        painter.line_segment([Pos2::new(cx, top_cy - ry * 0.55), Pos2::new(cx, top_cy + ry * 0.55)], ast);
                        // Twin standing antennas
                        for ox in [-rx * 0.55, rx * 0.55] {
                            let a0 = Pos2::new(cx + ox, top_cy - ry * 0.35);
                            let a1 = Pos2::new(cx + ox, top_cy - ry * 0.35 - r.height() * 0.28);
                            painter.line_segment([a0, a1], Stroke::new(1.2_f32, rim_c));
                            painter.circle_filled(a1, 1.4, Color32::from_rgb(56, 189, 248));
                        }
                    }
                }
                ShapeKind::IsoCloud => {
                    // 3D shaded puffy cloud
                    let base_y = cy + r.height() * 0.16;
                    let base_rx = r.width() * 0.44;
                    let base_ry = r.height() * 0.18;
                    painter.add(egui::Shape::convex_polygon(
                        ellipse_pts(cx, base_y + 2.5, base_rx, base_ry, 14),
                        right_c,
                        Stroke::NONE,
                    ));
                    painter.add(egui::Shape::convex_polygon(
                        ellipse_pts(cx, base_y, base_rx, base_ry, 14),
                        left_c,
                        s,
                    ));
                    for (ox, oy, rad) in [
                        (-r.width() * 0.20, -r.height() * 0.02, r.width() * 0.21),
                        (r.width() * 0.20, 0.0, r.width() * 0.19),
                        (0.0, -r.height() * 0.12, r.width() * 0.25),
                    ] {
                        let p = Pos2::new(cx + ox, cy + oy);
                        painter.circle_filled(p, rad, top_c);
                        painter.circle_stroke(p, rad, Stroke::new(0.8_f32, rim_c));
                    }
                }
                ShapeKind::IsoLaptop => {
                    // Keyboard base slab + standing glowing display screen
                    let ky = cy + r.height() * 0.18;
                    let kw = r.width() * 0.44;
                    let kh = r.height() * 0.18;
                    let base_pts = vec![
                        Pos2::new(cx - kw * 0.72, ky - kh),
                        Pos2::new(cx + kw * 0.72, ky - kh),
                        Pos2::new(cx + kw, ky + kh),
                        Pos2::new(cx - kw, ky + kh),
                    ];
                    painter.add(egui::Shape::convex_polygon(base_pts, left_c, s));
                    // Standing angled screen
                    let scr = vec![
                        Pos2::new(cx - kw * 0.72, ky - kh),
                        Pos2::new(cx + kw * 0.72, ky - kh),
                        Pos2::new(cx + kw * 0.72, ky - kh - r.height() * 0.46),
                        Pos2::new(cx - kw * 0.72, ky - kh - r.height() * 0.46),
                    ];
                    painter.add(egui::Shape::convex_polygon(scr, Color32::from_rgb(30, 41, 59), s));
                    let inner_scr = Rect::from_min_max(
                        Pos2::new(cx - kw * 0.58, ky - kh - r.height() * 0.40),
                        Pos2::new(cx + kw * 0.58, ky - kh - 2.0),
                    );
                    painter.rect_filled(inner_scr, 1.0, Color32::from_rgb(56, 189, 248));
                }
                ShapeKind::IsoLoadBalancer => {
                    // 3D emerald hexagonal hub + white traffic lines
                    let rx = r.width() * 0.44;
                    let ry = r.height() * 0.25;
                    let ex = r.height() * 0.24;
                    let top_cy = cy - ex * 0.45;
                    let hex = |hy: f32| -> Vec<Pos2> {
                        (0..6)
                            .map(|i| {
                                let a = (i as f32) * std::f32::consts::TAU / 6.0;
                                Pos2::new(cx + rx * a.cos(), hy + ry * a.sin())
                            })
                            .collect()
                    };
                    let top_h = hex(top_cy);
                    let bot_h = hex(top_cy + ex);
                    for i in 0..3 {
                        let j = i + 1;
                        let col = if i < 2 { left_c } else { right_c };
                        painter.add(egui::Shape::convex_polygon(
                            vec![top_h[i], top_h[j], bot_h[j], bot_h[i]],
                            col,
                            s,
                        ));
                    }
                    painter.add(egui::Shape::convex_polygon(top_h, top_c, s));
                    let ast = Stroke::new(1.1_f32, Color32::WHITE);
                    painter.line_segment([Pos2::new(cx - rx * 0.45, top_cy), Pos2::new(cx + rx * 0.45, top_cy)], ast);
                    painter.line_segment([Pos2::new(cx, top_cy - ry * 0.48), Pos2::new(cx, top_cy + ry * 0.48)], ast);
                }
                _ => {
                    // IsoCube, IsoServer, IsoPlatform, IsoFirewall
                    let w2 = match shape {
                        ShapeKind::IsoServer => r.width() * 0.36,
                        ShapeKind::IsoFirewall => r.width() * 0.44,
                        ShapeKind::IsoPlatform => r.width() * 0.48,
                        _ => r.width() * 0.42,
                    };
                    let h_top = match shape {
                        ShapeKind::IsoPlatform => r.height() * 0.32,
                        ShapeKind::IsoServer => r.height() * 0.18,
                        ShapeKind::IsoFirewall => r.height() * 0.16,
                        _ => r.height() * 0.25,
                    };
                    let extrude = match shape {
                        ShapeKind::IsoPlatform => r.height() * 0.15,
                        ShapeKind::IsoServer => r.height() * 0.56,
                        ShapeKind::IsoFirewall => r.height() * 0.46,
                        _ => r.height() * 0.40,
                    };
                    let top_y = cy - (h_top + extrude * 0.5) * 0.72;
                    let p_top = Pos2::new(cx, top_y);
                    let p_right = Pos2::new(cx + w2, top_y + h_top);
                    let p_mid = Pos2::new(cx, top_y + h_top * 2.0);
                    let p_left = Pos2::new(cx - w2, top_y + h_top);
                    let b_right = Pos2::new(p_right.x, p_right.y + extrude);
                    let b_mid = Pos2::new(p_mid.x, p_mid.y + extrude);
                    let b_left = Pos2::new(p_left.x, p_left.y + extrude);
                    painter.add(egui::Shape::convex_polygon(vec![p_left, p_mid, b_mid, b_left], left_c, s));
                    painter.add(egui::Shape::convex_polygon(vec![p_mid, p_right, b_right, b_mid], right_c, s));
                    painter.add(egui::Shape::convex_polygon(vec![p_top, p_right, p_mid, p_left], top_c, s));

                    if matches!(shape, ShapeKind::IsoServer) {
                        for k in 1..=3 {
                            let f = k as f32 / 4.0;
                            let y0 = p_left.y + extrude * f;
                            let y1 = p_mid.y + extrude * f;
                            painter.line_segment(
                                [Pos2::new(p_left.x + 2.0, y0 + 0.5), Pos2::new(p_mid.x - 2.0, y1 - 0.5)],
                                Stroke::new(0.9_f32, Color32::from_rgba_unmultiplied(255, 255, 255, 160)),
                            );
                            let led_col = if k == 1 { Color32::from_rgb(34, 197, 94) } else { Color32::from_rgb(56, 189, 248) };
                            painter.circle_filled(Pos2::new(p_mid.x - 2.5, y1 - 1.2), 1.3, led_col);
                        }
                    } else if matches!(shape, ShapeKind::IsoFirewall) {
                        let mortar = Stroke::new(0.85_f32, Color32::from_rgba_unmultiplied(255, 255, 255, 185));
                        for k in 1..=3 {
                            let f = k as f32 / 4.0;
                            painter.line_segment(
                                [Pos2::new(p_left.x, p_left.y + extrude * f), Pos2::new(p_mid.x, p_mid.y + extrude * f)],
                                mortar,
                            );
                            painter.line_segment(
                                [Pos2::new(p_mid.x, p_mid.y + extrude * f), Pos2::new(p_right.x, p_right.y + extrude * f)],
                                mortar,
                            );
                        }
                    }
                }
            }
        }
        ShapeKind::ImageNode => {
            painter.rect_filled(r, 2.0, fill);
            painter.rect_stroke(r, 2.0, stroke, egui::StrokeKind::Inside);
            let inner = r.shrink(2.5);
            painter.rect_filled(inner, 1.0, Color32::from_rgb(230, 236, 245));
            painter.circle_filled(Pos2::new(inner.max.x - 4.0, inner.min.y + 4.0), 1.8, Color32::from_rgb(245, 158, 11));
            let mtn = vec![
                Pos2::new(inner.min.x + 1.5, inner.max.y - 1.0),
                Pos2::new(inner.min.x + inner.width() * 0.42, inner.min.y + 4.5),
                Pos2::new(inner.max.x - 1.5, inner.max.y - 1.0),
            ];
            painter.add(egui::Shape::convex_polygon(mtn, Color32::from_rgb(100, 128, 178), Stroke::NONE));
        }
        ShapeKind::SketchPad => {
            painter.rect_filled(r, 3.0, Color32::WHITE);
            painter.rect_stroke(r, 3.0, stroke, egui::StrokeKind::Inside);
            let hdr_y = r.min.y + r.height() * 0.28;
            painter.line_segment(
                [Pos2::new(r.min.x + 1.0, hdr_y), Pos2::new(r.max.x - 1.0, hdr_y)],
                Stroke::new(0.9_f32, Color32::from_rgb(203, 213, 225)),
            );
            // Mini freehand squiggle inside the pad
            let body_h = r.max.y - hdr_y;
            let pts = vec![
                Pos2::new(r.min.x + r.width() * 0.16, hdr_y + body_h * 0.68),
                Pos2::new(r.min.x + r.width() * 0.36, hdr_y + body_h * 0.28),
                Pos2::new(r.min.x + r.width() * 0.56, hdr_y + body_h * 0.72),
                Pos2::new(r.min.x + r.width() * 0.80, hdr_y + body_h * 0.34),
            ];
            painter.add(egui::Shape::line(pts, Stroke::new(1.5_f32, Color32::from_rgb(37, 99, 235))));
        }
        ShapeKind::Timeline => {
            painter.rect_filled(r, 3.0, Color32::WHITE);
            painter.rect_stroke(r, 3.0, stroke, egui::StrokeKind::Inside);
            let ty = r.center().y;
            let x0 = r.min.x + 4.0;
            let x1 = r.max.x - 4.0;
            painter.line_segment([Pos2::new(x0, ty), Pos2::new(x1, ty)], Stroke::new(1.4_f32, Color32::from_rgb(148, 163, 184)));
            painter.line_segment([Pos2::new(x0, ty), Pos2::new(x0 + (x1 - x0) * 0.62, ty)], Stroke::new(1.8_f32, Color32::from_rgb(16, 185, 129)));
            for (frac, col) in [(0.05_f32, Color32::from_rgb(16, 185, 129)), (0.38, Color32::from_rgb(16, 185, 129)), (0.68, Color32::from_rgb(59, 130, 246)), (0.95, Color32::from_rgb(148, 163, 184))] {
                let px = x0 + (x1 - x0) * frac;
                painter.circle_filled(Pos2::new(px, ty), 2.5, col);
            }
        }
        ShapeKind::GanttChart => {
            painter.rect_filled(r, 3.0, Color32::WHITE);
            painter.rect_stroke(r, 3.0, stroke, egui::StrokeKind::Inside);
            let iw = r.width() - 6.0;
            for (row, (sx, sw, col)) in [
                (0.24_f32, (0.04_f32, 0.42_f32, Color32::from_rgb(16, 185, 129))),
                (0.50, (0.24, 0.48, Color32::from_rgb(59, 130, 246))),
                (0.76, (0.50, 0.44, Color32::from_rgb(139, 92, 246))),
            ].into_iter() {
                let by = r.min.y + r.height() * row;
                let bar = Rect::from_min_size(
                    Pos2::new(r.min.x + 3.0 + iw * sx, by - 2.2),
                    Vec2::new((iw * sw).max(4.0), 4.4),
                );
                painter.rect_filled(bar, 2.0, col);
            }
        }
        ShapeKind::ChartGraph => {
            painter.rect_filled(r, 3.0, Color32::WHITE);
            painter.rect_stroke(r, 3.0, stroke, egui::StrokeKind::Inside);
            let base_y = r.max.y - 3.5;
            let iw = r.width() - 8.0;
            let ih = r.height() - 8.0;
            for (i, (hf, col)) in [
                (0.45_f32, Color32::from_rgb(59, 130, 246)),
                (0.85, Color32::from_rgb(16, 185, 129)),
                (0.62, Color32::from_rgb(139, 92, 246)),
                (0.95, Color32::from_rgb(245, 158, 11)),
            ].into_iter().enumerate() {
                let bw = (iw / 4.0) * 0.68;
                let bx = r.min.x + 4.0 + (i as f32 + 0.16) * (iw / 4.0);
                let bh = (ih * hf).max(3.0);
                painter.rect_filled(
                    Rect::from_min_max(Pos2::new(bx, base_y - bh), Pos2::new(bx + bw, base_y)),
                    1.2,
                    col,
                );
            }
        }
        _ => {
            let cr = if matches!(shape, ShapeKind::RoundedRect | ShapeKind::ReactFlowCard) { 4.0 } else { 1.0 };
            painter.rect_filled(r, cr, fill);
            painter.rect_stroke(r, cr, stroke, egui::StrokeKind::Inside);
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ToolIcon {
    NewFile,
    OpenFile,
    Undo,
    Redo,
    Copy,
    Paste,
    Duplicate,
    Delete,
    ZoomOut,
    ZoomIn,
    FitView,
    Image,
    Symbol,
    Png,
    Gif,
    Layout,
    Share,
    Help,
    Search,
    AlignLeft,
    AlignCenterH,
    AlignRight,
    AlignTop,
    AlignCenterV,
    AlignBottom,
    DistH,
    DistV,
    BringFront,
    BringForward,
    SendBackward,
    SendBack,
}

pub fn draw_tool_icon(painter: &Painter, rect: Rect, icon: ToolIcon, col: Color32) {
    let s = Stroke::new(1.4_f32, col);
    let r = rect.shrink(2.0);
    let c = r.center();
    match icon {
        ToolIcon::NewFile => {
            let fold = 4.0;
            let pts = [
                r.left_top(),
                Pos2::new(r.max.x - fold, r.min.y),
                Pos2::new(r.max.x, r.min.y + fold),
                r.right_bottom(),
                r.left_bottom(),
                r.left_top(),
            ];
            for w in pts.windows(2) {
                painter.line_segment([w[0], w[1]], s);
            }
        }
        ToolIcon::OpenFile => {
            let body = Rect::from_min_max(Pos2::new(r.min.x, r.min.y + 3.0), r.max);
            painter.rect_stroke(body, 1.0, s, egui::StrokeKind::Inside);
            painter.line_segment([Pos2::new(r.min.x, r.min.y + 3.0), Pos2::new(r.min.x + 2.0, r.min.y + 1.0)], s);
            painter.line_segment([Pos2::new(r.min.x + 2.0, r.min.y + 1.0), Pos2::new(r.min.x + 6.0, r.min.y + 1.0)], s);
        }
        ToolIcon::Undo => {
            painter.line_segment([Pos2::new(r.min.x + 1.0, c.y - 1.0), Pos2::new(r.max.x - 2.0, c.y - 1.0)], s);
            painter.line_segment([Pos2::new(r.max.x - 2.0, c.y - 1.0), Pos2::new(r.max.x - 2.0, r.max.y - 1.0)], s);
            painter.line_segment([Pos2::new(r.min.x + 1.0, c.y - 1.0), Pos2::new(r.min.x + 4.5, c.y - 4.5)], s);
            painter.line_segment([Pos2::new(r.min.x + 1.0, c.y - 1.0), Pos2::new(r.min.x + 4.5, c.y + 2.5)], s);
        }
        ToolIcon::Redo => {
            painter.line_segment([Pos2::new(r.max.x - 1.0, c.y - 1.0), Pos2::new(r.min.x + 2.0, c.y - 1.0)], s);
            painter.line_segment([Pos2::new(r.min.x + 2.0, c.y - 1.0), Pos2::new(r.min.x + 2.0, r.max.y - 1.0)], s);
            painter.line_segment([Pos2::new(r.max.x - 1.0, c.y - 1.0), Pos2::new(r.max.x - 4.5, c.y - 4.5)], s);
            painter.line_segment([Pos2::new(r.max.x - 1.0, c.y - 1.0), Pos2::new(r.max.x - 4.5, c.y + 2.5)], s);
        }
        ToolIcon::Copy => {
            let b1 = Rect::from_min_size(r.min, Vec2::new(r.width() * 0.68, r.height() * 0.72));
            let b2 = Rect::from_min_size(r.min + Vec2::new(3.5, 3.0), Vec2::new(r.width() * 0.68, r.height() * 0.72));
            painter.rect_stroke(b1, 1.0, s, egui::StrokeKind::Inside);
            painter.rect_filled(b2, 1.0, Color32::from_rgb(232, 232, 236));
            painter.rect_stroke(b2, 1.0, s, egui::StrokeKind::Inside);
        }
        ToolIcon::Paste => {
            let body = Rect::from_min_max(Pos2::new(r.min.x + 1.0, r.min.y + 2.5), Pos2::new(r.max.x - 1.0, r.max.y));
            let clip = Rect::from_center_size(Pos2::new(c.x, r.min.y + 2.5), Vec2::new(5.5, 3.0));
            painter.rect_stroke(body, 1.0, s, egui::StrokeKind::Inside);
            painter.rect_filled(clip, 0.5, col);
        }
        ToolIcon::Duplicate => {
            let b1 = Rect::from_min_size(r.min, Vec2::new(7.5, 7.5));
            let b2 = Rect::from_min_size(r.min + Vec2::new(3.5, 3.5), Vec2::new(7.5, 7.5));
            painter.rect_stroke(b1, 1.0, s, egui::StrokeKind::Inside);
            painter.rect_stroke(b2, 1.0, s, egui::StrokeKind::Inside);
        }
        ToolIcon::Delete => {
            let ds = Stroke::new(1.4_f32, Color32::from_rgb(185, 28, 28));
            painter.line_segment([Pos2::new(r.min.x + 1.0, r.min.y + 2.5), Pos2::new(r.max.x - 1.0, r.min.y + 2.5)], ds);
            let bin = Rect::from_min_max(Pos2::new(r.min.x + 2.5, r.min.y + 2.5), Pos2::new(r.max.x - 2.5, r.max.y));
            painter.rect_stroke(bin, 1.0, ds, egui::StrokeKind::Inside);
            painter.line_segment([Pos2::new(c.x, r.min.y + 5.0), Pos2::new(c.x, r.max.y - 2.0)], ds);
        }
        ToolIcon::ZoomOut => {
            painter.line_segment([Pos2::new(r.min.x + 2.0, c.y), Pos2::new(r.max.x - 2.0, c.y)], s);
        }
        ToolIcon::ZoomIn => {
            painter.line_segment([Pos2::new(r.min.x + 2.0, c.y), Pos2::new(r.max.x - 2.0, c.y)], s);
            painter.line_segment([Pos2::new(c.x, r.min.y + 2.0), Pos2::new(c.x, r.max.y - 2.0)], s);
        }
        ToolIcon::FitView => {
            let d = 3.5;
            painter.line_segment([r.left_top(), r.left_top() + Vec2::new(d, 0.0)], s);
            painter.line_segment([r.left_top(), r.left_top() + Vec2::new(0.0, d)], s);
            painter.line_segment([r.right_top(), r.right_top() + Vec2::new(-d, 0.0)], s);
            painter.line_segment([r.right_top(), r.right_top() + Vec2::new(0.0, d)], s);
            painter.line_segment([r.left_bottom(), r.left_bottom() + Vec2::new(d, 0.0)], s);
            painter.line_segment([r.left_bottom(), r.left_bottom() + Vec2::new(0.0, -d)], s);
            painter.line_segment([r.right_bottom(), r.right_bottom() + Vec2::new(-d, 0.0)], s);
            painter.line_segment([r.right_bottom(), r.right_bottom() + Vec2::new(0.0, -d)], s);
        }
        ToolIcon::Image | ToolIcon::Png => {
            painter.rect_stroke(r, 1.0, s, egui::StrokeKind::Inside);
            painter.line_segment([Pos2::new(r.min.x + 1.5, r.max.y - 1.5), Pos2::new(c.x - 1.0, c.y)], s);
            painter.line_segment([Pos2::new(c.x - 1.0, c.y), Pos2::new(r.max.x - 1.5, r.max.y - 1.5)], s);
            painter.circle_filled(Pos2::new(r.max.x - 3.5, r.min.y + 3.5), 1.4, col);
        }
        ToolIcon::Symbol => {
            let pts = vec![
                Pos2::new(c.x, r.min.y),
                Pos2::new(r.max.x, c.y),
                Pos2::new(c.x, r.max.y),
                Pos2::new(r.min.x, c.y),
            ];
            painter.add(egui::Shape::convex_polygon(pts, Color32::TRANSPARENT, s));
        }
        ToolIcon::Gif => {
            painter.rect_stroke(r, 1.0, s, egui::StrokeKind::Inside);
            let tri = vec![
                Pos2::new(c.x - 2.0, c.y - 3.5),
                Pos2::new(c.x + 3.5, c.y),
                Pos2::new(c.x - 2.0, c.y + 3.5),
            ];
            painter.add(egui::Shape::convex_polygon(tri, col, Stroke::NONE));
        }
        ToolIcon::Layout => {
            let top = Rect::from_center_size(Pos2::new(c.x, r.min.y + 2.5), Vec2::new(5.0, 3.5));
            let bl = Rect::from_center_size(Pos2::new(r.min.x + 3.0, r.max.y - 2.5), Vec2::new(4.5, 3.5));
            let br = Rect::from_center_size(Pos2::new(r.max.x - 3.0, r.max.y - 2.5), Vec2::new(4.5, 3.5));
            painter.rect_filled(top, 0.5, col);
            painter.rect_filled(bl, 0.5, col);
            painter.rect_filled(br, 0.5, col);
            painter.line_segment([Pos2::new(c.x, r.min.y + 4.0), Pos2::new(c.x, c.y + 1.0)], s);
            painter.line_segment([Pos2::new(r.min.x + 3.0, c.y + 1.0), Pos2::new(r.max.x - 3.0, c.y + 1.0)], s);
        }
        ToolIcon::Share => {
            let p1 = Pos2::new(r.min.x + 2.5, c.y);
            let p2 = Pos2::new(r.max.x - 2.5, r.min.y + 2.5);
            let p3 = Pos2::new(r.max.x - 2.5, r.max.y - 2.5);
            painter.line_segment([p1, p2], s);
            painter.line_segment([p1, p3], s);
            painter.circle_filled(p1, 2.0, col);
            painter.circle_filled(p2, 2.0, col);
            painter.circle_filled(p3, 2.0, col);
        }
        ToolIcon::Help => {
            painter.circle_stroke(c, r.width() * 0.45, s);
            painter.text(c, Align2::CENTER_CENTER, "?", FontId::proportional(10.0), col);
        }
        ToolIcon::Search => {
            let lens = Pos2::new(c.x - 1.5, c.y - 1.5);
            painter.circle_stroke(lens, 3.8, s);
            painter.line_segment([lens + Vec2::splat(2.8), r.right_bottom()], s);
        }
        ToolIcon::AlignLeft => {
            painter.line_segment([r.left_top(), r.left_bottom()], s);
            painter.rect_filled(Rect::from_min_size(Pos2::new(r.min.x + 2.5, r.min.y + 2.0), Vec2::new(8.0, 3.0)), 0.5, col);
            painter.rect_filled(Rect::from_min_size(Pos2::new(r.min.x + 2.5, r.max.y - 5.0), Vec2::new(5.0, 3.0)), 0.5, col);
        }
        ToolIcon::AlignCenterH => {
            painter.line_segment([Pos2::new(c.x, r.min.y), Pos2::new(c.x, r.max.y)], s);
            painter.rect_filled(Rect::from_center_size(Pos2::new(c.x, r.min.y + 3.5), Vec2::new(9.0, 3.0)), 0.5, col);
            painter.rect_filled(Rect::from_center_size(Pos2::new(c.x, r.max.y - 3.5), Vec2::new(5.5, 3.0)), 0.5, col);
        }
        ToolIcon::AlignRight => {
            painter.line_segment([r.right_top(), r.right_bottom()], s);
            painter.rect_filled(Rect::from_min_size(Pos2::new(r.max.x - 10.5, r.min.y + 2.0), Vec2::new(8.0, 3.0)), 0.5, col);
            painter.rect_filled(Rect::from_min_size(Pos2::new(r.max.x - 7.5, r.max.y - 5.0), Vec2::new(5.0, 3.0)), 0.5, col);
        }
        ToolIcon::AlignTop => {
            painter.line_segment([r.left_top(), r.right_top()], s);
            painter.rect_filled(Rect::from_min_size(Pos2::new(r.min.x + 2.0, r.min.y + 2.5), Vec2::new(3.0, 8.0)), 0.5, col);
            painter.rect_filled(Rect::from_min_size(Pos2::new(r.max.x - 5.0, r.min.y + 2.5), Vec2::new(3.0, 5.0)), 0.5, col);
        }
        ToolIcon::AlignCenterV => {
            painter.line_segment([Pos2::new(r.min.x, c.y), Pos2::new(r.max.x, c.y)], s);
            painter.rect_filled(Rect::from_center_size(Pos2::new(r.min.x + 3.5, c.y), Vec2::new(3.0, 9.0)), 0.5, col);
            painter.rect_filled(Rect::from_center_size(Pos2::new(r.max.x - 3.5, c.y), Vec2::new(3.0, 5.5)), 0.5, col);
        }
        ToolIcon::AlignBottom => {
            painter.line_segment([r.left_bottom(), r.right_bottom()], s);
            painter.rect_filled(Rect::from_min_size(Pos2::new(r.min.x + 2.0, r.max.y - 10.5), Vec2::new(3.0, 8.0)), 0.5, col);
            painter.rect_filled(Rect::from_min_size(Pos2::new(r.max.x - 5.0, r.max.y - 7.5), Vec2::new(3.0, 5.0)), 0.5, col);
        }
        ToolIcon::DistH => {
            painter.line_segment([r.left_top(), r.left_bottom()], s);
            painter.line_segment([r.right_top(), r.right_bottom()], s);
            painter.rect_filled(Rect::from_center_size(c, Vec2::new(3.5, 7.5)), 0.5, col);
        }
        ToolIcon::DistV => {
            painter.line_segment([r.left_top(), r.right_top()], s);
            painter.line_segment([r.left_bottom(), r.right_bottom()], s);
            painter.rect_filled(Rect::from_center_size(c, Vec2::new(7.5, 3.5)), 0.5, col);
        }
        ToolIcon::BringFront => {
            let b1 = Rect::from_min_size(r.min, Vec2::splat(7.0));
            let b2 = Rect::from_min_size(r.min + Vec2::splat(4.0), Vec2::splat(7.0));
            painter.rect_stroke(b1, 0.5, s, egui::StrokeKind::Inside);
            painter.rect_filled(b2, 0.5, col);
        }
        ToolIcon::BringForward => {
            painter.line_segment([Pos2::new(c.x, r.max.y), Pos2::new(c.x, r.min.y + 1.0)], s);
            painter.line_segment([Pos2::new(c.x, r.min.y + 1.0), Pos2::new(c.x - 3.5, r.min.y + 4.5)], s);
            painter.line_segment([Pos2::new(c.x, r.min.y + 1.0), Pos2::new(c.x + 3.5, r.min.y + 4.5)], s);
        }
        ToolIcon::SendBackward => {
            painter.line_segment([Pos2::new(c.x, r.min.y), Pos2::new(c.x, r.max.y - 1.0)], s);
            painter.line_segment([Pos2::new(c.x, r.max.y - 1.0), Pos2::new(c.x - 3.5, r.max.y - 4.5)], s);
            painter.line_segment([Pos2::new(c.x, r.max.y - 1.0), Pos2::new(c.x + 3.5, r.max.y - 4.5)], s);
        }
        ToolIcon::SendBack => {
            let b1 = Rect::from_min_size(r.min, Vec2::splat(7.0));
            let b2 = Rect::from_min_size(r.min + Vec2::splat(4.0), Vec2::splat(7.0));
            painter.rect_filled(b1, 0.5, col);
            painter.rect_filled(b2, 0.5, Color32::WHITE);
            painter.rect_stroke(b2, 0.5, s, egui::StrokeKind::Inside);
        }
    }
}

/// Compact visual icon button for adding a new Diagram page (connected nodes +) or Doc page (document sheet +).
pub fn page_add_icon_button(ui: &mut egui::Ui, is_doc: bool, tooltip: &str) -> bool {
    let size = Vec2::new(26.0, 22.0);
    let (rect, resp) = ui.allocate_exact_size(size, egui::Sense::click());
    let accent = if is_doc {
        Color32::from_rgb(37, 99, 235)
    } else {
        Color32::from_rgb(15, 118, 110)
    };
    let bg = if resp.is_pointer_button_down_on() {
        accent.gamma_multiply(0.85)
    } else if resp.hovered() {
        accent
    } else {
        Color32::from_rgba_unmultiplied(accent.r(), accent.g(), accent.b(), 24)
    };
    let fg = if resp.hovered() || resp.is_pointer_button_down_on() {
        Color32::WHITE
    } else {
        accent
    };
    let p = ui.painter();
    p.rect_filled(rect, 5.0, bg);
    p.rect_stroke(
        rect,
        5.0,
        Stroke::new(1.0_f32, Color32::from_rgba_unmultiplied(accent.r(), accent.g(), accent.b(), 110)),
        egui::StrokeKind::Inside,
    );
    let c = rect.center() + Vec2::new(-1.5, 0.5);
    let st = Stroke::new(1.3_f32, fg);
    if is_doc {
        // Mini document sheet with 2 text lines
        let sheet = Rect::from_center_size(c, Vec2::new(9.5, 11.5));
        p.rect_stroke(sheet, 1.5, st, egui::StrokeKind::Inside);
        p.line_segment([Pos2::new(sheet.min.x + 2.2, sheet.min.y + 4.2), Pos2::new(sheet.max.x - 2.2, sheet.min.y + 4.2)], Stroke::new(1.1_f32, fg));
        p.line_segment([Pos2::new(sheet.min.x + 2.2, sheet.min.y + 7.2), Pos2::new(sheet.max.x - 3.2, sheet.min.y + 7.2)], Stroke::new(1.1_f32, fg));
    } else {
        // Mini connected-nodes diagram icon
        let n1 = Rect::from_center_size(c + Vec2::new(-3.2, -2.5), Vec2::new(4.8, 4.0));
        let n2 = Rect::from_center_size(c + Vec2::new(3.0, 2.8), Vec2::new(4.8, 4.0));
        p.rect_stroke(n1, 1.0, st, egui::StrokeKind::Inside);
        p.rect_stroke(n2, 1.0, st, egui::StrokeKind::Inside);
        p.line_segment([Pos2::new(n1.max.x, n1.center().y), Pos2::new(n2.center().x, n1.center().y)], Stroke::new(1.1_f32, fg));
        p.line_segment([Pos2::new(n2.center().x, n1.center().y), Pos2::new(n2.center().x, n2.min.y)], Stroke::new(1.1_f32, fg));
    }
    // Crisp mini "+" badge at top-right
    let pc = Pos2::new(rect.max.x - 5.2, rect.min.y + 5.2);
    let pst = Stroke::new(1.4_f32, fg);
    p.line_segment([Pos2::new(pc.x - 2.3, pc.y), Pos2::new(pc.x + 2.3, pc.y)], pst);
    p.line_segment([Pos2::new(pc.x, pc.y - 2.3), Pos2::new(pc.x, pc.y + 2.3)], pst);

    resp.on_hover_text(tooltip).clicked()
}

pub fn icon_button(
    ui: &mut egui::Ui,
    icon: ToolIcon,
    label: Option<&str>,
    tooltip: &str,
    enabled: bool,
    primary: bool,
) -> egui::Response {
    let dark = ui.visuals().dark_mode;
    let text_w = label.map(|l| l.len() as f32 * 6.0 + 5.0).unwrap_or(0.0);
    let size = Vec2::new(24.0 + text_w, 24.0);
    let sense = if enabled { egui::Sense::click() } else { egui::Sense::hover() };
    let (rect, resp) = ui.allocate_exact_size(size, sense);
    let bg = if !enabled {
        if dark {
            Color32::from_rgb(26, 31, 44)
        } else {
            Color32::from_rgb(241, 245, 249)
        }
    } else if primary {
        if resp.hovered() {
            Color32::from_rgb(29, 78, 216)
        } else {
            Color32::from_rgb(37, 99, 235)
        }
    } else if resp.hovered() {
        if dark {
            Color32::from_rgb(44, 54, 78)
        } else {
            Color32::from_rgb(239, 246, 255)
        }
    } else if dark {
        Color32::from_rgb(32, 38, 54)
    } else {
        Color32::WHITE
    };
    let fg = if !enabled {
        if dark {
            Color32::from_rgb(90, 102, 126)
        } else {
            Color32::from_rgb(160, 170, 188)
        }
    } else if primary {
        Color32::WHITE
    } else if resp.hovered() {
        if dark {
            Color32::from_rgb(147, 197, 253)
        } else {
            Color32::from_rgb(29, 78, 216)
        }
    } else if dark {
        Color32::from_rgb(226, 232, 240)
    } else {
        Color32::from_rgb(30, 41, 59)
    };
    let border = if !enabled {
        if dark {
            Color32::from_rgb(38, 45, 62)
        } else {
            Color32::from_rgb(226, 232, 240)
        }
    } else if primary {
        Color32::from_rgb(29, 78, 216)
    } else if resp.hovered() {
        Color32::from_rgb(59, 130, 246)
    } else if dark {
        Color32::from_rgb(56, 68, 92)
    } else {
        Color32::from_rgb(203, 213, 225)
    };
    ui.painter().rect_filled(rect, 6.0, bg);
    ui.painter().rect_stroke(rect, 6.0, Stroke::new(1.0_f32, border), egui::StrokeKind::Inside);
    let icon_rect = Rect::from_min_size(Pos2::new(rect.min.x + 4.0, rect.min.y + 4.0), Vec2::splat(16.0));
    draw_tool_icon(ui.painter(), icon_rect, icon, fg);
    if let Some(lbl) = label {
        ui.painter().text(
            Pos2::new(rect.min.x + 22.0, rect.center().y),
            Align2::LEFT_CENTER,
            lbl,
            FontId::proportional(11.0),
            fg,
        );
    }
    resp.on_hover_text(tooltip)
}

pub fn to_color32(c: ColorRgba) -> Color32 {
    Color32::from_rgba_unmultiplied(
        (c.r.clamp(0.0, 1.0) * 255.0).round() as u8,
        (c.g.clamp(0.0, 1.0) * 255.0).round() as u8,
        (c.b.clamp(0.0, 1.0) * 255.0).round() as u8,
        (c.a.clamp(0.0, 1.0) * 255.0).round() as u8,
    )
}

pub fn from_color32(c: Color32) -> ColorRgba {
    ColorRgba::new(
        c.r() as f32 / 255.0,
        c.g() as f32 / 255.0,
        c.b() as f32 / 255.0,
        c.a() as f32 / 255.0,
    )
}

pub fn symbol_icon_accent(icon: SymbolIcon) -> Color32 {
    match icon {
        SymbolIcon::AwsEc2
        | SymbolIcon::AwsLambda
        | SymbolIcon::AwsEcs
        | SymbolIcon::AwsEks
        | SymbolIcon::AwsEcr
        | SymbolIcon::AwsFargate
        | SymbolIcon::AwsAppRunner
        | SymbolIcon::AwsElasticBeanstalk
        | SymbolIcon::AwsLightsail
        | SymbolIcon::AwsBatch
        | SymbolIcon::AwsOutposts => Color32::from_rgb(237, 113, 0),
        SymbolIcon::AwsS3
        | SymbolIcon::AwsEbs
        | SymbolIcon::AwsEfs
        | SymbolIcon::AwsGlacier
        | SymbolIcon::AwsBackup => Color32::from_rgb(63, 134, 36),
        SymbolIcon::AwsRds
        | SymbolIcon::AwsDynamoDb
        | SymbolIcon::AwsAurora
        | SymbolIcon::AwsElastiCache
        | SymbolIcon::AwsRedshift
        | SymbolIcon::AwsDocumentDb
        | SymbolIcon::AwsNeptune
        | SymbolIcon::AwsTimestream
        | SymbolIcon::AwsMemoryDb
        | SymbolIcon::AwsKeyspaces => Color32::from_rgb(59, 72, 204),
        SymbolIcon::AwsVpc
        | SymbolIcon::AwsApiGateway
        | SymbolIcon::AwsCloudFront
        | SymbolIcon::AwsRoute53
        | SymbolIcon::AwsElb
        | SymbolIcon::AwsDirectConnect
        | SymbolIcon::AwsTransitGateway
        | SymbolIcon::AwsPrivateLink
        | SymbolIcon::AwsGlobalAccelerator
        | SymbolIcon::AwsNatGateway
        | SymbolIcon::AwsMsk
        | SymbolIcon::AwsFlink
        | SymbolIcon::AwsKinesis
        | SymbolIcon::AwsDataFirehose
        | SymbolIcon::AwsAthena
        | SymbolIcon::AwsGlue
        | SymbolIcon::AwsEmr
        | SymbolIcon::AwsOpenSearch
        | SymbolIcon::AwsQuickSight
        | SymbolIcon::AwsLakeFormation => Color32::from_rgb(140, 79, 255),
        SymbolIcon::AwsSqs
        | SymbolIcon::AwsSns
        | SymbolIcon::AwsEventBridge
        | SymbolIcon::AwsStepFunctions
        | SymbolIcon::AwsAppSync
        | SymbolIcon::AwsSes
        | SymbolIcon::AwsMq
        | SymbolIcon::AwsAmplify
        | SymbolIcon::AwsCloudWatch
        | SymbolIcon::AwsCloudTrail
        | SymbolIcon::AwsConfig
        | SymbolIcon::AwsOrganizations
        | SymbolIcon::AwsCodePipeline
        | SymbolIcon::AwsCodeBuild
        | SymbolIcon::AwsXRay
        | SymbolIcon::AwsSsm
        | SymbolIcon::AwsCloudFormation => Color32::from_rgb(231, 21, 123),
        SymbolIcon::AwsIam
        | SymbolIcon::AwsCognito
        | SymbolIcon::AwsKms
        | SymbolIcon::AwsWaf
        | SymbolIcon::AwsShield
        | SymbolIcon::AwsGuardDuty
        | SymbolIcon::AwsSecretsManager => Color32::from_rgb(221, 52, 76),
        SymbolIcon::AwsBedrock
        | SymbolIcon::AwsSageMaker
        | SymbolIcon::AwsRekognition
        | SymbolIcon::AwsTextract
        | SymbolIcon::AwsPolly
        | SymbolIcon::AwsQ => Color32::from_rgb(1, 168, 141),
        SymbolIcon::AzureVm
        | SymbolIcon::AzureAks
        | SymbolIcon::AzureFunctions
        | SymbolIcon::AzureAppService
        | SymbolIcon::AzureContainerApps
        | SymbolIcon::AzureContainerInstances
        | SymbolIcon::AzureSpringApps => Color32::from_rgb(0, 120, 212),
        SymbolIcon::AzureBlob
        | SymbolIcon::AzureFiles
        | SymbolIcon::AzureDisk
        | SymbolIcon::AzureDataLake => Color32::from_rgb(0, 148, 198),
        SymbolIcon::AzureSql
        | SymbolIcon::AzureCosmosDb
        | SymbolIcon::AzurePostgres
        | SymbolIcon::AzureRedis
        | SymbolIcon::AzureSynapse => Color32::from_rgb(14, 90, 178),
        SymbolIcon::AzureVnet
        | SymbolIcon::AzureFrontDoor
        | SymbolIcon::AzureAppGateway
        | SymbolIcon::AzureLoadBalancer
        | SymbolIcon::AzureDns
        | SymbolIcon::AzureFirewall
        | SymbolIcon::AzureApiManagement => Color32::from_rgb(2, 132, 199),
        SymbolIcon::AzureServiceBus
        | SymbolIcon::AzureEventHubs
        | SymbolIcon::AzureEventGrid
        | SymbolIcon::AzureLogicApps => Color32::from_rgb(67, 56, 202),
        SymbolIcon::AzureEntraId
        | SymbolIcon::AzureKeyVault
        | SymbolIcon::AzureMonitor
        | SymbolIcon::AzureDevOps => Color32::from_rgb(3, 105, 161),
        SymbolIcon::AzureOpenAi | SymbolIcon::AzureAiSearch => Color32::from_rgb(109, 40, 217),
        SymbolIcon::GcpCloudRun
        | SymbolIcon::GcpGke
        | SymbolIcon::GcpBigQuery
        | SymbolIcon::GcpPubSub
        | SymbolIcon::GcpCloudStorage
        | SymbolIcon::GcpCloudSql => Color32::from_rgb(66, 133, 244),
        SymbolIcon::Kubernetes => Color32::from_rgb(50, 108, 229),
        SymbolIcon::Docker => Color32::from_rgb(36, 150, 237),
        SymbolIcon::Postgres => Color32::from_rgb(51, 103, 145),
        SymbolIcon::Redis => Color32::from_rgb(216, 44, 32),
        SymbolIcon::Kafka => Color32::from_rgb(35, 31, 32),
        SymbolIcon::Nginx => Color32::from_rgb(0, 150, 57),
        SymbolIcon::LoadBalancer | SymbolIcon::Cdn => Color32::from_rgb(79, 70, 229),
        SymbolIcon::Git => Color32::from_rgb(240, 80, 50),
        SymbolIcon::CiCd => Color32::from_rgb(13, 148, 136),
        SymbolIcon::VirtualMachine => Color32::from_rgb(67, 56, 202),
        SymbolIcon::ServerNode => Color32::from_rgb(30, 41, 59),
        SymbolIcon::Disk => Color32::from_rgb(71, 85, 105),
        SymbolIcon::Storage => Color32::from_rgb(37, 99, 235),
        SymbolIcon::Router => Color32::from_rgb(2, 132, 199),
        SymbolIcon::Switch => Color32::from_rgb(3, 105, 161),
        SymbolIcon::Firewall => Color32::from_rgb(220, 38, 38),
        SymbolIcon::Dns => Color32::from_rgb(109, 40, 217),
        SymbolIcon::Vpn => Color32::from_rgb(5, 150, 105),
        SymbolIcon::MessageQueue => Color32::from_rgb(217, 119, 6),
        SymbolIcon::Cache => Color32::from_rgb(225, 29, 72),
        SymbolIcon::Microservice => Color32::from_rgb(124, 58, 237),
        SymbolIcon::User | SymbolIcon::Users => Color32::from_rgb(30, 64, 175),
        SymbolIcon::Browser => Color32::from_rgb(29, 78, 216),
        SymbolIcon::MobileApp => Color32::from_rgb(51, 65, 85),
        SymbolIcon::VsCode => Color32::from_rgb(0, 122, 204),
        SymbolIcon::Ide => Color32::from_rgb(124, 58, 237),
        SymbolIcon::Postman => Color32::from_rgb(255, 108, 55),
        SymbolIcon::GitHub => Color32::from_rgb(36, 41, 47),
        SymbolIcon::GitLab => Color32::from_rgb(252, 109, 38),
        SymbolIcon::Jenkins => Color32::from_rgb(210, 73, 57),
        SymbolIcon::Terraform => Color32::from_rgb(123, 66, 188),
        SymbolIcon::Ansible => Color32::from_rgb(26, 25, 24),
        SymbolIcon::Grafana => Color32::from_rgb(244, 104, 0),
        SymbolIcon::Prometheus => Color32::from_rgb(230, 82, 44),
        SymbolIcon::Elasticsearch => Color32::from_rgb(0, 191, 179),
        SymbolIcon::RabbitMq => Color32::from_rgb(255, 102, 0),
        SymbolIcon::ZooKeeper => Color32::from_rgb(180, 83, 9),
        SymbolIcon::Confluent => Color32::from_rgb(23, 51, 97),
        SymbolIcon::OpenShift => Color32::from_rgb(204, 0, 0),
        SymbolIcon::OpenTelemetry => Color32::from_rgb(66, 92, 199),
        SymbolIcon::Logstash => Color32::from_rgb(0, 191, 179),
        SymbolIcon::Kibana => Color32::from_rgb(240, 78, 152),
        SymbolIcon::Debezium => Color32::from_rgb(76, 175, 80),
        SymbolIcon::ApacheSpark => Color32::from_rgb(226, 90, 28),
        SymbolIcon::Snowflake => Color32::from_rgb(41, 181, 232),
        SymbolIcon::Airflow => Color32::from_rgb(1, 124, 238),
        SymbolIcon::Dbt => Color32::from_rgb(255, 105, 75),
        SymbolIcon::Istio => Color32::from_rgb(70, 107, 176),
        SymbolIcon::GraphQl => Color32::from_rgb(225, 0, 152),
        SymbolIcon::Keycloak => Color32::from_rgb(0, 138, 170),
        SymbolIcon::Jira => Color32::from_rgb(0, 82, 204),
        SymbolIcon::Slack => Color32::from_rgb(74, 21, 75),
        SymbolIcon::Figma => Color32::from_rgb(162, 89, 255),
        SymbolIcon::Swagger => Color32::from_rgb(73, 156, 36),
        SymbolIcon::Globe => Color32::from_rgb(14, 116, 144),
        SymbolIcon::Lock | SymbolIcon::Key => Color32::from_rgb(180, 83, 9),
        SymbolIcon::Api | SymbolIcon::Webhook => Color32::from_rgb(15, 118, 110),
        SymbolIcon::Monitor | SymbolIcon::Terminal => Color32::from_rgb(51, 65, 85),
        SymbolIcon::AiModel => Color32::from_rgb(124, 58, 237),
        // Microsoft 365 & Products
        SymbolIcon::MsTeams => Color32::from_rgb(98, 100, 167),
        SymbolIcon::MsOutlook => Color32::from_rgb(0, 120, 212),
        SymbolIcon::MsSharePoint => Color32::from_rgb(3, 131, 135),
        SymbolIcon::MsOneDrive => Color32::from_rgb(0, 120, 212),
        SymbolIcon::MsExcel => Color32::from_rgb(33, 115, 70),
        SymbolIcon::MsWord => Color32::from_rgb(43, 87, 154),
        SymbolIcon::MsPowerPoint => Color32::from_rgb(210, 71, 38),
        SymbolIcon::MsPowerBi => Color32::from_rgb(230, 168, 0),
        SymbolIcon::MsPowerAutomate => Color32::from_rgb(0, 102, 255),
        SymbolIcon::MsDefender => Color32::from_rgb(15, 108, 189),
        SymbolIcon::MsCopilot => Color32::from_rgb(124, 58, 237),
        SymbolIcon::MsSqlServer => Color32::from_rgb(204, 41, 39),
        // Team, Human, Agile & AI Agents
        SymbolIcon::HumanLead => Color32::from_rgb(67, 56, 202),
        SymbolIcon::Developer => Color32::from_rgb(37, 99, 235),
        SymbolIcon::ProductOwner => Color32::from_rgb(13, 148, 136),
        SymbolIcon::Stakeholder => Color32::from_rgb(51, 65, 85),
        SymbolIcon::Squad => Color32::from_rgb(2, 132, 199),
        SymbolIcon::HumanInLoop => Color32::from_rgb(5, 150, 105),
        SymbolIcon::Sprint => Color32::from_rgb(124, 58, 237),
        SymbolIcon::KanbanBoard => Color32::from_rgb(2, 132, 199),
        SymbolIcon::Backlog => Color32::from_rgb(217, 119, 6),
        SymbolIcon::UserStory => Color32::from_rgb(234, 88, 12),
        SymbolIcon::Standup => Color32::from_rgb(8, 145, 178),
        SymbolIcon::Retrospective => Color32::from_rgb(225, 29, 72),
        SymbolIcon::AiAgent => Color32::from_rgb(124, 58, 237),
        SymbolIcon::MultiAgent => Color32::from_rgb(192, 38, 211),
        SymbolIcon::Orchestrator => Color32::from_rgb(79, 70, 229),
        SymbolIcon::AgentTool => Color32::from_rgb(15, 118, 110),
        SymbolIcon::AgentMemory => Color32::from_rgb(14, 116, 144),
        SymbolIcon::RagPipeline => Color32::from_rgb(29, 78, 216),
        SymbolIcon::PromptTemplate => Color32::from_rgb(180, 83, 9),
        SymbolIcon::Guardrail => Color32::from_rgb(4, 120, 87),
    }
}

pub fn draw_symbol_icon(painter: &Painter, rect: Rect, icon: SymbolIcon) {
    draw_symbol_icon_styled(painter, rect, icon, None, None, 1.0, 0.0);
}

pub fn draw_symbol_icon_styled(
    painter: &Painter,
    rect: Rect,
    icon: SymbolIcon,
    custom_fill: Option<Color32>,
    custom_border: Option<Stroke>,
    opacity: f32,
    depth_25d: f32,
) {
    use rustflow_core::SymbolShape;
    let side = rect.width().min(rect.height()).max(14.0);
    let badge = Rect::from_center_size(rect.center(), Vec2::splat(side));
    let op = opacity.clamp(0.08, 1.0);
    let accent = match custom_fill {
        Some(c) => c,
        None => {
            let ac = symbol_icon_accent(icon);
            Color32::from_rgba_unmultiplied(ac.r(), ac.g(), ac.b(), (ac.a() as f32 * op).round() as u8)
        }
    };
    let border = custom_border.unwrap_or_else(|| {
        Stroke::new(
            (side * 0.015).clamp(1.0, 2.5),
            Color32::from_rgba_unmultiplied(0, 0, 0, (65.0 * op).round() as u8),
        )
    });
    let c = badge.center();
    let r = side * 0.5;
    let shade = |col: Color32, f: f32| -> Color32 {
        Color32::from_rgba_unmultiplied(
            (col.r() as f32 * f).clamp(0.0, 255.0).round() as u8,
            (col.g() as f32 * f).clamp(0.0, 255.0).round() as u8,
            (col.b() as f32 * f).clamp(0.0, 255.0).round() as u8,
            col.a(),
        )
    };
    let ext_steps: usize = if depth_25d > 0.5 {
        ((depth_25d * 0.45).round() as usize).clamp(3, 12)
    } else {
        0
    };
    let dx_total = depth_25d * 0.65;
    let dy_total = depth_25d * 0.52;

    match icon.canonical_shape() {
        SymbolShape::Cylinder | SymbolShape::Circle => {
            for s in (1..=ext_steps).rev() {
                let t = s as f32 / ext_steps as f32;
                let off = Vec2::new(dx_total * t, dy_total * t);
                let col = shade(accent, 0.84 - 0.16 * t);
                painter.circle_filled(c + off, r, col);
                if s == ext_steps {
                    painter.circle_stroke(c + off, r, border);
                }
            }
            painter.circle_filled(c, r, accent);
            painter.circle_stroke(c, r, border);
            if matches!(icon.canonical_shape(), SymbolShape::Cylinder) {
                // Subtle inner rim hint for cylinder top-down look
                painter.circle_stroke(
                    c,
                    r * 0.86,
                    Stroke::new((side * 0.014).clamp(0.7, 1.5), Color32::from_rgba_unmultiplied(255, 255, 255, 70)),
                );
            }
        }
        SymbolShape::Shield => {
            let x0 = badge.min.x;
            let x1 = badge.max.x;
            let y0 = badge.min.y;
            let y1 = badge.max.y;
            let inset = side * 0.12;
            let pts = vec![
                Pos2::new(x0, y0 + side * 0.14),
                Pos2::new(c.x, y0),
                Pos2::new(x1, y0 + side * 0.14),
                Pos2::new(x1 - inset * 0.5, y0 + side * 0.68),
                Pos2::new(c.x, y1),
                Pos2::new(x0 + inset * 0.5, y0 + side * 0.68),
            ];
            for s in (1..=ext_steps).rev() {
                let t = s as f32 / ext_steps as f32;
                let off = Vec2::new(dx_total * t, dy_total * t);
                let shifted: Vec<Pos2> = pts.iter().map(|&p| p + off).collect();
                let st = if s == ext_steps { border } else { Stroke::NONE };
                painter.add(egui::Shape::convex_polygon(shifted, shade(accent, 0.84 - 0.16 * t), st));
            }
            painter.add(egui::Shape::convex_polygon(pts, accent, border));
        }
        SymbolShape::Hexagon => {
            let x0 = badge.min.x;
            let x1 = badge.max.x;
            let y0 = badge.min.y;
            let y1 = badge.max.y;
            let inset = side * 0.23;
            let pts = vec![
                Pos2::new(x0 + inset, y0),
                Pos2::new(x1 - inset, y0),
                Pos2::new(x1, c.y),
                Pos2::new(x1 - inset, y1),
                Pos2::new(x0 + inset, y1),
                Pos2::new(x0, c.y),
            ];
            for s in (1..=ext_steps).rev() {
                let t = s as f32 / ext_steps as f32;
                let off = Vec2::new(dx_total * t, dy_total * t);
                let shifted: Vec<Pos2> = pts.iter().map(|&p| p + off).collect();
                let st = if s == ext_steps { border } else { Stroke::NONE };
                painter.add(egui::Shape::convex_polygon(shifted, shade(accent, 0.84 - 0.16 * t), st));
            }
            painter.add(egui::Shape::convex_polygon(pts, accent, border));
        }
        SymbolShape::Diamond => {
            let pts = vec![
                Pos2::new(c.x, badge.min.y),
                Pos2::new(badge.max.x, c.y),
                Pos2::new(c.x, badge.max.y),
                Pos2::new(badge.min.x, c.y),
            ];
            for s in (1..=ext_steps).rev() {
                let t = s as f32 / ext_steps as f32;
                let off = Vec2::new(dx_total * t, dy_total * t);
                let shifted: Vec<Pos2> = pts.iter().map(|&p| p + off).collect();
                let st = if s == ext_steps { border } else { Stroke::NONE };
                painter.add(egui::Shape::convex_polygon(shifted, shade(accent, 0.84 - 0.16 * t), st));
            }
            painter.add(egui::Shape::convex_polygon(pts, accent, border));
        }
        SymbolShape::Cloud => {
            // Soft puffy cloud badge matching 3D sculpted cloud
            let draw_cloud_layer = |off: Vec2, col: Color32| {
                let base = Rect::from_center_size(
                    Pos2::new(c.x + off.x, c.y + side * 0.12 + off.y),
                    Vec2::new(side * 0.96, side * 0.56),
                );
                painter.rect_filled(base, side * 0.28, col);
                for (ox, oy, rf) in [
                    (-side * 0.20, -side * 0.02, 0.26_f32),
                    (side * 0.20, 0.0, 0.24_f32),
                    (0.0, -side * 0.12, 0.30_f32),
                ] {
                    painter.circle_filled(Pos2::new(c.x + ox + off.x, c.y + oy + off.y), side * rf, col);
                }
            };
            for s in (1..=ext_steps).rev() {
                let t = s as f32 / ext_steps as f32;
                draw_cloud_layer(Vec2::new(dx_total * t, dy_total * t), shade(accent, 0.84 - 0.16 * t));
            }
            draw_cloud_layer(Vec2::ZERO, accent);
        }
        SymbolShape::ServerSquare | SymbolShape::RoundedSquare => {
            let cr = (side * 0.22).clamp(3.0, 36.0);
            for s in (1..=ext_steps).rev() {
                let t = s as f32 / ext_steps as f32;
                let off = Vec2::new(dx_total * t, dy_total * t);
                let rr = badge.translate(off);
                painter.rect_filled(rr, cr, shade(accent, 0.84 - 0.16 * t));
                if s == ext_steps {
                    painter.rect_stroke(rr, cr, border, egui::StrokeKind::Inside);
                }
            }
            painter.rect_filled(badge, cr, accent);
            painter.rect_stroke(badge, cr, border, egui::StrokeKind::Inside);
        }
    }

    // Scale glyph slightly inside narrower silhouettes (Diamond / Shield / Cloud) so it never clips
    let glyph_scale = match icon.canonical_shape() {
        SymbolShape::Diamond => 0.72,
        SymbolShape::Shield | SymbolShape::Cloud => 0.80,
        SymbolShape::Hexagon | SymbolShape::Cylinder | SymbolShape::Circle => 0.86,
        _ => 1.0,
    };
    let glyph_rect = Rect::from_center_size(c, Vec2::splat(side * glyph_scale));
    draw_symbol_icon_glyph(painter, glyph_rect, icon);
}

/// Draws only the white vector glyph of a `SymbolIcon` with no background square badge.
pub fn draw_symbol_icon_glyph(painter: &Painter, rect: Rect, icon: SymbolIcon) {
    let side = rect.width().min(rect.height()).max(14.0);
    let badge = Rect::from_center_size(rect.center(), Vec2::splat(side));
    let c = badge.center();
    let u = side * 0.30;
    let sw = (side * 0.075).clamp(1.2, 12.0);
    let white = Color32::WHITE;
    let st = Stroke::new(sw, white);
    let thin = Stroke::new((sw * 0.85).max(1.0), white);

    match icon {
        SymbolIcon::AwsLambda => {
            painter.line_segment([Pos2::new(c.x - u * 0.45, c.y - u * 0.9), Pos2::new(c.x + u * 0.75, c.y + u * 0.9)], st);
            painter.line_segment([Pos2::new(c.x + u * 0.05, c.y - u * 0.1), Pos2::new(c.x - u * 0.75, c.y + u * 0.9)], st);
            painter.line_segment([Pos2::new(c.x - u * 0.75, c.y - u * 0.9), Pos2::new(c.x - u * 0.35, c.y - u * 0.9)], st);
        }
        SymbolIcon::AwsS3
        | SymbolIcon::AwsGlacier
        | SymbolIcon::AwsBackup
        | SymbolIcon::GcpCloudStorage
        | SymbolIcon::AzureBlob
        | SymbolIcon::AzureDataLake => {
            let pts = vec![
                Pos2::new(c.x - u * 0.78, c.y - u * 0.55),
                Pos2::new(c.x + u * 0.78, c.y - u * 0.55),
                Pos2::new(c.x + u * 0.56, c.y + u * 0.78),
                Pos2::new(c.x - u * 0.56, c.y + u * 0.78),
            ];
            painter.add(egui::Shape::closed_line(pts, st));
            painter.line_segment([Pos2::new(c.x - u * 0.65, c.y - u * 0.15), Pos2::new(c.x + u * 0.65, c.y - u * 0.15)], thin);
            painter.line_segment([Pos2::new(c.x - u * 0.45, c.y - u * 0.85), Pos2::new(c.x + u * 0.45, c.y - u * 0.85)], thin);
        }
        SymbolIcon::AwsEbs | SymbolIcon::AwsEfs | SymbolIcon::AzureFiles | SymbolIcon::AzureDisk => {
            let folder = Rect::from_center_size(c, Vec2::new(u * 1.6, u * 1.25));
            painter.rect_stroke(folder, 2.0, st, egui::StrokeKind::Inside);
            painter.line_segment([Pos2::new(folder.min.x, c.y - u * 0.1), Pos2::new(folder.max.x, c.y - u * 0.1)], thin);
            painter.line_segment([Pos2::new(folder.min.x, c.y + u * 0.3), Pos2::new(folder.max.x, c.y + u * 0.3)], thin);
        }
        SymbolIcon::AwsEc2
        | SymbolIcon::AwsLightsail
        | SymbolIcon::AwsBatch
        | SymbolIcon::AwsOutposts
        | SymbolIcon::AzureVm
        | SymbolIcon::AzureAppService
        | SymbolIcon::AzureSpringApps => {
            let chip = Rect::from_center_size(c, Vec2::splat(u * 1.25));
            painter.rect_stroke(chip, 1.5, st, egui::StrokeKind::Inside);
            for t in [-0.35_f32, 0.35] {
                painter.line_segment([Pos2::new(c.x + u * t, chip.min.y - u * 0.35), Pos2::new(c.x + u * t, chip.min.y)], thin);
                painter.line_segment([Pos2::new(c.x + u * t, chip.max.y), Pos2::new(c.x + u * t, chip.max.y + u * 0.35)], thin);
                painter.line_segment([Pos2::new(chip.min.x - u * 0.35, c.y + u * t), Pos2::new(chip.min.x, c.y + u * t)], thin);
                painter.line_segment([Pos2::new(chip.max.x, c.y + u * t), Pos2::new(chip.max.x + u * 0.35, c.y + u * t)], thin);
            }
        }
        SymbolIcon::AwsEcs
        | SymbolIcon::AwsEcr
        | SymbolIcon::AwsFargate
        | SymbolIcon::AwsAppRunner
        | SymbolIcon::AwsElasticBeanstalk
        | SymbolIcon::AzureContainerApps
        | SymbolIcon::AzureContainerInstances => {
            for (dx, dy) in [(-0.42_f32, -0.35), (0.42, -0.35), (-0.42, 0.35), (0.42, 0.35)] {
                let r = Rect::from_center_size(Pos2::new(c.x + u * dx, c.y + u * dy), Vec2::splat(u * 0.62));
                painter.rect_stroke(r, 1.2, st, egui::StrokeKind::Inside);
            }
        }
        SymbolIcon::AwsRds
        | SymbolIcon::AwsAurora
        | SymbolIcon::AwsRedshift
        | SymbolIcon::AwsDocumentDb
        | SymbolIcon::AwsNeptune
        | SymbolIcon::AwsTimestream
        | SymbolIcon::AwsKeyspaces
        | SymbolIcon::AwsLakeFormation
        | SymbolIcon::AzureSql
        | SymbolIcon::AzurePostgres
        | SymbolIcon::AzureSynapse
        | SymbolIcon::GcpCloudSql
        | SymbolIcon::Postgres => {
            let db = Rect::from_center_size(c, Vec2::new(u * 1.45, u * 1.55));
            painter.rect_stroke(db, u * 0.35, st, egui::StrokeKind::Inside);
            painter.line_segment([Pos2::new(db.min.x + 1.0, c.y - u * 0.25), Pos2::new(db.max.x - 1.0, c.y - u * 0.25)], thin);
            painter.line_segment([Pos2::new(db.min.x + 1.0, c.y + u * 0.25), Pos2::new(db.max.x - 1.0, c.y + u * 0.25)], thin);
        }
        SymbolIcon::AwsDynamoDb | SymbolIcon::AzureFunctions => {
            let bolt = vec![
                Pos2::new(c.x + u * 0.15, c.y - u * 0.92),
                Pos2::new(c.x - u * 0.58, c.y + u * 0.08),
                Pos2::new(c.x + u * 0.05, c.y + u * 0.08),
                Pos2::new(c.x - u * 0.18, c.y + u * 0.92),
                Pos2::new(c.x + u * 0.60, c.y - u * 0.12),
                Pos2::new(c.x - u * 0.02, c.y - u * 0.12),
            ];
            painter.add(egui::Shape::convex_polygon(bolt, white, Stroke::NONE));
        }
        SymbolIcon::AwsApiGateway
        | SymbolIcon::AwsAppSync
        | SymbolIcon::AwsAmplify
        | SymbolIcon::AzureApiManagement
        | SymbolIcon::Api => {
            painter.line_segment([Pos2::new(c.x - u * 0.85, c.y - u * 0.45), Pos2::new(c.x - u * 0.35, c.y - u * 0.85)], st);
            painter.line_segment([Pos2::new(c.x - u * 0.85, c.y - u * 0.45), Pos2::new(c.x - u * 0.35, c.y)], st);
            painter.line_segment([Pos2::new(c.x + u * 0.85, c.y + u * 0.45), Pos2::new(c.x + u * 0.35, c.y)], st);
            painter.line_segment([Pos2::new(c.x + u * 0.85, c.y + u * 0.45), Pos2::new(c.x + u * 0.35, c.y + u * 0.85)], st);
            painter.line_segment([Pos2::new(c.x - u * 0.2, c.y + u * 0.7), Pos2::new(c.x + u * 0.2, c.y - u * 0.7)], st);
        }
        SymbolIcon::AwsSqs
        | SymbolIcon::AwsSns
        | SymbolIcon::AwsEventBridge
        | SymbolIcon::AwsSes
        | SymbolIcon::AwsMq
        | SymbolIcon::AwsMsk
        | SymbolIcon::AwsFlink
        | SymbolIcon::AwsKinesis
        | SymbolIcon::AwsDataFirehose
        | SymbolIcon::AwsGlue
        | SymbolIcon::AwsEmr
        | SymbolIcon::AzureServiceBus
        | SymbolIcon::AzureEventHubs
        | SymbolIcon::AzureEventGrid
        | SymbolIcon::GcpPubSub
        | SymbolIcon::Kafka => {
            for (dx, dy) in [(-0.55_f32, -0.55), (0.55, -0.55), (-0.55, 0.55), (0.55, 0.55)] {
                let p = Pos2::new(c.x + u * dx, c.y + u * dy);
                painter.line_segment([c, p], thin);
                painter.circle_filled(p, (u * 0.24).max(1.8), white);
            }
            painter.circle_filled(c, (u * 0.30).max(2.2), white);
        }
        SymbolIcon::AwsStepFunctions
        | SymbolIcon::AwsCodePipeline
        | SymbolIcon::AwsCodeBuild
        | SymbolIcon::AwsCloudFormation
        | SymbolIcon::AwsSsm
        | SymbolIcon::AwsOrganizations
        | SymbolIcon::AzureLogicApps
        | SymbolIcon::AzureDevOps => {
            let b0 = Rect::from_center_size(Pos2::new(c.x - u * 0.52, c.y - u * 0.45), Vec2::splat(u * 0.55));
            let b1 = Rect::from_center_size(Pos2::new(c.x + u * 0.52, c.y), Vec2::splat(u * 0.55));
            let b2 = Rect::from_center_size(Pos2::new(c.x - u * 0.52, c.y + u * 0.45), Vec2::splat(u * 0.55));
            painter.rect_stroke(b0, 1.0, st, egui::StrokeKind::Inside);
            painter.rect_stroke(b1, 1.0, st, egui::StrokeKind::Inside);
            painter.rect_stroke(b2, 1.0, st, egui::StrokeKind::Inside);
            painter.line_segment([b0.right_center(), b1.left_center()], thin);
            painter.line_segment([b1.left_center(), b2.right_center()], thin);
        }
        SymbolIcon::AwsCloudFront
        | SymbolIcon::AwsRoute53
        | SymbolIcon::AwsGlobalAccelerator
        | SymbolIcon::AzureFrontDoor
        | SymbolIcon::AzureDns
        | SymbolIcon::Cdn
        | SymbolIcon::Globe => {
            let rad = u * 0.88;
            painter.circle_stroke(c, rad, st);
            painter.line_segment([Pos2::new(c.x - rad, c.y), Pos2::new(c.x + rad, c.y)], thin);
            painter.line_segment([Pos2::new(c.x, c.y - rad), Pos2::new(c.x, c.y + rad)], thin);
            painter.circle_stroke(c, rad * 0.48, thin);
        }
        SymbolIcon::AwsVpc
        | SymbolIcon::AwsDirectConnect
        | SymbolIcon::AwsTransitGateway
        | SymbolIcon::AwsPrivateLink
        | SymbolIcon::AwsNatGateway
        | SymbolIcon::AzureVnet => {
            let outer = Rect::from_center_size(c, Vec2::new(u * 1.75, u * 1.35));
            painter.rect_stroke(outer, 2.5, st, egui::StrokeKind::Inside);
            painter.line_segment([Pos2::new(c.x, outer.min.y), Pos2::new(c.x, outer.max.y)], thin);
            painter.circle_filled(Pos2::new(c.x - u * 0.42, c.y), (u * 0.18).max(1.5), white);
            painter.circle_filled(Pos2::new(c.x + u * 0.42, c.y), (u * 0.18).max(1.5), white);
        }
        SymbolIcon::AwsWaf | SymbolIcon::AwsShield | SymbolIcon::AwsGuardDuty | SymbolIcon::AzureFirewall => {
            let sh = vec![
                Pos2::new(c.x, c.y - u * 0.88),
                Pos2::new(c.x + u * 0.72, c.y - u * 0.52),
                Pos2::new(c.x + u * 0.58, c.y + u * 0.42),
                Pos2::new(c.x, c.y + u * 0.88),
                Pos2::new(c.x - u * 0.58, c.y + u * 0.42),
                Pos2::new(c.x - u * 0.72, c.y - u * 0.52),
            ];
            painter.add(egui::Shape::closed_line(sh, st));
            painter.line_segment([Pos2::new(c.x - u * 0.35, c.y), Pos2::new(c.x + u * 0.35, c.y)], thin);
        }
        SymbolIcon::GcpCloudRun => {
            let pts = vec![
                Pos2::new(c.x - u * 0.55, c.y - u * 0.78),
                Pos2::new(c.x + u * 0.75, c.y),
                Pos2::new(c.x - u * 0.55, c.y + u * 0.78),
                Pos2::new(c.x - u * 0.12, c.y),
            ];
            painter.add(egui::Shape::convex_polygon(pts, white, Stroke::NONE));
        }
        SymbolIcon::AwsEks | SymbolIcon::GcpGke | SymbolIcon::AzureAks | SymbolIcon::Kubernetes => {
            let n = 7usize;
            let rad = u * 0.85;
            let mut pts = Vec::with_capacity(n);
            for i in 0..n {
                let a = (i as f32 / n as f32) * std::f32::consts::TAU - std::f32::consts::FRAC_PI_2;
                let p = Pos2::new(c.x + a.cos() * rad, c.y + a.sin() * rad);
                pts.push(p);
                painter.line_segment([c, p], thin);
            }
            painter.add(egui::Shape::closed_line(pts, st));
            painter.circle_filled(c, (u * 0.22).max(1.8), white);
        }
        SymbolIcon::AwsCloudWatch
        | SymbolIcon::AwsCloudTrail
        | SymbolIcon::AwsConfig
        | SymbolIcon::AwsXRay
        | SymbolIcon::AwsAthena
        | SymbolIcon::AwsOpenSearch
        | SymbolIcon::AwsQuickSight
        | SymbolIcon::AzureMonitor
        | SymbolIcon::GcpBigQuery
        | SymbolIcon::Monitor => {
            for (i, h) in [0.45_f32, 0.85, 0.62].iter().enumerate() {
                let bx = c.x - u * 0.55 + i as f32 * u * 0.55;
                let bar = Rect::from_min_max(
                    Pos2::new(bx - u * 0.18, c.y + u * 0.65 - u * 1.3 * h),
                    Pos2::new(bx + u * 0.18, c.y + u * 0.65),
                );
                painter.rect_filled(bar, 1.0, white);
            }
        }
        SymbolIcon::AzureCosmosDb => {
            painter.circle_filled(c, (u * 0.34).max(2.2), white);
            painter.circle_stroke(c, u * 0.82, st);
            painter.line_segment([Pos2::new(c.x - u * 0.85, c.y - u * 0.35), Pos2::new(c.x + u * 0.85, c.y + u * 0.35)], thin);
        }
        SymbolIcon::AwsKms | SymbolIcon::AwsSecretsManager | SymbolIcon::AzureKeyVault | SymbolIcon::Key => {
            let head = Pos2::new(c.x - u * 0.35, c.y);
            painter.circle_stroke(head, u * 0.42, st);
            painter.line_segment([Pos2::new(head.x + u * 0.42, c.y), Pos2::new(c.x + u * 0.88, c.y)], st);
            painter.line_segment([Pos2::new(c.x + u * 0.55, c.y), Pos2::new(c.x + u * 0.55, c.y + u * 0.35)], st);
            painter.line_segment([Pos2::new(c.x + u * 0.82, c.y), Pos2::new(c.x + u * 0.82, c.y + u * 0.35)], st);
        }
        SymbolIcon::Docker => {
            let box_s = u * 0.42;
            for (gx, gy) in [(-0.55_f32, -0.25), (0.0, -0.25), (0.55, -0.25), (-0.28, -0.72), (0.28, -0.72)] {
                let r = Rect::from_center_size(Pos2::new(c.x + u * gx, c.y + u * gy), Vec2::splat(box_s));
                painter.rect_filled(r, 0.8, white);
            }
            let hull = Rect::from_min_max(
                Pos2::new(c.x - u * 0.88, c.y + u * 0.1),
                Pos2::new(c.x + u * 0.88, c.y + u * 0.68),
            );
            painter.rect_filled(hull, u * 0.25, white);
        }
        SymbolIcon::AwsElastiCache | SymbolIcon::AwsMemoryDb | SymbolIcon::AzureRedis | SymbolIcon::Redis => {
            for dy in [-0.45_f32, 0.0, 0.45] {
                let pts = vec![
                    Pos2::new(c.x, c.y + u * (dy - 0.25)),
                    Pos2::new(c.x + u * 0.82, c.y + u * dy),
                    Pos2::new(c.x, c.y + u * (dy + 0.25)),
                    Pos2::new(c.x - u * 0.82, c.y + u * dy),
                ];
                painter.add(egui::Shape::closed_line(pts, st));
            }
        }
        SymbolIcon::Nginx => {
            painter.line_segment([Pos2::new(c.x - u * 0.58, c.y + u * 0.68), Pos2::new(c.x - u * 0.58, c.y - u * 0.68)], st);
            painter.line_segment([Pos2::new(c.x - u * 0.58, c.y - u * 0.68), Pos2::new(c.x + u * 0.58, c.y + u * 0.68)], st);
            painter.line_segment([Pos2::new(c.x + u * 0.58, c.y + u * 0.68), Pos2::new(c.x + u * 0.58, c.y - u * 0.68)], st);
        }
        SymbolIcon::AwsElb | SymbolIcon::AzureAppGateway | SymbolIcon::AzureLoadBalancer | SymbolIcon::LoadBalancer => {
            let left = Pos2::new(c.x - u * 0.78, c.y);
            painter.circle_filled(left, (u * 0.24).max(1.8), white);
            for dy in [-0.62_f32, 0.0, 0.62] {
                let right = Pos2::new(c.x + u * 0.72, c.y + u * dy);
                painter.line_segment([left, right], thin);
                painter.circle_filled(right, (u * 0.22).max(1.8), white);
            }
        }
        SymbolIcon::AwsCognito | SymbolIcon::AzureEntraId | SymbolIcon::User => {
            painter.circle_filled(Pos2::new(c.x, c.y - u * 0.38), (u * 0.36).max(2.2), white);
            let body = Rect::from_min_max(
                Pos2::new(c.x - u * 0.65, c.y + u * 0.12),
                Pos2::new(c.x + u * 0.65, c.y + u * 0.82),
            );
            painter.rect_filled(body, u * 0.35, white);
        }
        SymbolIcon::Users => {
            for (dx, s) in [(-0.36_f32, 0.82_f32), (0.36, 0.82)] {
                let cx = c.x + u * dx;
                painter.circle_filled(Pos2::new(cx, c.y - u * 0.32), (u * 0.28 * s).max(1.8), white);
                let body = Rect::from_min_max(
                    Pos2::new(cx - u * 0.42, c.y + u * 0.12),
                    Pos2::new(cx + u * 0.42, c.y + u * 0.74),
                );
                painter.rect_filled(body, u * 0.25, white);
            }
        }
        SymbolIcon::AwsIam | SymbolIcon::Lock => {
            let body = Rect::from_min_max(
                Pos2::new(c.x - u * 0.62, c.y - u * 0.08),
                Pos2::new(c.x + u * 0.62, c.y + u * 0.78),
            );
            painter.rect_filled(body, 2.0, white);
            let shackle = Rect::from_min_max(
                Pos2::new(c.x - u * 0.38, c.y - u * 0.72),
                Pos2::new(c.x + u * 0.38, c.y),
            );
            painter.rect_stroke(shackle, u * 0.38, st, egui::StrokeKind::Inside);
        }
        SymbolIcon::Webhook => {
            let p0 = Pos2::new(c.x, c.y - u * 0.62);
            let p1 = Pos2::new(c.x - u * 0.58, c.y + u * 0.48);
            let p2 = Pos2::new(c.x + u * 0.58, c.y + u * 0.48);
            painter.line_segment([p0, p1], st);
            painter.line_segment([p1, p2], st);
            painter.line_segment([p2, p0], st);
            for p in [p0, p1, p2] {
                painter.circle_filled(p, (u * 0.24).max(2.0), white);
            }
        }
        SymbolIcon::Terminal => {
            painter.line_segment([Pos2::new(c.x - u * 0.68, c.y - u * 0.45), Pos2::new(c.x - u * 0.12, c.y)], st);
            painter.line_segment([Pos2::new(c.x - u * 0.12, c.y), Pos2::new(c.x - u * 0.68, c.y + u * 0.45)], st);
            painter.line_segment([Pos2::new(c.x + u * 0.05, c.y + u * 0.45), Pos2::new(c.x + u * 0.72, c.y + u * 0.45)], st);
        }
        SymbolIcon::Git => {
            // Git branch tree: main trunk + forked branch with 3 commit nodes
            let n_bot = Pos2::new(c.x - u * 0.42, c.y + u * 0.62);
            let n_top = Pos2::new(c.x - u * 0.42, c.y - u * 0.62);
            let n_br = Pos2::new(c.x + u * 0.45, c.y - u * 0.28);
            painter.line_segment([n_bot, n_top], st);
            painter.line_segment([Pos2::new(c.x - u * 0.42, c.y + u * 0.15), n_br], st);
            for p in [n_bot, n_top, n_br] {
                painter.circle_filled(p, (u * 0.24).max(2.2), white);
            }
        }
        SymbolIcon::CiCd => {
            // 3 pipeline stage nodes connected by forward arrows
            let xs = [-u * 0.66, 0.0, u * 0.66];
            painter.line_segment([Pos2::new(c.x - u * 0.66, c.y), Pos2::new(c.x + u * 0.66, c.y)], st);
            for x in xs {
                painter.circle_filled(Pos2::new(c.x + x, c.y), (u * 0.25).max(2.2), white);
            }
            painter.line_segment([Pos2::new(c.x - u * 0.18, c.y - u * 0.48), Pos2::new(c.x + u * 0.18, c.y - u * 0.48)], thin);
            painter.line_segment([Pos2::new(c.x + u * 0.04, c.y - u * 0.64), Pos2::new(c.x + u * 0.22, c.y - u * 0.48)], thin);
            painter.line_segment([Pos2::new(c.x + u * 0.18, c.y + u * 0.48), Pos2::new(c.x - u * 0.18, c.y + u * 0.48)], thin);
            painter.line_segment([Pos2::new(c.x - u * 0.04, c.y + u * 0.64), Pos2::new(c.x - u * 0.22, c.y + u * 0.48)], thin);
        }
        SymbolIcon::VirtualMachine => {
            // Outer hypervisor box + inner VM container & CPU pins
            let outer = Rect::from_center_size(c, Vec2::new(u * 1.56, u * 1.32));
            painter.rect_stroke(outer, 2.5, st, egui::StrokeKind::Inside);
            let inner = Rect::from_center_size(c, Vec2::new(u * 0.86, u * 0.66));
            painter.rect_stroke(inner, 1.5, thin, egui::StrokeKind::Inside);
            for dx in [-0.40, 0.0, 0.40] {
                painter.line_segment([Pos2::new(c.x + u * dx, outer.min.y - u * 0.22), Pos2::new(c.x + u * dx, outer.min.y)], thin);
                painter.line_segment([Pos2::new(c.x + u * dx, outer.max.y), Pos2::new(c.x + u * dx, outer.max.y + u * 0.22)], thin);
            }
        }
        SymbolIcon::ServerNode => {
            // 2U stacked server rack units with status LEDs
            for dy in [-0.42, 0.42] {
                let r = Rect::from_center_size(Pos2::new(c.x, c.y + u * dy), Vec2::new(u * 1.62, u * 0.60));
                painter.rect_stroke(r, 2.0, st, egui::StrokeKind::Inside);
                painter.circle_filled(Pos2::new(r.min.x + u * 0.26, r.center().y), (u * 0.11).max(1.5), white);
                painter.line_segment(
                    [Pos2::new(r.center().x - u * 0.10, r.center().y), Pos2::new(r.max.x - u * 0.20, r.center().y)],
                    thin,
                );
            }
        }
        SymbolIcon::Disk => {
            // Hard drive / SSD chassis with platter ring + spindle
            let drive = Rect::from_center_size(c, Vec2::new(u * 1.44, u * 1.66));
            painter.rect_stroke(drive, 3.0, st, egui::StrokeKind::Inside);
            let platter_c = Pos2::new(c.x, c.y - u * 0.16);
            painter.circle_stroke(platter_c, u * 0.46, thin);
            painter.circle_filled(platter_c, (u * 0.15).max(1.8), white);
            painter.line_segment(
                [Pos2::new(drive.min.x + u * 0.24, drive.max.y - u * 0.26), Pos2::new(drive.max.x - u * 0.24, drive.max.y - u * 0.26)],
                thin,
            );
        }
        SymbolIcon::Storage => {
            // Stacked storage cylinder / object bucket
            let top = Rect::from_center_size(Pos2::new(c.x, c.y - u * 0.56), Vec2::new(u * 1.44, u * 0.44));
            painter.rect_stroke(top, (u * 0.22).max(2.0), st, egui::StrokeKind::Inside);
            painter.line_segment([Pos2::new(top.min.x, top.center().y), Pos2::new(top.min.x, c.y + u * 0.62)], st);
            painter.line_segment([Pos2::new(top.max.x, top.center().y), Pos2::new(top.max.x, c.y + u * 0.62)], st);
            painter.line_segment([Pos2::new(top.min.x, c.y + u * 0.08), Pos2::new(top.max.x, c.y + u * 0.08)], thin);
            painter.line_segment([Pos2::new(top.min.x, c.y + u * 0.62), Pos2::new(top.max.x, c.y + u * 0.62)], st);
        }
        SymbolIcon::Router => {
            // Classic network router circle with 4 opposing directional arrows
            painter.circle_stroke(c, u * 0.84, st);
            painter.line_segment([Pos2::new(c.x - u * 0.52, c.y), Pos2::new(c.x + u * 0.52, c.y)], thin);
            painter.line_segment([Pos2::new(c.x, c.y - u * 0.52), Pos2::new(c.x, c.y + u * 0.52)], thin);
            painter.circle_filled(c, (u * 0.16).max(1.8), white);
            for (dx, dy) in [(0.52, 0.0), (-0.52, 0.0), (0.0, 0.52), (0.0, -0.52)] {
                painter.circle_filled(Pos2::new(c.x + u * dx, c.y + u * dy), (u * 0.12).max(1.4), white);
            }
        }
        SymbolIcon::Switch => {
            // Network switch box with bidirectional arrows & 4 port dots
            let r = Rect::from_center_size(c, Vec2::new(u * 1.66, u * 1.06));
            painter.rect_stroke(r, 2.5, st, egui::StrokeKind::Inside);
            painter.line_segment([Pos2::new(c.x - u * 0.52, c.y - u * 0.18), Pos2::new(c.x + u * 0.52, c.y - u * 0.18)], thin);
            painter.line_segment([Pos2::new(c.x - u * 0.52, c.y + u * 0.18), Pos2::new(c.x + u * 0.52, c.y + u * 0.18)], thin);
            for dx in [-0.48, -0.16, 0.16, 0.48] {
                painter.circle_filled(Pos2::new(c.x + u * dx, r.max.y - u * 0.18), (u * 0.09).max(1.3), white);
            }
        }
        SymbolIcon::Firewall => {
            // Brick wall grid
            let r = Rect::from_center_size(c, Vec2::new(u * 1.62, u * 1.32));
            painter.rect_stroke(r, 2.0, st, egui::StrokeKind::Inside);
            let y1 = r.min.y + r.height() / 3.0;
            let y2 = r.min.y + r.height() * 2.0 / 3.0;
            painter.line_segment([Pos2::new(r.min.x, y1), Pos2::new(r.max.x, y1)], thin);
            painter.line_segment([Pos2::new(r.min.x, y2), Pos2::new(r.max.x, y2)], thin);
            painter.line_segment([Pos2::new(c.x, r.min.y), Pos2::new(c.x, y1)], thin);
            painter.line_segment([Pos2::new(r.min.x + r.width() * 0.33, y1), Pos2::new(r.min.x + r.width() * 0.33, y2)], thin);
            painter.line_segment([Pos2::new(r.min.x + r.width() * 0.67, y1), Pos2::new(r.min.x + r.width() * 0.67, y2)], thin);
            painter.line_segment([Pos2::new(c.x, y2), Pos2::new(c.x, r.max.y)], thin);
        }
        SymbolIcon::Dns => {
            // Domain hierarchy tree (root -> 2 child resolvers)
            let root = Pos2::new(c.x, c.y - u * 0.56);
            let left = Pos2::new(c.x - u * 0.54, c.y + u * 0.48);
            let right = Pos2::new(c.x + u * 0.54, c.y + u * 0.48);
            painter.line_segment([root, left], thin);
            painter.line_segment([root, right], thin);
            painter.line_segment([left, right], thin);
            for p in [root, left, right] {
                painter.circle_filled(p, (u * 0.24).max(2.0), white);
            }
        }
        SymbolIcon::Vpn => {
            // Shield outline + keyhole lock center
            let shield = vec![
                Pos2::new(c.x, c.y - u * 0.86),
                Pos2::new(c.x + u * 0.72, c.y - u * 0.46),
                Pos2::new(c.x + u * 0.56, c.y + u * 0.36),
                Pos2::new(c.x, c.y + u * 0.86),
                Pos2::new(c.x - u * 0.56, c.y + u * 0.36),
                Pos2::new(c.x - u * 0.72, c.y - u * 0.46),
            ];
            painter.add(egui::Shape::closed_line(shield, st));
            painter.circle_filled(Pos2::new(c.x, c.y - u * 0.06), (u * 0.18).max(1.8), white);
            painter.line_segment([Pos2::new(c.x, c.y + u * 0.08), Pos2::new(c.x, c.y + u * 0.38)], thin);
        }
        SymbolIcon::MessageQueue => {
            // Horizontal queue tube with 3 message slots
            let r = Rect::from_center_size(c, Vec2::new(u * 1.66, u * 0.96));
            painter.rect_stroke(r, 3.0, st, egui::StrokeKind::Inside);
            for dx in [-0.36, 0.0, 0.36] {
                painter.line_segment(
                    [Pos2::new(c.x + u * dx, r.min.y + u * 0.18), Pos2::new(c.x + u * dx, r.max.y - u * 0.18)],
                    thin,
                );
            }
        }
        SymbolIcon::Cache => {
            // High-speed lightning bolt
            let bolt = vec![
                Pos2::new(c.x + u * 0.18, c.y - u * 0.84),
                Pos2::new(c.x - u * 0.44, c.y + u * 0.06),
                Pos2::new(c.x + u * 0.04, c.y + u * 0.06),
                Pos2::new(c.x - u * 0.18, c.y + u * 0.84),
                Pos2::new(c.x + u * 0.44, c.y - u * 0.06),
                Pos2::new(c.x - u * 0.04, c.y - u * 0.06),
            ];
            painter.add(egui::Shape::closed_line(bolt, st));
        }
        SymbolIcon::Microservice => {
            // Hexagon service cube with center dot
            let mut hex = Vec::with_capacity(6);
            for i in 0..6 {
                let a = (i as f32) * std::f32::consts::FRAC_PI_3 - std::f32::consts::FRAC_PI_6;
                hex.push(Pos2::new(c.x + a.cos() * u * 0.82, c.y + a.sin() * u * 0.82));
            }
            painter.add(egui::Shape::closed_line(hex, st));
            painter.circle_filled(c, (u * 0.24).max(2.0), white);
        }
        SymbolIcon::Browser => {
            // Browser window frame with titlebar & 3 window dots
            let r = Rect::from_center_size(c, Vec2::new(u * 1.64, u * 1.32));
            painter.rect_stroke(r, 2.5, st, egui::StrokeKind::Inside);
            let bar_y = r.min.y + u * 0.38;
            painter.line_segment([Pos2::new(r.min.x, bar_y), Pos2::new(r.max.x, bar_y)], thin);
            for i in 0..3 {
                painter.circle_filled(
                    Pos2::new(r.min.x + u * (0.24 + i as f32 * 0.24), r.min.y + u * 0.19),
                    (u * 0.08).max(1.2),
                    white,
                );
            }
        }
        SymbolIcon::MobileApp => {
            // Smartphone outline with home bar
            let r = Rect::from_center_size(c, Vec2::new(u * 1.02, u * 1.66));
            painter.rect_stroke(r, 3.0, st, egui::StrokeKind::Inside);
            painter.line_segment(
                [Pos2::new(c.x - u * 0.22, r.max.y - u * 0.22), Pos2::new(c.x + u * 0.22, r.max.y - u * 0.22)],
                thin,
            );
        }
        SymbolIcon::VsCode => {
            // VS Code iconic ribbon / folded chevron
            let right_bar_top = Pos2::new(c.x + u * 0.56, c.y - u * 0.78);
            let right_bar_bot = Pos2::new(c.x + u * 0.56, c.y + u * 0.78);
            let left_top = Pos2::new(c.x - u * 0.66, c.y - u * 0.36);
            let left_bot = Pos2::new(c.x - u * 0.66, c.y + u * 0.36);
            painter.line_segment([right_bar_top, right_bar_bot], st);
            painter.line_segment([right_bar_top, left_bot], st);
            painter.line_segment([right_bar_bot, left_top], st);
            painter.line_segment([left_top, Pos2::new(c.x - u * 0.28, c.y)], thin);
            painter.line_segment([left_bot, Pos2::new(c.x - u * 0.28, c.y)], thin);
        }
        SymbolIcon::Ide => {
            // Code editor frame with </> brackets
            let r = Rect::from_center_size(c, Vec2::new(u * 1.64, u * 1.32));
            painter.rect_stroke(r, 2.5, st, egui::StrokeKind::Inside);
            painter.line_segment([Pos2::new(c.x - u * 0.28, c.y - u * 0.28), Pos2::new(c.x - u * 0.54, c.y)], thin);
            painter.line_segment([Pos2::new(c.x - u * 0.54, c.y), Pos2::new(c.x - u * 0.28, c.y + u * 0.28)], thin);
            painter.line_segment([Pos2::new(c.x + u * 0.28, c.y - u * 0.28), Pos2::new(c.x + u * 0.54, c.y)], thin);
            painter.line_segment([Pos2::new(c.x + u * 0.54, c.y), Pos2::new(c.x + u * 0.28, c.y + u * 0.28)], thin);
            painter.line_segment([Pos2::new(c.x + u * 0.08, c.y - u * 0.32), Pos2::new(c.x - u * 0.08, c.y + u * 0.32)], thin);
        }
        SymbolIcon::Postman => {
            // Postman circle + diagonal launch vector
            painter.circle_stroke(c, u * 0.80, st);
            let tail = Pos2::new(c.x - u * 0.42, c.y + u * 0.42);
            let nose = Pos2::new(c.x + u * 0.44, c.y - u * 0.44);
            painter.line_segment([tail, nose], st);
            painter.line_segment([nose, Pos2::new(nose.x - u * 0.38, nose.y + u * 0.08)], thin);
            painter.line_segment([nose, Pos2::new(nose.x - u * 0.08, nose.y + u * 0.38)], thin);
            painter.circle_filled(c, (u * 0.16).max(1.8), white);
        }
        SymbolIcon::GitHub => {
            // Octocat-style rounded head with two cat ears
            let head_c = Pos2::new(c.x, c.y + u * 0.10);
            painter.circle_stroke(head_c, u * 0.62, st);
            painter.line_segment([Pos2::new(c.x - u * 0.46, c.y - u * 0.32), Pos2::new(c.x - u * 0.56, c.y - u * 0.74)], st);
            painter.line_segment([Pos2::new(c.x - u * 0.56, c.y - u * 0.74), Pos2::new(c.x - u * 0.18, c.y - u * 0.50)], st);
            painter.line_segment([Pos2::new(c.x + u * 0.46, c.y - u * 0.32), Pos2::new(c.x + u * 0.56, c.y - u * 0.74)], st);
            painter.line_segment([Pos2::new(c.x + u * 0.56, c.y - u * 0.74), Pos2::new(c.x + u * 0.18, c.y - u * 0.50)], st);
            painter.circle_filled(Pos2::new(c.x - u * 0.22, c.y + u * 0.06), (u * 0.11).max(1.5), white);
            painter.circle_filled(Pos2::new(c.x + u * 0.22, c.y + u * 0.06), (u * 0.11).max(1.5), white);
        }
        SymbolIcon::GitLab => {
            // Geometric tanuki fox silhouette
            let fox = vec![
                Pos2::new(c.x, c.y + u * 0.78),
                Pos2::new(c.x - u * 0.78, c.y + u * 0.10),
                Pos2::new(c.x - u * 0.52, c.y - u * 0.74),
                Pos2::new(c.x - u * 0.22, c.y - u * 0.12),
                Pos2::new(c.x + u * 0.22, c.y - u * 0.12),
                Pos2::new(c.x + u * 0.52, c.y - u * 0.74),
                Pos2::new(c.x + u * 0.78, c.y + u * 0.10),
            ];
            painter.add(egui::Shape::closed_line(fox, st));
        }
        SymbolIcon::Jenkins => {
            // Build gear ring + bowtie center
            painter.circle_stroke(c, u * 0.78, st);
            let bow = vec![
                Pos2::new(c.x - u * 0.44, c.y - u * 0.26),
                Pos2::new(c.x, c.y),
                Pos2::new(c.x - u * 0.44, c.y + u * 0.26),
            ];
            let bow2 = vec![
                Pos2::new(c.x + u * 0.44, c.y - u * 0.26),
                Pos2::new(c.x, c.y),
                Pos2::new(c.x + u * 0.44, c.y + u * 0.26),
            ];
            painter.add(egui::Shape::closed_line(bow, thin));
            painter.add(egui::Shape::closed_line(bow2, thin));
        }
        SymbolIcon::Terraform => {
            // Signature 3 isometric stacked blocks
            let b1 = vec![
                Pos2::new(c.x - u * 0.68, c.y - u * 0.66),
                Pos2::new(c.x - u * 0.12, c.y - u * 0.34),
                Pos2::new(c.x - u * 0.12, c.y + u * 0.22),
                Pos2::new(c.x - u * 0.68, c.y - u * 0.10),
            ];
            let b2 = vec![
                Pos2::new(c.x + u * 0.04, c.y - u * 0.30),
                Pos2::new(c.x + u * 0.64, c.y - u * 0.62),
                Pos2::new(c.x + u * 0.64, c.y - u * 0.06),
                Pos2::new(c.x + u * 0.04, c.y + u * 0.26),
            ];
            let b3 = vec![
                Pos2::new(c.x - u * 0.12, c.y + u * 0.30),
                Pos2::new(c.x + u * 0.44, c.y + u * 0.62),
                Pos2::new(c.x + u * 0.44, c.y + u * 0.06),
                Pos2::new(c.x - u * 0.12, c.y - u * 0.26),
            ];
            painter.add(egui::Shape::closed_line(b1, thin));
            painter.add(egui::Shape::closed_line(b2, thin));
            painter.add(egui::Shape::closed_line(b3, thin));
        }
        SymbolIcon::Ansible => {
            // Circle + bold A slash
            painter.circle_stroke(c, u * 0.82, st);
            painter.line_segment([Pos2::new(c.x - u * 0.38, c.y + u * 0.48), Pos2::new(c.x + u * 0.02, c.y - u * 0.52)], st);
            painter.line_segment([Pos2::new(c.x + u * 0.02, c.y - u * 0.52), Pos2::new(c.x + u * 0.40, c.y + u * 0.48)], st);
            painter.line_segment([Pos2::new(c.x - u * 0.22, c.y + u * 0.12), Pos2::new(c.x + u * 0.40, c.y + u * 0.48)], thin);
        }
        SymbolIcon::Grafana => {
            // Gauge arc + rising telemetry bars
            painter.circle_stroke(c, u * 0.78, st);
            painter.line_segment([Pos2::new(c.x - u * 0.36, c.y + u * 0.34), Pos2::new(c.x - u * 0.36, c.y + u * 0.02)], st);
            painter.line_segment([Pos2::new(c.x, c.y + u * 0.34), Pos2::new(c.x, c.y - u * 0.28)], st);
            painter.line_segment([Pos2::new(c.x + u * 0.36, c.y + u * 0.34), Pos2::new(c.x + u * 0.36, c.y - u * 0.12)], st);
        }
        SymbolIcon::Prometheus => {
            // Flame over pedestal bars
            let flame = vec![
                Pos2::new(c.x, c.y - u * 0.80),
                Pos2::new(c.x + u * 0.44, c.y - u * 0.10),
                Pos2::new(c.x + u * 0.32, c.y + u * 0.28),
                Pos2::new(c.x - u * 0.32, c.y + u * 0.28),
                Pos2::new(c.x - u * 0.44, c.y - u * 0.10),
            ];
            painter.add(egui::Shape::closed_line(flame, st));
            painter.line_segment([Pos2::new(c.x - u * 0.52, c.y + u * 0.52), Pos2::new(c.x + u * 0.52, c.y + u * 0.52)], st);
            painter.line_segment([Pos2::new(c.x - u * 0.30, c.y + u * 0.76), Pos2::new(c.x + u * 0.30, c.y + u * 0.76)], thin);
        }
        SymbolIcon::Elasticsearch => {
            // 3 stacked horizontal search bands inside circle
            painter.circle_stroke(c, u * 0.82, st);
            for dy in [-0.32, 0.0, 0.32] {
                painter.line_segment([Pos2::new(c.x - u * 0.54, c.y + u * dy), Pos2::new(c.x + u * 0.54, c.y + u * dy)], st);
            }
        }
        SymbolIcon::RabbitMq => {
            // Rabbit ears + message box body
            let body = Rect::from_center_size(Pos2::new(c.x, c.y + u * 0.28), Vec2::new(u * 1.40, u * 0.96));
            painter.rect_stroke(body, 2.0, st, egui::StrokeKind::Inside);
            painter.line_segment([Pos2::new(body.min.x + u * 0.20, body.min.y), Pos2::new(body.min.x + u * 0.20, c.y - u * 0.74)], st);
            painter.line_segment([Pos2::new(body.min.x + u * 0.56, body.min.y), Pos2::new(body.min.x + u * 0.56, c.y - u * 0.74)], st);
            painter.circle_filled(Pos2::new(body.max.x - u * 0.30, body.center().y), (u * 0.14).max(1.6), white);
        }
        SymbolIcon::ZooKeeper => {
            // 3-node quorum triangle with center leader dot
            let p0 = Pos2::new(c.x, c.y - u * 0.68);
            let p1 = Pos2::new(c.x - u * 0.66, c.y + u * 0.50);
            let p2 = Pos2::new(c.x + u * 0.66, c.y + u * 0.50);
            painter.add(egui::Shape::closed_line(vec![p0, p1, p2], thin));
            for p in [p0, p1, p2] {
                painter.circle_filled(p, (u * 0.22).max(2.0), white);
            }
            painter.circle_stroke(c + Vec2::new(0.0, u * 0.10), u * 0.24, thin);
        }
        SymbolIcon::Confluent => {
            // Concentric C-arc + 3 streaming orbital nodes
            painter.circle_stroke(c, u * 0.66, st);
            painter.circle_stroke(c, u * 0.30, thin);
            for (dx, dy) in [(0.66, 0.0), (-0.46, -0.46), (-0.46, 0.46)] {
                painter.circle_filled(Pos2::new(c.x + u * dx, c.y + u * dy), (u * 0.16).max(1.8), white);
            }
        }
        SymbolIcon::OpenShift => {
            // OpenShift split ring emblem
            painter.circle_stroke(c, u * 0.74, st);
            painter.circle_stroke(c, u * 0.38, thin);
            painter.line_segment([Pos2::new(c.x - u * 0.80, c.y - u * 0.24), Pos2::new(c.x + u * 0.80, c.y + u * 0.24)], st);
        }
        SymbolIcon::OpenTelemetry => {
            // OTel telescope / 3-signal collector prism
            painter.line_segment([Pos2::new(c.x - u * 0.62, c.y + u * 0.44), Pos2::new(c.x + u * 0.52, c.y - u * 0.56)], st);
            painter.circle_stroke(Pos2::new(c.x - u * 0.48, c.y + u * 0.36), u * 0.28, st);
            painter.circle_filled(Pos2::new(c.x + u * 0.52, c.y - u * 0.56), (u * 0.18).max(1.8), white);
            painter.line_segment([Pos2::new(c.x + u * 0.12, c.y + u * 0.54), Pos2::new(c.x + u * 0.66, c.y + u * 0.54)], thin);
        }
        SymbolIcon::Logstash => {
            // L-shaped ingest funnel + horizontal output bar
            let l = vec![
                Pos2::new(c.x - u * 0.54, c.y - u * 0.72),
                Pos2::new(c.x - u * 0.08, c.y - u * 0.72),
                Pos2::new(c.x - u * 0.08, c.y + u * 0.68),
                Pos2::new(c.x - u * 0.54, c.y + u * 0.24),
            ];
            painter.add(egui::Shape::closed_line(l, st));
            let bar = Rect::from_min_max(Pos2::new(c.x + u * 0.06, c.y + u * 0.12), Pos2::new(c.x + u * 0.68, c.y + u * 0.68));
            painter.rect_stroke(bar, 1.5, st, egui::StrokeKind::Inside);
        }
        SymbolIcon::Kibana => {
            // Kibana K-wedge + lower arc slice
            painter.line_segment([Pos2::new(c.x - u * 0.46, c.y - u * 0.72), Pos2::new(c.x - u * 0.46, c.y + u * 0.72)], st);
            painter.line_segment([Pos2::new(c.x - u * 0.46, c.y - u * 0.72), Pos2::new(c.x + u * 0.56, c.y - u * 0.72)], st);
            painter.line_segment([Pos2::new(c.x + u * 0.56, c.y - u * 0.72), Pos2::new(c.x - u * 0.46, c.y + u * 0.20)], st);
            painter.line_segment([Pos2::new(c.x - u * 0.08, c.y - u * 0.08), Pos2::new(c.x + u * 0.56, c.y + u * 0.72)], st);
            painter.line_segment([Pos2::new(c.x - u * 0.46, c.y + u * 0.72), Pos2::new(c.x + u * 0.56, c.y + u * 0.72)], thin);
        }
        SymbolIcon::Debezium => {
            // CDC database log-tailing arrow
            painter.circle_stroke(Pos2::new(c.x - u * 0.24, c.y), u * 0.52, st);
            painter.line_segment([Pos2::new(c.x + u * 0.16, c.y), Pos2::new(c.x + u * 0.74, c.y)], st);
            painter.line_segment([Pos2::new(c.x + u * 0.48, c.y - u * 0.28), Pos2::new(c.x + u * 0.74, c.y)], st);
            painter.line_segment([Pos2::new(c.x + u * 0.48, c.y + u * 0.28), Pos2::new(c.x + u * 0.74, c.y)], st);
            painter.circle_filled(Pos2::new(c.x - u * 0.24, c.y), (u * 0.18).max(1.8), white);
        }
        SymbolIcon::ApacheSpark => {
            // 5-point Spark star emblem
            let mut pts = Vec::with_capacity(10);
            for i in 0..10 {
                let ang = -std::f32::consts::FRAC_PI_2 + i as f32 * std::f32::consts::TAU / 10.0;
                let r = if i % 2 == 0 { u * 0.80 } else { u * 0.34 };
                pts.push(Pos2::new(c.x + ang.cos() * r, c.y + ang.sin() * r));
            }
            painter.add(egui::Shape::closed_line(pts, st));
        }
        SymbolIcon::Snowflake => {
            // 6-axis crystal snowflake
            for i in 0..3 {
                let a = i as f32 * std::f32::consts::FRAC_PI_3;
                let dx = a.cos() * u * 0.78;
                let dy = a.sin() * u * 0.78;
                painter.line_segment([Pos2::new(c.x - dx, c.y - dy), Pos2::new(c.x + dx, c.y + dy)], st);
            }
            painter.circle_stroke(c, u * 0.28, thin);
        }
        SymbolIcon::Airflow => {
            // 4-blade pinwheel DAG emblem
            for i in 0..4 {
                let a = i as f32 * std::f32::consts::FRAC_PI_2;
                let tip = Pos2::new(c.x + a.cos() * u * 0.76, c.y + a.sin() * u * 0.76);
                let wing = Pos2::new(c.x + (a + 0.55).cos() * u * 0.46, c.y + (a + 0.55).sin() * u * 0.46);
                painter.add(egui::Shape::closed_line(vec![c, tip, wing], thin));
            }
            painter.circle_filled(c, (u * 0.16).max(1.8), white);
        }
        SymbolIcon::Dbt => {
            // dbt 4-node bowtie/diamond transform mark
            let pts = vec![
                Pos2::new(c.x - u * 0.64, c.y - u * 0.56),
                Pos2::new(c.x + u * 0.64, c.y + u * 0.56),
                Pos2::new(c.x + u * 0.64, c.y - u * 0.56),
                Pos2::new(c.x - u * 0.64, c.y + u * 0.56),
            ];
            painter.add(egui::Shape::closed_line(pts, st));
            painter.circle_filled(c, (u * 0.16).max(1.8), white);
        }
        SymbolIcon::Istio => {
            // Istio twin sailboat sails + hull
            let left_sail = vec![
                Pos2::new(c.x - u * 0.10, c.y - u * 0.76),
                Pos2::new(c.x - u * 0.10, c.y + u * 0.36),
                Pos2::new(c.x - u * 0.64, c.y + u * 0.36),
            ];
            let right_sail = vec![
                Pos2::new(c.x + u * 0.08, c.y - u * 0.52),
                Pos2::new(c.x + u * 0.64, c.y + u * 0.36),
                Pos2::new(c.x + u * 0.08, c.y + u * 0.36),
            ];
            painter.add(egui::Shape::closed_line(left_sail, thin));
            painter.add(egui::Shape::closed_line(right_sail, thin));
            painter.line_segment([Pos2::new(c.x - u * 0.68, c.y + u * 0.60), Pos2::new(c.x + u * 0.68, c.y + u * 0.60)], st);
        }
        SymbolIcon::GraphQl => {
            // GraphQL hexagon + inscribed triangle + 6 vertex dots
            let mut hex = Vec::with_capacity(6);
            for i in 0..6 {
                let a = -std::f32::consts::FRAC_PI_2 + i as f32 * std::f32::consts::FRAC_PI_3;
                hex.push(Pos2::new(c.x + a.cos() * u * 0.72, c.y + a.sin() * u * 0.72));
            }
            painter.add(egui::Shape::closed_line(hex.clone(), thin));
            painter.add(egui::Shape::closed_line(vec![hex[0], hex[2], hex[4]], thin));
            for p in &hex {
                painter.circle_filled(*p, (u * 0.14).max(1.6), white);
            }
        }
        SymbolIcon::Keycloak => {
            // Identity shield + keyhole mark
            let sh = vec![
                Pos2::new(c.x, c.y - u * 0.76),
                Pos2::new(c.x + u * 0.64, c.y - u * 0.38),
                Pos2::new(c.x + u * 0.52, c.y + u * 0.34),
                Pos2::new(c.x, c.y + u * 0.76),
                Pos2::new(c.x - u * 0.52, c.y + u * 0.34),
                Pos2::new(c.x - u * 0.64, c.y - u * 0.38),
            ];
            painter.add(egui::Shape::closed_line(sh, st));
            painter.circle_filled(Pos2::new(c.x, c.y - u * 0.10), (u * 0.18).max(1.8), white);
            painter.line_segment([Pos2::new(c.x, c.y + u * 0.06), Pos2::new(c.x, c.y + u * 0.40)], st);
        }
        SymbolIcon::Jira => {
            // Stacked upward-right chevrons
            for off in [-0.22, 0.22] {
                let p0 = Pos2::new(c.x - u * 0.42 + u * off, c.y - u * 0.12 - u * off);
                let p1 = Pos2::new(c.x + u * 0.26 + u * off, c.y - u * 0.12 - u * off);
                let p2 = Pos2::new(c.x + u * 0.26 + u * off, c.y + u * 0.56 - u * off);
                painter.line_segment([p0, p1], st);
                painter.line_segment([p1, p2], st);
            }
        }
        SymbolIcon::Slack => {
            // Iconic # hash grid
            for off in [-0.30, 0.30] {
                painter.line_segment([Pos2::new(c.x + u * off, c.y - u * 0.70), Pos2::new(c.x + u * off, c.y + u * 0.70)], st);
                painter.line_segment([Pos2::new(c.x - u * 0.70, c.y + u * off), Pos2::new(c.x + u * 0.70, c.y + u * off)], st);
            }
        }
        SymbolIcon::Figma => {
            // Iconic 5-circle Figma grid (3 left, 2 right)
            let r = (u * 0.28).max(2.2);
            for (dx, dy) in [(-0.28, -0.56), (0.28, -0.56), (-0.28, 0.0), (0.28, 0.0), (-0.28, 0.56)] {
                painter.circle_stroke(Pos2::new(c.x + u * dx, c.y + u * dy), r, thin);
            }
        }
        SymbolIcon::Swagger => {
            // OpenAPI { ... } curly braces + 3 dots
            painter.line_segment([Pos2::new(c.x - u * 0.40, c.y - u * 0.64), Pos2::new(c.x - u * 0.64, c.y)], st);
            painter.line_segment([Pos2::new(c.x - u * 0.64, c.y), Pos2::new(c.x - u * 0.40, c.y + u * 0.64)], st);
            painter.line_segment([Pos2::new(c.x + u * 0.40, c.y - u * 0.64), Pos2::new(c.x + u * 0.64, c.y)], st);
            painter.line_segment([Pos2::new(c.x + u * 0.64, c.y), Pos2::new(c.x + u * 0.40, c.y + u * 0.64)], st);
            for dx in [-0.24, 0.0, 0.24] {
                painter.circle_filled(Pos2::new(c.x + u * dx, c.y), (u * 0.10).max(1.5), white);
            }
        }
        SymbolIcon::AwsBedrock
        | SymbolIcon::AwsSageMaker
        | SymbolIcon::AwsRekognition
        | SymbolIcon::AwsTextract
        | SymbolIcon::AwsPolly
        | SymbolIcon::AwsQ
        | SymbolIcon::AzureOpenAi
        | SymbolIcon::AzureAiSearch
        | SymbolIcon::AiModel => {
            let star = vec![
                Pos2::new(c.x, c.y - u * 0.88),
                Pos2::new(c.x + u * 0.26, c.y - u * 0.26),
                Pos2::new(c.x + u * 0.88, c.y),
                Pos2::new(c.x + u * 0.26, c.y + u * 0.26),
                Pos2::new(c.x, c.y + u * 0.88),
                Pos2::new(c.x - u * 0.26, c.y + u * 0.26),
                Pos2::new(c.x - u * 0.88, c.y),
                Pos2::new(c.x - u * 0.26, c.y - u * 0.26),
            ];
            painter.add(egui::Shape::closed_line(star, st));
            painter.circle_filled(c, (u * 0.24).max(2.0), white);
        }
        SymbolIcon::MsTeams => {
            // Iconic MS Teams: bold "T" badge on left + two teammate silhouettes on right
            let t_box = Rect::from_center_size(
                Pos2::new(c.x - u * 0.34, c.y + u * 0.04),
                Vec2::new(u * 0.96, u * 0.96),
            );
            painter.rect_stroke(t_box, (u * 0.14).max(1.5), st, egui::StrokeKind::Inside);
            // Bold T inside box
            painter.line_segment(
                [Pos2::new(t_box.center().x - u * 0.28, t_box.center().y - u * 0.24), Pos2::new(t_box.center().x + u * 0.28, t_box.center().y - u * 0.24)],
                st,
            );
            painter.line_segment(
                [Pos2::new(t_box.center().x, t_box.center().y - u * 0.24), Pos2::new(t_box.center().x, t_box.center().y + u * 0.30)],
                st,
            );
            // Primary teammate head + body on upper-right
            painter.circle_filled(Pos2::new(c.x + u * 0.38, c.y - u * 0.44), (u * 0.23).max(2.0), white);
            let p1_body = Rect::from_min_max(
                Pos2::new(c.x + u * 0.14, c.y - u * 0.12),
                Pos2::new(c.x + u * 0.72, c.y + u * 0.56),
            );
            painter.rect_stroke(p1_body, (u * 0.18).max(1.5), thin, egui::StrokeKind::Inside);
            // Secondary teammate head on far right
            painter.circle_stroke(Pos2::new(c.x + u * 0.74, c.y - u * 0.28), (u * 0.15).max(1.6), thin);
        }
        SymbolIcon::MsOutlook => {
            // Envelope body + V flap + O accent
            let env = Rect::from_center_size(Pos2::new(c.x, c.y + u * 0.06), Vec2::new(u * 1.56, u * 1.12));
            painter.rect_stroke(env, 2.0, st, egui::StrokeKind::Inside);
            painter.line_segment([env.left_top(), Pos2::new(c.x, env.center().y + u * 0.06)], st);
            painter.line_segment([env.right_top(), Pos2::new(c.x, env.center().y + u * 0.06)], st);
            painter.line_segment([Pos2::new(env.min.x + u * 0.10, env.max.y), Pos2::new(c.x - u * 0.22, env.center().y)], thin);
            painter.line_segment([Pos2::new(env.max.x - u * 0.10, env.max.y), Pos2::new(c.x + u * 0.22, env.center().y)], thin);
        }
        SymbolIcon::MsSharePoint => {
            // Iconic 3-circle cluster
            painter.circle_stroke(Pos2::new(c.x - u * 0.22, c.y - u * 0.28), u * 0.42, st);
            painter.circle_stroke(Pos2::new(c.x + u * 0.36, c.y + u * 0.04), u * 0.34, st);
            painter.circle_stroke(Pos2::new(c.x - u * 0.14, c.y + u * 0.40), u * 0.28, thin);
            painter.circle_filled(Pos2::new(c.x - u * 0.22, c.y - u * 0.28), (u * 0.13).max(1.5), white);
        }
        SymbolIcon::MsOneDrive => {
            // Twin layered cloud silhouette
            let base = Rect::from_center_size(Pos2::new(c.x, c.y + u * 0.22), Vec2::new(u * 1.56, u * 0.62));
            painter.rect_stroke(base, u * 0.30, st, egui::StrokeKind::Inside);
            painter.circle_stroke(Pos2::new(c.x - u * 0.24, c.y - u * 0.10), u * 0.38, st);
            painter.circle_stroke(Pos2::new(c.x + u * 0.28, c.y - u * 0.02), u * 0.30, thin);
        }
        SymbolIcon::MsExcel => {
            // Bold X on left + spreadsheet grid on right
            painter.line_segment([Pos2::new(c.x - u * 0.74, c.y - u * 0.56), Pos2::new(c.x - u * 0.08, c.y + u * 0.56)], st);
            painter.line_segment([Pos2::new(c.x - u * 0.08, c.y - u * 0.56), Pos2::new(c.x - u * 0.74, c.y + u * 0.56)], st);
            let grid = Rect::from_min_max(Pos2::new(c.x + u * 0.10, c.y - u * 0.56), Pos2::new(c.x + u * 0.78, c.y + u * 0.56));
            painter.rect_stroke(grid, 1.5, thin, egui::StrokeKind::Inside);
            painter.line_segment([Pos2::new(grid.min.x, c.y - u * 0.18), Pos2::new(grid.max.x, c.y - u * 0.18)], thin);
            painter.line_segment([Pos2::new(grid.min.x, c.y + u * 0.18), Pos2::new(grid.max.x, c.y + u * 0.18)], thin);
            painter.line_segment([Pos2::new(grid.center().x, grid.min.y), Pos2::new(grid.center().x, grid.max.y)], thin);
        }
        SymbolIcon::MsWord => {
            // Bold W on left + document lines on right
            let w_pts = vec![
                Pos2::new(c.x - u * 0.78, c.y - u * 0.54),
                Pos2::new(c.x - u * 0.58, c.y + u * 0.54),
                Pos2::new(c.x - u * 0.36, c.y - u * 0.08),
                Pos2::new(c.x - u * 0.14, c.y + u * 0.54),
                Pos2::new(c.x + u * 0.04, c.y - u * 0.54),
            ];
            for seg in w_pts.windows(2) {
                painter.line_segment([seg[0], seg[1]], st);
            }
            for dy in [-0.42_f32, -0.14, 0.14, 0.42] {
                painter.line_segment([Pos2::new(c.x + u * 0.22, c.y + u * dy), Pos2::new(c.x + u * 0.78, c.y + u * dy)], thin);
            }
        }
        SymbolIcon::MsPowerPoint => {
            // Pie chart circle with upper-right wedge cut
            painter.circle_stroke(c, u * 0.74, st);
            painter.line_segment([c, Pos2::new(c.x, c.y - u * 0.74)], st);
            painter.line_segment([c, Pos2::new(c.x + u * 0.74, c.y)], st);
            painter.circle_filled(Pos2::new(c.x + u * 0.28, c.y - u * 0.28), (u * 0.16).max(1.8), white);
        }
        SymbolIcon::MsPowerBi => {
            // 3 ascending analytics bar columns
            for (dx, h) in [(-0.46_f32, 0.56_f32), (0.0, 0.96), (0.46, 1.38)] {
                let bar = Rect::from_min_max(
                    Pos2::new(c.x + u * (dx - 0.16), c.y + u * 0.68 - u * h),
                    Pos2::new(c.x + u * (dx + 0.16), c.y + u * 0.68),
                );
                painter.rect_filled(bar, 1.5, white);
            }
        }
        SymbolIcon::MsPowerAutomate => {
            // Double right-pointing flow chevrons (>>)
            for off in [-0.34_f32, 0.20] {
                let top = Pos2::new(c.x + u * (off - 0.30), c.y - u * 0.62);
                let tip = Pos2::new(c.x + u * (off + 0.36), c.y);
                let bot = Pos2::new(c.x + u * (off - 0.30), c.y + u * 0.62);
                painter.line_segment([top, tip], st);
                painter.line_segment([tip, bot], st);
            }
        }
        SymbolIcon::MsDefender => {
            // Security shield outline + bold checkmark
            let sh = vec![
                Pos2::new(c.x, c.y - u * 0.84),
                Pos2::new(c.x + u * 0.68, c.y - u * 0.50),
                Pos2::new(c.x + u * 0.56, c.y + u * 0.30),
                Pos2::new(c.x, c.y + u * 0.84),
                Pos2::new(c.x - u * 0.56, c.y + u * 0.30),
                Pos2::new(c.x - u * 0.68, c.y - u * 0.50),
            ];
            painter.add(egui::Shape::closed_line(sh, st));
            painter.line_segment([Pos2::new(c.x - u * 0.30, c.y + u * 0.04), Pos2::new(c.x - u * 0.06, c.y + u * 0.30)], st);
            painter.line_segment([Pos2::new(c.x - u * 0.06, c.y + u * 0.30), Pos2::new(c.x + u * 0.36, c.y - u * 0.26)], st);
        }
        SymbolIcon::MsCopilot => {
            // Interlocking Copilot ribbon loops + center sparkle
            let l_loop = Rect::from_center_size(Pos2::new(c.x - u * 0.36, c.y), Vec2::new(u * 0.72, u * 0.92));
            let r_loop = Rect::from_center_size(Pos2::new(c.x + u * 0.36, c.y), Vec2::new(u * 0.72, u * 0.92));
            painter.rect_stroke(l_loop, u * 0.32, st, egui::StrokeKind::Inside);
            painter.rect_stroke(r_loop, u * 0.32, st, egui::StrokeKind::Inside);
            painter.circle_filled(c, (u * 0.18).max(2.0), white);
        }
        SymbolIcon::MsSqlServer => {
            // Stacked database cylinder rings with bold data bars
            let top = Rect::from_center_size(Pos2::new(c.x, c.y - u * 0.46), Vec2::new(u * 1.32, u * 0.42));
            painter.rect_stroke(top, u * 0.20, st, egui::StrokeKind::Inside);
            painter.line_segment([Pos2::new(top.min.x, top.center().y), Pos2::new(top.min.x, c.y + u * 0.56)], st);
            painter.line_segment([Pos2::new(top.max.x, top.center().y), Pos2::new(top.max.x, c.y + u * 0.56)], st);
            painter.line_segment([Pos2::new(top.min.x, c.y + u * 0.06), Pos2::new(top.max.x, c.y + u * 0.06)], thin);
            painter.line_segment([Pos2::new(top.min.x, c.y + u * 0.56), Pos2::new(top.max.x, c.y + u * 0.56)], st);
        }
        // --- Team, Human, Agile & AI Agents ---
        SymbolIcon::HumanLead => {
            // Person silhouette + 3-point crown above head
            let crown = vec![
                Pos2::new(c.x - u * 0.42, c.y - u * 0.50),
                Pos2::new(c.x - u * 0.34, c.y - u * 0.80),
                Pos2::new(c.x - u * 0.14, c.y - u * 0.62),
                Pos2::new(c.x, c.y - u * 0.86),
                Pos2::new(c.x + u * 0.14, c.y - u * 0.62),
                Pos2::new(c.x + u * 0.34, c.y - u * 0.80),
                Pos2::new(c.x + u * 0.42, c.y - u * 0.50),
            ];
            painter.add(egui::Shape::line(crown, thin));
            painter.circle_filled(Pos2::new(c.x, c.y - u * 0.16), (u * 0.30).max(2.0), white);
            let body = Rect::from_min_max(
                Pos2::new(c.x - u * 0.58, c.y + u * 0.24),
                Pos2::new(c.x + u * 0.58, c.y + u * 0.82),
            );
            painter.rect_filled(body, u * 0.28, white);
        }
        SymbolIcon::Developer => {
            // Bold code brackets < / >
            painter.line_segment([Pos2::new(c.x - u * 0.34, c.y - u * 0.42), Pos2::new(c.x - u * 0.72, c.y)], st);
            painter.line_segment([Pos2::new(c.x - u * 0.72, c.y), Pos2::new(c.x - u * 0.34, c.y + u * 0.42)], st);
            painter.line_segment([Pos2::new(c.x + u * 0.34, c.y - u * 0.42), Pos2::new(c.x + u * 0.72, c.y)], st);
            painter.line_segment([Pos2::new(c.x + u * 0.72, c.y), Pos2::new(c.x + u * 0.34, c.y + u * 0.42)], st);
            painter.line_segment([Pos2::new(c.x + u * 0.14, c.y - u * 0.52), Pos2::new(c.x - u * 0.14, c.y + u * 0.52)], st);
        }
        SymbolIcon::ProductOwner => {
            // Target rings + center bullseye dot (vision & ownership)
            painter.circle_stroke(c, u * 0.72, st);
            painter.circle_stroke(c, u * 0.40, thin);
            painter.circle_filled(c, (u * 0.18).max(2.0), white);
        }
        SymbolIcon::Stakeholder => {
            // Executive briefcase
            let handle = Rect::from_min_max(
                Pos2::new(c.x - u * 0.28, c.y - u * 0.68),
                Pos2::new(c.x + u * 0.28, c.y - u * 0.34),
            );
            painter.rect_stroke(handle, u * 0.12, st, egui::StrokeKind::Inside);
            let bag = Rect::from_min_max(
                Pos2::new(c.x - u * 0.72, c.y - u * 0.36),
                Pos2::new(c.x + u * 0.72, c.y + u * 0.64),
            );
            painter.rect_stroke(bag, u * 0.16, st, egui::StrokeKind::Inside);
            painter.line_segment([Pos2::new(c.x - u * 0.72, c.y + u * 0.08), Pos2::new(c.x + u * 0.72, c.y + u * 0.08)], thin);
            painter.rect_filled(Rect::from_center_size(Pos2::new(c.x, c.y + u * 0.08), Vec2::new(u * 0.26, u * 0.20)), 1.0, white);
        }
        SymbolIcon::Squad => {
            // 3-person cross-functional squad (left, right, center lead)
            for (dx, dy, r, bw) in [(-0.48_f32, 0.06_f32, 0.20_f32, 0.28_f32), (0.48, 0.06, 0.20, 0.28), (0.0, -0.10, 0.26, 0.38)] {
                let px = c.x + u * dx;
                let py = c.y + u * dy;
                painter.circle_filled(Pos2::new(px, py - u * 0.32), (u * r).max(1.8), white);
                let body = Rect::from_min_max(
                    Pos2::new(px - u * bw, py + u * 0.04),
                    Pos2::new(px + u * bw, py + u * 0.64),
                );
                painter.rect_filled(body, u * 0.20, white);
            }
        }
        SymbolIcon::HumanInLoop => {
            // Human silhouette framed inside a circular feedback loop with arrowheads
            painter.circle_stroke(c, u * 0.76, thin);
            // Arrow tip at top-right of loop
            painter.line_segment([Pos2::new(c.x + u * 0.50, c.y - u * 0.56), Pos2::new(c.x + u * 0.78, c.y - u * 0.42)], st);
            painter.line_segment([Pos2::new(c.x + u * 0.78, c.y - u * 0.42), Pos2::new(c.x + u * 0.60, c.y - u * 0.20)], st);
            painter.circle_filled(Pos2::new(c.x, c.y - u * 0.24), (u * 0.24).max(2.0), white);
            let body = Rect::from_min_max(
                Pos2::new(c.x - u * 0.42, c.y + u * 0.10),
                Pos2::new(c.x + u * 0.42, c.y + u * 0.52),
            );
            painter.rect_filled(body, u * 0.20, white);
        }
        SymbolIcon::Sprint => {
            // Agile circular sprint cycle + forward exit arrow at bottom
            let pts: Vec<Pos2> = (0..=14)
                .map(|i| {
                    let a = -std::f32::consts::FRAC_PI_2 + (i as f32 / 14.0) * std::f32::consts::PI * 1.55;
                    Pos2::new(c.x + a.cos() * u * 0.56, c.y - u * 0.08 + a.sin() * u * 0.56)
                })
                .collect();
            painter.add(egui::Shape::line(pts, st));
            // Arrowhead on loop top
            painter.line_segment([Pos2::new(c.x - u * 0.16, c.y - u * 0.76), Pos2::new(c.x + u * 0.06, c.y - u * 0.64)], st);
            painter.line_segment([Pos2::new(c.x - u * 0.16, c.y - u * 0.50), Pos2::new(c.x + u * 0.06, c.y - u * 0.64)], st);
            // Forward delivery arrow along bottom
            painter.line_segment([Pos2::new(c.x - u * 0.58, c.y + u * 0.64), Pos2::new(c.x + u * 0.66, c.y + u * 0.64)], st);
            painter.line_segment([Pos2::new(c.x + u * 0.44, c.y + u * 0.46), Pos2::new(c.x + u * 0.66, c.y + u * 0.64)], st);
            painter.line_segment([Pos2::new(c.x + u * 0.44, c.y + u * 0.82), Pos2::new(c.x + u * 0.66, c.y + u * 0.64)], st);
        }
        SymbolIcon::KanbanBoard => {
            // 3 vertical kanban columns of varying card stacks
            let board = Rect::from_center_size(c, Vec2::new(u * 1.48, u * 1.24));
            painter.rect_stroke(board, u * 0.12, st, egui::StrokeKind::Inside);
            for (dx, h) in [(-0.42_f32, 0.76_f32), (0.0, 0.50), (0.42, 0.64)] {
                let col = Rect::from_min_max(
                    Pos2::new(c.x + u * (dx - 0.14), c.y - u * 0.42),
                    Pos2::new(c.x + u * (dx + 0.14), c.y - u * 0.42 + u * h),
                );
                painter.rect_filled(col, 1.5, white);
            }
        }
        SymbolIcon::Backlog => {
            // Prioritized stacked bars with top priority dot
            for (idx, dy) in [-0.46_f32, 0.0, 0.46].iter().enumerate() {
                let row = Rect::from_min_max(
                    Pos2::new(c.x - u * 0.34, c.y + u * (dy - 0.12)),
                    Pos2::new(c.x + u * 0.70, c.y + u * (dy + 0.12)),
                );
                painter.rect_filled(
                    row,
                    1.5,
                    if idx == 0 {
                        white
                    } else {
                        Color32::from_rgba_unmultiplied(255, 255, 255, 190)
                    },
                );
                painter.circle_filled(Pos2::new(c.x - u * 0.56, c.y + u * dy), (u * 0.14).max(1.8), white);
            }
        }
        SymbolIcon::UserStory => {
            // Story index card with header stripe + checklist lines
            let card = Rect::from_center_size(c, Vec2::new(u * 1.28, u * 1.44));
            painter.rect_stroke(card, u * 0.14, st, egui::StrokeKind::Inside);
            painter.line_segment([Pos2::new(card.min.x, c.y - u * 0.30), Pos2::new(card.max.x, c.y - u * 0.30)], thin);
            painter.line_segment([Pos2::new(c.x - u * 0.40, c.y + u * 0.04), Pos2::new(c.x + u * 0.42, c.y + u * 0.04)], thin);
            painter.line_segment([Pos2::new(c.x - u * 0.40, c.y + u * 0.36), Pos2::new(c.x + u * 0.24, c.y + u * 0.36)], thin);
        }
        SymbolIcon::Standup => {
            // Speech bubble with 3 sync dots
            let bubble = Rect::from_min_max(
                Pos2::new(c.x - u * 0.72, c.y - u * 0.62),
                Pos2::new(c.x + u * 0.72, c.y + u * 0.32),
            );
            painter.rect_stroke(bubble, u * 0.22, st, egui::StrokeKind::Inside);
            painter.line_segment([Pos2::new(c.x - u * 0.28, c.y + u * 0.32), Pos2::new(c.x - u * 0.44, c.y + u * 0.70)], st);
            painter.line_segment([Pos2::new(c.x - u * 0.44, c.y + u * 0.70), Pos2::new(c.x + u * 0.04, c.y + u * 0.32)], st);
            for dx in [-0.34_f32, 0.0, 0.34] {
                painter.circle_filled(Pos2::new(c.x + u * dx, c.y - u * 0.15), (u * 0.12).max(1.6), white);
            }
        }
        SymbolIcon::Retrospective => {
            // Split board with + (went well) on left and check/spark on right
            let board = Rect::from_center_size(c, Vec2::new(u * 1.44, u * 1.18));
            painter.rect_stroke(board, u * 0.14, st, egui::StrokeKind::Inside);
            painter.line_segment([Pos2::new(c.x, board.min.y), Pos2::new(c.x, board.max.y)], thin);
            // Left "+"
            painter.line_segment([Pos2::new(c.x - u * 0.52, c.y), Pos2::new(c.x - u * 0.18, c.y)], st);
            painter.line_segment([Pos2::new(c.x - u * 0.35, c.y - u * 0.18), Pos2::new(c.x - u * 0.35, c.y + u * 0.18)], st);
            // Right "Δ" (delta/improve)
            let tri = vec![
                Pos2::new(c.x + u * 0.35, c.y - u * 0.20),
                Pos2::new(c.x + u * 0.54, c.y + u * 0.18),
                Pos2::new(c.x + u * 0.16, c.y + u * 0.18),
            ];
            painter.add(egui::Shape::closed_line(tri, thin));
        }
        SymbolIcon::AiAgent => {
            // Robot / autonomous agent head with antenna + glowing eyes
            painter.line_segment([Pos2::new(c.x, c.y - u * 0.76), Pos2::new(c.x, c.y - u * 0.42)], st);
            painter.circle_filled(Pos2::new(c.x, c.y - u * 0.80), (u * 0.14).max(1.8), white);
            let head = Rect::from_min_max(
                Pos2::new(c.x - u * 0.66, c.y - u * 0.42),
                Pos2::new(c.x + u * 0.66, c.y + u * 0.62),
            );
            painter.rect_stroke(head, u * 0.24, st, egui::StrokeKind::Inside);
            painter.circle_filled(Pos2::new(c.x - u * 0.26, c.y + u * 0.02), (u * 0.15).max(1.8), white);
            painter.circle_filled(Pos2::new(c.x + u * 0.26, c.y + u * 0.02), (u * 0.15).max(1.8), white);
            painter.line_segment([Pos2::new(c.x - u * 0.24, c.y + u * 0.36), Pos2::new(c.x + u * 0.24, c.y + u * 0.36)], thin);
        }
        SymbolIcon::MultiAgent => {
            // 3 interconnected agent nodes in a swarm mesh
            let p0 = Pos2::new(c.x, c.y - u * 0.56);
            let p1 = Pos2::new(c.x - u * 0.56, c.y + u * 0.44);
            let p2 = Pos2::new(c.x + u * 0.56, c.y + u * 0.44);
            painter.line_segment([p0, p1], thin);
            painter.line_segment([p1, p2], thin);
            painter.line_segment([p2, p0], thin);
            for p in [p0, p1, p2] {
                painter.circle_filled(p, (u * 0.26).max(2.2), white);
            }
            painter.circle_filled(
                Pos2::new(c.x, c.y + u * 0.10),
                (u * 0.12).max(1.5),
                Color32::from_rgba_unmultiplied(255, 255, 255, 190),
            );
        }
        SymbolIcon::Orchestrator => {
            // Central hub diamond radiating to 4 outer agent nodes
            let hub = vec![
                Pos2::new(c.x, c.y - u * 0.30),
                Pos2::new(c.x + u * 0.30, c.y),
                Pos2::new(c.x, c.y + u * 0.30),
                Pos2::new(c.x - u * 0.30, c.y),
            ];
            for (dx, dy) in [(-0.62_f32, -0.52_f32), (0.62, -0.52), (-0.62, 0.52), (0.62, 0.52)] {
                let p = Pos2::new(c.x + u * dx, c.y + u * dy);
                painter.line_segment([c, p], thin);
                painter.circle_filled(p, (u * 0.18).max(1.8), white);
            }
            painter.add(egui::Shape::convex_polygon(hub, white, Stroke::NONE));
        }
        SymbolIcon::AgentTool => {
            // MCP / Tool plug & gear-wrench emblem
            let plug = Rect::from_min_max(
                Pos2::new(c.x - u * 0.34, c.y - u * 0.24),
                Pos2::new(c.x + u * 0.34, c.y + u * 0.34),
            );
            painter.rect_filled(plug, u * 0.14, white);
            painter.line_segment([Pos2::new(c.x - u * 0.18, c.y - u * 0.68), Pos2::new(c.x - u * 0.18, c.y - u * 0.24)], st);
            painter.line_segment([Pos2::new(c.x + u * 0.18, c.y - u * 0.68), Pos2::new(c.x + u * 0.18, c.y - u * 0.24)], st);
            painter.line_segment([Pos2::new(c.x, c.y + u * 0.34), Pos2::new(c.x, c.y + u * 0.74)], st);
        }
        SymbolIcon::AgentMemory => {
            // Layered neural memory rings + central core node
            painter.circle_stroke(c, u * 0.68, st);
            painter.circle_stroke(c, u * 0.38, thin);
            painter.circle_filled(c, (u * 0.16).max(1.8), white);
            for (dx, dy) in [(-0.68_f32, 0.0_f32), (0.68, 0.0), (0.0, -0.68), (0.0, 0.68)] {
                painter.circle_filled(Pos2::new(c.x + u * dx, c.y + u * dy), (u * 0.12).max(1.5), white);
            }
        }
        SymbolIcon::RagPipeline => {
            // Document + magnifying glass retrieval emblem
            let doc = Rect::from_min_max(
                Pos2::new(c.x - u * 0.64, c.y - u * 0.68),
                Pos2::new(c.x + u * 0.16, c.y + u * 0.56),
            );
            painter.rect_stroke(doc, u * 0.10, thin, egui::StrokeKind::Inside);
            painter.line_segment([Pos2::new(c.x - u * 0.48, c.y - u * 0.36), Pos2::new(c.x - u * 0.02, c.y - u * 0.36)], thin);
            painter.line_segment([Pos2::new(c.x - u * 0.48, c.y - u * 0.06), Pos2::new(c.x - u * 0.08, c.y - u * 0.06)], thin);
            let lens = Pos2::new(c.x + u * 0.24, c.y + u * 0.18);
            painter.circle_stroke(lens, u * 0.32, st);
            painter.line_segment([Pos2::new(lens.x + u * 0.22, lens.y + u * 0.22), Pos2::new(c.x + u * 0.72, c.y + u * 0.68)], st);
        }
        SymbolIcon::PromptTemplate => {
            // 4-point AI sparkle + prompt chevron lines
            let sp = Pos2::new(c.x - u * 0.34, c.y - u * 0.30);
            painter.line_segment([Pos2::new(sp.x, sp.y - u * 0.38), Pos2::new(sp.x, sp.y + u * 0.38)], st);
            painter.line_segment([Pos2::new(sp.x - u * 0.38, sp.y), Pos2::new(sp.x + u * 0.38, sp.y)], st);
            painter.line_segment([Pos2::new(c.x + u * 0.14, c.y - u * 0.22), Pos2::new(c.x + u * 0.68, c.y - u * 0.22)], st);
            painter.line_segment([Pos2::new(c.x - u * 0.48, c.y + u * 0.26), Pos2::new(c.x + u * 0.68, c.y + u * 0.26)], thin);
            painter.line_segment([Pos2::new(c.x - u * 0.48, c.y + u * 0.56), Pos2::new(c.x + u * 0.38, c.y + u * 0.56)], thin);
        }
        SymbolIcon::Guardrail => {
            // Safety shield with horizontal barrier bar + checkmark
            let sh = vec![
                Pos2::new(c.x, c.y - u * 0.84),
                Pos2::new(c.x + u * 0.68, c.y - u * 0.50),
                Pos2::new(c.x + u * 0.56, c.y + u * 0.30),
                Pos2::new(c.x, c.y + u * 0.84),
                Pos2::new(c.x - u * 0.56, c.y + u * 0.30),
                Pos2::new(c.x - u * 0.68, c.y - u * 0.50),
            ];
            painter.add(egui::Shape::closed_line(sh, st));
            painter.line_segment([Pos2::new(c.x - u * 0.30, c.y + u * 0.04), Pos2::new(c.x - u * 0.06, c.y + u * 0.30)], st);
            painter.line_segment([Pos2::new(c.x - u * 0.06, c.y + u * 0.30), Pos2::new(c.x + u * 0.36, c.y - u * 0.26)], st);
        }
    }
}
