#![allow(unused_imports)]
use crate::app::{BohatDrawApp, CanvasBgStyle, ResizeHandle};
use crate::theme::{canvas_bg_color, draw_symbol_icon_styled, symbol_icon_accent, to_color32};
use egui::{Align2, Color32, CornerRadius, FontId, Painter, Pos2, Rect as EguiRect, Sense, Stroke, Vec2};
use rustflow_collab_protocol::ClientMsg;
use rustflow_core::{
    BorderStyle, Edge, EdgeAnimation, EdgeArrowStyle, EdgeId, EdgeKind, Node, NodeId, Point,
    PortId, PortSide, Rect, ShapeKind,
};
use rustflow_renderer::{
    tessellate_cubic_bezier, tessellate_edge_path, tessellate_self_loop,
    tessellate_smooth_step_oriented,
};

use super::{node_supports_body, port_handle_screen_pos, rect_to_screen, world_to_screen};
use super::interaction::resize_handle_positions;

pub(super) fn draw_smart_guides(painter: &Painter, canvas_rect: EguiRect, app: &BohatDrawApp) {
    for &(is_vertical, world_coord, is_center) in &app.active_guides {
        let color = if is_center {
            Color32::from_rgb(217, 70, 239)
        } else {
            Color32::from_rgb(239, 68, 68)
        };
        let guide_stroke = Stroke::new(if is_center { 1.4_f32 } else { 1.0_f32 }, color);
        if is_vertical {
            let sx = world_to_screen(canvas_rect, app, Point::new(world_coord, 0.0)).x;
            painter.line_segment(
                [Pos2::new(sx, canvas_rect.min.y), Pos2::new(sx, canvas_rect.max.y)],
                guide_stroke,
            );
        } else {
            let sy = world_to_screen(canvas_rect, app, Point::new(0.0, world_coord)).y;
            painter.line_segment(
                [Pos2::new(canvas_rect.min.x, sy), Pos2::new(canvas_rect.max.x, sy)],
                guide_stroke,
            );
        }
    }

    // Symmetry / Mirror guides (cyan mirror axis + equal-distance dimension bars)
    let sym_col = Color32::from_rgb(6, 182, 212);
    let sym_stroke = Stroke::new(1.5_f32, sym_col);
    let axis_stroke = Stroke::new(1.3_f32, Color32::from_rgba_unmultiplied(6, 182, 212, 200));
    for sg in &app.active_symmetry_guides {
        let dist_lbl = format!("{}px", sg.distance.round() as i32);
        if sg.is_vertical_axis {
            let left_s = world_to_screen(canvas_rect, app, Point::new(sg.axis_coord - sg.distance, sg.cross_coord));
            let mid_s = world_to_screen(canvas_rect, app, Point::new(sg.axis_coord, sg.cross_coord));
            let right_s = world_to_screen(canvas_rect, app, Point::new(sg.axis_coord + sg.distance, sg.cross_coord));
            let ref_s = world_to_screen(canvas_rect, app, Point::new(sg.axis_coord, sg.axis_ref_cross));
            // Vertical mirror axis line
            let ax_top = ref_s.y.min(mid_s.y) - 24.0;
            let ax_bot = ref_s.y.max(mid_s.y) + 24.0;
            draw_stroked_polyline(
                painter,
                &[Pos2::new(mid_s.x, ax_top), Pos2::new(mid_s.x, ax_bot)],
                axis_stroke,
                BorderStyle::Dashed,
                0.0,
            );
            // Equal-distance horizontal dimension bars & end ticks
            painter.line_segment([left_s, right_s], sym_stroke);
            for x in [left_s.x, mid_s.x, right_s.x] {
                painter.line_segment([Pos2::new(x, mid_s.y - 5.0), Pos2::new(x, mid_s.y + 5.0)], sym_stroke);
            }
            // Mirror diamond on center axis
            let d = 4.0_f32;
            painter.add(egui::Shape::convex_polygon(
                vec![
                    Pos2::new(mid_s.x, mid_s.y - d),
                    Pos2::new(mid_s.x + d, mid_s.y),
                    Pos2::new(mid_s.x, mid_s.y + d),
                    Pos2::new(mid_s.x - d, mid_s.y),
                ],
                sym_col,
                Stroke::new(1.0_f32, Color32::WHITE),
            ));
            // Distance pills on both sides
            for cx in [(left_s.x + mid_s.x) * 0.5, (mid_s.x + right_s.x) * 0.5] {
                let p = Pos2::new(cx, mid_s.y - 12.0);
                let pill = EguiRect::from_center_size(p, Vec2::new(38.0, 14.0));
                painter.rect_filled(pill, 4.0, sym_col);
                painter.text(p, Align2::CENTER_CENTER, &dist_lbl, FontId::proportional(9.5), Color32::WHITE);
            }
        } else {
            let top_s = world_to_screen(canvas_rect, app, Point::new(sg.cross_coord, sg.axis_coord - sg.distance));
            let mid_s = world_to_screen(canvas_rect, app, Point::new(sg.cross_coord, sg.axis_coord));
            let bot_s = world_to_screen(canvas_rect, app, Point::new(sg.cross_coord, sg.axis_coord + sg.distance));
            let ref_s = world_to_screen(canvas_rect, app, Point::new(sg.axis_ref_cross, sg.axis_coord));
            // Horizontal mirror axis line
            let ax_left = ref_s.x.min(mid_s.x) - 24.0;
            let ax_right = ref_s.x.max(mid_s.x) + 24.0;
            draw_stroked_polyline(
                painter,
                &[Pos2::new(ax_left, mid_s.y), Pos2::new(ax_right, mid_s.y)],
                axis_stroke,
                BorderStyle::Dashed,
                0.0,
            );
            // Equal-distance vertical dimension bars & end ticks
            painter.line_segment([top_s, bot_s], sym_stroke);
            for y in [top_s.y, mid_s.y, bot_s.y] {
                painter.line_segment([Pos2::new(mid_s.x - 5.0, y), Pos2::new(mid_s.x + 5.0, y)], sym_stroke);
            }
            // Mirror diamond on center axis
            let d = 4.0_f32;
            painter.add(egui::Shape::convex_polygon(
                vec![
                    Pos2::new(mid_s.x, mid_s.y - d),
                    Pos2::new(mid_s.x + d, mid_s.y),
                    Pos2::new(mid_s.x, mid_s.y + d),
                    Pos2::new(mid_s.x - d, mid_s.y),
                ],
                sym_col,
                Stroke::new(1.0_f32, Color32::WHITE),
            ));
            // Distance pills on both sides
            for cy in [(top_s.y + mid_s.y) * 0.5, (mid_s.y + bot_s.y) * 0.5] {
                let p = Pos2::new(mid_s.x + 24.0, cy);
                let pill = EguiRect::from_center_size(p, Vec2::new(38.0, 14.0));
                painter.rect_filled(pill, 4.0, sym_col);
                painter.text(p, Align2::CENTER_CENTER, &dist_lbl, FontId::proportional(9.5), Color32::WHITE);
            }
        }
    }
}

fn push_mesh_segment(mesh: &mut egui::Mesh, a: Pos2, b: Pos2, width: f32, color: Color32) {
    let seg = b - a;
    let len = seg.length();
    if len < 0.001 {
        return;
    }
    let half = width * 0.5;
    let perp = Vec2::new(-seg.y / len * half, seg.x / len * half);
    let idx = mesh.vertices.len() as u32;
    let uv = egui::epaint::WHITE_UV;
    mesh.vertices.push(egui::epaint::Vertex { pos: a + perp, uv, color });
    mesh.vertices.push(egui::epaint::Vertex { pos: b + perp, uv, color });
    mesh.vertices.push(egui::epaint::Vertex { pos: b - perp, uv, color });
    mesh.vertices.push(egui::epaint::Vertex { pos: a - perp, uv, color });
    mesh.indices
        .extend_from_slice(&[idx, idx + 1, idx + 2, idx, idx + 2, idx + 3]);
}

fn ensure_bg_tile_texture(
    app: &mut BohatDrawApp,
    ctx: &egui::Context,
) -> Option<egui::TextureId> {
    let style = app.bg_style;
    let mode = app.theme_mode;
    if matches!(style, CanvasBgStyle::None | CanvasBgStyle::Isometric) {
        return None;
    }
    let needs_rebuild = app
        .bg_tile_tex
        .as_ref()
        .is_none_or(|(s, m, _)| *s != style || *m != mode);
    if needs_rebuild {
        let (dot_col, minor_col, major_col) = match mode {
            rustflow_core::ThemeMode::Dark => (
                Color32::from_rgba_unmultiplied(150, 165, 195, 68),
                Color32::from_rgba_unmultiplied(120, 135, 165, 36),
                Color32::from_rgba_unmultiplied(150, 165, 200, 68),
            ),
            _ => (
                Color32::from_rgba_unmultiplied(92, 104, 134, 88),
                Color32::from_rgba_unmultiplied(130, 142, 168, 52),
                Color32::from_rgba_unmultiplied(100, 114, 146, 86),
            ),
        };
        let sz: usize = 32;
        let mut pixels = vec![Color32::TRANSPARENT; sz * sz];
        match style {
            CanvasBgStyle::Dots => {
                for dy in 0..3 {
                    for dx in 0..3 {
                        pixels[dy * sz + dx] = dot_col;
                    }
                }
            }
            CanvasBgStyle::Grid => {
                for i in 0..sz {
                    pixels[i] = minor_col;
                    pixels[i * sz] = minor_col;
                }
                pixels[0] = major_col;
            }
            CanvasBgStyle::Crosshair => {
                let c = 16usize;
                for d in (c - 4)..=(c + 4) {
                    pixels[c * sz + d] = major_col;
                    pixels[d * sz + c] = major_col;
                }
            }
            CanvasBgStyle::None | CanvasBgStyle::Isometric => {}
        }
        let img = egui::ColorImage {
            size: [sz, sz],
            pixels,
        };
        let opts = egui::TextureOptions {
            magnification: egui::TextureFilter::Linear,
            minification: egui::TextureFilter::Linear,
            wrap_mode: egui::TextureWrapMode::Repeat,
            mipmap_mode: None,
        };
        let handle = ctx.load_texture("canvas_bg_tile", img, opts);
        app.bg_tile_tex = Some((style, mode, handle));
    }
    app.bg_tile_tex.as_ref().map(|(_, _, h)| h.id())
}

/// Ultra-fast micro-zoom text greeking (skeleton pill bar) when zoomed out below 5.5px.
fn draw_text_skeleton(
    painter: &Painter,
    pos: Pos2,
    align: Align2,
    char_count: usize,
    raw_font_px: f32,
    max_w: f32,
    base_col: Color32,
) {
    if char_count == 0 || raw_font_px < 1.6 || max_w < 4.0 {
        return;
    }
    let w = (char_count as f32 * raw_font_px * 0.52).clamp(4.0, max_w);
    let h = (raw_font_px * 0.62).clamp(1.6, 3.8);
    let x0 = match align.x() {
        egui::Align::Min => pos.x,
        egui::Align::Center => pos.x - w * 0.5,
        egui::Align::Max => pos.x - w,
    };
    let y0 = match align.y() {
        egui::Align::Min => pos.y,
        egui::Align::Center => pos.y - h * 0.5,
        egui::Align::Max => pos.y - h,
    };
    let col = Color32::from_rgba_unmultiplied(
        base_col.r(),
        base_col.g(),
        base_col.b(),
        ((base_col.a() as f32) * 0.42).round() as u8,
    );
    painter.rect_filled(
        EguiRect::from_min_size(Pos2::new(x0, y0), Vec2::new(w, h)),
        CornerRadius::same((h * 0.5).max(1.0).round() as u8),
        col,
    );
}

fn format_latency_ms(ms: f32) -> String {
    if !ms.is_finite() || ms <= 0.0 {
        return "0ms".to_string();
    }
    if ms >= 1000.0 {
        let s = ms / 1000.0;
        if (s - s.round()).abs() < 0.05 {
            format!("{:.0}s", s)
        } else {
            format!("{:.1}s", s)
        }
    } else {
        format!("{:.0}ms", ms)
    }
}

fn format_compact_load(v: f32) -> String {
    if !v.is_finite() || v <= 0.0 {
        return "0".to_string();
    }
    if v >= 1_000_000.0 {
        let m = v / 1_000_000.0;
        if (m - m.round()).abs() < 0.05 {
            format!("{:.0}M", m)
        } else {
            format!("{:.1}M", m)
        }
    } else if v >= 10_000.0 {
        format!("{:.0}K", v / 1_000.0)
    } else if v >= 1_000.0 {
        let k = v / 1_000.0;
        if (k - k.round()).abs() < 0.05 {
            format!("{:.0}K", k)
        } else {
            format!("{:.1}K", k)
        }
    } else {
        format!("{:.0}", v)
    }
}

pub(super) fn draw_canvas_background(
    painter: &Painter,
    canvas_rect: EguiRect,
    app: &mut BohatDrawApp,
    ctx: &egui::Context,
) {
    let vp = &app.bridge.viewport;
    let mut step = (vp.grid_size * vp.zoom).max(2.0);
    while step < 18.0 {
        step *= 2.0;
    }
    step = step.min(80.0);
    let pan = vp.pan;

    if let Some(tex_id) = ensure_bg_tile_texture(app, ctx) {
        let u0 = -pan.x / step;
        let v0 = -pan.y / step;
        let u1 = (canvas_rect.width() - pan.x) / step;
        let v1 = (canvas_rect.height() - pan.y) / step;
        let uv = EguiRect::from_min_max(Pos2::new(u0, v0), Pos2::new(u1, v1));
        painter.image(tex_id, canvas_rect, uv, Color32::WHITE);
        return;
    }

    if matches!(app.bg_style, CanvasBgStyle::Isometric) {
        let minor_col = match app.theme_mode {
            rustflow_core::ThemeMode::Dark => Color32::from_rgba_unmultiplied(120, 135, 165, 32),
            _ => Color32::from_rgba_unmultiplied(130, 142, 168, 44),
        };
        let line_stroke = Stroke::new(1.0_f32, minor_col);
        let iso_step = (step * 1.6).max(1.0);
        let h = canvas_rect.height();
        let w = canvas_rect.width();
        let diag = w + h * 2.0;
        let mut d = -h * 1.8 + pan.x.rem_euclid(iso_step);
        let mut iso_iters = 0usize;
        while d.is_finite() && diag.is_finite() && d < diag && iso_iters < 4096 {
            iso_iters += 1;
            let p0 = Pos2::new(canvas_rect.min.x + d, canvas_rect.min.y);
            let p1 = Pos2::new(canvas_rect.min.x + d + h * 1.732, canvas_rect.max.y);
            painter.line_segment([p0, p1], line_stroke);
            let q0 = Pos2::new(canvas_rect.min.x + d, canvas_rect.min.y);
            let q1 = Pos2::new(canvas_rect.min.x + d - h * 1.732, canvas_rect.max.y);
            painter.line_segment([q0, q1], line_stroke);
            d += iso_step;
        }
    }
}

pub(super) fn draw_stroked_polyline(
    painter: &Painter,
    pts: &[Pos2],
    stroke: Stroke,
    style: BorderStyle,
    dash_offset: f32,
) {
    if pts.len() < 2 || matches!(style, BorderStyle::None) || !dash_offset.is_finite() {
        return;
    }
    match style {
        BorderStyle::Solid => {
            painter.add(egui::Shape::line(pts.to_vec(), stroke));
        }
        BorderStyle::Double => {
            painter.add(egui::Shape::line(
                pts.to_vec(),
                Stroke::new(stroke.width + 2.0, stroke.color),
            ));
            painter.add(egui::Shape::line(
                pts.to_vec(),
                Stroke::new((stroke.width - 0.5).max(0.8), Color32::WHITE),
            ));
        }
        BorderStyle::Dashed | BorderStyle::Dotted | BorderStyle::DashDot => {
            const MAX_STEPS_PER_SEGMENT: usize = 2048;
            let (dash, gap) = match style {
                BorderStyle::Dashed => (8.0_f32, 5.0_f32),
                BorderStyle::Dotted => (2.5_f32, 4.0_f32),
                BorderStyle::DashDot => (9.0_f32, 4.0_f32),
                _ => (8.0_f32, 5.0_f32),
            };
            let period = dash + gap;
            let mut dist_acc = dash_offset.rem_euclid(period);
            let mut mesh = egui::Mesh::default();
            for w in pts.windows(2) {
                let a = w[0];
                let b = w[1];
                if !a.x.is_finite() || !a.y.is_finite() || !b.x.is_finite() || !b.y.is_finite() {
                    continue;
                }
                let seg = b - a;
                let len = seg.length();
                if !len.is_finite() || len < 0.001 {
                    continue;
                }
                let dir = seg / len;
                let mut pos = 0.0_f32;
                let mut steps = 0usize;
                while pos < len && steps < MAX_STEPS_PER_SEGMENT {
                    steps += 1;
                    let phase = (dist_acc + pos).rem_euclid(period);
                    let remaining = len - pos;
                    let step = if phase < dash {
                        let s = (dash - phase).max(1.0).min(remaining);
                        push_mesh_segment(
                            &mut mesh,
                            a + dir * pos,
                            a + dir * (pos + s),
                            stroke.width,
                            stroke.color,
                        );
                        s
                    } else {
                        (period - phase).max(1.0).min(remaining)
                    };
                    if !step.is_finite() || step <= 0.0 {
                        break;
                    }
                    let next_pos = pos + step;
                    if next_pos <= pos {
                        break;
                    }
                    pos = next_pos;
                }
                dist_acc = (dist_acc + len).rem_euclid(period);
            }
            if !mesh.vertices.is_empty() {
                painter.add(egui::Shape::mesh(mesh));
            }
        }
        BorderStyle::None => {}
    }
}

pub(super) fn draw_rect_border(
    painter: &Painter,
    r: EguiRect,
    corner: f32,
    stroke: Stroke,
    style: BorderStyle,
    dash_offset: f32,
) {
    match style {
        BorderStyle::None => {}
        BorderStyle::Solid => {
            painter.rect_stroke(r, CornerRadius::same(corner as u8), stroke, egui::StrokeKind::Inside);
        }
        BorderStyle::Double => {
            painter.rect_stroke(r, CornerRadius::same(corner as u8), stroke, egui::StrokeKind::Inside);
            let inner = r.shrink(3.0);
            if inner.width() > 4.0 && inner.height() > 4.0 {
                painter.rect_stroke(
                    inner,
                    CornerRadius::same((corner - 2.0).max(0.0) as u8),
                    Stroke::new((stroke.width * 0.8).max(1.0), stroke.color),
                    egui::StrokeKind::Inside,
                );
            }
        }
        _ => {
            let pts = [
                r.left_top(),
                r.right_top(),
                r.right_bottom(),
                r.left_bottom(),
                r.left_top(),
            ];
            draw_stroked_polyline(painter, &pts, stroke, style, dash_offset);
        }
    }
}

#[allow(clippy::too_many_arguments)]
pub(super) fn draw_node(
    painter: &Painter,
    canvas_rect: EguiRect,
    app: &BohatDrawApp,
    node: &Node,
    is_selected: bool,
    is_hovered: bool,
    hovered_port: Option<(NodeId, PortId)>,
    pointer_pos: Option<Pos2>,
    busy_dragging: bool,
    skip_shadows: bool,
    now_sec: f32,
) {
    let mut draw_bounds = node.bounds;
    if matches!(node.shape, ShapeKind::Collapsible) && node.collapsed {
        draw_bounds.height = 34.0;
    }
    let srect = rect_to_screen(canvas_rect, app, draw_bounds);
    if !srect.intersects(canvas_rect.expand(40.0)) {
        return;
    }

    let spotlight = crate::panels::story::active_spotlight_filter(app);
    let is_spotlight_dimmed = spotlight
        .as_ref()
        .is_some_and(|(fnodes, _)| !fnodes.is_empty() && !fnodes.contains(&node.id));
    let is_spotlight_focused = spotlight
        .as_ref()
        .is_some_and(|(fnodes, _)| fnodes.contains(&node.id) && !node.is_section && !matches!(node.shape, ShapeKind::Section));

    let opacity = node.style.opacity.clamp(0.08, 1.0) * if is_spotlight_dimmed { 0.22 } else { 1.0 };
    let mut fill = to_color32(node.style.fill);
    fill = Color32::from_rgba_unmultiplied(
        fill.r(),
        fill.g(),
        fill.b(),
        (fill.a() as f32 * opacity).round() as u8,
    );
    let raw_stroke_col = to_color32(node.style.stroke);
    let stroke_col = if is_spotlight_dimmed {
        Color32::from_rgba_unmultiplied(
            raw_stroke_col.r(),
            raw_stroke_col.g(),
            raw_stroke_col.b(),
            (raw_stroke_col.a() as f32 * 0.24).round() as u8,
        )
    } else {
        raw_stroke_col
    };
    let stroke = Stroke::new((node.style.stroke_width * app.bridge.viewport.zoom).max(1.0), stroke_col);
    let dash_offset = if node.style.border_anim { -now_sec * 36.0 } else { 0.0 };
    let corner = (node.style.corner_radius * app.bridge.viewport.zoom).clamp(0.0, 24.0);

    if is_spotlight_focused {
        let halo_r = srect.expand(4.0);
        painter.rect_stroke(
            halo_r,
            CornerRadius::same((corner + 4.0).min(28.0) as u8),
            Stroke::new(2.4_f32, Color32::from_rgba_unmultiplied(59, 130, 246, 175)),
            egui::StrokeKind::Outside,
        );
    }

    if (is_selected || is_hovered) && app.bridge.scene.is_node_overridden_in_scenario(node.id) {
        let badge_pos = Pos2::new(srect.min.x + 5.0, srect.min.y + 5.0);
        painter.circle_filled(badge_pos, 3.2, Color32::from_rgba_unmultiplied(99, 102, 241, 210));
        painter.circle_stroke(badge_pos, 3.2, Stroke::new(1.0_f32, Color32::WHITE));
    }

    let is_icon_only = node.icon.is_some() && node.custom_layers.is_empty();
    let shadow_col = Color32::from_rgba_unmultiplied(15, 23, 42, (28.0 * opacity) as u8);
    let is_box_shadow_shape = !is_icon_only
        && matches!(
            node.shape,
            ShapeKind::ReactFlowCard
                | ShapeKind::Rectangle
                | ShapeKind::RoundedRect
                | ShapeKind::BrowserWindow
                | ShapeKind::MobileScreen
                | ShapeKind::Server
                | ShapeKind::Firewall
                | ShapeKind::Queue
                | ShapeKind::FolderTree
            | ShapeKind::ErTable
                | ShapeKind::Collapsible
                | ShapeKind::ImageNode
                | ShapeKind::SketchPad
                | ShapeKind::Timeline
                | ShapeKind::GanttChart
                | ShapeKind::ChartGraph
        );
    if !skip_shadows && is_box_shadow_shape {
        let shadow_rect = srect.translate(Vec2::new(3.0, 4.0));
        let scr = if matches!(node.shape, ShapeKind::MobileScreen) {
            12
        } else if matches!(node.shape, ShapeKind::Queue) {
            (srect.height() * 0.35).min(24.0) as u8
        } else {
            corner as u8
        };
        painter.rect_filled(shadow_rect, CornerRadius::same(scr), shadow_col);
    }

    // Multi-instance stacked replica cards behind the main node
    if node.instance_count > 1 && !node.is_section && !matches!(node.shape, ShapeKind::Section | ShapeKind::TextBox) {
        let layers = (node.instance_count - 1).min(2);
        let step = (5.0 * app.bridge.viewport.zoom).clamp(2.5, 9.0);
        let r_corner = CornerRadius::same(corner.clamp(0.0, 24.0) as u8);
        for i in (1..=layers).rev() {
            let offset = Vec2::new(step * i as f32, -step * i as f32);
            let shade = if i == 2 { 0.88 } else { 0.94 };
            let r_fill = Color32::from_rgba_unmultiplied(
                (fill.r() as f32 * shade).round() as u8,
                (fill.g() as f32 * shade).round() as u8,
                (fill.b() as f32 * shade).round() as u8,
                fill.a(),
            );
            let r_stroke = Stroke::new(
                stroke.width,
                Color32::from_rgba_unmultiplied(
                    stroke.color.r(),
                    stroke.color.g(),
                    stroke.color.b(),
                    ((stroke.color.a() as f32) * 0.72).round() as u8,
                ),
            );
            let rr = srect.translate(offset);
            painter.rect_filled(rr, r_corner, r_fill);
            if !matches!(node.style.border_style, BorderStyle::None) {
                painter.rect_stroke(rr, r_corner, r_stroke, egui::StrokeKind::Inside);
            }
        }
    }

    let depth_25d_px = if node.style.depth_25d > 0.5 {
        (node.style.depth_25d * app.bridge.viewport.zoom).clamp(2.0, 48.0)
    } else {
        0.0
    };
    let shade_25d = |c: Color32, f: f32| -> Color32 {
        Color32::from_rgba_unmultiplied(
            (c.r() as f32 * f).clamp(0.0, 255.0).round() as u8,
            (c.g() as f32 * f).clamp(0.0, 255.0).round() as u8,
            (c.b() as f32 * f).clamp(0.0, 255.0).round() as u8,
            c.a(),
        )
    };
    let extrude_poly_25d = |painter: &Painter, pts: &[Pos2]| {
        if depth_25d_px <= 0.5 || pts.len() < 3 {
            return;
        }
        let steps = ((depth_25d_px * 0.45).round() as usize).clamp(3, 12);
        let dx = depth_25d_px * 0.72;
        let dy = depth_25d_px * 0.56;
        for s in (1..=steps).rev() {
            let t = s as f32 / steps as f32;
            let off = Vec2::new(dx * t, dy * t);
            let shifted: Vec<Pos2> = pts.iter().map(|&p| p + off).collect();
            let st = if s == steps && !matches!(node.style.border_style, BorderStyle::None) {
                stroke
            } else {
                Stroke::NONE
            };
            painter.add(egui::Shape::convex_polygon(shifted, shade_25d(fill, 0.85 - 0.15 * t), st));
        }
    };
    let extrude_rrect_25d = |painter: &Painter, r: EguiRect, cr: f32| {
        if depth_25d_px <= 0.5 {
            return;
        }
        let steps = ((depth_25d_px * 0.45).round() as usize).clamp(3, 12);
        let dx = depth_25d_px * 0.72;
        let dy = depth_25d_px * 0.56;
        let corner_rad = CornerRadius::same(cr.clamp(0.0, 24.0) as u8);
        for s in (1..=steps).rev() {
            let t = s as f32 / steps as f32;
            let rr = r.translate(Vec2::new(dx * t, dy * t));
            painter.rect_filled(rr, corner_rad, shade_25d(fill, 0.85 - 0.15 * t));
            if s == steps && !matches!(node.style.border_style, BorderStyle::None) {
                painter.rect_stroke(rr, corner_rad, stroke, egui::StrokeKind::Inside);
            }
        }
    };

    if !node.custom_layers.is_empty() {
        if let Some(tex) = app.image_textures.get(&node.id) {
            painter.image(
                tex.id(),
                srect.shrink((3.0 * app.bridge.viewport.zoom).clamp(1.0, 6.0)),
                EguiRect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0)),
                Color32::WHITE,
            );
        }
        let zoom = app.bridge.viewport.zoom;
        let has_25d = node.style.depth_25d > 0.5;
        for layer in &node.custom_layers {
            let z_lift = if has_25d { layer.z_offset * 0.35 * zoom } else { 0.0 };
            let lr = EguiRect::from_min_size(
                Pos2::new(
                    srect.min.x + layer.x * srect.width(),
                    srect.min.y + layer.y * srect.height() - z_lift,
                ),
                Vec2::new((layer.w * srect.width()).max(4.0), (layer.h * srect.height()).max(4.0)),
            );
            let lf = to_color32(layer.fill);
            let sw = if layer.stroke_width > 0.1 { layer.stroke_width } else { 1.6 };
            let ls = Stroke::new((sw * zoom).max(1.0), to_color32(layer.stroke));
            let ext_depth = if has_25d {
                if layer.depth > 0.5 { layer.depth * 0.45 } else { node.style.depth_25d }
            } else {
                0.0
            };
            if ext_depth > 0.5 {
                let d = (ext_depth * zoom).clamp(2.0, 28.0);
                let side_col = Color32::from_rgba_unmultiplied(
                    (lf.r() as f32 * 0.72) as u8,
                    (lf.g() as f32 * 0.72) as u8,
                    (lf.b() as f32 * 0.72) as u8,
                    lf.a(),
                );
                draw_simple_layer_shape(
                    painter,
                    lr.translate(Vec2::new(d * 0.75, d * 0.55)),
                    &layer.shape,
                    side_col,
                    Stroke::new((sw * 0.7 * zoom).max(0.8), to_color32(layer.stroke)),
                );
            }
            draw_simple_layer_shape(painter, lr, &layer.shape, lf, ls);
        }
    } else if !is_icon_only {
    match &node.shape {
        ShapeKind::Diamond | ShapeKind::GatewayXor | ShapeKind::GatewayParallel => {
            let c = srect.center();
            let pts = vec![
                Pos2::new(c.x, srect.min.y),
                Pos2::new(srect.max.x, c.y),
                Pos2::new(c.x, srect.max.y),
                Pos2::new(srect.min.x, c.y),
            ];
            extrude_poly_25d(painter, &pts);
            painter.add(egui::Shape::convex_polygon(pts.clone(), fill, Stroke::NONE));
            let mut closed = pts;
            closed.push(closed[0]);
            draw_stroked_polyline(painter, &closed, stroke, node.style.border_style, dash_offset);
            if matches!(node.shape, ShapeKind::GatewayXor) {
                let d = srect.width().min(srect.height()) * 0.16;
                painter.line_segment([Pos2::new(c.x - d, c.y - d), Pos2::new(c.x + d, c.y + d)], stroke);
                painter.line_segment([Pos2::new(c.x + d, c.y - d), Pos2::new(c.x - d, c.y + d)], stroke);
            } else if matches!(node.shape, ShapeKind::GatewayParallel) {
                let d = srect.width().min(srect.height()) * 0.18;
                painter.line_segment([Pos2::new(c.x - d, c.y), Pos2::new(c.x + d, c.y)], stroke);
                painter.line_segment([Pos2::new(c.x, c.y - d), Pos2::new(c.x, c.y + d)], stroke);
            }
        }
        ShapeKind::Ellipse | ShapeKind::TimerEvent => {
            let c = srect.center();
            let rx = srect.width() * 0.5;
            let ry = srect.height() * 0.5;
            let segs = 32;
            let mut pts = Vec::with_capacity(segs + 1);
            for i in 0..=segs {
                let a = (i as f32 / segs as f32) * std::f32::consts::TAU;
                pts.push(Pos2::new(c.x + a.cos() * rx, c.y + a.sin() * ry));
            }
            extrude_poly_25d(painter, &pts[..segs]);
            painter.add(egui::Shape::convex_polygon(pts[..segs].to_vec(), fill, Stroke::NONE));
            draw_stroked_polyline(painter, &pts, stroke, node.style.border_style, dash_offset);
            if matches!(node.shape, ShapeKind::TimerEvent) {
                painter.line_segment([c, Pos2::new(c.x, c.y - ry * 0.55)], stroke);
                painter.line_segment([c, Pos2::new(c.x + rx * 0.4, c.y)], stroke);
            }
        }
        ShapeKind::Cylinder => {
            let cap_h = (srect.height() * 0.18).clamp(8.0, 22.0);
            let body = EguiRect::from_min_max(
                Pos2::new(srect.min.x, srect.min.y + cap_h * 0.5),
                Pos2::new(srect.max.x, srect.max.y - cap_h * 0.5),
            );
            painter.rect_filled(body, 2.0, fill);
            let segs = 24;
            let top_c = Pos2::new(srect.center().x, srect.min.y + cap_h * 0.5);
            let bot_c = Pos2::new(srect.center().x, srect.max.y - cap_h * 0.5);
            let rx = srect.width() * 0.5;
            let ry = cap_h * 0.5;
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
            draw_stroked_polyline(painter, &top_pts, stroke, node.style.border_style, dash_offset);
            draw_stroked_polyline(painter, &bot_arc, stroke, node.style.border_style, dash_offset);
            painter.line_segment([body.left_top(), body.left_bottom()], stroke);
            painter.line_segment([body.right_top(), body.right_bottom()], stroke);
        }
        ShapeKind::Cloud => {
            let c = srect.center();
            let r1 = srect.height() * 0.34;
            let r2 = srect.height() * 0.28;
            if depth_25d_px > 0.5 {
                let steps = ((depth_25d_px * 0.45).round() as usize).clamp(3, 10);
                let dx = depth_25d_px * 0.72;
                let dy = depth_25d_px * 0.56;
                for s in (1..=steps).rev() {
                    let t = s as f32 / steps as f32;
                    let off = Vec2::new(dx * t, dy * t);
                    let col = shade_25d(fill, 0.85 - 0.15 * t);
                    painter.circle_filled(Pos2::new(c.x - srect.width() * 0.22, c.y + 4.0) + off, r2, col);
                    painter.circle_filled(Pos2::new(c.x + srect.width() * 0.22, c.y + 4.0) + off, r2, col);
                    painter.circle_filled(Pos2::new(c.x, c.y - 4.0) + off, r1, col);
                    painter.rect_filled(
                        EguiRect::from_center_size(Pos2::new(c.x, c.y + 4.0) + off, Vec2::new(srect.width() * 0.56, r1 * 1.1)),
                        4.0,
                        col,
                    );
                }
            }
            painter.circle_filled(Pos2::new(c.x - srect.width() * 0.22, c.y + 4.0), r2, fill);
            painter.circle_filled(Pos2::new(c.x + srect.width() * 0.22, c.y + 4.0), r2, fill);
            painter.circle_filled(Pos2::new(c.x, c.y - 4.0), r1, fill);
            painter.circle_stroke(Pos2::new(c.x - srect.width() * 0.22, c.y + 4.0), r2, stroke);
            painter.circle_stroke(Pos2::new(c.x + srect.width() * 0.22, c.y + 4.0), r2, stroke);
            painter.circle_stroke(Pos2::new(c.x, c.y - 4.0), r1, stroke);
            painter.rect_filled(
                EguiRect::from_center_size(Pos2::new(c.x, c.y + 4.0), Vec2::new(srect.width() * 0.56, r1 * 1.1)),
                4.0,
                fill,
            );
        }
        ShapeKind::Actor => {
            let cx = srect.center().x;
            let h = srect.height();
            let w = srect.width();
            let top_pad = h * 0.055;
            let bottom_pad = h * 0.16;
            let head_r = (h * 0.135).min(w * 0.28).max(1.5);
            let head_c = Pos2::new(cx, srect.min.y + top_pad + head_r);
            let is_pale_default = node.style.stroke.r > 0.72
                && node.style.stroke.g > 0.72
                && node.style.stroke.b > 0.72;
            let actor_col = if is_pale_default {
                let base = if matches!(app.theme_mode, rustflow_core::ThemeMode::Dark) {
                    Color32::from_rgb(226, 232, 240)
                } else {
                    Color32::from_rgb(30, 41, 59)
                };
                let alpha = (255.0 * opacity).round() as u8;
                Color32::from_rgba_unmultiplied(base.r(), base.g(), base.b(), alpha)
            } else {
                stroke_col
            };
            let actor_stroke = Stroke::new(
                (node.style.stroke_width.max(2.0) * app.bridge.viewport.zoom).max(1.25),
                actor_col,
            );
            painter.circle_filled(head_c, head_r, fill);
            painter.circle_stroke(head_c, head_r, actor_stroke);
            let neck = head_c.y + head_r;
            let hip = srect.max.y - h * 0.34;
            painter.line_segment([Pos2::new(cx, neck), Pos2::new(cx, hip)], actor_stroke);
            let arm_y = neck + (hip - neck) * 0.32;
            let arm_w = (w * 0.32).min(h * 0.28);
            painter.line_segment([Pos2::new(cx - arm_w, arm_y), Pos2::new(cx + arm_w, arm_y)], actor_stroke);
            let feet_y = srect.max.y - bottom_pad;
            painter.line_segment([Pos2::new(cx, hip), Pos2::new(cx - arm_w * 0.85, feet_y)], actor_stroke);
            painter.line_segment([Pos2::new(cx, hip), Pos2::new(cx + arm_w * 0.85, feet_y)], actor_stroke);
        }
        ShapeKind::Document => {
            let wave = (srect.height() * 0.14).clamp(6.0, 18.0);
            let pts = vec![
                srect.left_top(),
                srect.right_top(),
                Pos2::new(srect.max.x, srect.max.y - wave),
                Pos2::new(srect.min.x + srect.width() * 0.72, srect.max.y - wave * 1.4),
                Pos2::new(srect.min.x + srect.width() * 0.3, srect.max.y),
                Pos2::new(srect.min.x, srect.max.y - wave * 0.5),
            ];
            painter.add(egui::Shape::convex_polygon(pts.clone(), fill, Stroke::NONE));
            let mut closed = pts;
            closed.push(closed[0]);
            draw_stroked_polyline(painter, &closed, stroke, node.style.border_style, dash_offset);
        }
        ShapeKind::Callout => {
            let tail_h = (srect.height() * 0.22).clamp(10.0, 22.0);
            let body = EguiRect::from_min_max(srect.min, Pos2::new(srect.max.x, srect.max.y - tail_h));
            painter.rect_filled(body, CornerRadius::same(corner as u8), fill);
            draw_rect_border(painter, body, corner, stroke, node.style.border_style, dash_offset);
            let tail = vec![
                Pos2::new(srect.min.x + srect.width() * 0.24, body.max.y - 1.0),
                Pos2::new(srect.min.x + srect.width() * 0.18, srect.max.y),
                Pos2::new(srect.min.x + srect.width() * 0.38, body.max.y - 1.0),
            ];
            painter.add(egui::Shape::convex_polygon(tail.clone(), fill, Stroke::NONE));
            painter.line_segment([tail[0], tail[1]], stroke);
            painter.line_segment([tail[1], tail[2]], stroke);
        }
        ShapeKind::Package => {
            let tab_h = (18.0 * app.bridge.viewport.zoom).clamp(12.0, 24.0);
            let tab_w = (srect.width() * 0.42).clamp(36.0, 120.0);
            let tab = EguiRect::from_min_size(srect.min, Vec2::new(tab_w, tab_h));
            let body = EguiRect::from_min_max(Pos2::new(srect.min.x, srect.min.y + tab_h - 1.0), srect.max);
            painter.rect_filled(tab, CornerRadius::same(2), Color32::from_rgb(214, 222, 240));
            draw_rect_border(painter, tab, 2.0, stroke, node.style.border_style, dash_offset);
            painter.rect_filled(body, CornerRadius::same(2), fill);
            draw_rect_border(painter, body, 2.0, stroke, node.style.border_style, dash_offset);
        }
        ShapeKind::Component => {
            let nub_w = (14.0 * app.bridge.viewport.zoom).clamp(8.0, 20.0);
            let nub_h = (10.0 * app.bridge.viewport.zoom).clamp(6.0, 14.0);
            let body = EguiRect::from_min_max(Pos2::new(srect.min.x + nub_w * 0.5, srect.min.y), srect.max);
            painter.rect_filled(body, CornerRadius::same(2), fill);
            draw_rect_border(painter, body, 2.0, stroke, node.style.border_style, dash_offset);
            for frac in [0.28, 0.68] {
                let ny = srect.min.y + srect.height() * frac - nub_h * 0.5;
                let nub = EguiRect::from_min_size(Pos2::new(srect.min.x, ny), Vec2::new(nub_w, nub_h));
                painter.rect_filled(nub, 1.0, fill);
                draw_rect_border(painter, nub, 1.0, stroke, node.style.border_style, dash_offset);
            }
        }
        ShapeKind::Interface => {
            let r = (srect.height() * 0.28).clamp(10.0, 26.0);
            let cy = srect.center().y;
            let cx = srect.min.x + r + 8.0;
            painter.circle_filled(Pos2::new(cx, cy), r, fill);
            painter.circle_stroke(Pos2::new(cx, cy), r, stroke);
            painter.line_segment([Pos2::new(cx + r, cy), Pos2::new(srect.max.x - 4.0, cy)], stroke);
        }
        ShapeKind::Queue => {
            painter.rect_filled(srect, CornerRadius::same((srect.height() * 0.35).min(24.0) as u8), fill);
            draw_rect_border(
                painter,
                srect,
                (srect.height() * 0.35).min(24.0),
                stroke,
                node.style.border_style,
                dash_offset,
            );
            for frac in [0.28, 0.52, 0.76] {
                let x = srect.min.x + srect.width() * frac;
                painter.line_segment([Pos2::new(x, srect.min.y + 3.0), Pos2::new(x, srect.max.y - 3.0)], stroke);
            }
        }
        ShapeKind::Server => {
            painter.rect_filled(srect, CornerRadius::same(4), fill);
            draw_rect_border(painter, srect, 4.0, stroke, node.style.border_style, dash_offset);
            for frac in [0.33, 0.66] {
                let y = srect.min.y + srect.height() * frac;
                painter.line_segment([Pos2::new(srect.min.x, y), Pos2::new(srect.max.x, y)], stroke);
            }
            for frac in [0.16, 0.5, 0.83] {
                let y = srect.min.y + srect.height() * frac;
                painter.circle_filled(Pos2::new(srect.max.x - 12.0, y), 3.0, Color32::from_rgb(16, 185, 129));
            }
        }
        ShapeKind::Firewall => {
            painter.rect_filled(srect, CornerRadius::same(2), fill);
            draw_rect_border(painter, srect, 2.0, stroke, node.style.border_style, dash_offset);
            let rows = 3;
            for r in 1..rows {
                let y = srect.min.y + srect.height() * (r as f32 / rows as f32);
                painter.line_segment([Pos2::new(srect.min.x, y), Pos2::new(srect.max.x, y)], stroke);
            }
            for r in 0..rows {
                let y0 = srect.min.y + srect.height() * (r as f32 / rows as f32);
                let y1 = srect.min.y + srect.height() * ((r + 1) as f32 / rows as f32);
                let offset = if r % 2 == 0 { 0.5 } else { 0.25 };
                let x = srect.min.x + srect.width() * offset;
                painter.line_segment([Pos2::new(x, y0), Pos2::new(x, y1)], stroke);
                if r % 2 == 1 {
                    let x2 = srect.min.x + srect.width() * 0.75;
                    painter.line_segment([Pos2::new(x2, y0), Pos2::new(x2, y1)], stroke);
                }
            }
        }
        ShapeKind::Shield => {
            let cx = srect.center().x;
            let pts = vec![
                Pos2::new(cx, srect.min.y),
                Pos2::new(srect.max.x, srect.min.y + srect.height() * 0.18),
                Pos2::new(srect.max.x - srect.width() * 0.12, srect.max.y - srect.height() * 0.24),
                Pos2::new(cx, srect.max.y),
                Pos2::new(srect.min.x + srect.width() * 0.12, srect.max.y - srect.height() * 0.24),
                Pos2::new(srect.min.x, srect.min.y + srect.height() * 0.18),
            ];
            extrude_poly_25d(painter, &pts);
            painter.add(egui::Shape::convex_polygon(pts.clone(), fill, Stroke::NONE));
            let mut closed = pts;
            closed.push(closed[0]);
            draw_stroked_polyline(painter, &closed, stroke, node.style.border_style, dash_offset);
        }
        ShapeKind::Subprocess => {
            painter.rect_filled(srect, CornerRadius::same(2), fill);
            draw_rect_border(painter, srect, 2.0, stroke, node.style.border_style, dash_offset);
            let bar = (srect.width() * 0.12).clamp(8.0, 20.0);
            painter.line_segment([Pos2::new(srect.min.x + bar, srect.min.y), Pos2::new(srect.min.x + bar, srect.max.y)], stroke);
            painter.line_segment([Pos2::new(srect.max.x - bar, srect.min.y), Pos2::new(srect.max.x - bar, srect.max.y)], stroke);
        }
        ShapeKind::ManualInput => {
            let slope = (srect.height() * 0.24).clamp(8.0, 22.0);
            let pts = vec![
                Pos2::new(srect.min.x, srect.min.y + slope),
                srect.right_top(),
                srect.right_bottom(),
                srect.left_bottom(),
            ];
            extrude_poly_25d(painter, &pts);
            painter.add(egui::Shape::convex_polygon(pts.clone(), fill, Stroke::NONE));
            let mut closed = pts;
            closed.push(closed[0]);
            draw_stroked_polyline(painter, &closed, stroke, node.style.border_style, dash_offset);
        }
        ShapeKind::Delay => {
            let r = srect.height() * 0.5;
            let cx = (srect.max.x - r).max(srect.min.x + 8.0);
            let cy = srect.center().y;
            let mut pts = vec![srect.left_top(), Pos2::new(cx, srect.min.y)];
            let segs = 16;
            for i in 1..=segs {
                let a = -std::f32::consts::FRAC_PI_2 + (i as f32 / segs as f32) * std::f32::consts::PI;
                pts.push(Pos2::new(cx + a.cos() * r, cy + a.sin() * r));
            }
            pts.push(srect.left_bottom());
            extrude_poly_25d(painter, &pts);
            painter.add(egui::Shape::convex_polygon(pts.clone(), fill, Stroke::NONE));
            let mut closed = pts;
            closed.push(closed[0]);
            draw_stroked_polyline(painter, &closed, stroke, node.style.border_style, dash_offset);
        }
        ShapeKind::OffPage => {
            let tip = (srect.height() * 0.28).clamp(10.0, 24.0);
            let pts = vec![
                srect.left_top(),
                srect.right_top(),
                Pos2::new(srect.max.x, srect.max.y - tip),
                Pos2::new(srect.center().x, srect.max.y),
                Pos2::new(srect.min.x, srect.max.y - tip),
            ];
            extrude_poly_25d(painter, &pts);
            painter.add(egui::Shape::convex_polygon(pts.clone(), fill, Stroke::NONE));
            let mut closed = pts;
            closed.push(closed[0]);
            draw_stroked_polyline(painter, &closed, stroke, node.style.border_style, dash_offset);
        }
        ShapeKind::Triangle => {
            let pts = vec![
                Pos2::new(srect.center().x, srect.min.y),
                srect.right_bottom(),
                srect.left_bottom(),
            ];
            extrude_poly_25d(painter, &pts);
            painter.add(egui::Shape::convex_polygon(pts.clone(), fill, Stroke::NONE));
            let mut closed = pts;
            closed.push(closed[0]);
            draw_stroked_polyline(painter, &closed, stroke, node.style.border_style, dash_offset);
        }
        ShapeKind::TextBox => {
            let cr = (node.style.corner_radius * app.bridge.viewport.zoom).clamp(0.0, 20.0);
            if node.style.fill.a > 0.02 {
                painter.rect_filled(srect, cr, fill);
            }
            if !matches!(node.style.border_style, BorderStyle::None) {
                draw_rect_border(painter, srect, cr, stroke, node.style.border_style, dash_offset);
            } else if is_hovered && !is_selected {
                draw_rect_border(
                    painter,
                    srect,
                    cr,
                    Stroke::new(1.0_f32, Color32::from_rgba_unmultiplied(100, 116, 139, 130)),
                    BorderStyle::Dashed,
                    0.0,
                );
            }
        }
        ShapeKind::Note => {
            let fold = (srect.width().min(srect.height()) * 0.2).clamp(10.0, 22.0);
            let pts = vec![
                srect.left_top(),
                Pos2::new(srect.max.x - fold, srect.min.y),
                Pos2::new(srect.max.x, srect.min.y + fold),
                srect.right_bottom(),
                srect.left_bottom(),
            ];
            painter.add(egui::Shape::convex_polygon(pts.clone(), fill, Stroke::NONE));
            let mut closed = pts;
            closed.push(closed[0]);
            draw_stroked_polyline(painter, &closed, stroke, node.style.border_style, dash_offset);
            painter.line_segment(
                [Pos2::new(srect.max.x - fold, srect.min.y), Pos2::new(srect.max.x - fold, srect.min.y + fold)],
                stroke,
            );
            painter.line_segment(
                [Pos2::new(srect.max.x - fold, srect.min.y + fold), Pos2::new(srect.max.x, srect.min.y + fold)],
                stroke,
            );
        }
        ShapeKind::Hexagon => {
            let inset = srect.width() * 0.18;
            let cy = srect.center().y;
            let pts = vec![
                Pos2::new(srect.min.x + inset, srect.min.y),
                Pos2::new(srect.max.x - inset, srect.min.y),
                Pos2::new(srect.max.x, cy),
                Pos2::new(srect.max.x - inset, srect.max.y),
                Pos2::new(srect.min.x + inset, srect.max.y),
                Pos2::new(srect.min.x, cy),
            ];
            extrude_poly_25d(painter, &pts);
            painter.add(egui::Shape::convex_polygon(pts.clone(), fill, Stroke::NONE));
            let mut closed = pts;
            closed.push(closed[0]);
            draw_stroked_polyline(painter, &closed, stroke, node.style.border_style, dash_offset);
        }
        ShapeKind::Parallelogram => {
            let skew = srect.width() * 0.16;
            let pts = vec![
                Pos2::new(srect.min.x + skew, srect.min.y),
                Pos2::new(srect.max.x, srect.min.y),
                Pos2::new(srect.max.x - skew, srect.max.y),
                Pos2::new(srect.min.x, srect.max.y),
            ];
            extrude_poly_25d(painter, &pts);
            painter.add(egui::Shape::convex_polygon(pts.clone(), fill, Stroke::NONE));
            let mut closed = pts;
            closed.push(closed[0]);
            draw_stroked_polyline(painter, &closed, stroke, node.style.border_style, dash_offset);
        }
        ShapeKind::BrowserWindow => {
            painter.rect_filled(srect, CornerRadius::same(4), fill);
            let hh = (22.0 * app.bridge.viewport.zoom).clamp(14.0, 28.0);
            let hrect = EguiRect::from_min_size(srect.min, Vec2::new(srect.width(), hh));
            painter.rect_filled(hrect, CornerRadius::same(4), Color32::from_rgb(212, 218, 232));
            draw_rect_border(painter, srect, 4.0, stroke, node.style.border_style, dash_offset);
            painter.line_segment([hrect.left_bottom(), hrect.right_bottom()], stroke);
            for (i, c) in [
                Color32::from_rgb(239, 68, 68),
                Color32::from_rgb(245, 158, 11),
                Color32::from_rgb(34, 197, 94),
            ]
            .iter()
            .enumerate()
            {
                painter.circle_filled(
                    Pos2::new(srect.min.x + 10.0 + i as f32 * 10.0, srect.min.y + hh * 0.5),
                    3.2,
                    *c,
                );
            }
        }
        ShapeKind::MobileScreen => {
            painter.rect_filled(srect, CornerRadius::same(12), fill);
            draw_rect_border(painter, srect, 12.0, stroke, node.style.border_style, dash_offset);
            let notch = EguiRect::from_center_size(
                Pos2::new(srect.center().x, srect.min.y + 8.0),
                Vec2::new(srect.width() * 0.34, 4.0),
            );
            painter.rect_filled(notch, 2.0, stroke_col);
            painter.circle_stroke(Pos2::new(srect.center().x, srect.max.y - 10.0), 4.0, stroke);
        }
        ShapeKind::Section => {
            let is_scenario_scope = app.bridge.scene.is_scenario_boundary(node.id);
            let zoom = app.bridge.viewport.zoom;
            let header_h = (24.0 * zoom).clamp(4.0, 96.0);
            if is_scenario_scope {
                // Ultra-clean, whisper-quiet Scenario Boundary frame (wakes up gently on hover/select)
                let focused = is_selected || is_hovered;
                let is_dark = matches!(app.theme_mode, rustflow_core::ThemeMode::Dark);
                let body_fill = if focused {
                    Color32::from_rgba_unmultiplied(99, 102, 241, if is_dark { 18 } else { 12 })
                } else {
                    Color32::from_rgba_unmultiplied(148, 163, 184, if is_dark { 10 } else { 7 })
                };
                painter.rect_filled(srect, CornerRadius::same(corner as u8), body_fill);
                let bcol = if focused {
                    Color32::from_rgba_unmultiplied(99, 102, 241, 155)
                } else {
                    Color32::from_rgba_unmultiplied(148, 163, 184, 95)
                };
                let sec_stroke = Stroke::new((1.1 * zoom).clamp(0.9, 1.8), bcol);
                draw_rect_border(painter, srect, corner, sec_stroke, BorderStyle::Dashed, dash_offset);

                let title_sz = ((node.text_style.font_size.min(11.5)).max(9.5) * zoom).clamp(2.5, 48.0);
                let editing_this = app.editing_node == Some(node.id) && !app.editing_focus_body;
                if title_sz >= 3.0 && !editing_this {
                    let muted_title = if focused {
                        if is_dark { Color32::from_rgb(199, 210, 254) } else { Color32::from_rgb(71, 85, 105) }
                    } else {
                        Color32::from_rgba_unmultiplied(100, 116, 139, 175)
                    };
                    painter.text(
                        Pos2::new(srect.min.x + (10.0 * zoom).clamp(2.0, 20.0), srect.min.y + header_h * 0.5),
                        Align2::LEFT_CENTER,
                        &node.title,
                        FontId::proportional(title_sz),
                        muted_title,
                    );
                }
                // Minimal quiet inline tabs inside top-right of the boundary (no heavy boxes)
                if header_h >= 12.0 && srect.width() >= 110.0 {
                    let pills = section_scenario_pill_rects(srect, header_h, zoom, node.id, &app.bridge.scene);
                    let pill_font = (9.5 * zoom).clamp(7.0, 13.0);
                    for (prect, label, is_active, _accent, action) in pills {
                        let is_add = matches!(action, SectionScenarioPillAction::AddScenario);
                        if is_add && !focused {
                            continue;
                        }
                        let cr = CornerRadius::same((prect.height() * 0.35).clamp(2.0, 6.0) as u8);
                        if is_active {
                            let bg = if focused {
                                Color32::from_rgba_unmultiplied(99, 102, 241, 34)
                            } else {
                                Color32::from_rgba_unmultiplied(100, 116, 139, 22)
                            };
                            let fg = if focused {
                                if is_dark { Color32::from_rgb(199, 210, 254) } else { Color32::from_rgb(67, 56, 202) }
                            } else if is_dark {
                                Color32::from_rgb(203, 213, 225)
                            } else {
                                Color32::from_rgb(71, 85, 105)
                            };
                            painter.rect_filled(prect, cr, bg);
                            painter.text(prect.center(), Align2::CENTER_CENTER, label, FontId::proportional(pill_font), fg);
                        } else {
                            let fg = if focused {
                                Color32::from_rgba_unmultiplied(100, 116, 139, 210)
                            } else {
                                Color32::from_rgba_unmultiplied(148, 163, 184, 155)
                            };
                            painter.text(prect.center(), Align2::CENTER_CENTER, label, FontId::proportional(pill_font), fg);
                        }
                    }
                }
            } else {
                painter.rect_filled(srect, CornerRadius::same(corner as u8), fill);
                let header_rect = EguiRect::from_min_size(srect.min, Vec2::new(srect.width(), header_h));
                painter.rect_filled(
                    header_rect,
                    CornerRadius::same(corner as u8),
                    Color32::from_rgba_unmultiplied(185, 198, 224, (150.0 * opacity) as u8),
                );
                draw_rect_border(painter, srect, corner, stroke, node.style.border_style, dash_offset);
                let title_sz = (node.text_style.font_size.max(10.0) * zoom).clamp(2.5, 96.0);
                let editing_this = app.editing_node == Some(node.id) && !app.editing_focus_body;
                if title_sz >= 3.0 && !editing_this {
                    painter.text(
                        Pos2::new(srect.min.x + (10.0 * zoom).clamp(2.0, 24.0), srect.min.y + header_h * 0.5),
                        Align2::LEFT_CENTER,
                        &node.title,
                        FontId::proportional(title_sz),
                        to_color32(node.text_style.color),
                    );
                }
            }
        }
        ShapeKind::FolderTree => {
            painter.rect_filled(srect, CornerRadius::same(corner as u8), fill);
            let zoom = app.bridge.viewport.zoom;
            let header_h = (24.0 * zoom).clamp(4.0, 96.0);
            let header_rect = EguiRect::from_min_size(srect.min, Vec2::new(srect.width(), header_h));
            painter.rect_filled(header_rect, CornerRadius::same(4), Color32::from_rgb(218, 224, 236));
            draw_rect_border(painter, srect, corner, stroke, node.style.border_style, dash_offset);
            let title_sz = (12.0 * zoom).clamp(2.5, 96.0);
            let editing_this = app.editing_node == Some(node.id) && !app.editing_focus_body;
            if title_sz >= 3.0 && !editing_this {
                painter.text(
                    Pos2::new(srect.min.x + (8.0 * zoom).clamp(2.0, 20.0), srect.min.y + header_h * 0.5),
                    Align2::LEFT_CENTER,
                    &node.title,
                    FontId::proportional(title_sz),
                    to_color32(node.text_style.color),
                );
            }
            let row_h = (20.0 * zoom).clamp(3.0, 80.0);
            let item_sz = (11.5 * zoom).clamp(2.5, 96.0);
            let mut y = srect.min.y + header_h + (4.0 * zoom).clamp(1.0, 12.0);
            let mut hidden_depth: Option<u8> = None;
            if item_sz >= 3.0 {
                for item in &node.tree_items {
                    if let Some(hd) = hidden_depth {
                        if item.depth > hd {
                            continue;
                        } else {
                            hidden_depth = None;
                        }
                    }
                    if y + row_h > srect.max.y - 2.0 {
                        break;
                    }
                    let indent = item.depth as f32 * 14.0 * zoom;
                    let prefix = if item.is_folder {
                        if item.expanded { "v [D] " } else { "> [D] " }
                    } else {
                        "  [F] "
                    };
                    painter.text(
                        Pos2::new(srect.min.x + (8.0 * zoom).clamp(2.0, 20.0) + indent, y + row_h * 0.5),
                        Align2::LEFT_CENTER,
                        format!("{prefix}{}", item.label),
                        FontId::proportional(item_sz),
                        to_color32(node.text_style.color),
                    );
                    if item.is_folder && !item.expanded {
                        hidden_depth = Some(item.depth);
                    }
                    y += row_h;
                }
            }
        }
        ShapeKind::ErTable => {
            let is_dark = matches!(app.theme_mode, rustflow_core::ThemeMode::Dark);
            let card_bg = if fill.a() > 20 {
                fill
            } else if is_dark {
                Color32::from_rgb(24, 30, 44)
            } else {
                Color32::WHITE
            };
            let cr = corner.clamp(4.0, 12.0);
            painter.rect_filled(srect, CornerRadius::same(cr as u8), card_bg);
            let zoom = app.bridge.viewport.zoom;
            let header_h = (28.0 * zoom).clamp(6.0, 96.0);
            let hdr_col = Color32::from_rgba_unmultiplied(
                raw_stroke_col.r(),
                raw_stroke_col.g(),
                raw_stroke_col.b(),
                (235.0 * opacity).round() as u8,
            );
            let header_rect = EguiRect::from_min_size(srect.min, Vec2::new(srect.width(), header_h));
            painter.rect_filled(
                header_rect,
                CornerRadius {
                    nw: cr as u8,
                    ne: cr as u8,
                    sw: 0,
                    se: 0,
                },
                hdr_col,
            );
            draw_rect_border(painter, srect, cr, stroke, node.style.border_style, dash_offset);

            let pad_x = (9.0 * zoom).clamp(2.0, 18.0);
            let title_sz = (12.5 * zoom).clamp(2.5, 42.0);
            let editing_this = app.editing_node == Some(node.id) && !app.editing_focus_body;
            if title_sz >= 3.0 && !editing_this {
                let hdr_lum = 0.299 * hdr_col.r() as f32 + 0.587 * hdr_col.g() as f32 + 0.114 * hdr_col.b() as f32;
                let hdr_txt_col = if hdr_lum > 165.0 {
                    Color32::from_rgb(15, 23, 42)
                } else {
                    Color32::WHITE
                };
                painter.text(
                    Pos2::new(srect.min.x + pad_x, srect.min.y + header_h * 0.5),
                    Align2::LEFT_CENTER,
                    &node.title,
                    FontId::proportional(title_sz),
                    hdr_txt_col,
                );
            }

            let rows = rustflow_core::parse_er_table_rows(&node.body);
            let row_h = (21.0 * zoom).clamp(4.0, 64.0);
            let font_sz = (10.8 * zoom).clamp(2.5, 32.0);
            let badge_sz = (8.5 * zoom).clamp(2.5, 24.0);
            let mut y = srect.min.y + header_h + (2.0 * zoom).clamp(1.0, 6.0);
            let divider_col = if is_dark {
                Color32::from_rgba_unmultiplied(148, 163, 184, 38)
            } else {
                Color32::from_rgba_unmultiplied(15, 23, 42, 24)
            };
            let zebra_col = if is_dark {
                Color32::from_rgba_unmultiplied(255, 255, 255, 10)
            } else {
                Color32::from_rgba_unmultiplied(15, 23, 42, 8)
            };
            let name_col = if is_dark {
                Color32::from_rgb(226, 232, 240)
            } else {
                to_color32(node.text_style.color)
            };
            let type_col = if is_dark {
                Color32::from_rgb(148, 163, 184)
            } else {
                Color32::from_rgb(71, 85, 105)
            };

            if font_sz >= 3.0 {
                let clipped = painter.with_clip_rect(srect.shrink(1.5));
                for (r_idx, row) in rows.iter().enumerate() {
                    if y + row_h * 0.7 > srect.max.y - 2.0 {
                        break;
                    }
                    let row_rect = EguiRect::from_min_size(
                        Pos2::new(srect.min.x + 1.0, y),
                        Vec2::new((srect.width() - 2.0).max(4.0), row_h),
                    );
                    if r_idx % 2 == 1 {
                        clipped.rect_filled(row_rect, 0.0, zebra_col);
                    }
                    if r_idx > 0 {
                        clipped.line_segment(
                            [Pos2::new(row_rect.min.x, y), Pos2::new(row_rect.max.x, y)],
                            Stroke::new(0.75_f32, divider_col),
                        );
                    }

                    let badge_w = (30.0 * zoom).clamp(10.0, 56.0);
                    let badge_h = (13.5 * zoom).clamp(4.0, 26.0);
                    let bx = srect.min.x + pad_x;
                    let cy = y + row_h * 0.5;
                    let b_str = row.badge.as_str();
                    let badge_fill = match b_str {
                        "PK" => Some(Color32::from_rgb(217, 119, 6)),
                        "FK" => Some(Color32::from_rgb(79, 70, 229)),
                        "UQ" | "UNI" | "UNIQUE" => Some(Color32::from_rgb(147, 51, 234)),
                        "IDX" | "INDEX" | "GIN" | "BTREE" => Some(Color32::from_rgb(13, 148, 136)),
                        "NN" | "CHK" => Some(Color32::from_rgb(100, 116, 139)),
                        _ => None,
                    };
                    if let Some(bf) = badge_fill {
                        let brect = EguiRect::from_center_size(
                            Pos2::new(bx + badge_w * 0.5, cy),
                            Vec2::new(badge_w, badge_h),
                        );
                        clipped.rect_filled(brect, (3.0 * zoom).clamp(1.5, 5.0), bf);
                        if badge_sz >= 4.0 {
                            let short_b = match b_str {
                                "UNIQUE" => "UQ",
                                "INDEX" => "IDX",
                                other => other,
                            };
                            clipped.text(
                                brect.center(),
                                Align2::CENTER_CENTER,
                                short_b,
                                FontId::proportional(badge_sz),
                                Color32::WHITE,
                            );
                        }
                    } else {
                        clipped.circle_filled(
                            Pos2::new(bx + badge_w * 0.5, cy),
                            (2.2 * zoom).clamp(1.0, 4.0),
                            type_col,
                        );
                    }

                    let name_x = bx + badge_w + (6.0 * zoom).clamp(2.0, 12.0);
                    clipped.text(
                        Pos2::new(name_x, cy),
                        Align2::LEFT_CENTER,
                        &row.name,
                        FontId::proportional(font_sz),
                        name_col,
                    );

                    let right_text = if !row.col_type.is_empty() && !row.extra.is_empty() && srect.width() > 210.0 * zoom {
                        format!("{} {}", row.col_type, row.extra)
                    } else if !row.col_type.is_empty() {
                        row.col_type.clone()
                    } else {
                        row.extra.clone()
                    };
                    if !right_text.is_empty() {
                        clipped.text(
                            Pos2::new(srect.max.x - pad_x, cy),
                            Align2::RIGHT_CENTER,
                            right_text,
                            FontId::proportional((font_sz * 0.90).max(2.5)),
                            type_col,
                        );
                    }
                    y += row_h;
                }
            }
        }
        ShapeKind::Collapsible => {
            painter.rect_filled(srect, CornerRadius::same(corner as u8), fill);
            let zoom = app.bridge.viewport.zoom;
            let header_h = (30.0 * zoom).clamp(5.0, 110.0);
            let header_rect = EguiRect::from_min_size(srect.min, Vec2::new(srect.width(), header_h));
            painter.rect_filled(header_rect, CornerRadius::same(4), Color32::from_rgb(220, 226, 238));
            draw_rect_border(painter, srect, corner, stroke, node.style.border_style, dash_offset);
            let chev = if node.collapsed { ">" } else { "v" };
            let title_sz = (12.5 * zoom).clamp(2.5, 96.0);
            if title_sz >= 3.0 {
                painter.text(
                    Pos2::new(srect.min.x + (10.0 * zoom).clamp(2.0, 24.0), srect.min.y + header_h * 0.5),
                    Align2::LEFT_CENTER,
                    format!("{chev} {}", node.title),
                    FontId::proportional(title_sz),
                    to_color32(node.text_style.color),
                );
            }
            let body_sz = (11.0 * zoom).clamp(2.5, 96.0);
            if !node.collapsed && !node.body.is_empty() && body_sz >= 3.0 {
                painter.text(
                    Pos2::new(
                        srect.min.x + (10.0 * zoom).clamp(2.0, 24.0),
                        srect.min.y + header_h + (10.0 * zoom).clamp(2.0, 24.0),
                    ),
                    Align2::LEFT_TOP,
                    &node.body,
                    FontId::proportional(body_sz),
                    to_color32(node.text_style.color),
                );
            }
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
            let shade = |c: Color32, f: f32| -> Color32 {
                Color32::from_rgba_unmultiplied(
                    (c.r() as f32 * f).clamp(0.0, 255.0).round() as u8,
                    (c.g() as f32 * f).clamp(0.0, 255.0).round() as u8,
                    (c.b() as f32 * f).clamp(0.0, 255.0).round() as u8,
                    c.a(),
                )
            };
            // Use user's custom fill when non-white, otherwise use rich per-model 2.5D palette
            let is_default_white =
                node.style.fill.r > 0.96 && node.style.fill.g > 0.96 && node.style.fill.b > 0.96;
            let base = if !is_default_white {
                fill
            } else {
                let raw = match node.shape {
                    ShapeKind::IsoServer => Color32::from_rgb(71, 85, 105),
                    ShapeKind::IsoDatabase => Color32::from_rgb(59, 130, 246),
                    ShapeKind::IsoPlatform => Color32::from_rgb(165, 180, 252),
                    ShapeKind::IsoRouter => Color32::from_rgb(14, 165, 233),
                    ShapeKind::IsoLoadBalancer => Color32::from_rgb(16, 185, 129),
                    ShapeKind::IsoFirewall => Color32::from_rgb(239, 68, 68),
                    ShapeKind::IsoDisk => Color32::from_rgb(100, 116, 139),
                    ShapeKind::IsoLaptop => Color32::from_rgb(59, 130, 246),
                    ShapeKind::IsoCloud => Color32::from_rgb(125, 211, 252),
                    _ => Color32::from_rgb(99, 102, 241),
                };
                Color32::from_rgba_unmultiplied(raw.r(), raw.g(), raw.b(), fill.a())
            };
            let top_c = shade(base, 1.32);
            let left_c = shade(base, 0.96);
            let right_c = shade(base, 0.68);
            let rim = Stroke::new((1.2 * app.bridge.viewport.zoom).clamp(0.9, 2.2), shade(base, 0.48));
            let detail = Stroke::new((1.1 * app.bridge.viewport.zoom).clamp(0.8, 2.0), Color32::from_rgba_unmultiplied(255, 255, 255, 215));

            let cx = srect.center().x;
            let model_h = if matches!(node.shape, ShapeKind::IsoPlatform) {
                srect.height() * 0.92
            } else {
                srect.height() * 0.78
            };
            let cy = srect.min.y + model_h * 0.5;
            let zoom = app.bridge.viewport.zoom;
            let sh_col = Color32::from_rgba_unmultiplied(15, 23, 42, (36.0 * opacity) as u8);
            let sh_off = Vec2::new(3.0 * zoom, 6.0 * zoom);
            let ellipse_pts = |ecx: f32, ecy: f32, rx: f32, ry: f32, segs: usize| -> Vec<Pos2> {
                (0..segs)
                    .map(|i| {
                        let a = (i as f32) * std::f32::consts::TAU / (segs as f32);
                        Pos2::new(ecx + rx * a.cos(), ecy + ry * a.sin())
                    })
                    .collect()
            };

            match node.shape {
                ShapeKind::IsoLoadBalancer => {
                    // 3D Hexagonal Hub matching palette & 3D view
                    let rx = srect.width() * 0.44;
                    let ry = model_h * 0.25;
                    let ex = model_h * 0.26;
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
                    if !skip_shadows {
                        let sh_pts: Vec<Pos2> = bot_h.iter().map(|&p| p + sh_off).collect();
                        painter.add(egui::Shape::convex_polygon(sh_pts, sh_col, Stroke::NONE));
                    }
                    // Front 3 side faces (indices 0->1->2->3 are the lower-front half of the hexagon)
                    for i in 0..3 {
                        let j = i + 1;
                        let col = if i == 0 {
                            right_c
                        } else if i == 1 {
                            shade(base, 0.82)
                        } else {
                            left_c
                        };
                        painter.add(egui::Shape::convex_polygon(
                            vec![top_h[i], top_h[j], bot_h[j], bot_h[i]],
                            col,
                            rim,
                        ));
                    }
                    painter.add(egui::Shape::convex_polygon(top_h.clone(), top_c, rim));
                    // Specular highlight along front top edges
                    let spec = Stroke::new(1.0_f32, Color32::from_rgba_unmultiplied(255, 255, 255, 135));
                    for i in 0..3 {
                        painter.line_segment([top_h[i], top_h[i + 1]], spec);
                    }
                    // Traffic routing cross + center hub dot
                    let tc = Pos2::new(cx, top_cy);
                    painter.line_segment([Pos2::new(tc.x - rx * 0.48, tc.y), Pos2::new(tc.x + rx * 0.48, tc.y)], detail);
                    painter.line_segment([Pos2::new(tc.x, tc.y - ry * 0.52), Pos2::new(tc.x, tc.y + ry * 0.52)], detail);
                    painter.circle_filled(tc, (3.2 * zoom).clamp(2.0, 5.5), Color32::WHITE);
                }
                ShapeKind::IsoDatabase | ShapeKind::IsoDisk | ShapeKind::IsoRouter => {
                    // True 3D Cylinder / Flat Disc matching palette & 3D view
                    let rx = srect.width() * 0.42;
                    let ry = model_h * 0.19;
                    let body_h = match node.shape {
                        ShapeKind::IsoDatabase => model_h * 0.46,
                        _ => model_h * 0.24,
                    };
                    let top_cy = cy - body_h * 0.45 + if matches!(node.shape, ShapeKind::IsoRouter) { model_h * 0.08 } else { 0.0 };
                    let bot_cy = top_cy + body_h;
                    let bot_ell = ellipse_pts(cx, bot_cy, rx, ry, 24);
                    if !skip_shadows {
                        let sh_pts: Vec<Pos2> = bot_ell.iter().map(|&p| p + sh_off).collect();
                        painter.add(egui::Shape::convex_polygon(sh_pts, sh_col, Stroke::NONE));
                    }
                    painter.add(egui::Shape::convex_polygon(bot_ell, right_c, rim));
                    // Shaded curved cylinder wall (left bright -> right darker)
                    let wall_segs = 12usize;
                    for i in 0..wall_segs {
                        let a0 = (i as f32 / wall_segs as f32) * std::f32::consts::PI;
                        let a1 = ((i + 1) as f32 / wall_segs as f32) * std::f32::consts::PI;
                        let x0 = cx + rx * a0.cos();
                        let x1 = cx + rx * a1.cos();
                        let y0t = top_cy + ry * a0.sin();
                        let y1t = top_cy + ry * a1.sin();
                        let y0b = bot_cy + ry * a0.sin();
                        let y1b = bot_cy + ry * a1.sin();
                        let shade_f = 0.66 + 0.34 * ((i as f32 + 0.5) / wall_segs as f32);
                        painter.add(egui::Shape::convex_polygon(
                            vec![Pos2::new(x0, y0t), Pos2::new(x1, y1t), Pos2::new(x1, y1b), Pos2::new(x0, y0b)],
                            shade(base, shade_f),
                            Stroke::NONE,
                        ));
                    }
                    painter.line_segment([Pos2::new(cx - rx, top_cy), Pos2::new(cx - rx, bot_cy)], rim);
                    painter.line_segment([Pos2::new(cx + rx, top_cy), Pos2::new(cx + rx, bot_cy)], rim);
                    // Curved bottom rim arc
                    let bot_arc: Vec<Pos2> = (0..=16)
                        .map(|i| {
                            let a = (i as f32 / 16.0) * std::f32::consts::PI;
                            Pos2::new(cx + rx * a.cos(), bot_cy + ry * a.sin())
                        })
                        .collect();
                    painter.add(egui::Shape::line(bot_arc, rim));
                    if matches!(node.shape, ShapeKind::IsoDatabase) {
                        for frac in [0.34_f32, 0.67] {
                            let ry_y = top_cy + body_h * frac;
                            let ring_arc: Vec<Pos2> = (0..=14)
                                .map(|i| {
                                    let a = (i as f32 / 14.0) * std::f32::consts::PI;
                                    Pos2::new(cx + rx * a.cos(), ry_y + ry * a.sin())
                                })
                                .collect();
                            painter.add(egui::Shape::line(ring_arc, detail));
                        }
                    }
                    let top_ell = ellipse_pts(cx, top_cy, rx, ry, 24);
                    painter.add(egui::Shape::convex_polygon(top_ell, top_c, rim));
                    if matches!(node.shape, ShapeKind::IsoDisk) {
                        let inner = ellipse_pts(cx, top_cy, rx * 0.42, ry * 0.42, 18);
                        painter.add(egui::Shape::closed_line(inner, detail));
                        painter.circle_filled(Pos2::new(cx, top_cy), (2.8 * zoom).clamp(1.8, 4.8), Color32::WHITE);
                    } else if matches!(node.shape, ShapeKind::IsoRouter) {
                        let ar = rx * 0.48;
                        painter.line_segment([Pos2::new(cx - ar, top_cy), Pos2::new(cx + ar, top_cy)], detail);
                        painter.line_segment([Pos2::new(cx, top_cy - ry * 0.55), Pos2::new(cx, top_cy + ry * 0.55)], detail);
                        painter.circle_filled(Pos2::new(cx, top_cy), (2.6 * zoom).clamp(1.6, 4.5), Color32::WHITE);
                        // Twin standing antennas
                        for ox in [-rx * 0.52, rx * 0.52] {
                            let a0 = Pos2::new(cx + ox, top_cy - ry * 0.30);
                            let a1 = Pos2::new(cx + ox, top_cy - ry * 0.30 - model_h * 0.30);
                            painter.line_segment([a0, a1], Stroke::new((1.6 * zoom).clamp(1.1, 3.0), shade(base, 0.45)));
                            painter.circle_filled(a1, (2.6 * zoom).clamp(1.6, 4.5), Color32::from_rgb(56, 189, 248));
                        }
                    }
                }
                ShapeKind::IsoCloud => {
                    // 3D Sculpted Puffy Cloud (no square cube underneath)
                    let base_y = cy + model_h * 0.16;
                    let base_rx = srect.width() * 0.44;
                    let base_ry = model_h * 0.19;
                    if !skip_shadows {
                        let sh_pts = ellipse_pts(cx + sh_off.x, base_y + sh_off.y + 4.0 * zoom, base_rx, base_ry, 20);
                        painter.add(egui::Shape::convex_polygon(sh_pts, sh_col, Stroke::NONE));
                    }
                    painter.add(egui::Shape::convex_polygon(
                        ellipse_pts(cx, base_y + 4.0 * zoom, base_rx, base_ry, 20),
                        right_c,
                        Stroke::NONE,
                    ));
                    painter.add(egui::Shape::convex_polygon(
                        ellipse_pts(cx, base_y, base_rx, base_ry, 20),
                        left_c,
                        rim,
                    ));
                    for (ox, oy, rad) in [
                        (-srect.width() * 0.21, -model_h * 0.02, srect.width() * 0.22),
                        (srect.width() * 0.21, 0.0, srect.width() * 0.20),
                        (0.0, -model_h * 0.12, srect.width() * 0.26),
                    ] {
                        let p = Pos2::new(cx + ox, cy + oy);
                        painter.circle_filled(p, rad, top_c);
                        painter.circle_stroke(p, rad, rim);
                    }
                    // Smooth inner highlight merge so puff outlines look soft
                    painter.circle_filled(Pos2::new(cx, cy - model_h * 0.04), srect.width() * 0.21, top_c);
                }
                ShapeKind::IsoLaptop => {
                    // Sleek 2.5D Workstation Laptop (keyboard deck + standing display)
                    let ky = cy + model_h * 0.20;
                    let kw = srect.width() * 0.44;
                    let kh = model_h * 0.18;
                    let base_pts = vec![
                        Pos2::new(cx - kw * 0.72, ky - kh),
                        Pos2::new(cx + kw * 0.72, ky - kh),
                        Pos2::new(cx + kw, ky + kh),
                        Pos2::new(cx - kw, ky + kh),
                    ];
                    if !skip_shadows {
                        let sh_pts: Vec<Pos2> = base_pts.iter().map(|&p| p + sh_off).collect();
                        painter.add(egui::Shape::convex_polygon(sh_pts, sh_col, Stroke::NONE));
                    }
                    // Thin keyboard deck thickness lip
                    let lip_h = (5.0 * zoom).clamp(2.0, 9.0);
                    painter.add(egui::Shape::convex_polygon(
                        vec![
                            Pos2::new(cx - kw, ky + kh),
                            Pos2::new(cx + kw, ky + kh),
                            Pos2::new(cx + kw, ky + kh + lip_h),
                            Pos2::new(cx - kw, ky + kh + lip_h),
                        ],
                        right_c,
                        rim,
                    ));
                    painter.add(egui::Shape::convex_polygon(base_pts, left_c, rim));
                    // Standing display bezel + glowing screen
                    let scr_h = model_h * 0.48;
                    let scr = vec![
                        Pos2::new(cx - kw * 0.72, ky - kh),
                        Pos2::new(cx + kw * 0.72, ky - kh),
                        Pos2::new(cx + kw * 0.72, ky - kh - scr_h),
                        Pos2::new(cx - kw * 0.72, ky - kh - scr_h),
                    ];
                    painter.add(egui::Shape::convex_polygon(scr, Color32::from_rgb(30, 41, 59), rim));
                    let pad_x = kw * 0.12;
                    let pad_y = (scr_h * 0.10).max(2.0);
                    let inner_scr = EguiRect::from_min_max(
                        Pos2::new(cx - kw * 0.72 + pad_x, ky - kh - scr_h + pad_y),
                        Pos2::new(cx + kw * 0.72 - pad_x, ky - kh - pad_y),
                    );
                    painter.rect_filled(inner_scr, 2.0, Color32::from_rgb(56, 189, 248));
                }
                _ => {
                    // IsoCube, IsoServer, IsoPlatform, IsoFirewall
                    let w2 = match node.shape {
                        ShapeKind::IsoServer => srect.width() * 0.36,
                        ShapeKind::IsoPlatform => srect.width() * 0.46,
                        _ => srect.width() * 0.44,
                    };
                    let h_top = match node.shape {
                        ShapeKind::IsoPlatform => model_h * 0.36,
                        ShapeKind::IsoServer => model_h * 0.20,
                        ShapeKind::IsoFirewall => model_h * 0.18,
                        _ => model_h * 0.27,
                    };
                    let extrude = match node.shape {
                        ShapeKind::IsoPlatform => model_h * 0.14,
                        ShapeKind::IsoServer => model_h * 0.56,
                        ShapeKind::IsoFirewall => model_h * 0.46,
                        _ => model_h * 0.40,
                    };
                    let top_y = srect.min.y + (model_h - (h_top * 2.0 + extrude)).max(4.0) * 0.5;
                    let p_top = Pos2::new(cx, top_y);
                    let p_right = Pos2::new(cx + w2, top_y + h_top);
                    let p_mid = Pos2::new(cx, top_y + h_top * 2.0);
                    let p_left = Pos2::new(cx - w2, top_y + h_top);
                    let b_right = Pos2::new(p_right.x, p_right.y + extrude);
                    let b_mid = Pos2::new(p_mid.x, p_mid.y + extrude);
                    let b_left = Pos2::new(p_left.x, p_left.y + extrude);

                    if !skip_shadows {
                        painter.add(egui::Shape::convex_polygon(
                            vec![
                                p_top + Vec2::new(0.0, extrude) + sh_off,
                                b_right + sh_off,
                                b_mid + sh_off,
                                b_left + sh_off,
                            ],
                            sh_col,
                            Stroke::NONE,
                        ));
                    }

                    painter.add(egui::Shape::convex_polygon(vec![p_left, p_mid, b_mid, b_left], left_c, rim));
                    painter.add(egui::Shape::convex_polygon(vec![p_mid, p_right, b_right, b_mid], right_c, rim));
                    painter.add(egui::Shape::convex_polygon(vec![p_top, p_right, p_mid, p_left], top_c, rim));

                    let spec = Stroke::new(1.0_f32, Color32::from_rgba_unmultiplied(255, 255, 255, 130));
                    painter.line_segment([p_left, p_mid], spec);
                    painter.line_segment([p_mid, p_right], spec);

                    match node.shape {
                        ShapeKind::IsoServer => {
                            for i in 1..=3 {
                                let f = i as f32 / 4.0;
                                let ly = p_left.y + extrude * f;
                                let my = p_mid.y + extrude * f;
                                painter.line_segment([Pos2::new(p_left.x + 3.0, ly), Pos2::new(p_mid.x - 3.0, my)], detail);
                                let led_col = if i == 1 {
                                    Color32::from_rgb(34, 197, 94)
                                } else {
                                    Color32::from_rgb(56, 189, 248)
                                };
                                painter.circle_filled(
                                    Pos2::new(p_left.x + (p_mid.x - p_left.x) * 0.22, ly - 3.0),
                                    (2.4 * zoom).clamp(1.6, 4.0),
                                    led_col,
                                );
                            }
                        }
                        ShapeKind::IsoFirewall => {
                            for f in [0.33, 0.66] {
                                let ly = p_left.y + extrude * f;
                                let my = p_mid.y + extrude * f;
                                let ry = p_right.y + extrude * f;
                                painter.line_segment([Pos2::new(p_left.x, ly), Pos2::new(p_mid.x, my)], detail);
                                painter.line_segment([Pos2::new(p_mid.x, my), Pos2::new(p_right.x, ry)], detail);
                            }
                            let mx = (p_left.x + p_mid.x) * 0.5;
                            let my0 = (p_left.y + p_mid.y) * 0.5;
                            painter.line_segment([Pos2::new(mx, my0), Pos2::new(mx, my0 + extrude)], detail);
                        }
                        _ => {}
                    }
                }
            }
        }
        ShapeKind::ImageNode => {
            painter.rect_filled(srect, CornerRadius::same(corner as u8), fill);
            draw_rect_border(painter, srect, corner, stroke, node.style.border_style, dash_offset);
            let inner = srect.shrink(5.0);
            if let Some(tex) = app.image_textures.get(&node.id) {
                let uv = EguiRect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0));
                painter.image(tex.id(), inner, uv, Color32::WHITE);
            } else {
                painter.rect_filled(inner, CornerRadius::same(4), Color32::from_rgb(230, 236, 245));
                painter.text(
                    inner.center(),
                    Align2::CENTER_CENTER,
                    format!("[IMG] Drop or Upload\n{}", node.title),
                    FontId::proportional((11.5 * app.bridge.viewport.zoom).round().clamp(8.0, 18.0)),
                    Color32::from_rgb(70, 82, 104),
                );
            }
        }
        ShapeKind::SketchPad => {
            let zoom = app.bridge.viewport.zoom;
            let is_active_pad = app.drawing_pad_node == Some(node.id);
            painter.rect_filled(srect, CornerRadius::same(corner as u8), fill);
            let pad_stroke = if is_active_pad {
                Stroke::new((2.2 * zoom.sqrt()).clamp(1.6, 3.5), Color32::from_rgb(37, 99, 235))
            } else {
                stroke
            };
            draw_rect_border(painter, srect, corner, pad_stroke, node.style.border_style, dash_offset);

            let body_world = node.sketch_pad_body_rect();
            let body_screen = rect_to_screen(canvas_rect, app, body_world);
            let hdr_y = body_screen.min.y - (2.0 * zoom).clamp(1.0, 6.0);

            // Subtle header strip
            let hdr_rect = EguiRect::from_min_max(
                srect.min,
                Pos2::new(srect.max.x, hdr_y.clamp(srect.min.y + 4.0, srect.max.y)),
            );
            painter.rect_filled(
                hdr_rect,
                CornerRadius {
                    nw: corner as u8,
                    ne: corner as u8,
                    sw: 0,
                    se: 0,
                },
                if is_active_pad {
                    Color32::from_rgba_unmultiplied(219, 234, 254, 220)
                } else {
                    Color32::from_rgba_unmultiplied(241, 245, 249, 220)
                },
            );
            painter.line_segment(
                [Pos2::new(srect.min.x, hdr_rect.max.y), Pos2::new(srect.max.x, hdr_rect.max.y)],
                Stroke::new((1.0 * zoom).clamp(0.5, 2.0), Color32::from_rgb(203, 213, 225)),
            );

            // Header title & active status badge
            let hdr_font = (11.5 * zoom).clamp(3.0, 42.0);
            if hdr_font >= 4.0 {
                let editing_this = app.editing_node == Some(node.id) && !app.editing_focus_body;
                if !editing_this {
                    painter.text(
                        Pos2::new(srect.min.x + (10.0 * zoom).clamp(3.0, 18.0), hdr_rect.center().y),
                        Align2::LEFT_CENTER,
                        &node.title,
                        FontId::proportional(hdr_font),
                        to_color32(node.text_style.color),
                    );
                }
                let badge_txt = if is_active_pad {
                    if app.sketch_eraser_mode {
                        "ERASER"
                    } else {
                        app.sketch_pen_style.label()
                    }
                } else if node.sketch_strokes.is_empty() {
                    "Double-click to draw"
                } else {
                    ""
                };
                if !badge_txt.is_empty() {
                    let bfont = (9.5 * zoom).clamp(3.0, 28.0);
                    if bfont >= 4.5 {
                        painter.text(
                            Pos2::new(srect.max.x - (10.0 * zoom).clamp(3.0, 18.0), hdr_rect.center().y),
                            Align2::RIGHT_CENTER,
                            badge_txt,
                            FontId::proportional(bfont),
                            if is_active_pad {
                                Color32::from_rgb(29, 78, 216)
                            } else {
                                Color32::from_rgb(148, 163, 184)
                            },
                        );
                    }
                }
            }

            // Faint dot-paper grid inside the sketch body when zoomed reasonably
            let clipped = painter.with_clip_rect(body_screen.intersect(canvas_rect));
            let dot_step = 18.0 * zoom;
            if dot_step >= 8.0 {
                let dot_col = Color32::from_rgba_unmultiplied(148, 163, 184, 55);
                let mut gy = body_screen.min.y + dot_step * 0.6;
                while gy < body_screen.max.y - 2.0 {
                    let mut gx = body_screen.min.x + dot_step * 0.6;
                    while gx < body_screen.max.x - 2.0 {
                        clipped.circle_filled(Pos2::new(gx, gy), (1.0 * zoom).clamp(0.6, 2.0), dot_col);
                        gx += dot_step;
                    }
                    gy += dot_step;
                }
            }

            let fit_world = node.sketch_fit_rect(body_world);
            let fit_screen = rect_to_screen(canvas_rect, app, fit_world);
            let ref_w = if node.sketch_ref_size[0] > 1.0 {
                node.sketch_ref_size[0]
            } else {
                body_world.width.max(1.0)
            };
            let stroke_zoom = (fit_screen.width() / ref_w).clamp(0.1, 10.0);

            // Draw committed strokes
            for sk in &node.sketch_strokes {
                draw_sketch_stroke_2d(
                    &clipped,
                    fit_screen,
                    &sk.points,
                    &sk.pressures,
                    sk.color,
                    sk.width,
                    sk.pen_style,
                    stroke_zoom,
                );
            }
            // Draw in-progress remote strokes from collaborators live
            for ((_, nid), rsk) in &app.collab.remote_sketch_strokes {
                if *nid == node.id {
                    draw_sketch_stroke_2d(
                        &clipped,
                        fit_screen,
                        &rsk.points,
                        &rsk.pressures,
                        rustflow_core::ColorRgba::new(rsk.color[0], rsk.color[1], rsk.color[2], rsk.color[3]),
                        rsk.width,
                        pen_style_from_label(&rsk.pen_style),
                        stroke_zoom,
                    );
                }
            }
            // Draw in-progress stroke live
            if is_active_pad {
                if let Some(active_pts) = &app.active_sketch_stroke {
                    let active_p = app.active_sketch_pressures.as_deref().unwrap_or(&[]);
                    draw_sketch_stroke_2d(
                        &clipped,
                        fit_screen,
                        active_pts,
                        active_p,
                        app.sketch_pen_color,
                        app.sketch_pen_width,
                        app.sketch_pen_style,
                        stroke_zoom,
                    );
                }
            }
        }
        ShapeKind::Timeline => {
            extrude_rrect_25d(painter, srect, corner);
            painter.rect_filled(srect, CornerRadius::same(corner as u8), fill);
            draw_rect_border(painter, srect, corner, stroke, node.style.border_style, dash_offset);
            let zoom = app.bridge.viewport.zoom;
            let pad = (14.0 * zoom).clamp(4.0, 28.0);
            let hdr_h = (28.0 * zoom).clamp(10.0, 48.0);
            let title_sz = (13.0 * zoom).clamp(5.0, 26.0);
            if title_sz >= 5.5 && !node.title.is_empty() {
                painter.text(
                    Pos2::new(srect.min.x + pad, srect.min.y + hdr_h * 0.56),
                    Align2::LEFT_CENTER,
                    &node.title,
                    FontId::proportional(title_sz),
                    to_color32(node.text_style.color),
                );
            }
            let items = &node.timeline_items;
            let n = items.len();
            if n > 0 {
                let track_y = srect.min.y + hdr_h + (srect.height() - hdr_h) * 0.44;
                let x0 = srect.min.x + pad * 2.2;
                let x1 = (srect.max.x - pad * 2.2).max(x0 + 8.0);
                painter.line_segment(
                    [Pos2::new(x0, track_y), Pos2::new(x1, track_y)],
                    Stroke::new((3.0 * zoom).clamp(1.2, 6.0), Color32::from_rgb(203, 213, 225)),
                );
                let mut done_frac = 0.0_f32;
                for (i, item) in items.iter().enumerate() {
                    let pos_f = if n == 1 { 0.5 } else { i as f32 / (n - 1) as f32 };
                    if item.progress > 0.01 {
                        done_frac = done_frac.max(pos_f);
                    }
                }
                if done_frac > 0.0 {
                    painter.line_segment(
                        [Pos2::new(x0, track_y), Pos2::new(x0 + (x1 - x0) * done_frac, track_y)],
                        Stroke::new((3.4 * zoom).clamp(1.5, 7.0), Color32::from_rgb(16, 185, 129)),
                    );
                }
                let node_r = (8.0 * zoom).clamp(3.0, 14.0);
                let date_sz = (10.5 * zoom).clamp(5.0, 18.0);
                let lbl_sz = (11.5 * zoom).clamp(5.0, 20.0);
                let det_sz = (9.5 * zoom).clamp(5.0, 16.0);
                let palette_cols = [
                    Color32::from_rgb(16, 185, 129),
                    Color32::from_rgb(59, 130, 246),
                    Color32::from_rgb(139, 92, 246),
                    Color32::from_rgb(245, 158, 11),
                    Color32::from_rgb(236, 72, 153),
                ];
                for (i, item) in items.iter().enumerate() {
                    let frac = if n == 1 { 0.5 } else { i as f32 / (n - 1) as f32 };
                    let px = x0 + (x1 - x0) * frac;
                    let dot_col = if let Some(c) = item.color {
                        to_color32(c)
                    } else if item.progress >= 0.99 {
                        Color32::from_rgb(16, 185, 129)
                    } else if item.progress > 0.01 {
                        Color32::from_rgb(59, 130, 246)
                    } else {
                        palette_cols[i % palette_cols.len()].gamma_multiply(0.55)
                    };
                    if item.progress > 0.01 && item.progress < 0.99 {
                        painter.circle_stroke(
                            Pos2::new(px, track_y),
                            node_r * 1.45,
                            Stroke::new((1.6 * zoom).clamp(1.0, 3.0), Color32::from_rgba_unmultiplied(59, 130, 246, 110)),
                        );
                    }
                    painter.circle_filled(Pos2::new(px, track_y), node_r, dot_col);
                    painter.circle_stroke(Pos2::new(px, track_y), node_r, Stroke::new((1.8 * zoom).clamp(0.8, 3.0), Color32::WHITE));
                    if date_sz >= 5.5 && !item.date.is_empty() {
                        painter.text(
                            Pos2::new(px, track_y - node_r - (8.0 * zoom).clamp(3.0, 14.0)),
                            Align2::CENTER_BOTTOM,
                            &item.date,
                            FontId::proportional(date_sz),
                            Color32::from_rgb(100, 116, 139),
                        );
                    }
                    if lbl_sz >= 5.5 && !item.title.is_empty() {
                        painter.text(
                            Pos2::new(px, track_y + node_r + (7.0 * zoom).clamp(3.0, 14.0)),
                            Align2::CENTER_TOP,
                            &item.title,
                            FontId::proportional(lbl_sz),
                            to_color32(node.text_style.color),
                        );
                    }
                    if det_sz >= 6.0 && !item.detail.is_empty() {
                        painter.text(
                            Pos2::new(px, track_y + node_r + lbl_sz + (10.0 * zoom).clamp(4.0, 18.0)),
                            Align2::CENTER_TOP,
                            &item.detail,
                            FontId::proportional(det_sz),
                            Color32::from_rgb(100, 116, 139),
                        );
                    }
                }
            }
        }
        ShapeKind::GanttChart => {
            extrude_rrect_25d(painter, srect, corner);
            painter.rect_filled(srect, CornerRadius::same(corner as u8), fill);
            draw_rect_border(painter, srect, corner, stroke, node.style.border_style, dash_offset);
            let zoom = app.bridge.viewport.zoom;
            let pad = (12.0 * zoom).clamp(4.0, 24.0);
            let hdr_h = (28.0 * zoom).clamp(10.0, 48.0);
            let title_sz = (13.0 * zoom).clamp(5.0, 26.0);
            if title_sz >= 5.5 && !node.title.is_empty() {
                painter.text(
                    Pos2::new(srect.min.x + pad, srect.min.y + hdr_h * 0.56),
                    Align2::LEFT_CENTER,
                    &node.title,
                    FontId::proportional(title_sz),
                    to_color32(node.text_style.color),
                );
            }
            let label_w = (srect.width() * 0.28).clamp(36.0 * zoom, 150.0 * zoom);
            let grid_x0 = srect.min.x + pad + label_w;
            let grid_x1 = (srect.max.x - pad).max(grid_x0 + 12.0);
            let grid_y0 = srect.min.y + hdr_h + (4.0 * zoom);
            let grid_y1 = (srect.max.y - pad).max(grid_y0 + 12.0);
            for c in 0..=4usize {
                let gx = grid_x0 + (grid_x1 - grid_x0) * (c as f32 / 4.0);
                painter.line_segment(
                    [Pos2::new(gx, grid_y0), Pos2::new(gx, grid_y1)],
                    Stroke::new(1.0_f32, Color32::from_rgba_unmultiplied(148, 163, 184, 70)),
                );
            }
            let items = &node.timeline_items;
            let n = items.len();
            if n > 0 {
                let row_h = (grid_y1 - grid_y0) / n as f32;
                let bar_h = (row_h * 0.56).clamp(6.0, 28.0 * zoom);
                let lbl_sz = (11.0 * zoom).clamp(5.0, 18.0);
                let pct_sz = (9.5 * zoom).clamp(5.0, 15.0);
                let palette_cols = [
                    Color32::from_rgb(16, 185, 129),
                    Color32::from_rgb(59, 130, 246),
                    Color32::from_rgb(139, 92, 246),
                    Color32::from_rgb(245, 158, 11),
                    Color32::from_rgb(236, 72, 153),
                ];
                for (i, item) in items.iter().enumerate() {
                    let cy = grid_y0 + row_h * (i as f32 + 0.5);
                    if lbl_sz >= 5.5 {
                        painter.text(
                            Pos2::new(srect.min.x + pad, cy),
                            Align2::LEFT_CENTER,
                            &item.title,
                            FontId::proportional(lbl_sz),
                            to_color32(node.text_style.color),
                        );
                    }
                    let s0 = item.start.clamp(0.0, 0.95);
                    let sp = item.span.clamp(0.05, 1.0 - s0);
                    let bx0 = grid_x0 + (grid_x1 - grid_x0) * s0;
                    let bx1 = grid_x0 + (grid_x1 - grid_x0) * (s0 + sp);
                    let bar_r = EguiRect::from_min_max(
                        Pos2::new(bx0, cy - bar_h * 0.5),
                        Pos2::new(bx1.max(bx0 + 6.0), cy + bar_h * 0.5),
                    );
                    let base_c = item.color.map(to_color32).unwrap_or(palette_cols[i % palette_cols.len()]);
                    let track_c = Color32::from_rgba_unmultiplied(base_c.r(), base_c.g(), base_c.b(), 65);
                    let br_rad = CornerRadius::same((bar_h * 0.35).clamp(2.0, 8.0) as u8);
                    painter.rect_filled(bar_r, br_rad, track_c);
                    let prog = item.progress.clamp(0.0, 1.0);
                    if prog > 0.01 {
                        let fill_r = EguiRect::from_min_max(
                            bar_r.min,
                            Pos2::new(bar_r.min.x + bar_r.width() * prog, bar_r.max.y),
                        );
                        painter.rect_filled(fill_r, br_rad, base_c);
                    }
                    painter.rect_stroke(bar_r, br_rad, Stroke::new(1.0_f32, base_c), egui::StrokeKind::Inside);
                    if pct_sz >= 6.0 && bar_r.width() > 26.0 * zoom {
                        let pct_txt = format!("{}%", (prog * 100.0).round() as i32);
                        painter.text(
                            bar_r.center(),
                            Align2::CENTER_CENTER,
                            pct_txt,
                            FontId::proportional(pct_sz),
                            if prog >= 0.45 { Color32::WHITE } else { to_color32(node.text_style.color) },
                        );
                    }
                }
            }
        }
        ShapeKind::ChartGraph => {
            extrude_rrect_25d(painter, srect, corner);
            painter.rect_filled(srect, CornerRadius::same(corner as u8), fill);
            draw_rect_border(painter, srect, corner, stroke, node.style.border_style, dash_offset);
            let zoom = app.bridge.viewport.zoom;
            let pad = (12.0 * zoom).clamp(4.0, 24.0);
            let hdr_h = (28.0 * zoom).clamp(10.0, 48.0);
            let title_sz = (13.0 * zoom).clamp(5.0, 26.0);
            if title_sz >= 5.5 && !node.title.is_empty() {
                painter.text(
                    Pos2::new(srect.min.x + pad, srect.min.y + hdr_h * 0.56),
                    Align2::LEFT_CENTER,
                    &node.title,
                    FontId::proportional(title_sz),
                    to_color32(node.text_style.color),
                );
            }
            let pts = &node.chart_points;
            let palette_cols = [
                Color32::from_rgb(59, 130, 246),
                Color32::from_rgb(16, 185, 129),
                Color32::from_rgb(139, 92, 246),
                Color32::from_rgb(245, 158, 11),
                Color32::from_rgb(236, 72, 153),
                Color32::from_rgb(14, 165, 233),
            ];
            let plot = EguiRect::from_min_max(
                Pos2::new(srect.min.x + pad * 1.4, srect.min.y + hdr_h + (6.0 * zoom)),
                Pos2::new(srect.max.x - pad, srect.max.y - pad * 2.0),
            );
            if !pts.is_empty() && plot.width() > 16.0 && plot.height() > 16.0 {
                let lbl_sz = (10.0 * zoom).clamp(5.0, 16.0);
                let val_sz = (9.5 * zoom).clamp(5.0, 15.0);
                let max_v = pts.iter().map(|p| p.value.abs()).fold(1.0_f32, f32::max);
                match node.chart_kind {
                    rustflow_core::ChartKind::Pie | rustflow_core::ChartKind::Donut => {
                        let total: f32 = pts.iter().map(|p| p.value.max(0.0)).sum::<f32>().max(0.001);
                        let pie_area_w = plot.width() * 0.60;
                        let rad = (pie_area_w.min(plot.height()) * 0.46).max(8.0);
                        let pc = Pos2::new(plot.min.x + pie_area_w * 0.5, plot.center().y + (4.0 * zoom));
                        let mut ang = -std::f32::consts::FRAC_PI_2;
                        for (i, p) in pts.iter().enumerate() {
                            let frac = p.value.max(0.0) / total;
                            let sweep = frac * std::f32::consts::TAU;
                            if sweep > 0.005 {
                                let segs = ((sweep * 14.0).ceil() as usize).clamp(3, 36);
                                let mut poly = Vec::with_capacity(segs + 2);
                                poly.push(pc);
                                for s in 0..=segs {
                                    let a = ang + sweep * (s as f32 / segs as f32);
                                    poly.push(Pos2::new(pc.x + rad * a.cos(), pc.y + rad * a.sin()));
                                }
                                let col = p.color.map(to_color32).unwrap_or(palette_cols[i % palette_cols.len()]);
                                painter.add(egui::Shape::convex_polygon(poly, col, Stroke::new(1.0_f32, fill)));
                            }
                            ang += sweep;
                        }
                        if matches!(node.chart_kind, rustflow_core::ChartKind::Donut) {
                            painter.circle_filled(pc, rad * 0.54, fill);
                        }
                        let lx = plot.min.x + pie_area_w + (6.0 * zoom);
                        let row_step = (plot.height() / pts.len().max(1) as f32).min(20.0 * zoom);
                        let mut ly = plot.center().y - (row_step * pts.len() as f32) * 0.5 + row_step * 0.5;
                        for (i, p) in pts.iter().enumerate() {
                            let col = p.color.map(to_color32).unwrap_or(palette_cols[i % palette_cols.len()]);
                            painter.circle_filled(Pos2::new(lx + (4.0 * zoom), ly), (3.6 * zoom).clamp(2.0, 6.0), col);
                            if lbl_sz >= 5.5 {
                                let pct = ((p.value.max(0.0) / total) * 100.0).round() as i32;
                                painter.text(
                                    Pos2::new(lx + (11.0 * zoom), ly),
                                    Align2::LEFT_CENTER,
                                    format!("{} {}%", p.label, pct),
                                    FontId::proportional(lbl_sz),
                                    to_color32(node.text_style.color),
                                );
                            }
                            ly += row_step;
                        }
                    }
                    rustflow_core::ChartKind::Bar => {
                        for g in 0..=3 {
                            let gy = plot.min.y + plot.height() * (g as f32 / 3.0);
                            painter.line_segment(
                                [Pos2::new(plot.min.x, gy), Pos2::new(plot.max.x, gy)],
                                Stroke::new(1.0_f32, Color32::from_rgba_unmultiplied(148, 163, 184, 75)),
                            );
                        }
                        let slot = plot.width() / pts.len() as f32;
                        let bw = (slot * 0.58).max(4.0);
                        for (i, p) in pts.iter().enumerate() {
                            let cx = plot.min.x + slot * (i as f32 + 0.5);
                            let bh = ((p.value.max(0.0) / max_v) * plot.height()).max(2.0);
                            let col = p.color.map(to_color32).unwrap_or(palette_cols[i % palette_cols.len()]);
                            let bar_r = EguiRect::from_min_max(
                                Pos2::new(cx - bw * 0.5, plot.max.y - bh),
                                Pos2::new(cx + bw * 0.5, plot.max.y),
                            );
                            painter.rect_filled(bar_r, CornerRadius::same((3.0 * zoom).clamp(1.0, 6.0) as u8), col);
                            if val_sz >= 6.0 {
                                painter.text(
                                    Pos2::new(cx, bar_r.min.y - (3.0 * zoom)),
                                    Align2::CENTER_BOTTOM,
                                    format!("{:.0}", p.value),
                                    FontId::proportional(val_sz),
                                    Color32::from_rgb(100, 116, 139),
                                );
                            }
                            if lbl_sz >= 5.5 {
                                painter.text(
                                    Pos2::new(cx, plot.max.y + (5.0 * zoom)),
                                    Align2::CENTER_TOP,
                                    &p.label,
                                    FontId::proportional(lbl_sz),
                                    to_color32(node.text_style.color),
                                );
                            }
                        }
                    }
                    rustflow_core::ChartKind::Line | rustflow_core::ChartKind::Area => {
                        for g in 0..=3 {
                            let gy = plot.min.y + plot.height() * (g as f32 / 3.0);
                            painter.line_segment(
                                [Pos2::new(plot.min.x, gy), Pos2::new(plot.max.x, gy)],
                                Stroke::new(1.0_f32, Color32::from_rgba_unmultiplied(148, 163, 184, 75)),
                            );
                        }
                        let line_col = palette_cols[0];
                        let n = pts.len();
                        let coords: Vec<Pos2> = pts
                            .iter()
                            .enumerate()
                            .map(|(i, p)| {
                                let fx = if n == 1 { 0.5 } else { i as f32 / (n - 1) as f32 };
                                let px = plot.min.x + plot.width() * (0.06 + fx * 0.88);
                                let py = plot.max.y - (p.value.max(0.0) / max_v) * plot.height();
                                Pos2::new(px, py)
                            })
                            .collect();
                        if matches!(node.chart_kind, rustflow_core::ChartKind::Area) && coords.len() >= 2 {
                            let area_col = Color32::from_rgba_unmultiplied(line_col.r(), line_col.g(), line_col.b(), 48);
                            for w in coords.windows(2) {
                                painter.add(egui::Shape::convex_polygon(
                                    vec![w[0], w[1], Pos2::new(w[1].x, plot.max.y), Pos2::new(w[0].x, plot.max.y)],
                                    area_col,
                                    Stroke::NONE,
                                ));
                            }
                        }
                        if coords.len() >= 2 {
                            painter.add(egui::Shape::line(
                                coords.clone(),
                                Stroke::new((2.4 * zoom).clamp(1.2, 5.0), line_col),
                            ));
                        }
                        let mr = (4.2 * zoom).clamp(2.0, 7.0);
                        for (&pt, p) in coords.iter().zip(pts.iter()) {
                            let c = p.color.map(to_color32).unwrap_or(line_col);
                            painter.circle_filled(pt, mr, c);
                            painter.circle_filled(pt, mr * 0.45, Color32::WHITE);
                            if val_sz >= 6.0 {
                                painter.text(
                                    Pos2::new(pt.x, pt.y - mr - (3.0 * zoom)),
                                    Align2::CENTER_BOTTOM,
                                    format!("{:.0}", p.value),
                                    FontId::proportional(val_sz),
                                    Color32::from_rgb(100, 116, 139),
                                );
                            }
                            if lbl_sz >= 5.5 {
                                painter.text(
                                    Pos2::new(pt.x, plot.max.y + (5.0 * zoom)),
                                    Align2::CENTER_TOP,
                                    &p.label,
                                    FontId::proportional(lbl_sz),
                                    to_color32(node.text_style.color),
                                );
                            }
                        }
                    }
                }
            }
        }
        _ => {
            extrude_rrect_25d(painter, srect, corner);
            painter.rect_filled(srect, CornerRadius::same(corner as u8), fill);
            draw_rect_border(painter, srect, corner, stroke, node.style.border_style, dash_offset);
        }
    }
    }

    let editing_title_inline = app.editing_node == Some(node.id) && !app.editing_focus_body;

    if !matches!(
        node.shape,
        ShapeKind::Section
            | ShapeKind::FolderTree
            | ShapeKind::ErTable
            | ShapeKind::Collapsible
            | ShapeKind::ImageNode
            | ShapeKind::SketchPad
            | ShapeKind::Timeline
            | ShapeKind::GanttChart
            | ShapeKind::ChartGraph
    ) {
        let zoom = app.bridge.viewport.zoom;
        let raw_font = node.text_style.font_size * zoom;
        let draw_text = raw_font >= 5.5;
        let font_size = if raw_font > 24.0 {
            ((raw_font * 0.5).round() * 2.0).clamp(6.0, 96.0)
        } else {
            raw_font.round().clamp(6.0, 24.0)
        };
        let max_chars = ((srect.width() / (font_size * 0.56).max(1.0)).floor() as usize).max(4);
        let label = if !draw_text {
            String::new()
        } else if node.title.chars().count() > max_chars {
            let truncated: String = node.title.chars().take(max_chars.saturating_sub(1)).collect();
            format!("{truncated}...")
        } else {
            node.title.clone()
        };
        let has_body_raw = node_supports_body(&node.shape) && !node.body.trim().is_empty();
        let has_body = draw_text && has_body_raw;
        let (title_pos, _) = node_title_screen_pos(srect, node, zoom);
        let title_align = match node.text_style.position {
            rustflow_core::NodeTextPosition::Left => Align2::RIGHT_CENTER,
            rustflow_core::NodeTextPosition::Right => Align2::LEFT_CENTER,
            _ => Align2::CENTER_CENTER,
        };
        let skel_max_w = (srect.width() * 0.82).max(4.0);
        if let Some(icon) = node.icon {
            let icon_sz = (srect.width().min(srect.height() * if has_body_raw { 0.38 } else { 0.62 }))
                .max(4.0);
            let icon_center_y = srect.min.y + icon_sz * 0.5 + (4.0 * zoom).clamp(1.0, 12.0);
            let icon_rect = EguiRect::from_center_size(
                Pos2::new(srect.center().x, icon_center_y),
                Vec2::splat(icon_sz),
            );
            let is_default_fill =
                node.style.fill.r > 0.96 && node.style.fill.g > 0.96 && node.style.fill.b > 0.96;
            let is_default_stroke = (node.style.stroke.r - 0.82).abs() < 0.03
                && (node.style.stroke.g - 0.85).abs() < 0.03
                && (node.style.stroke.b - 0.90).abs() < 0.03
                && (node.style.stroke_width - 1.5).abs() < 0.1
                && matches!(node.style.border_style, BorderStyle::Solid);
            let custom_fill = if is_default_fill { None } else { Some(fill) };
            let custom_border = if matches!(node.style.border_style, BorderStyle::None) {
                Some(Stroke::NONE)
            } else if is_default_stroke {
                None
            } else {
                Some(stroke)
            };
            if icon_sz >= 10.0 {
                draw_symbol_icon_styled(painter, icon_rect, icon, custom_fill, custom_border, opacity, depth_25d_px);
            } else {
                let lod_col = custom_fill.unwrap_or_else(|| {
                    let ac = crate::theme::symbol_icon_accent(icon);
                    Color32::from_rgba_unmultiplied(ac.r(), ac.g(), ac.b(), (ac.a() as f32 * opacity).round() as u8)
                });
                painter.rect_filled(icon_rect.shrink(1.0), 2.0, lod_col);
            }
            let title_y = title_pos.y;
            if !editing_title_inline {
                if draw_text {
                    painter.text(
                        title_pos,
                        title_align,
                        label,
                        FontId::proportional(font_size),
                        to_color32(node.text_style.color),
                    );
                } else {
                    draw_text_skeleton(
                        painter,
                        title_pos,
                        title_align,
                        node.title.chars().count(),
                        raw_font,
                        skel_max_w,
                        to_color32(node.text_style.color),
                    );
                }
            }
            let raw_body_font = raw_font * 0.80;
            let body_font = raw_body_font.round().clamp(6.0, 72.0);
            if has_body && raw_body_font >= 6.0 {
                let body_max_chars = ((srect.width() - (14.0 * zoom).clamp(2.0, 24.0)) / (body_font * 0.54).max(1.0)).floor().max(6.0) as usize;
                let mut by = title_y + font_size * 0.58 + (2.5 * zoom).clamp(0.5, 6.0);
                let line_h = body_font + (2.5 * zoom).clamp(0.8, 8.0);
                for raw_line in node.body.lines() {
                    if by > srect.max.y - (5.0 * zoom).clamp(1.0, 10.0) {
                        break;
                    }
                    let clipped: String = if raw_line.chars().count() > body_max_chars {
                        format!("{}...", raw_line.chars().take(body_max_chars.saturating_sub(3)).collect::<String>())
                    } else {
                        raw_line.to_string()
                    };
                    painter.text(
                        Pos2::new(title_pos.x, by),
                        Align2::CENTER_TOP,
                        clipped,
                        FontId::proportional(body_font),
                        Color32::from_rgba_unmultiplied(
                            to_color32(node.text_style.color).r(),
                            to_color32(node.text_style.color).g(),
                            to_color32(node.text_style.color).b(),
                            210,
                        ),
                    );
                    by += line_h;
                }
            } else if has_body_raw && !draw_text {
                let mut by = title_y + raw_font * 0.8 + 2.0;
                let step = (raw_body_font * 1.35).max(3.2);
                for raw_line in node.body.lines().take(3) {
                    if by > srect.max.y - 2.0 {
                        break;
                    }
                    draw_text_skeleton(
                        painter,
                        Pos2::new(title_pos.x, by),
                        Align2::CENTER_TOP,
                        raw_line.chars().count(),
                        raw_body_font,
                        skel_max_w * 0.88,
                        to_color32(node.text_style.color),
                    );
                    by += step;
                }
            }
        } else if has_body_raw {
            let title_y = title_pos.y;
            if !editing_title_inline {
                if draw_text {
                    painter.text(
                        title_pos,
                        title_align,
                        label,
                        FontId::proportional(font_size),
                        to_color32(node.text_style.color),
                    );
                } else {
                    draw_text_skeleton(
                        painter,
                        title_pos,
                        title_align,
                        node.title.chars().count(),
                        raw_font,
                        skel_max_w,
                        to_color32(node.text_style.color),
                    );
                }
            }
            let raw_body_font = raw_font * 0.82;
            let body_font = raw_body_font.round().clamp(6.0, 72.0);
            if draw_text && raw_body_font >= 6.0 {
                let body_max_chars = ((srect.width() - (16.0 * zoom).clamp(2.0, 26.0)) / (body_font * 0.54).max(1.0)).floor().max(6.0) as usize;
                let mut by = title_y + body_font + (6.0 * zoom).clamp(1.0, 12.0);
                let line_h = body_font + (3.0 * zoom).clamp(1.0, 8.0);
                for raw_line in node.body.lines() {
                    if by > srect.max.y - (6.0 * zoom).clamp(1.0, 12.0) {
                        break;
                    }
                    let clipped: String = if raw_line.chars().count() > body_max_chars {
                        format!("{}...", raw_line.chars().take(body_max_chars.saturating_sub(3)).collect::<String>())
                    } else {
                        raw_line.to_string()
                    };
                    painter.text(
                        Pos2::new(title_pos.x, by),
                        Align2::CENTER_TOP,
                        clipped,
                        FontId::proportional(body_font),
                        Color32::from_rgba_unmultiplied(
                            to_color32(node.text_style.color).r(),
                            to_color32(node.text_style.color).g(),
                            to_color32(node.text_style.color).b(),
                            215,
                        ),
                    );
                    by += line_h;
                }
            } else {
                let mut by = title_y + raw_font * 0.9 + 2.5;
                let step = (raw_body_font * 1.4).max(3.2);
                for raw_line in node.body.lines().take(3) {
                    if by > srect.max.y - 2.0 {
                        break;
                    }
                    draw_text_skeleton(
                        painter,
                        Pos2::new(title_pos.x, by),
                        Align2::CENTER_TOP,
                        raw_line.chars().count(),
                        raw_body_font,
                        skel_max_w * 0.88,
                        to_color32(node.text_style.color),
                    );
                    by += step;
                }
            }
        } else if !editing_title_inline {
            let mut text_col = to_color32(node.text_style.color);
            if matches!(node.shape, ShapeKind::TextBox) && node.style.fill.a <= 0.02 {
                let bg = canvas_bg_color(app.theme_mode);
                let bg_dark = (bg.r() as u32 * 299 + bg.g() as u32 * 587 + bg.b() as u32 * 114) < 128_000;
                let tc_dark = (text_col.r() as u32 * 299 + text_col.g() as u32 * 587 + text_col.b() as u32 * 114) < 128_000;
                if bg_dark && tc_dark {
                    text_col = Color32::from_rgb(241, 245, 249);
                } else if !bg_dark && !tc_dark {
                    text_col = Color32::from_rgb(15, 23, 42);
                }
            }
            if draw_text {
                painter.text(
                    title_pos,
                    title_align,
                    label,
                    FontId::proportional(font_size),
                    text_col,
                );
            } else {
                draw_text_skeleton(
                    painter,
                    title_pos,
                    title_align,
                    node.title.chars().count(),
                    raw_font,
                    skel_max_w,
                    text_col,
                );
            }
        }
    }

    if !matches!(node.style.status_effect, rustflow_core::NodeStatusEffect::None) {
        use rustflow_core::NodeStatusEffect;
        let phase = (node.id.wrapping_mul(0x9E37_79B9_7F4A_7C15) >> 32) as f32 / (u32::MAX as f32) * 6.0;
        let pulse = (now_sec * 5.2 + phase).sin().abs();
        let corner_pos = symbol_top_right_corner(srect, node, app.bridge.viewport.zoom);
        let base_r = (srect.width().min(srect.height()) * 0.105).clamp(5.0, 9.0);
        let br = base_r * (0.94 + 0.12 * pulse);
        // Badge stays fully opaque (never disappears); outer halo & scale pulse smoothly
        match node.style.status_effect {
            NodeStatusEffect::None => {}
            NodeStatusEffect::ErrorBlink => {
                let red = Color32::from_rgb(220, 38, 38);
                painter.circle_filled(
                    corner_pos,
                    base_r * (1.22 + 0.38 * pulse),
                    Color32::from_rgba_unmultiplied(red.r(), red.g(), red.b(), (45.0 + 80.0 * pulse) as u8),
                );
                painter.circle_filled(corner_pos, br, red);
                painter.circle_stroke(corner_pos, br, Stroke::new(1.1_f32, Color32::WHITE));
                let xr = br * 0.42;
                let xst = Stroke::new((br * 0.22).clamp(1.2, 2.0), Color32::WHITE);
                painter.line_segment([Pos2::new(corner_pos.x - xr, corner_pos.y - xr), Pos2::new(corner_pos.x + xr, corner_pos.y + xr)], xst);
                painter.line_segment([Pos2::new(corner_pos.x + xr, corner_pos.y - xr), Pos2::new(corner_pos.x - xr, corner_pos.y + xr)], xst);
            }
            NodeStatusEffect::WarningBlink => {
                let amber = Color32::from_rgb(245, 158, 11);
                painter.circle_filled(
                    corner_pos,
                    base_r * (1.22 + 0.38 * pulse),
                    Color32::from_rgba_unmultiplied(amber.r(), amber.g(), amber.b(), (42.0 + 78.0 * pulse) as u8),
                );
                let tr = br * 1.12;
                let tri = vec![
                    Pos2::new(corner_pos.x, corner_pos.y - tr),
                    Pos2::new(corner_pos.x + tr * 0.94, corner_pos.y + tr * 0.72),
                    Pos2::new(corner_pos.x - tr * 0.94, corner_pos.y + tr * 0.72),
                ];
                painter.add(egui::Shape::convex_polygon(
                    tri,
                    amber,
                    Stroke::new(1.0_f32, Color32::from_rgb(120, 53, 15)),
                ));
                let ex_col = Color32::from_rgb(24, 24, 27);
                painter.line_segment(
                    [Pos2::new(corner_pos.x, corner_pos.y - tr * 0.40), Pos2::new(corner_pos.x, corner_pos.y + tr * 0.14)],
                    Stroke::new((tr * 0.20).clamp(1.2, 1.9), ex_col),
                );
                painter.circle_filled(Pos2::new(corner_pos.x, corner_pos.y + tr * 0.42), (tr * 0.13).max(1.0), ex_col);
            }
        }
    }

    if let Some(owner) = app.collab.locked_by_other(node.id) {
        let badge_pos = Pos2::new(srect.min.x + 4.0, srect.min.y - 16.0);
        painter.text(
            badge_pos,
            Align2::LEFT_TOP,
            format!("LOCKED: {owner} (click to duel)"),
            FontId::proportional(10.5),
            Color32::from_rgb(220, 38, 38),
        );
    }

    if node.locked {
        let badge_r = (7.5 * app.bridge.viewport.zoom.sqrt()).clamp(6.0, 9.5);
        let bc = Pos2::new(srect.max.x - badge_r * 0.4, srect.min.y + badge_r * 0.4);
        painter.circle_filled(bc, badge_r, Color32::from_rgba_unmultiplied(15, 23, 42, 220));
        painter.circle_stroke(
            bc,
            badge_r,
            Stroke::new(1.0_f32, Color32::from_rgb(245, 158, 11)),
        );
        let bw = badge_r * 0.92;
        let bh = badge_r * 0.68;
        let body = EguiRect::from_center_size(
            Pos2::new(bc.x, bc.y + badge_r * 0.22),
            Vec2::new(bw, bh),
        );
        painter.rect_filled(body, CornerRadius::same(1), Color32::from_rgb(251, 191, 36));
        let shackle_w = bw * 0.56;
        let shackle_top = body.min.y - bh * 0.62;
        let shackle_stroke = Stroke::new((badge_r * 0.16).clamp(1.0, 1.6), Color32::from_rgb(251, 191, 36));
        painter.line_segment(
            [Pos2::new(bc.x - shackle_w * 0.5, body.min.y), Pos2::new(bc.x - shackle_w * 0.5, shackle_top)],
            shackle_stroke,
        );
        painter.line_segment(
            [Pos2::new(bc.x + shackle_w * 0.5, body.min.y), Pos2::new(bc.x + shackle_w * 0.5, shackle_top)],
            shackle_stroke,
        );
        painter.line_segment(
            [Pos2::new(bc.x - shackle_w * 0.5, shackle_top), Pos2::new(bc.x + shackle_w * 0.5, shackle_top)],
            shackle_stroke,
        );
    }

    if node.instance_count > 1 && !node.is_section && !matches!(node.shape, ShapeKind::Section) {
        let zoom = app.bridge.viewport.zoom;
        let badge_font = (10.0 * zoom).clamp(3.0, 28.0);
        if badge_font >= 4.0 {
            let badge_text = format!("x{}", node.instance_count);
            let galley = painter.layout_no_wrap(
                badge_text,
                FontId::proportional(badge_font),
                Color32::WHITE,
            );
            let pad = Vec2::new((5.5 * zoom).clamp(1.5, 10.0), (2.0 * zoom).clamp(0.8, 5.0));
            let pill_sz = galley.size() + pad * 2.0;
            let x_shift = if node.locked { -18.0 * zoom.clamp(0.4, 1.5) } else { 4.0 * zoom.clamp(0.4, 1.5) };
            let pill_rect = EguiRect::from_min_size(
                Pos2::new(srect.max.x - pill_sz.x + x_shift, srect.min.y - pill_sz.y * 0.45),
                pill_sz,
            );
            painter.rect_filled(
                pill_rect,
                CornerRadius::same((pill_sz.y * 0.45).min(10.0) as u8),
                Color32::from_rgba_unmultiplied(15, 118, 110, 240),
            );
            painter.rect_stroke(
                pill_rect,
                CornerRadius::same((pill_sz.y * 0.45).min(10.0) as u8),
                Stroke::new((1.0 * zoom).clamp(0.5, 1.8), Color32::from_rgba_unmultiplied(255, 255, 255, 220)),
                egui::StrokeKind::Inside,
            );
            painter.galley(pill_rect.min + pad, galley, Color32::WHITE);
        }
    }

    // Live Capacity & TPS Load Simulation visuals (warning glow, redirect badge, slowdown indicator)
    let mut cap_pill_drawn: Option<(EguiRect, bool)> = None;
    if let Some(load) = app.capacity_sim.nodes.get(&node.id).copied() {
        let emit_tps = node.flow_rule.emit_tps;
        let show_badge = emit_tps > 0.1
            || load.effective_capacity > 0.1
            || ((is_selected || is_hovered) && load.incoming_tps > 0.1);
        if load.overloaded {
            let pulse = 0.55 + 0.45 * (now_sec * 5.2).sin().abs();
            let glow_col = Color32::from_rgba_unmultiplied(239, 68, 68, (195.0 * pulse) as u8);
            painter.rect_stroke(
                srect.expand(2.0),
                CornerRadius::same((corner as u8).saturating_add(2)),
                Stroke::new((2.4 * app.bridge.viewport.zoom.sqrt()).clamp(1.8, 3.6), glow_col),
                egui::StrokeKind::Outside,
            );
        } else if load.warning {
            let pulse = 0.5 + 0.5 * (now_sec * 3.5).sin().abs();
            let glow_col = Color32::from_rgba_unmultiplied(245, 158, 11, (175.0 * pulse) as u8);
            painter.rect_stroke(
                srect.expand(2.0),
                CornerRadius::same((corner as u8).saturating_add(2)),
                Stroke::new((2.0 * app.bridge.viewport.zoom.sqrt()).clamp(1.5, 3.2), glow_col),
                egui::StrokeKind::Outside,
            );
        }
        if show_badge {
            let raw_zoom = app.bridge.viewport.zoom;
            let u = load.unit.label();
            let compact_mode = raw_zoom < 0.65 && !is_selected && !is_hovered;
            let dot_only_mode = raw_zoom < 0.42 && !is_selected && !is_hovered;
            let u_sp = if compact_mode { "" } else { " " };
            let u_txt = if compact_mode { "" } else { u };
            // Visual telemetry pill: vector icon + compact numbers + live mini progress bar
            // icon_kind: 0=source(arrow), 1=healthy(check), 2=redirect(branch), 3=overload(triangle)
            let (icon_kind, badge_text, fill_frac, accent_col, bg_col, border_col) =
                if emit_tps > 0.1 && load.effective_capacity <= 0.1 {
                    (
                        0u8,
                        format!("{}{u_sp}{u_txt}", format_compact_load(emit_tps)),
                        1.0_f32,
                        Color32::from_rgb(96, 165, 250),
                        Color32::from_rgba_unmultiplied(23, 37, 84, 238),
                        Color32::from_rgb(96, 165, 250),
                    )
                } else if load.overloaded {
                    let effective_in = (load.incoming_tps - load.redirected_tps).max(load.incoming_tps);
                    let handled = effective_in.min(load.effective_capacity);
                    (
                        3u8,
                        format!("{}/{}{u_sp}{u_txt}", format_compact_load(handled), format_compact_load(load.effective_capacity)),
                        1.0_f32,
                        Color32::from_rgb(248, 113, 113),
                        Color32::from_rgba_unmultiplied(127, 29, 29, 242),
                        Color32::from_rgb(248, 113, 113),
                    )
                } else if load.redirected_tps > 0.1 {
                    let handled = (load.incoming_tps - load.redirected_tps).max(0.0).min(load.effective_capacity);
                    (
                        2u8,
                        format!("{}/{}{u_sp}{u_txt}", format_compact_load(handled), format_compact_load(load.effective_capacity)),
                        1.0_f32,
                        Color32::from_rgb(251, 191, 36),
                        Color32::from_rgba_unmultiplied(120, 53, 15, 240),
                        Color32::from_rgb(251, 191, 36),
                    )
                } else if load.effective_capacity > 0.1 {
                    let frac = (load.incoming_tps / load.effective_capacity).clamp(0.0, 1.0);
                    (
                        if load.warning { 3u8 } else { 1u8 },
                        format!("{}/{}{u_sp}{u_txt}", format_compact_load(load.incoming_tps), format_compact_load(load.effective_capacity)),
                        frac,
                        if load.warning {
                            Color32::from_rgb(251, 191, 36)
                        } else {
                            Color32::from_rgb(52, 211, 153)
                        },
                        if load.warning {
                            Color32::from_rgba_unmultiplied(120, 53, 15, 238)
                        } else {
                            Color32::from_rgba_unmultiplied(6, 78, 59, 238)
                        },
                        if load.warning {
                            Color32::from_rgb(251, 191, 36)
                        } else {
                            Color32::from_rgb(52, 211, 153)
                        },
                    )
                } else {
                    (
                        1u8,
                        format!("{}{u_sp}{u_txt}", format_compact_load(load.incoming_tps)),
                        0.6_f32,
                        Color32::from_rgb(56, 189, 248),
                        Color32::from_rgba_unmultiplied(15, 23, 42, 232),
                        Color32::from_rgb(56, 189, 248),
                    )
                };

            // Smart Top vs Bottom placement: avoid side where wires connect to this node!
            let node_cy = node.bounds.center().y;
            let mut has_top_wire = false;
            let mut has_bot_wire = false;
            for e in app.bridge.scene.edges() {
                let other_id = if e.source_node == node.id {
                    Some(e.target_node)
                } else if e.target_node == node.id {
                    Some(e.source_node)
                } else {
                    None
                };
                if let Some(oid) = other_id {
                    if let Some(other) = app.bridge.scene.get_node(oid) {
                        let dy = other.bounds.center().y - node_cy;
                        if dy < -12.0 {
                            has_top_wire = true;
                        } else if dy > 12.0 {
                            has_bot_wire = true;
                        }
                    }
                }
            }
            let place_below = has_top_wire && !has_bot_wire;
            let z = raw_zoom.clamp(0.25, 1.8);
            let gap_y = (5.5 * z).clamp(2.5, 6.5);

            if dot_only_mode {
                // Far zoom-out LOD: sleek micro load bar tucked against the card (zero oversized text overlap!)
                let bar_w = (srect.width() * 0.55).clamp(14.0, 44.0);
                let bar_h = 4.5_f32;
                let pill_y = if place_below {
                    srect.max.y + gap_y
                } else {
                    srect.min.y - bar_h - gap_y
                };
                let pill_rect = EguiRect::from_min_size(Pos2::new(srect.min.x, pill_y), Vec2::new(bar_w, bar_h));
                cap_pill_drawn = Some((pill_rect, place_below));
                painter.rect_filled(pill_rect, CornerRadius::same(2), bg_col);
                let fw = (bar_w * fill_frac).max(3.5);
                painter.rect_filled(EguiRect::from_min_size(pill_rect.min, Vec2::new(fw, bar_h)), CornerRadius::same(2), accent_col);
            } else {
                let font_px = (9.0 * z).round().clamp(5.5, 11.5);
                let galley = painter.layout_no_wrap(
                    badge_text,
                    FontId::proportional(font_px),
                    Color32::WHITE,
                );
                let icon_w = (9.5 * z).clamp(5.5, 12.0);
                let pad_x = (4.2 * z).clamp(2.2, 6.0);
                let pad_top = (2.0 * z).clamp(1.2, 3.0);
                let bar_h = (2.2 * z).clamp(1.5, 3.0);
                let pill_sz = Vec2::new(
                    pad_x + icon_w + 2.0 + galley.size().x + pad_x,
                    pad_top + galley.size().y + 1.8 + bar_h + 1.8,
                );
                let pill_y = if place_below {
                    srect.max.y + gap_y
                } else {
                    srect.min.y - pill_sz.y - gap_y
                };
                let pill_rect = EguiRect::from_min_size(Pos2::new(srect.min.x, pill_y), pill_sz);
                cap_pill_drawn = Some((pill_rect, place_below));
                painter.rect_filled(pill_rect, CornerRadius::same((5.0 * z).clamp(3.0, 6.0) as u8), bg_col);
                painter.rect_stroke(
                    pill_rect,
                    CornerRadius::same((5.0 * z).clamp(3.0, 6.0) as u8),
                    Stroke::new(1.0_f32, border_col),
                    egui::StrokeKind::Inside,
                );

                // Draw crisp vector status icon on the left
                let ic = Pos2::new(
                    pill_rect.min.x + pad_x + icon_w * 0.45,
                    pill_rect.min.y + pad_top + galley.size().y * 0.5,
                );
                let isc = (icon_w / 10.0).clamp(0.6, 1.1);
                match icon_kind {
                    0 => {
                        painter.add(egui::Shape::convex_polygon(
                            vec![
                                Pos2::new(ic.x - 3.2 * isc, ic.y - 3.8 * isc),
                                Pos2::new(ic.x + 4.2 * isc, ic.y),
                                Pos2::new(ic.x - 3.2 * isc, ic.y + 3.8 * isc),
                            ],
                            accent_col,
                            Stroke::NONE,
                        ));
                    }
                    1 => {
                        painter.circle_filled(ic, 3.0 * isc, accent_col);
                    }
                    2 => {
                        painter.line_segment([Pos2::new(ic.x - 3.6 * isc, ic.y + 2.2 * isc), Pos2::new(ic.x + 3.2 * isc, ic.y - 2.2 * isc)], Stroke::new(1.4_f32, accent_col));
                        painter.line_segment([Pos2::new(ic.x + 0.4 * isc, ic.y - 2.2 * isc), Pos2::new(ic.x + 3.2 * isc, ic.y - 2.2 * isc)], Stroke::new(1.4_f32, accent_col));
                        painter.line_segment([Pos2::new(ic.x + 3.2 * isc, ic.y - 2.2 * isc), Pos2::new(ic.x + 3.2 * isc, ic.y + 0.5 * isc)], Stroke::new(1.4_f32, accent_col));
                    }
                    _ => {
                        painter.add(egui::Shape::convex_polygon(
                            vec![
                                Pos2::new(ic.x, ic.y - 4.2 * isc),
                                Pos2::new(ic.x + 4.2 * isc, ic.y + 3.2 * isc),
                                Pos2::new(ic.x - 4.2 * isc, ic.y + 3.2 * isc),
                            ],
                            accent_col,
                            Stroke::NONE,
                        ));
                        painter.line_segment(
                            [Pos2::new(ic.x, ic.y - 1.8 * isc), Pos2::new(ic.x, ic.y + 0.9 * isc)],
                            Stroke::new(1.1_f32, bg_col),
                        );
                    }
                }

                painter.galley(
                    Pos2::new(pill_rect.min.x + pad_x + icon_w + 2.0, pill_rect.min.y + pad_top),
                    galley,
                    Color32::WHITE,
                );

                let bar_track = EguiRect::from_min_max(
                    Pos2::new(pill_rect.min.x + 4.0, pill_rect.max.y - bar_h - 2.0),
                    Pos2::new(pill_rect.max.x - 4.0, pill_rect.max.y - 2.0),
                );
                painter.rect_filled(bar_track, CornerRadius::same(2), Color32::from_rgba_unmultiplied(0, 0, 0, 95));
                let fw = (bar_track.width() * fill_frac).max(3.0);
                let bar_fill = EguiRect::from_min_size(bar_track.min, Vec2::new(fw, bar_h));
                painter.rect_filled(bar_fill, CornerRadius::same(2), accent_col);
            }
        }

        // Per-symbol & E2E Latency badge:
        // Show on any symbol with its own latency, on all terminal destination symbols receiving E2E latency,
        // or when hovered/selected/critical-path highlighted!
        let is_destination_node = load.e2e_latency_ms > 0.1
            && app.bridge.scene.edges().iter().any(|e| e.target_node == node.id && e.source_node != node.id)
            && !app.bridge.scene.edges().iter().any(|e| e.source_node == node.id && e.target_node != node.id);
        let show_lat_badge = load.effective_latency_ms > 0.1
            || is_destination_node
            || ((is_selected || is_hovered || (app.capacity_sim.highlight_critical_path && load.on_critical_path))
                && load.e2e_latency_ms > 0.1);
        if show_lat_badge {
            let raw_zoom = app.bridge.viewport.zoom;
            let z = raw_zoom.clamp(0.25, 1.8);
            let compact_lat = raw_zoom < 0.65 && !is_selected && !is_hovered;
            let dot_only_lat = raw_zoom < 0.42 && !is_selected && !is_hovered;
            let ref_ms = load.e2e_latency_ms.max(load.effective_latency_ms);
            let (lat_accent, lat_bg) = if ref_ms >= 300.0 {
                (Color32::from_rgb(248, 113, 113), Color32::from_rgba_unmultiplied(127, 29, 29, 236))
            } else if ref_ms >= 100.0 {
                (Color32::from_rgb(251, 191, 36), Color32::from_rgba_unmultiplied(120, 53, 15, 236))
            } else {
                (Color32::from_rgb(52, 211, 153), Color32::from_rgba_unmultiplied(6, 78, 59, 236))
            };
            let gap_y = (5.5 * z).clamp(2.5, 6.5);
            let gap_x = (4.0 * z).clamp(2.0, 5.0);

            if dot_only_lat {
                // Far zoom-out LOD: crisp color-coded latency dot right beside the status bar
                let dot_d = 5.5_f32;
                let (lx, ly, l_below) = if let Some((cap_r, cap_below)) = cap_pill_drawn {
                    (cap_r.max.x + gap_x, cap_r.center().y - dot_d * 0.5, cap_below)
                } else {
                    (srect.min.x, srect.min.y - dot_d - gap_y, false)
                };
                let lrect = EguiRect::from_min_size(Pos2::new(lx, ly), Vec2::splat(dot_d));
                cap_pill_drawn = Some((lrect, l_below));
                painter.circle_filled(lrect.center(), dot_d * 0.5, lat_accent);
            } else {
                let font_px = (8.6 * z).round().clamp(5.5, 11.0);
                let lat_txt = if compact_lat {
                    format_latency_ms(ref_ms)
                } else if load.effective_latency_ms > 0.1 && load.e2e_latency_ms > load.effective_latency_ms + 0.5 {
                    format!(
                        "{} | E2E {}",
                        format_latency_ms(load.effective_latency_ms),
                        format_latency_ms(load.e2e_latency_ms)
                    )
                } else if load.effective_latency_ms > 0.1 {
                    format_latency_ms(load.effective_latency_ms)
                } else {
                    format!("E2E {}", format_latency_ms(load.e2e_latency_ms))
                };
                let galley = painter.layout_no_wrap(lat_txt, FontId::proportional(font_px), Color32::WHITE);
                let icon_w = (9.0 * z).clamp(5.5, 11.5);
                let pad_x = (4.0 * z).clamp(2.2, 5.5);
                let pad_y = (1.8 * z).clamp(1.2, 2.8);
                let lsz = Vec2::new(pad_x + icon_w + 2.0 + galley.size().x + pad_x, galley.size().y + pad_y * 2.0);

                let (lx, ly, l_below) = if let Some((cap_r, cap_below)) = cap_pill_drawn {
                    (cap_r.max.x + gap_x, cap_r.center().y - lsz.y * 0.5, cap_below)
                } else {
                    let node_cy = node.bounds.center().y;
                    let has_top_w = app.bridge.scene.edges().iter().any(|e| {
                        let oid = if e.source_node == node.id { Some(e.target_node) } else if e.target_node == node.id { Some(e.source_node) } else { None };
                        oid.and_then(|id| app.bridge.scene.get_node(id)).is_some_and(|o| o.bounds.center().y < node_cy - 12.0)
                    });
                    let has_bot_w = app.bridge.scene.edges().iter().any(|e| {
                        let oid = if e.source_node == node.id { Some(e.target_node) } else if e.target_node == node.id { Some(e.source_node) } else { None };
                        oid.and_then(|id| app.bridge.scene.get_node(id)).is_some_and(|o| o.bounds.center().y > node_cy + 12.0)
                    });
                    let below = has_top_w && !has_bot_w;
                    let y = if below { srect.max.y + gap_y } else { srect.min.y - lsz.y - gap_y };
                    (srect.min.x, y, below)
                };
                let lrect = EguiRect::from_min_size(Pos2::new(lx, ly), lsz);
                cap_pill_drawn = Some((lrect, l_below));
                let border_c = if app.capacity_sim.highlight_critical_path && load.on_critical_path {
                    Color32::from_rgb(167, 139, 250)
                } else {
                    lat_accent
                };
                let cr_box = (5.0 * z).clamp(3.0, 6.0) as u8;
                painter.rect_filled(lrect, CornerRadius::same(cr_box), lat_bg);
                painter.rect_stroke(lrect, CornerRadius::same(cr_box), Stroke::new(1.0_f32, border_c), egui::StrokeKind::Inside);
                let cc = Pos2::new(lrect.min.x + pad_x + icon_w * 0.45, lrect.center().y);
                let cr = (icon_w * 0.40).clamp(2.2, 4.4);
                painter.circle_stroke(cc, cr, Stroke::new(1.1_f32, lat_accent));
                painter.line_segment([cc, Pos2::new(cc.x, cc.y - cr * 0.62)], Stroke::new(1.0_f32, Color32::WHITE));
                painter.line_segment([cc, Pos2::new(cc.x + cr * 0.55, cc.y + cr * 0.15)], Stroke::new(1.0_f32, Color32::WHITE));
                painter.galley(Pos2::new(lrect.min.x + pad_x + icon_w + 2.0, lrect.min.y + pad_y), galley, Color32::WHITE);
            }
        }
    }

    if node.flow_rule.enabled && (app.bridge.viewport.zoom >= 0.48 || is_selected || is_hovered) {
        let rule = node.flow_rule;
        let cur = app.linked_flow.counters.get(&node.id).copied().unwrap_or(0);
        let dispatch_tag = match rule.dispatch {
            rustflow_core::FlowDispatchMode::Broadcast => "",
            rustflow_core::FlowDispatchMode::RoundRobin => " RR",
        };
        let badge_text = if rule.in_count > 1 {
            format!("{}/{} -> {}{}", cur, rule.in_count, rule.out_count, dispatch_tag)
        } else {
            format!("{} -> {}{}", rule.in_count, rule.out_count, dispatch_tag)
        };
        let z = app.bridge.viewport.zoom.clamp(0.35, 1.8);
        let galley = painter.layout_no_wrap(
            badge_text,
            FontId::proportional((8.5 * z).round().clamp(6.5, 11.0)),
            Color32::from_rgb(236, 253, 245),
        );
        let pad = Vec2::new((4.0 * z).clamp(2.5, 5.0), (1.8 * z).clamp(1.2, 2.2));
        let pill_sz = galley.size() + pad * 2.0;
        // Place cleanly outside top-right (or bottom-right if top has wires) so it never sits on outgoing wires
        let node_cy = node.bounds.center().y;
        let has_top_wire = app.bridge.scene.edges().iter().any(|e| {
            let oid = if e.source_node == node.id {
                Some(e.target_node)
            } else if e.target_node == node.id {
                Some(e.source_node)
            } else {
                None
            };
            oid.and_then(|id| app.bridge.scene.get_node(id))
                .is_some_and(|o| o.bounds.center().y < node_cy - 12.0)
        });
        let pill_y = if has_top_wire {
            srect.max.y + 6.0
        } else {
            srect.min.y - pill_sz.y - 6.0
        };
        let mut pill_x = srect.max.x - pill_sz.x;
        if let Some((cap_r, cap_below)) = cap_pill_drawn {
            if cap_below == has_top_wire && pill_x < cap_r.max.x + 5.0 {
                pill_x = cap_r.max.x + 5.0;
            }
        }
        let pill_rect = EguiRect::from_min_size(
            Pos2::new(pill_x, pill_y),
            pill_sz,
        );
        painter.rect_filled(pill_rect, CornerRadius::same(6), Color32::from_rgba_unmultiplied(6, 78, 59, 232));
        painter.rect_stroke(
            pill_rect,
            CornerRadius::same(6),
            Stroke::new(1.0_f32, Color32::from_rgb(16, 185, 129)),
            egui::StrokeKind::Inside,
        );
        painter.galley(pill_rect.min + pad, galley, Color32::from_rgb(236, 253, 245));
    }

    if is_selected {
        let sel_col = if node.locked {
            Color32::from_rgb(245, 158, 11)
        } else {
            Color32::from_rgb(96, 165, 250)
        };
        let sel_stroke = Stroke::new(1.6_f32, sel_col);
        let box_rect = srect.expand(3.0);
        draw_rect_border(
            painter,
            box_rect,
            3.0,
            sel_stroke,
            BorderStyle::Dotted,
            0.0,
        );
        if !node.locked {
            let show_mid = box_rect.width() >= 48.0 && box_rect.height() >= 40.0;
            for (kind, pos) in resize_handle_positions(box_rect) {
                if !show_mid
                    && matches!(
                        kind,
                        ResizeHandle::N | ResizeHandle::E | ResizeHandle::S | ResizeHandle::W
                    )
                {
                    continue;
                }
                let half = if matches!(
                    kind,
                    ResizeHandle::NW | ResizeHandle::NE | ResizeHandle::SE | ResizeHandle::SW
                ) {
                    3.8
                } else {
                    3.2
                };
                let hrect = EguiRect::from_center_size(pos, Vec2::splat(half * 2.0));
                painter.rect_filled(hrect, CornerRadius::same(1), Color32::WHITE);
                painter.rect_stroke(
                    hrect,
                    CornerRadius::same(1),
                    Stroke::new(1.4_f32, sel_col),
                    egui::StrokeKind::Outside,
                );
            }
        }
    }

    if !busy_dragging {
        let is_touch_ui = canvas_rect.width() <= 900.0;
        let is_bg_container = node.is_section
            || matches!(node.shape, ShapeKind::Section | ShapeKind::IsoPlatform);
        let single_selected = is_selected && app.bridge.selection.selected_nodes.len() == 1;
        let reveal_margin = if is_touch_ui {
            30.0_f32
        } else if app.connecting_from.is_some() {
            26.0_f32
        } else {
            24.0_f32
        };
        let near_pointer = !is_bg_container
            && pointer_pos.is_some_and(|p| srect.expand(reveal_margin).contains(p))
            && (is_hovered
                || pointer_pos.is_some_and(|p| {
                    let wp = super::screen_to_world(canvas_rect, app, p);
                    app.bridge
                        .scene
                        .hit_test_node(wp)
                        .is_none_or(|hnid| {
                            hnid == node.id
                                || app.bridge.scene.get_node(hnid).is_some_and(|hn| {
                                    hn.is_section
                                        || matches!(
                                            hn.shape,
                                            ShapeKind::Section | ShapeKind::IsoPlatform
                                        )
                                })
                        })
                }));
        let show_all_ports_on_node = !app.bridge.scene.is_scenario_boundary(node.id)
            && (single_selected
                || is_hovered
                || near_pointer
                || hovered_port.is_some_and(|(hnid, _)| hnid == node.id)
                || app.connecting_from.is_some_and(|(snid, _)| snid == node.id));

        if show_all_ports_on_node {
            let r_idle = if is_touch_ui { 7.0_f32 } else { 4.2_f32 };
            let r_hot = if is_touch_ui { 9.0_f32 } else { 5.8_f32 };
            for port in &node.ports {
                let (edge_s, handle_s) = port_handle_screen_pos(canvas_rect, app, &draw_bounds, port);
                let is_src = app.connecting_from == Some((node.id, port.id));
                let is_hot = hovered_port == Some((node.id, port.id));
                // Subtle stem connecting the node border to the outward port handle
                let stem_col = if is_hot || is_src {
                    Color32::from_rgba_unmultiplied(16, 185, 129, 230)
                } else {
                    Color32::from_rgba_unmultiplied(100, 116, 139, 145)
                };
                painter.line_segment([edge_s, handle_s], Stroke::new(if is_touch_ui { 1.6_f32 } else { 1.1_f32 }, stem_col));
                if is_hot || is_src {
                    painter.circle_filled(handle_s, r_hot + 3.5, Color32::from_rgba_unmultiplied(16, 185, 129, 75));
                    painter.circle_filled(handle_s, r_hot, Color32::from_rgb(16, 185, 129));
                    painter.circle_stroke(handle_s, r_hot, Stroke::new(1.8_f32, Color32::WHITE));
                } else {
                    if is_touch_ui {
                        painter.circle_filled(handle_s, r_idle + 2.5, Color32::from_rgba_unmultiplied(16, 185, 129, 45));
                    }
                    painter.circle_filled(handle_s, r_idle, Color32::from_rgba_unmultiplied(236, 253, 245, 248));
                    painter.circle_stroke(
                        handle_s,
                        r_idle,
                        Stroke::new(if is_touch_ui { 1.8_f32 } else { 1.3_f32 }, Color32::from_rgb(16, 185, 129)),
                    );
                }
            }
        }
    }
}

pub fn draw_simple_layer_shape(
    painter: &Painter,
    r: EguiRect,
    shape: &ShapeKind,
    fill: Color32,
    stroke: Stroke,
) {
    match shape {
        ShapeKind::Diamond => {
            let c = r.center();
            let pts = vec![
                Pos2::new(c.x, r.min.y),
                Pos2::new(r.max.x, c.y),
                Pos2::new(c.x, r.max.y),
                Pos2::new(r.min.x, c.y),
            ];
            painter.add(egui::Shape::convex_polygon(pts, fill, stroke));
        }
        ShapeKind::Ellipse => {
            let c = r.center();
            let rx = r.width() * 0.5;
            let ry = r.height() * 0.5;
            let segs = 24;
            let mut pts = Vec::with_capacity(segs);
            for i in 0..segs {
                let a = (i as f32 / segs as f32) * std::f32::consts::TAU;
                pts.push(Pos2::new(c.x + a.cos() * rx, c.y + a.sin() * ry));
            }
            painter.add(egui::Shape::convex_polygon(pts, fill, stroke));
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
        ShapeKind::Triangle => {
            let pts = vec![
                Pos2::new(r.center().x, r.min.y),
                Pos2::new(r.max.x, r.max.y),
                Pos2::new(r.min.x, r.max.y),
            ];
            painter.add(egui::Shape::convex_polygon(pts, fill, stroke));
        }
        ShapeKind::Parallelogram => {
            let skew = r.width() * 0.20;
            let pts = vec![
                Pos2::new(r.min.x + skew, r.min.y),
                Pos2::new(r.max.x, r.min.y),
                Pos2::new(r.max.x - skew, r.max.y),
                Pos2::new(r.min.x, r.max.y),
            ];
            painter.add(egui::Shape::convex_polygon(pts, fill, stroke));
        }
        ShapeKind::Cylinder | ShapeKind::IsoDatabase => {
            let cap_h = (r.height() * 0.22).clamp(4.0, 18.0);
            let body = EguiRect::from_min_max(
                Pos2::new(r.min.x, r.min.y + cap_h * 0.5),
                Pos2::new(r.max.x, r.max.y - cap_h * 0.5),
            );
            painter.rect_filled(body, 2.0, fill);
            painter.rect_stroke(body, 2.0, stroke, egui::StrokeKind::Inside);
            let top_cap = EguiRect::from_min_size(r.min, Vec2::new(r.width(), cap_h));
            let lighter = Color32::from_rgba_unmultiplied(
                fill.r().saturating_add(24),
                fill.g().saturating_add(24),
                fill.b().saturating_add(24),
                fill.a(),
            );
            painter.rect_filled(top_cap, cap_h * 0.5, lighter);
            painter.rect_stroke(top_cap, cap_h * 0.5, stroke, egui::StrokeKind::Inside);
        }
        ShapeKind::Cloud | ShapeKind::IsoCloud => {
            let c = r.center();
            let base = EguiRect::from_center_size(
                Pos2::new(c.x, c.y + r.height() * 0.14),
                Vec2::new(r.width() * 0.92, r.height() * 0.52),
            );
            painter.rect_filled(base, r.height() * 0.26, fill);
            painter.circle_filled(Pos2::new(c.x - r.width() * 0.18, c.y - r.height() * 0.02), r.height() * 0.28, fill);
            painter.circle_filled(Pos2::new(c.x + r.width() * 0.16, c.y - r.height() * 0.06), r.height() * 0.32, fill);
            painter.rect_stroke(base, r.height() * 0.26, stroke, egui::StrokeKind::Inside);
        }
        ShapeKind::IsoCube | ShapeKind::IsoServer | ShapeKind::IsoRouter => {
            let c = r.center();
            let top_y = r.min.y;
            let mid_y = r.min.y + r.height() * 0.30;
            let bot_y = r.max.y;
            let dark_l = Color32::from_rgba_unmultiplied(
                (fill.r() as f32 * 0.80) as u8,
                (fill.g() as f32 * 0.80) as u8,
                (fill.b() as f32 * 0.80) as u8,
                fill.a(),
            );
            let dark_r = Color32::from_rgba_unmultiplied(
                (fill.r() as f32 * 0.64) as u8,
                (fill.g() as f32 * 0.64) as u8,
                (fill.b() as f32 * 0.64) as u8,
                fill.a(),
            );
            let top = vec![
                Pos2::new(c.x, top_y),
                Pos2::new(r.max.x, mid_y),
                Pos2::new(c.x, mid_y + (mid_y - top_y)),
                Pos2::new(r.min.x, mid_y),
            ];
            let left = vec![
                Pos2::new(r.min.x, mid_y),
                Pos2::new(c.x, mid_y + (mid_y - top_y)),
                Pos2::new(c.x, bot_y),
                Pos2::new(r.min.x, bot_y - (mid_y - top_y)),
            ];
            let right = vec![
                Pos2::new(c.x, mid_y + (mid_y - top_y)),
                Pos2::new(r.max.x, mid_y),
                Pos2::new(r.max.x, bot_y - (mid_y - top_y)),
                Pos2::new(c.x, bot_y),
            ];
            painter.add(egui::Shape::convex_polygon(left, dark_l, stroke));
            painter.add(egui::Shape::convex_polygon(right, dark_r, stroke));
            painter.add(egui::Shape::convex_polygon(top, fill, stroke));
        }
        ShapeKind::Shield => {
            let cx = r.center().x;
            let pts = vec![
                Pos2::new(cx, r.min.y),
                Pos2::new(r.max.x, r.min.y + r.height() * 0.2),
                Pos2::new(r.max.x - r.width() * 0.14, r.max.y - r.height() * 0.25),
                Pos2::new(cx, r.max.y),
                Pos2::new(r.min.x + r.width() * 0.14, r.max.y - r.height() * 0.25),
                Pos2::new(r.min.x, r.min.y + r.height() * 0.2),
            ];
            painter.add(egui::Shape::convex_polygon(pts, fill, stroke));
        }
        ShapeKind::RoundedRect => {
            painter.rect_filled(r, 6.0, fill);
            painter.rect_stroke(r, 6.0, stroke, egui::StrokeKind::Inside);
        }
        _ => {
            painter.rect_filled(r, 1.5, fill);
            painter.rect_stroke(r, 1.5, stroke, egui::StrokeKind::Inside);
        }
    }
}

#[derive(Debug, Clone)]
pub(super) enum SectionScenarioPillAction {
    SelectBase,
    SelectScenario(String),
    AddScenario,
}

/// Shared layout for inline Scenario tabs drawn inside a Scenario Boundary Section header.
pub(super) fn section_scenario_pill_rects(
    srect: EguiRect,
    header_h: f32,
    zoom: f32,
    sec_id: NodeId,
    scene: &rustflow_core::SceneGraph,
) -> Vec<(EguiRect, String, bool, Color32, SectionScenarioPillAction)> {
    let mut items: Vec<(String, bool, Color32, SectionScenarioPillAction)> = Vec::new();
    let scope = scene.scenario_scope(sec_id);
    let active_id = scope.and_then(|s| s.active_scenario_id.as_deref());
    items.push((
        "Base".to_string(),
        active_id.is_none(),
        Color32::from_rgb(37, 99, 235),
        SectionScenarioPillAction::SelectBase,
    ));
    if let Some(sc_scope) = scope {
        for sc in &sc_scope.scenarios {
            let ac = sc.accent.map(to_color32).unwrap_or(Color32::from_rgb(124, 58, 237));
            items.push((
                sc.name.clone(),
                active_id == Some(sc.id.as_str()),
                ac,
                SectionScenarioPillAction::SelectScenario(sc.id.clone()),
            ));
        }
    }
    items.push((
        "+".to_string(),
        false,
        Color32::from_rgb(124, 58, 237),
        SectionScenarioPillAction::AddScenario,
    ));

    let pad_x = (6.0 * zoom).clamp(3.0, 12.0);
    let gap = (4.0 * zoom).clamp(2.0, 8.0);
    let pill_h = (header_h * 0.72).clamp(11.0, 22.0);
    let char_w = (6.0 * zoom).clamp(4.0, 9.0);
    let min_x_limit = srect.min.x + (srect.width() * 0.28).max(40.0 * zoom);
    let mut right_x = srect.max.x - pad_x;
    let mut out = Vec::new();
    for (label, is_active, accent, action) in items.into_iter().rev() {
        let pw = (label.chars().count() as f32 * char_w + (10.0 * zoom).clamp(6.0, 16.0))
            .clamp(16.0 * zoom.max(0.7), 110.0 * zoom.max(0.7));
        let x0 = right_x - pw;
        if x0 < min_x_limit {
            break;
        }
        let prect = EguiRect::from_min_size(
            Pos2::new(x0, srect.min.y + (header_h - pill_h) * 0.5),
            Vec2::new(pw, pill_h),
        );
        out.push((prect, label, is_active, accent, action));
        right_x = x0 - gap;
    }
    out.reverse();
    out
}

pub(super) fn find_end_tangent(pts: &[Pos2]) -> Option<(Pos2, Pos2)> {
    let tip = *pts.last()?;
    for &p in pts.iter().rev().skip(1) {
        if tip.distance(p) >= 1.5 {
            return Some((tip, p));
        }
    }
    None
}

fn find_start_tangent(pts: &[Pos2]) -> Option<(Pos2, Pos2)> {
    let tip = *pts.first()?;
    for &p in pts.iter().skip(1) {
        if tip.distance(p) >= 1.5 {
            return Some((tip, p));
        }
    }
    None
}

pub(super) fn draw_arrowhead(painter: &Painter, tip: Pos2, prev: Pos2, color: Color32, style: EdgeArrowStyle, zoom: f32) {
    let dir = (tip - prev).normalized();
    if dir.length_sq() < 0.1 {
        return;
    }
    let perp = Vec2::new(-dir.y, dir.x);
    let size = (9.5 * zoom).clamp(6.0, 15.0);
    match style {
        EdgeArrowStyle::None => {}
        EdgeArrowStyle::OneWay | EdgeArrowStyle::TwoWay => {
            let arrow = vec![
                tip,
                tip - dir * size + perp * (size * 0.52),
                tip - dir * size - perp * (size * 0.52),
            ];
            painter.add(egui::Shape::convex_polygon(arrow, color, Stroke::NONE));
        }
        EdgeArrowStyle::Open => {
            let s = Stroke::new(1.8_f32, color);
            painter.line_segment([tip, tip - dir * size + perp * (size * 0.55)], s);
            painter.line_segment([tip, tip - dir * size - perp * (size * 0.55)], s);
        }
        EdgeArrowStyle::Diamond => {
            let mid = tip - dir * (size * 0.6);
            let back = tip - dir * (size * 1.2);
            let pts = vec![
                tip,
                mid + perp * (size * 0.42),
                back,
                mid - perp * (size * 0.42),
            ];
            painter.add(egui::Shape::convex_polygon(pts, color, Stroke::NONE));
        }
    }
}

fn compute_edge_geom_fingerprint(scene: &rustflow_core::SceneGraph, edge: &Edge) -> u64 {
    use std::hash::{Hash, Hasher};
    let mut h = std::collections::hash_map::DefaultHasher::new();
    edge.source_node.hash(&mut h);
    edge.target_node.hash(&mut h);
    edge.source_port.hash(&mut h);
    edge.target_port.hash(&mut h);
    std::mem::discriminant(&edge.kind).hash(&mut h);
    if let Some(sn) = scene.get_node(edge.source_node) {
        sn.bounds.x.to_bits().hash(&mut h);
        sn.bounds.y.to_bits().hash(&mut h);
        sn.bounds.width.to_bits().hash(&mut h);
        sn.bounds.height.to_bits().hash(&mut h);
    }
    if let Some(tn) = scene.get_node(edge.target_node) {
        tn.bounds.x.to_bits().hash(&mut h);
        tn.bounds.y.to_bits().hash(&mut h);
        tn.bounds.width.to_bits().hash(&mut h);
        tn.bounds.height.to_bits().hash(&mut h);
    }
    edge.waypoints.len().hash(&mut h);
    for wp in &edge.waypoints {
        wp.x.to_bits().hash(&mut h);
        wp.y.to_bits().hash(&mut h);
    }
    h.finish()
}

pub(super) fn render_sketch_pad_fullscreen_overlay(
    app: &BohatDrawApp,
    painter: &egui::Painter,
    canvas_rect: EguiRect,
) {
    let Some(pad_id) = app.drawing_pad_node else {
        return;
    };
    if !app.sketch_pad_fullscreen {
        return;
    }
    let Some(node) = app.bridge.scene.get_node(pad_id) else {
        return;
    };
    // Dim backdrop
    painter.rect_filled(canvas_rect, 0.0, Color32::from_rgba_unmultiplied(15, 23, 42, 110));
    let ps = canvas_rect.shrink(6.0);
    let fill = to_color32(node.style.fill);
    painter.rect_filled(ps, CornerRadius::same(10), fill);
    painter.rect_stroke(
        ps,
        CornerRadius::same(10),
        Stroke::new(2.0_f32, Color32::from_rgb(37, 99, 235)),
        egui::StrokeKind::Inside,
    );
    // Header bar
    let hdr_h = 30.0_f32;
    let hdr_rect = EguiRect::from_min_max(ps.min, Pos2::new(ps.max.x, ps.min.y + hdr_h));
    painter.rect_filled(
        hdr_rect,
        CornerRadius { nw: 10, ne: 10, sw: 0, se: 0 },
        Color32::from_rgba_unmultiplied(219, 234, 254, 235),
    );
    painter.line_segment(
        [Pos2::new(ps.min.x, hdr_rect.max.y), Pos2::new(ps.max.x, hdr_rect.max.y)],
        Stroke::new(1.0_f32, Color32::from_rgb(147, 197, 253)),
    );
    painter.text(
        Pos2::new(ps.min.x + 12.0, hdr_rect.center().y),
        Align2::LEFT_CENTER,
        format!("{}  (Fullscreen Sketch)", node.title),
        FontId::proportional(12.5),
        Color32::from_rgb(15, 23, 42),
    );
    let badge = if app.sketch_eraser_mode {
        "ERASER"
    } else {
        app.sketch_pen_style.label()
    };
    painter.text(
        Pos2::new(ps.max.x - 12.0, hdr_rect.center().y),
        Align2::RIGHT_CENTER,
        format!("{badge}  |  Esc to exit"),
        FontId::proportional(10.5),
        Color32::from_rgb(29, 78, 216),
    );

    // Drawing body below header + embedded pen toolbar
    let tb_h = 36.0_f32;
    let body_screen = EguiRect::from_min_max(
        Pos2::new(ps.min.x + 8.0, (ps.min.y + hdr_h + tb_h + 6.0).min(ps.max.y - 16.0)),
        Pos2::new(ps.max.x - 8.0, ps.max.y - 8.0),
    );
    let clipped = painter.with_clip_rect(body_screen.intersect(canvas_rect));
    let dot_step = 20.0_f32;
    let dot_col = Color32::from_rgba_unmultiplied(148, 163, 184, 65);
    let mut gy = body_screen.min.y + dot_step * 0.6;
    while gy < body_screen.max.y - 2.0 {
        let mut gx = body_screen.min.x + dot_step * 0.6;
        while gx < body_screen.max.x - 2.0 {
            clipped.circle_filled(Pos2::new(gx, gy), 1.1, dot_col);
            gx += dot_step;
        }
        gy += dot_step;
    }
    let body_w_world = node.sketch_pad_body_rect();
    let ref_w = if node.sketch_ref_size[0] > 1.0 {
        node.sketch_ref_size[0]
    } else {
        body_w_world.width.max(1.0)
    };
    let ref_h = if node.sketch_ref_size[1] > 1.0 {
        node.sketch_ref_size[1]
    } else {
        body_w_world.height.max(1.0)
    };
    let fit_scale = (body_screen.width() / ref_w).min(body_screen.height() / ref_h);
    let fit_screen = EguiRect::from_center_size(
        body_screen.center(),
        Vec2::new((ref_w * fit_scale).max(1.0), (ref_h * fit_scale).max(1.0)),
    );
    let fs_zoom = fit_scale.clamp(0.4, 4.0);
    for sk in &node.sketch_strokes {
        draw_sketch_stroke_2d(
            &clipped,
            fit_screen,
            &sk.points,
            &sk.pressures,
            sk.color,
            sk.width,
            sk.pen_style,
            fs_zoom,
        );
    }
    for ((_, nid), rsk) in &app.collab.remote_sketch_strokes {
        if *nid == node.id {
            draw_sketch_stroke_2d(
                &clipped,
                fit_screen,
                &rsk.points,
                &rsk.pressures,
                rustflow_core::ColorRgba::new(rsk.color[0], rsk.color[1], rsk.color[2], rsk.color[3]),
                rsk.width,
                pen_style_from_label(&rsk.pen_style),
                fs_zoom,
            );
        }
    }
    if let Some(active_pts) = &app.active_sketch_stroke {
        let active_p = app.active_sketch_pressures.as_deref().unwrap_or(&[]);
        draw_sketch_stroke_2d(
            &clipped,
            fit_screen,
            active_pts,
            active_p,
            app.sketch_pen_color,
            app.sketch_pen_width,
            app.sketch_pen_style,
            fs_zoom,
        );
    }
}

fn pen_style_from_label(s: &str) -> rustflow_core::PenStyle {
    match s {
        "Marker" => rustflow_core::PenStyle::Marker,
        "Highlight" => rustflow_core::PenStyle::Highlighter,
        "Callig" => rustflow_core::PenStyle::Calligraphy,
        "Dashed" => rustflow_core::PenStyle::Dashed,
        "Dotted" => rustflow_core::PenStyle::Dotted,
        "Pencil" => rustflow_core::PenStyle::Pencil,
        _ => rustflow_core::PenStyle::Ballpoint,
    }
}

pub(super) fn draw_sketch_stroke_2d(
    painter: &egui::Painter,
    body_screen: EguiRect,
    norm_pts: &[[f32; 2]],
    pressures: &[f32],
    color: rustflow_core::ColorRgba,
    width: f32,
    pen_style: rustflow_core::PenStyle,
    zoom: f32,
) {
    if norm_pts.is_empty() {
        return;
    }
    let pts: Vec<Pos2> = norm_pts
        .iter()
        .map(|&[nx, ny]| {
            Pos2::new(
                body_screen.min.x + nx * body_screen.width(),
                body_screen.min.y + ny * body_screen.height(),
            )
        })
        .collect();
    let has_pressure = pressures.len() == norm_pts.len();
    let seg_p = |idx: usize| -> f32 {
        if has_pressure {
            ((pressures[idx] + pressures[idx + 1]) * 0.5).clamp(0.05, 1.0)
        } else {
            0.65
        }
    };
    let p_mul = |p: f32| -> f32 { 0.25 + 1.15 * p };
    let base_c = to_color32(color);
    let w = (width * zoom).clamp(0.8, 64.0);
    if pts.len() == 1 {
        let p0 = if has_pressure { pressures[0].clamp(0.05, 1.0) } else { 0.65 };
        let col = if matches!(pen_style, rustflow_core::PenStyle::Highlighter) {
            Color32::from_rgba_unmultiplied(base_c.r(), base_c.g(), base_c.b(), 86)
        } else {
            base_c
        };
        painter.circle_filled(pts[0], (w * 0.5 * p_mul(p0)).max(1.0), col);
        return;
    }
    match pen_style {
        rustflow_core::PenStyle::Ballpoint => {
            if has_pressure {
                for (i, seg) in pts.windows(2).enumerate() {
                    let sw = (w * p_mul(seg_p(i))).clamp(0.6, 72.0);
                    painter.line_segment([seg[0], seg[1]], Stroke::new(sw, base_c));
                }
            } else {
                painter.add(egui::Shape::line(pts, Stroke::new(w, base_c)));
            }
        }
        rustflow_core::PenStyle::Marker => {
            let col = Color32::from_rgba_unmultiplied(base_c.r(), base_c.g(), base_c.b(), 232);
            if has_pressure {
                for (i, seg) in pts.windows(2).enumerate() {
                    let sw = (w * 2.1 * p_mul(seg_p(i))).clamp(1.5, 84.0);
                    painter.line_segment([seg[0], seg[1]], Stroke::new(sw, col));
                }
            } else {
                painter.add(egui::Shape::line(pts, Stroke::new((w * 2.1).clamp(2.0, 72.0), col)));
            }
        }
        rustflow_core::PenStyle::Highlighter => {
            let col = Color32::from_rgba_unmultiplied(base_c.r(), base_c.g(), base_c.b(), 84);
            if has_pressure {
                for (i, seg) in pts.windows(2).enumerate() {
                    let sw = (w * 3.6 * (0.65 + 0.55 * seg_p(i))).clamp(3.0, 108.0);
                    painter.line_segment([seg[0], seg[1]], Stroke::new(sw, col));
                }
            } else {
                painter.add(egui::Shape::line(pts, Stroke::new((w * 3.6).clamp(4.0, 96.0), col)));
            }
        }
        rustflow_core::PenStyle::Calligraphy => {
            for (i, seg) in pts.windows(2).enumerate() {
                let dx = seg[1].x - seg[0].x;
                let dy = seg[1].y - seg[0].y;
                let angle = dy.atan2(dx);
                let nib = (angle - std::f32::consts::FRAC_PI_4).sin().abs();
                let pm = if has_pressure { p_mul(seg_p(i)) } else { 1.0 };
                let seg_w = (w * (0.38 + 1.45 * nib) * pm).clamp(0.7, 72.0);
                painter.line_segment([seg[0], seg[1]], Stroke::new(seg_w, base_c));
            }
        }
        rustflow_core::PenStyle::Dashed => {
            let dash = (w * 2.6).max(6.0);
            let gap = (w * 1.8).max(4.5);
            let period = dash + gap;
            let mut acc = 0.0_f32;
            for (i, seg) in pts.windows(2).enumerate() {
                let d = seg[0].distance(seg[1]);
                if d < 0.01 {
                    continue;
                }
                let sw = if has_pressure {
                    (w * p_mul(seg_p(i))).clamp(0.6, 64.0)
                } else {
                    w
                };
                let dir = (seg[1] - seg[0]) / d;
                let mut pos = 0.0_f32;
                while pos < d {
                    let phase = acc % period;
                    if phase < dash {
                        let step = (dash - phase).min(d - pos);
                        painter.line_segment(
                            [seg[0] + dir * pos, seg[0] + dir * (pos + step)],
                            Stroke::new(sw, base_c),
                        );
                        pos += step;
                        acc += step;
                    } else {
                        let step = (period - phase).min(d - pos);
                        pos += step;
                        acc += step;
                    }
                }
            }
        }
        rustflow_core::PenStyle::Dotted => {
            let step = (w * 2.1).max(4.5);
            let mut acc = 0.0_f32;
            let r0 = if has_pressure {
                (w * 0.55 * p_mul(pressures[0].clamp(0.05, 1.0))).max(0.9)
            } else {
                (w * 0.55).max(1.1)
            };
            painter.circle_filled(pts[0], r0, base_c);
            for (i, seg) in pts.windows(2).enumerate() {
                let d = seg[0].distance(seg[1]);
                if d < 0.01 {
                    continue;
                }
                let r = if has_pressure {
                    (w * 0.55 * p_mul(seg_p(i))).max(0.9)
                } else {
                    (w * 0.55).max(1.1)
                };
                let dir = (seg[1] - seg[0]) / d;
                let mut pos = step - acc;
                while pos <= d {
                    painter.circle_filled(seg[0] + dir * pos, r, base_c);
                    pos += step;
                }
                acc = d - (pos - step);
            }
        }
        rustflow_core::PenStyle::Pencil => {
            if has_pressure {
                for (i, seg) in pts.windows(2).enumerate() {
                    let p = seg_p(i);
                    let a_main = ((0.30 + 0.65 * p) * 210.0).clamp(38.0, 215.0) as u8;
                    let a_grain = ((0.25 + 0.55 * p) * 140.0).clamp(24.0, 145.0) as u8;
                    let soft = Color32::from_rgba_unmultiplied(base_c.r(), base_c.g(), base_c.b(), a_main);
                    let grain = Color32::from_rgba_unmultiplied(base_c.r(), base_c.g(), base_c.b(), a_grain);
                    let sw = (w * 1.15 * p_mul(p)).clamp(0.8, 64.0);
                    painter.line_segment([seg[0], seg[1]], Stroke::new(sw, soft));
                    let jitter = if i % 2 == 0 { 0.45 } else { -0.45 } * (sw * 0.32).clamp(0.4, 2.0);
                    painter.line_segment(
                        [
                            Pos2::new(seg[0].x + jitter, seg[0].y - jitter * 0.6),
                            Pos2::new(seg[1].x - jitter, seg[1].y + jitter * 0.6),
                        ],
                        Stroke::new((sw * 0.62).max(0.7), grain),
                    );
                }
            } else {
                let soft = Color32::from_rgba_unmultiplied(base_c.r(), base_c.g(), base_c.b(), 155);
                let grain = Color32::from_rgba_unmultiplied(base_c.r(), base_c.g(), base_c.b(), 95);
                painter.add(egui::Shape::line(pts.clone(), Stroke::new((w * 1.15).max(1.0), soft)));
                let offset_pts: Vec<Pos2> = pts
                    .iter()
                    .enumerate()
                    .map(|(i, p)| {
                        let jitter = if i % 2 == 0 { 0.45 } else { -0.45 } * (w * 0.35).clamp(0.4, 2.0);
                        Pos2::new(p.x + jitter, p.y - jitter * 0.6)
                    })
                    .collect();
                painter.add(egui::Shape::line(offset_pts, Stroke::new((w * 0.65).max(0.8), grain)));
            }
        }
    }
}

fn polyline_world_bounds(pts: &[Point]) -> Rect {
    let mut min_x = f32::INFINITY;
    let mut min_y = f32::INFINITY;
    let mut max_x = f32::NEG_INFINITY;
    let mut max_y = f32::NEG_INFINITY;
    for p in pts {
        min_x = min_x.min(p.x);
        min_y = min_y.min(p.y);
        max_x = max_x.max(p.x);
        max_y = max_y.max(p.y);
    }
    Rect::new(min_x, min_y, (max_x - min_x).max(1.0), (max_y - min_y).max(1.0)).expand(24.0)
}

pub(super) fn node_title_screen_pos(srect: EguiRect, node: &Node, zoom: f32) -> (Pos2, f32) {
    use rustflow_core::NodeTextPosition;
    let font_size = (node.text_style.font_size * zoom).clamp(2.5, 96.0);
    let has_body = node_supports_body(&node.shape) && !node.body.trim().is_empty();
    let pad = (10.0 * zoom).clamp(1.5, 36.0);
    let base_pos = match node.text_style.position {
        NodeTextPosition::Auto => {
            if node.icon.is_some() {
                let icon_sz = (srect.width().min(srect.height() * if has_body { 0.38 } else { 0.62 }))
                    .max(4.0);
                let icon_bottom = srect.min.y + icon_sz + (4.0 * zoom).clamp(1.0, 12.0);
                let title_y = icon_bottom + (font_size * 0.58) + (2.0 * zoom).clamp(0.5, 5.0);
                Pos2::new(srect.center().x, title_y)
            } else if has_body {
                let title_y = srect.min.y + (16.0 * zoom).clamp(3.0, 48.0);
                Pos2::new(srect.center().x, title_y)
            } else if matches!(node.shape, ShapeKind::Actor)
                || (node.shape.is_isometric_25d() && !matches!(node.shape, ShapeKind::IsoPlatform))
            {
                Pos2::new(srect.center().x, srect.max.y - (8.0 * zoom).clamp(1.5, 24.0))
            } else if matches!(
                node.shape,
                ShapeKind::Section | ShapeKind::FolderTree | ShapeKind::ErTable | ShapeKind::Collapsible
            ) {
                Pos2::new(srect.center().x, srect.min.y + (12.0 * zoom).clamp(2.5, 36.0))
            } else {
                srect.center()
            }
        }
        NodeTextPosition::Center => srect.center(),
        NodeTextPosition::Top => Pos2::new(srect.center().x, srect.min.y + pad + font_size * 0.45),
        NodeTextPosition::Bottom => Pos2::new(srect.center().x, srect.max.y - pad - font_size * 0.45),
        NodeTextPosition::Above => Pos2::new(srect.center().x, srect.min.y - (font_size * 0.72) - 4.0 * zoom),
        NodeTextPosition::Below => Pos2::new(srect.center().x, srect.max.y + (font_size * 0.72) + 4.0 * zoom),
        NodeTextPosition::Left => Pos2::new(srect.min.x - 8.0 * zoom, srect.center().y),
        NodeTextPosition::Right => Pos2::new(srect.max.x + 8.0 * zoom, srect.center().y),
    };
    let pos = Pos2::new(
        base_pos.x + node.text_style.offset_x * zoom,
        base_pos.y + node.text_style.offset_y * zoom,
    );
    (pos, font_size)
}

fn symbol_top_right_corner(srect: EguiRect, node: &Node, zoom: f32) -> Pos2 {
    if node.icon.is_some() {
        let has_body = node_supports_body(&node.shape) && !node.body.trim().is_empty();
        let icon_sz = (srect.width().min(srect.height() * if has_body { 0.50 } else { 0.68 }))
            .max(16.0);
        let iy = srect.min.y + (4.0 * zoom).clamp(2.0, 8.0);
        Pos2::new(srect.center().x + icon_sz * 0.44, iy + icon_sz * 0.06)
    } else {
        Pos2::new(srect.max.x - 3.0, srect.min.y + 3.0)
    }
}

fn is_persistent_corner_hit(effect: rustflow_core::NodeHitEffect) -> bool {
    matches!(
        effect,
        rustflow_core::NodeHitEffect::ErrorShake | rustflow_core::NodeHitEffect::WarningAlert
    )
}

pub(super) struct PendingHitEffect {
    pub target_node: NodeId,
    pub effect: rustflow_core::NodeHitEffect,
    pub color: Color32,
    /// `0.0` at exact impact, `1.0` when faded out / resting.
    pub progress: f32,
    pub impact_pos: Pos2,
}

pub(super) fn draw_node_hit_effects(
    painter: &Painter,
    canvas_rect: EguiRect,
    app: &BohatDrawApp,
    hits: &[PendingHitEffect],
    now_sec: f32,
) {
    use rustflow_core::{NodeHitEffect, NodeStatusEffect};
    use std::collections::HashMap;

    // Deduplicate overlapping identical effects per node (keeping the freshest hit)
    // while preserving distinct SparkBurst impact ports and laying out multiple corner badges side-by-side.
    let mut merged: Vec<&PendingHitEffect> = Vec::with_capacity(hits.len());
    let mut best_idx: HashMap<(NodeId, u8), usize> = HashMap::new();
    for hit in hits {
        let kind_key = match hit.effect {
            NodeHitEffect::None => continue,
            NodeHitEffect::PulseGlow => 1u8,
            NodeHitEffect::RippleRing => 2u8,
            NodeHitEffect::Bounce => 3u8,
            NodeHitEffect::SparkBurst => {
                merged.push(hit);
                continue;
            }
            NodeHitEffect::ErrorShake => 5u8,
            NodeHitEffect::WarningAlert => 6u8,
        };
        if let Some(&idx) = best_idx.get(&(hit.target_node, kind_key)) {
            if hit.progress < merged[idx].progress {
                merged[idx] = hit;
            }
        } else {
            best_idx.insert((hit.target_node, kind_key), merged.len());
            merged.push(hit);
        }
    }

    let is_3d = app.camera_3d.is_active();
    let mut corner_slots: HashMap<NodeId, usize> = HashMap::new();
    for hit in merged {
        let Some(node) = app.bridge.scene.get_node(hit.target_node) else {
            continue;
        };
        let (srect, corner_3d, eff_scale) = if is_3d {
            match super::render3d::node_top_screen_bounds_3d(canvas_rect, app, node) {
                Some((r, corner, scale)) => (r, Some(corner), scale),
                None => continue,
            }
        } else {
            (
                rect_to_screen(canvas_rect, app, node.bounds),
                None,
                app.bridge.viewport.zoom,
            )
        };
        let p = hit.progress.clamp(0.0, 1.0);
        let fade = (1.0 - p) * (1.0 - p);
        let c = hit.color;
        match hit.effect {
            NodeHitEffect::None => {}
            NodeHitEffect::PulseGlow => {
                let expand = 2.0 + p * 12.0 * eff_scale.clamp(0.5, 2.0);
                let glow_r = srect.expand(expand);
                let cr = (node.style.corner_radius * eff_scale + expand * 0.5).clamp(4.0, 28.0);
                painter.rect_filled(
                    glow_r,
                    cr,
                    Color32::from_rgba_unmultiplied(c.r(), c.g(), c.b(), (64.0 * fade) as u8),
                );
                painter.rect_stroke(
                    srect.expand(1.5 + p * 4.0),
                    cr * 0.8,
                    Stroke::new(
                        (2.4 * fade).max(0.8),
                        Color32::from_rgba_unmultiplied(c.r(), c.g(), c.b(), (220.0 * fade) as u8),
                    ),
                    egui::StrokeKind::Outside,
                );
            }
            NodeHitEffect::RippleRing => {
                let max_r = (srect.width().max(srect.height()) * 0.62).clamp(18.0, 96.0);
                let rad = max_r * (0.35 + p * 0.85);
                painter.circle_stroke(
                    srect.center(),
                    rad,
                    Stroke::new(
                        (2.6 * (1.0 - p * 0.6)).max(0.9),
                        Color32::from_rgba_unmultiplied(c.r(), c.g(), c.b(), (215.0 * fade) as u8),
                    ),
                );
                if p > 0.14 {
                    let p2 = (p - 0.14) / 0.86;
                    let fade2 = (1.0 - p2) * (1.0 - p2);
                    painter.circle_stroke(
                        srect.center(),
                        max_r * (0.28 + p2 * 0.72),
                        Stroke::new(
                            1.4_f32,
                            Color32::from_rgba_unmultiplied(c.r(), c.g(), c.b(), (140.0 * fade2) as u8),
                        ),
                    );
                }
            }
            NodeHitEffect::Bounce => {
                let pop = (p * std::f32::consts::PI).sin() * 6.0 * eff_scale.clamp(0.6, 1.8);
                let cr = (node.style.corner_radius * eff_scale + 3.0).clamp(4.0, 22.0);
                painter.rect_stroke(
                    srect.expand(pop),
                    cr,
                    Stroke::new(
                        (2.2 * (1.0 - p * 0.4)).max(1.0),
                        Color32::from_rgba_unmultiplied(c.r(), c.g(), c.b(), (210.0 * fade) as u8),
                    ),
                    egui::StrokeKind::Outside,
                );
            }
            NodeHitEffect::SparkBurst => {
                let reach = (18.0 * eff_scale).clamp(10.0, 34.0);
                let spark_col = Color32::from_rgba_unmultiplied(c.r(), c.g(), c.b(), (245.0 * fade) as u8);
                for k in 0..8 {
                    let ang = (k as f32) * std::f32::consts::FRAC_PI_4 + 0.25;
                    let d0 = reach * (0.15 + p * 0.55);
                    let d1 = reach * (0.38 + p * 0.92);
                    let p0 = Pos2::new(hit.impact_pos.x + ang.cos() * d0, hit.impact_pos.y + ang.sin() * d0);
                    let p1 = Pos2::new(hit.impact_pos.x + ang.cos() * d1, hit.impact_pos.y + ang.sin() * d1);
                    painter.line_segment([p0, p1], Stroke::new((2.0 * (1.0 - p * 0.5)).max(0.8), spark_col));
                }
                painter.circle_filled(
                    hit.impact_pos,
                    (4.5 * fade).max(1.2),
                    Color32::from_rgba_unmultiplied(255, 255, 255, (230.0 * fade) as u8),
                );
            }
            NodeHitEffect::ErrorShake => {
                // Compact top-right corner red X icon (always visible & pulsing; shakes on impact; stacks neatly if multiple)
                let slot = corner_slots
                    .entry(hit.target_node)
                    .or_insert_with(|| if !matches!(node.style.status_effect, NodeStatusEffect::None) { 1 } else { 0 });
                let slot_idx = *slot;
                *slot += 1;
                let phase = (node.id.wrapping_mul(0x9E37_79B9_7F4A_7C15) >> 32) as f32 / (u32::MAX as f32) * 6.0;
                let idle_pulse = (now_sec * 5.2 + phase).sin().abs();
                let pulse = (idle_pulse * 0.65 + fade * 0.35).clamp(0.0, 1.0);
                let base_r = (srect.width().min(srect.height()) * 0.105).clamp(5.0, 9.0);
                let base_corner = corner_3d.unwrap_or_else(|| symbol_top_right_corner(srect, node, eff_scale));
                let shake_x = (p * std::f32::consts::TAU * 3.0).sin() * 2.5 * (1.0 - p) * eff_scale.clamp(0.6, 1.8);
                let bc = Pos2::new(base_corner.x - slot_idx as f32 * (base_r * 2.35) + shake_x, base_corner.y);
                let br = base_r * (0.94 + 0.12 * pulse);
                painter.circle_filled(bc, base_r * (1.22 + 0.38 * pulse), Color32::from_rgba_unmultiplied(220, 38, 38, (45.0 + 80.0 * pulse) as u8));
                painter.circle_filled(bc, br, Color32::from_rgb(220, 38, 38));
                painter.circle_stroke(bc, br, Stroke::new(1.1_f32, Color32::WHITE));
                let xr = br * 0.42;
                let xst = Stroke::new((br * 0.22).clamp(1.2, 2.0), Color32::WHITE);
                painter.line_segment([Pos2::new(bc.x - xr, bc.y - xr), Pos2::new(bc.x + xr, bc.y + xr)], xst);
                painter.line_segment([Pos2::new(bc.x + xr, bc.y - xr), Pos2::new(bc.x - xr, bc.y + xr)], xst);
            }
            NodeHitEffect::WarningAlert => {
                // Compact top-right corner pulsing warning ! icon (always visible & pulsing; boosts on impact; stacks neatly if multiple)
                let slot = corner_slots
                    .entry(hit.target_node)
                    .or_insert_with(|| if !matches!(node.style.status_effect, NodeStatusEffect::None) { 1 } else { 0 });
                let slot_idx = *slot;
                *slot += 1;
                let phase = (node.id.wrapping_mul(0x9E37_79B9_7F4A_7C15) >> 32) as f32 / (u32::MAX as f32) * 6.0;
                let idle_pulse = (now_sec * 5.2 + phase).sin().abs();
                let pulse = (idle_pulse * 0.65 + fade * 0.35).clamp(0.0, 1.0);
                let base_r = (srect.width().min(srect.height()) * 0.105).clamp(5.0, 9.0);
                let base_corner = corner_3d.unwrap_or_else(|| symbol_top_right_corner(srect, node, eff_scale));
                let bc = Pos2::new(base_corner.x - slot_idx as f32 * (base_r * 2.35), base_corner.y);
                let br = base_r * (0.94 + 0.12 * pulse) * 1.12;
                painter.circle_filled(bc, base_r * (1.22 + 0.38 * pulse), Color32::from_rgba_unmultiplied(245, 158, 11, (42.0 + 78.0 * pulse) as u8));
                let tri = vec![
                    Pos2::new(bc.x, bc.y - br),
                    Pos2::new(bc.x + br * 0.94, bc.y + br * 0.72),
                    Pos2::new(bc.x - br * 0.94, bc.y + br * 0.72),
                ];
                painter.add(egui::Shape::convex_polygon(
                    tri,
                    Color32::from_rgb(245, 158, 11),
                    Stroke::new(1.0_f32, Color32::from_rgb(120, 53, 15)),
                ));
                let ex_col = Color32::from_rgb(24, 24, 27);
                painter.line_segment(
                    [Pos2::new(bc.x, bc.y - br * 0.40), Pos2::new(bc.x, bc.y + br * 0.14)],
                    Stroke::new((br * 0.20).clamp(1.2, 1.9), ex_col),
                );
                painter.circle_filled(Pos2::new(bc.x, bc.y + br * 0.42), (br * 0.13).max(1.0), ex_col);
            }
        }
    }
}

pub(super) fn draw_edge(
    painter: &Painter,
    canvas_rect: EguiRect,
    cull_rect: EguiRect,
    app: &mut BohatDrawApp,
    edge_idx: usize,
    now_sec: f32,
    placed_labels: &mut Vec<Rect>,
    pending_hits: &mut Vec<PendingHitEffect>,
) -> bool {
    let (edge_id, fp) = {
        let edge = &app.bridge.scene.edges()[edge_idx];
        if !app.bridge.scene.is_edge_visible(edge) {
            return false;
        }
        (edge.id, compute_edge_geom_fingerprint(&app.bridge.scene, edge))
    };
    let cache_hit = app
        .edge_path_cache
        .get(&edge_id)
        .is_some_and(|(cached_fp, _, _)| *cached_fp == fp);
    if !cache_hit {
        let edge = &app.bridge.scene.edges()[edge_idx];
        let pts = tessellate_edge_path(&app.bridge.scene, edge);
        let bounds = if pts.len() >= 2 {
            polyline_world_bounds(&pts)
        } else {
            Rect::new(0.0, 0.0, 0.0, 0.0)
        };
        app.edge_path_cache
            .insert(edge_id, (fp, std::sync::Arc::new(pts), bounds));
    }
    let (world_pts, world_bounds) = {
        let (_, pts, bounds) = &app.edge_path_cache[&edge_id];
        if pts.len() < 2 {
            return false;
        }
        (std::sync::Arc::clone(pts), *bounds)
    };
    if !rect_to_screen(canvas_rect, app, world_bounds).intersects(cull_rect) {
        return false;
    }
    let mut screen_pts = std::mem::take(&mut app.scratch_screen_pts);
    screen_pts.clear();
    screen_pts.reserve(world_pts.len());
    for &p in world_pts.iter() {
        screen_pts.push(world_to_screen(canvas_rect, app, p));
    }
    let edge = &app.bridge.scene.edges()[edge_idx];
    let is_animated = !matches!(edge.animation, EdgeAnimation::None);
    let is_selected = app.bridge.selection.selected_edges.contains(&edge.id);
    let edge_spotlight_dimmed = crate::panels::story::active_spotlight_filter(app)
        .is_some_and(|(_, fedges)| !fedges.contains(&edge.id));
    let raw_color = if is_selected {
        Color32::from_rgb(0, 0, 180)
    } else {
        to_color32(edge.stroke)
    };
    let color = if edge_spotlight_dimmed {
        Color32::from_rgba_unmultiplied(raw_color.r(), raw_color.g(), raw_color.b(), 38)
    } else {
        raw_color
    };
    let width = ((edge.stroke_width + if is_selected { 1.2 } else { 0.0 }) * app.bridge.viewport.zoom)
        .clamp(1.2, 8.0);
    let stroke = Stroke::new(width, color);
    let base_line_style = if matches!(edge.line_style, BorderStyle::None) {
        BorderStyle::Solid
    } else {
        edge.line_style
    };

    let cap_edge_load = app.capacity_sim.edges.get(&edge.id).copied();
    if app.capacity_sim.highlight_critical_path && cap_edge_load.is_some_and(|el| el.on_critical_path) {
        draw_stroked_polyline(
            painter,
            &screen_pts,
            Stroke::new(width + 6.0, Color32::from_rgba_unmultiplied(139, 92, 246, 90)),
            BorderStyle::Solid,
            0.0,
        );
    }
    let h = edge.id.wrapping_mul(0x9E37_79B9_7F4A_7C15);
    let edge_phase = ((h >> 32) as u32 as f32) / (u32::MAX as f32);
    let base_speed_factor = 0.86 + (((h & 0xFFFF) as u32 as f32) / 65535.0) * 0.28;
    // Automatically slow down edge animations when downstream node is overloaded!
    let speed_factor = base_speed_factor
        * cap_edge_load
            .map(|l| l.speed_multiplier.clamp(0.18, 1.0))
            .unwrap_or(1.0);

    let user_anim_override = !matches!(edge.animation, EdgeAnimation::None);
    let flow_controlled = app.edge_is_flow_controlled(edge) && !user_anim_override;
    if flow_controlled {
        let zoom = app.bridge.viewport.zoom;
        let path_len: f32 = world_pts
            .windows(2)
            .map(|w| w[0].distance_to(w[1]))
            .sum::<f32>()
            .max(48.0);
        // Base wire matches the outgoing edge's own animation style
        match &edge.animation {
            EdgeAnimation::MarchingAnts { speed, reverse, .. } => {
                let active = app.linked_flow.packets.iter().any(|p| p.edge_id == edge.id && p.delay <= 0.0);
                let phase = if active {
                    let dir = if *reverse { 1.0 } else { -1.0 };
                    (now_sec * speed * speed_factor * 0.9 + edge_phase * 24.0) * dir
                } else {
                    0.0
                };
                draw_stroked_polyline(painter, &screen_pts, stroke, BorderStyle::Dashed, phase);
            }
            EdgeAnimation::NeonBeam { .. } => {
                draw_stroked_polyline(
                    painter,
                    &screen_pts,
                    Stroke::new(
                        (width * 0.85).max(1.0),
                        Color32::from_rgba_unmultiplied(color.r(), color.g(), color.b(), 125),
                    ),
                    base_line_style,
                    0.0,
                );
            }
            EdgeAnimation::ErrorPacket { .. } => {
                draw_stroked_polyline(
                    painter,
                    &screen_pts,
                    Stroke::new((width + 0.5).min(6.0), Color32::from_rgb(220, 38, 38)),
                    base_line_style,
                    0.0,
                );
            }
            EdgeAnimation::WarningIssue { .. } => {
                draw_stroked_polyline(
                    painter,
                    &screen_pts,
                    Stroke::new(width, Color32::from_rgb(217, 119, 6)),
                    base_line_style,
                    0.0,
                );
            }
            _ => {
                draw_stroked_polyline(painter, &screen_pts, stroke, base_line_style, 0.0);
            }
        }

        // Render each event-driven packet using the outgoing edge's configured animation style
        for pkt in &app.linked_flow.packets {
            if pkt.edge_id != edge.id || pkt.delay > 0.0 {
                continue;
            }
            let t = pkt.progress.clamp(0.0, 1.0);
            let pcol = to_color32(pkt.color);
            match &edge.animation {
                EdgeAnimation::DataPackets { .. } => {
                    let half_span = (6.5 / path_len).clamp(0.012, 0.065);
                    let pkt_w = (5.0 * zoom).clamp(3.0, 9.0);
                    let t0 = (t - half_span).clamp(0.0, 1.0);
                    let t1 = (t + half_span).clamp(0.0, 1.0);
                    if let (Some(w0), Some(w1)) = (
                        rustflow_renderer::sample_polyline_at(&world_pts, t0),
                        rustflow_renderer::sample_polyline_at(&world_pts, t1),
                    ) {
                        let s0 = world_to_screen(canvas_rect, app, w0);
                        let s1 = world_to_screen(canvas_rect, app, w1);
                        painter.line_segment(
                            [s0, s1],
                            Stroke::new(
                                pkt_w + 3.0,
                                Color32::from_rgba_unmultiplied(pcol.r(), pcol.g(), pcol.b(), 65),
                            ),
                        );
                        painter.line_segment([s0, s1], Stroke::new(pkt_w, pcol));
                        painter.circle_filled(s1, (pkt_w * 0.42).max(1.5), Color32::WHITE);
                    }
                }
                EdgeAnimation::NeonBeam { beam_length, .. } => {
                    let span = beam_length.clamp(0.08, 0.45);
                    let steps = 8usize;
                    for s in 0..steps {
                        let f0 = s as f32 / steps as f32;
                        let f1 = (s + 1) as f32 / steps as f32;
                        let t0 = (t - span * (1.0 - f0)).clamp(0.0, 1.0);
                        let t1 = (t - span * (1.0 - f1)).clamp(0.0, 1.0);
                        if t1 > t0 + 1e-4 {
                            if let (Some(w0), Some(w1)) = (
                                rustflow_renderer::sample_polyline_at(&world_pts, t0),
                                rustflow_renderer::sample_polyline_at(&world_pts, t1),
                            ) {
                                let s0 = world_to_screen(canvas_rect, app, w0);
                                let s1 = world_to_screen(canvas_rect, app, w1);
                                let a = (245.0 * f1 * f1).round() as u8;
                                painter.line_segment(
                                    [s0, s1],
                                    Stroke::new(
                                        width + 4.5,
                                        Color32::from_rgba_unmultiplied(pcol.r(), pcol.g(), pcol.b(), a / 3),
                                    ),
                                );
                                painter.line_segment(
                                    [s0, s1],
                                    Stroke::new(
                                        width + 1.4,
                                        Color32::from_rgba_unmultiplied(pcol.r(), pcol.g(), pcol.b(), a),
                                    ),
                                );
                            }
                        }
                    }
                    if let Some(hw) = rustflow_renderer::sample_polyline_at(&world_pts, t) {
                        let hs = world_to_screen(canvas_rect, app, hw);
                        painter.circle_filled(hs, (width + 1.8).clamp(2.5, 6.0), Color32::WHITE);
                    }
                }
                EdgeAnimation::ErrorPacket { .. } => {
                    if let Some(pw) = rustflow_renderer::sample_polyline_at(&world_pts, t) {
                        let ps = world_to_screen(canvas_rect, app, pw);
                        let r = (6.0 * zoom).clamp(4.5, 10.5);
                        painter.circle_filled(ps, r * 1.4, Color32::from_rgba_unmultiplied(220, 38, 38, 72));
                        painter.circle_filled(ps, r, Color32::from_rgb(220, 38, 38));
                        painter.circle_stroke(ps, r, Stroke::new(1.2_f32, Color32::WHITE));
                        let xr = r * 0.45;
                        let xst = Stroke::new(1.6_f32, Color32::WHITE);
                        painter.line_segment([Pos2::new(ps.x - xr, ps.y - xr), Pos2::new(ps.x + xr, ps.y + xr)], xst);
                        painter.line_segment([Pos2::new(ps.x + xr, ps.y - xr), Pos2::new(ps.x - xr, ps.y + xr)], xst);
                    }
                }
                EdgeAnimation::WarningIssue { .. } => {
                    if let Some(pw) = rustflow_renderer::sample_polyline_at(&world_pts, t) {
                        let ps = world_to_screen(canvas_rect, app, pw);
                        let r = (5.6 * zoom).clamp(4.0, 9.5);
                        let tri = vec![
                            Pos2::new(ps.x, ps.y - r * 1.05),
                            Pos2::new(ps.x + r * 0.95, ps.y + r * 0.78),
                            Pos2::new(ps.x - r * 0.95, ps.y + r * 0.78),
                        ];
                        painter.add(egui::Shape::convex_polygon(
                            tri,
                            Color32::from_rgb(245, 158, 11),
                            Stroke::new(1.0_f32, Color32::from_rgb(120, 53, 15)),
                        ));
                        painter.line_segment(
                            [Pos2::new(ps.x, ps.y - r * 0.38), Pos2::new(ps.x, ps.y + r * 0.16)],
                            Stroke::new(1.4_f32, Color32::from_rgb(24, 24, 27)),
                        );
                        painter.circle_filled(
                            Pos2::new(ps.x, ps.y + r * 0.42),
                            (r * 0.14).max(1.0),
                            Color32::from_rgb(24, 24, 27),
                        );
                    }
                }
                EdgeAnimation::MarchingAnts { .. } => {
                    let half_span = (8.0 / path_len).clamp(0.015, 0.08);
                    let t0 = (t - half_span).clamp(0.0, 1.0);
                    let t1 = (t + half_span).clamp(0.0, 1.0);
                    if let (Some(w0), Some(w1)) = (
                        rustflow_renderer::sample_polyline_at(&world_pts, t0),
                        rustflow_renderer::sample_polyline_at(&world_pts, t1),
                    ) {
                        let s0 = world_to_screen(canvas_rect, app, w0);
                        let s1 = world_to_screen(canvas_rect, app, w1);
                        painter.line_segment(
                            [s0, s1],
                            Stroke::new(
                                width + 2.5,
                                Color32::from_rgba_unmultiplied(pcol.r(), pcol.g(), pcol.b(), 210),
                            ),
                        );
                    }
                }
                _ => {
                    let Some(p_world) = rustflow_renderer::sample_polyline_at(&world_pts, t) else {
                        continue;
                    };
                    let ps = world_to_screen(canvas_rect, app, p_world);
                    let r = (pkt.radius * zoom).clamp(3.0, 9.5);
                    painter.circle_filled(
                        ps,
                        r * 1.9,
                        Color32::from_rgba_unmultiplied(pcol.r(), pcol.g(), pcol.b(), 68),
                    );
                    painter.circle_filled(ps, r, pcol);
                    painter.circle_filled(
                        ps,
                        (r * 0.42).max(1.2),
                        Color32::from_rgba_unmultiplied(255, 255, 255, 225),
                    );
                }
            }
        }
    } else {
    match &edge.animation {
        EdgeAnimation::MarchingAnts { speed, reverse, .. } => {
            let dir = if *reverse { 1.0 } else { -1.0 };
            draw_stroked_polyline(
                painter,
                &screen_pts,
                stroke,
                BorderStyle::Dashed,
                (now_sec * speed * speed_factor * 0.9 + edge_phase * 24.0) * dir,
            );
        }
        EdgeAnimation::PulseParticles {
            speed,
            particle_count,
            radius,
            color: pcol,
        } => {
            draw_stroked_polyline(painter, &screen_pts, stroke, base_line_style, 0.0);
            let count = (*particle_count).clamp(1, 12);
            let path_len: f32 = world_pts
                .windows(2)
                .map(|w| w[0].distance_to(w[1]))
                .sum::<f32>()
                .max(48.0);
            let vel_px =
                (if *speed > 4.0 { *speed * 1.65 } else { *speed * 145.0 }) * speed_factor;
            let rate = (vel_px / path_len).clamp(0.12, 1.35);
            let base_col = to_color32(*pcol);
            let base_r = (*radius * app.bridge.viewport.zoom).clamp(2.5, 9.0);
            for i in 0..count {
                let t = (now_sec * rate + edge_phase + i as f32 / count as f32).rem_euclid(1.0);
                if !matches!(edge.hit_effect, rustflow_core::NodeHitEffect::None) && t < 0.30 {
                    if let Some(&impact_pos) = screen_pts.last() {
                        pending_hits.push(PendingHitEffect {
                            target_node: edge.target_node,
                            effect: edge.hit_effect,
                            color: base_col,
                            progress: t / 0.30,
                            impact_pos,
                        });
                    }
                }
                let env = if t < 0.08 {
                    (t / 0.08).clamp(0.15, 1.0)
                } else if t > 0.92 {
                    ((1.0 - t) / 0.08).clamp(0.15, 1.0)
                } else {
                    1.0
                };
                if let Some(pt_w) = rustflow_renderer::sample_polyline_at(&world_pts, t) {
                    let pt_s = world_to_screen(canvas_rect, app, pt_w);
                    let r = base_r * (0.68 + 0.32 * env);
                    let halo_a = (68.0 * env).round() as u8;
                    let core_a = (255.0 * env).round() as u8;
                    painter.circle_filled(
                        pt_s,
                        r * 1.45,
                        Color32::from_rgba_unmultiplied(
                            base_col.r(),
                            base_col.g(),
                            base_col.b(),
                            halo_a,
                        ),
                    );
                    painter.circle_filled(
                        pt_s,
                        r,
                        Color32::from_rgba_unmultiplied(
                            base_col.r(),
                            base_col.g(),
                            base_col.b(),
                            core_a,
                        ),
                    );
                }
            }
        }
        EdgeAnimation::DataPackets {
            speed,
            packet_count,
            color: pcol,
        } => {
            draw_stroked_polyline(painter, &screen_pts, stroke, base_line_style, 0.0);
            let count = (*packet_count).clamp(1, 10);
            let path_len: f32 = world_pts
                .windows(2)
                .map(|w| w[0].distance_to(w[1]))
                .sum::<f32>()
                .max(48.0);
            let vel_px = (if *speed > 4.0 { *speed * 1.5 } else { *speed * 130.0 }) * speed_factor;
            let rate = (vel_px / path_len).clamp(0.10, 1.25);
            let base_col = to_color32(*pcol);
            let half_span = (6.5 / path_len).clamp(0.012, 0.065);
            let pkt_w = (5.0 * app.bridge.viewport.zoom).clamp(3.0, 9.0);
            for i in 0..count {
                let t = (now_sec * rate + edge_phase + i as f32 / count as f32).rem_euclid(1.0);
                if !matches!(edge.hit_effect, rustflow_core::NodeHitEffect::None) && t < 0.32 {
                    if let Some(&impact_pos) = screen_pts.last() {
                        pending_hits.push(PendingHitEffect {
                            target_node: edge.target_node,
                            effect: edge.hit_effect,
                            color: base_col,
                            progress: t / 0.32,
                            impact_pos,
                        });
                    }
                }
                let t0 = (t - half_span).clamp(0.0, 1.0);
                let t1 = (t + half_span).clamp(0.0, 1.0);
                if let (Some(w0), Some(w1)) = (
                    rustflow_renderer::sample_polyline_at(&world_pts, t0),
                    rustflow_renderer::sample_polyline_at(&world_pts, t1),
                ) {
                    let s0 = world_to_screen(canvas_rect, app, w0);
                    let s1 = world_to_screen(canvas_rect, app, w1);
                    painter.line_segment(
                        [s0, s1],
                        Stroke::new(
                            pkt_w + 3.0,
                            Color32::from_rgba_unmultiplied(base_col.r(), base_col.g(), base_col.b(), 65),
                        ),
                    );
                    painter.line_segment([s0, s1], Stroke::new(pkt_w, base_col));
                    painter.circle_filled(s1, (pkt_w * 0.42).max(1.5), Color32::WHITE);
                }
            }
        }
        EdgeAnimation::NeonBeam {
            speed,
            beam_length,
            color: pcol,
        } => {
            draw_stroked_polyline(
                painter,
                &screen_pts,
                Stroke::new(
                    (width * 0.85).max(1.0),
                    Color32::from_rgba_unmultiplied(color.r(), color.g(), color.b(), 125),
                ),
                base_line_style,
                0.0,
            );
            let path_len: f32 = world_pts
                .windows(2)
                .map(|w| w[0].distance_to(w[1]))
                .sum::<f32>()
                .max(48.0);
            let vel_px = (if *speed > 4.0 { *speed * 2.0 } else { *speed * 180.0 }) * speed_factor;
            let rate = (vel_px / path_len).clamp(0.15, 1.6);
            let head_t = (now_sec * rate + edge_phase).rem_euclid(1.0);
            let base_col = to_color32(*pcol);
            if !matches!(edge.hit_effect, rustflow_core::NodeHitEffect::None) && head_t < 0.34 {
                if let Some(&impact_pos) = screen_pts.last() {
                    pending_hits.push(PendingHitEffect {
                        target_node: edge.target_node,
                        effect: edge.hit_effect,
                        color: base_col,
                        progress: head_t / 0.34,
                        impact_pos,
                    });
                }
            }
            let span = beam_length.clamp(0.08, 0.45);
            let steps = 8usize;
            for s in 0..steps {
                let f0 = s as f32 / steps as f32;
                let f1 = (s + 1) as f32 / steps as f32;
                let t0 = (head_t - span * (1.0 - f0)).clamp(0.0, 1.0);
                let t1 = (head_t - span * (1.0 - f1)).clamp(0.0, 1.0);
                if t1 > t0 + 1e-4 {
                    if let (Some(w0), Some(w1)) = (
                        rustflow_renderer::sample_polyline_at(&world_pts, t0),
                        rustflow_renderer::sample_polyline_at(&world_pts, t1),
                    ) {
                        let s0 = world_to_screen(canvas_rect, app, w0);
                        let s1 = world_to_screen(canvas_rect, app, w1);
                        let a = (245.0 * f1 * f1).round() as u8;
                        painter.line_segment(
                            [s0, s1],
                            Stroke::new(
                                width + 4.5,
                                Color32::from_rgba_unmultiplied(base_col.r(), base_col.g(), base_col.b(), a / 3),
                            ),
                        );
                        painter.line_segment(
                            [s0, s1],
                            Stroke::new(
                                width + 1.4,
                                Color32::from_rgba_unmultiplied(base_col.r(), base_col.g(), base_col.b(), a),
                            ),
                        );
                    }
                }
            }
            if let Some(hw) = rustflow_renderer::sample_polyline_at(&world_pts, head_t) {
                let hs = world_to_screen(canvas_rect, app, hw);
                painter.circle_filled(hs, (width + 1.8).clamp(2.5, 6.0), Color32::WHITE);
            }
        }
        EdgeAnimation::ErrorPacket { .. } => {
            // Red alert line preserving the user's chosen edge line style, with gently pulsing red X at midpoint
            let pulse = 0.65 + 0.35 * (now_sec * 5.0 + edge_phase * 6.0).sin().abs();
            let err_col = Color32::from_rgba_unmultiplied(220, 38, 38, (255.0 * pulse) as u8);
            draw_stroked_polyline(
                painter,
                &screen_pts,
                Stroke::new((width + 0.5).min(6.0), err_col),
                base_line_style,
                0.0,
            );
            if !matches!(edge.hit_effect, rustflow_core::NodeHitEffect::None) {
                let cycle = (now_sec * 0.85 + edge_phase).rem_euclid(1.0);
                if cycle < 0.45 {
                    if let Some(&impact_pos) = screen_pts.last() {
                        pending_hits.push(PendingHitEffect {
                            target_node: edge.target_node,
                            effect: edge.hit_effect,
                            color: Color32::from_rgb(220, 38, 38),
                            progress: cycle / 0.45,
                            impact_pos,
                        });
                    }
                }
            }
            let r = (6.5 * app.bridge.viewport.zoom).clamp(4.5, 11.0);
            if let Some(pw) = rustflow_renderer::sample_polyline_at(&world_pts, 0.5) {
                let ps = world_to_screen(canvas_rect, app, pw);
                painter.circle_filled(
                    ps,
                    r * (1.25 + 0.25 * pulse),
                    Color32::from_rgba_unmultiplied(220, 38, 38, (72.0 * pulse) as u8),
                );
                painter.circle_filled(ps, r, Color32::from_rgb(220, 38, 38));
                painter.circle_stroke(ps, r, Stroke::new(1.2_f32, Color32::WHITE));
                let xr = r * 0.45;
                let xst = Stroke::new(1.7_f32, Color32::WHITE);
                painter.line_segment([Pos2::new(ps.x - xr, ps.y - xr), Pos2::new(ps.x + xr, ps.y + xr)], xst);
                painter.line_segment([Pos2::new(ps.x + xr, ps.y - xr), Pos2::new(ps.x - xr, ps.y + xr)], xst);
            }
        }
        EdgeAnimation::WarningIssue { speed, packet_count } => {
            let warn_line = Color32::from_rgb(217, 119, 6);
            draw_stroked_polyline(
                painter,
                &screen_pts,
                Stroke::new(width, warn_line),
                base_line_style,
                -(now_sec * *speed * speed_factor * 0.55 + edge_phase * 18.0),
            );
            let count = (*packet_count).clamp(1, 8);
            let path_len: f32 = world_pts.windows(2).map(|w| w[0].distance_to(w[1])).sum::<f32>().max(48.0);
            let vel_px = (if *speed > 4.0 { *speed * 1.1 } else { *speed * 105.0 }) * speed_factor;
            let rate = (vel_px / path_len).clamp(0.10, 1.1);
            let r = (5.6 * app.bridge.viewport.zoom).clamp(4.0, 9.5);
            for i in 0..count {
                // Subtle stuttered cadence to visually suggest lag/retry/degraded link
                let raw_t = (now_sec * rate + edge_phase + i as f32 / count as f32).rem_euclid(1.0);
                let t = (raw_t + (raw_t * std::f32::consts::TAU * 3.0).sin() * 0.02).clamp(0.0, 1.0);
                if !matches!(edge.hit_effect, rustflow_core::NodeHitEffect::None) && raw_t < 0.36 {
                    if let Some(&impact_pos) = screen_pts.last() {
                        pending_hits.push(PendingHitEffect {
                            target_node: edge.target_node,
                            effect: edge.hit_effect,
                            color: Color32::from_rgb(245, 158, 11),
                            progress: raw_t / 0.36,
                            impact_pos,
                        });
                    }
                }
                if let Some(pw) = rustflow_renderer::sample_polyline_at(&world_pts, t) {
                    let ps = world_to_screen(canvas_rect, app, pw);
                    let tri = vec![
                        Pos2::new(ps.x, ps.y - r),
                        Pos2::new(ps.x + r * 0.92, ps.y + r * 0.72),
                        Pos2::new(ps.x - r * 0.92, ps.y + r * 0.72),
                    ];
                    painter.add(egui::Shape::convex_polygon(
                        tri,
                        Color32::from_rgb(245, 158, 11),
                        Stroke::new(1.1_f32, Color32::from_rgb(120, 53, 15)),
                    ));
                    painter.line_segment(
                        [Pos2::new(ps.x, ps.y - r * 0.38), Pos2::new(ps.x, ps.y + r * 0.16)],
                        Stroke::new(1.4_f32, Color32::from_rgb(24, 24, 27)),
                    );
                    painter.circle_filled(Pos2::new(ps.x, ps.y + r * 0.42), (r * 0.14).max(1.0), Color32::from_rgb(24, 24, 27));
                }
            }
        }
        EdgeAnimation::None => {
            if let Some(el) = cap_edge_load.filter(|el| el.tps > 0.01) {
                let wire_col = if el.overloaded {
                    Color32::from_rgb(220, 38, 38)
                } else if el.is_redirect {
                    Color32::from_rgb(217, 119, 6)
                } else {
                    color
                };
                let cap_style = if el.is_redirect && matches!(base_line_style, BorderStyle::Solid) {
                    BorderStyle::Dashed
                } else {
                    base_line_style
                };
                draw_stroked_polyline(
                    painter,
                    &screen_pts,
                    Stroke::new(width, wire_col),
                    cap_style,
                    if el.is_redirect { -now_sec * 36.0 * el.speed_multiplier } else { 0.0 },
                );
                // Auto-animated TPS packets: when overloaded, show dense fast incoming stream (t: 0..0.5)
                // hitting a pulsing choke ring at t=0.5, then thinning & slowing down (t: 0.5..1.0)!
                let path_len: f32 = world_pts
                    .windows(2)
                    .map(|w| w[0].distance_to(w[1]))
                    .sum::<f32>()
                    .max(48.0);
                let r = (4.2 * app.bridge.viewport.zoom).clamp(2.8, 7.5);
                // Logarithmic packet count & calm bounded velocity so 10 TPS or 1M TPS both animate smoothly
                let log_pkts = (el.tps.max(1.0).log10().ceil() as u32).clamp(2, 6);
                if el.overloaded {
                    let pkt_in = log_pkts.clamp(3, 6);
                    let pkt_out = ((pkt_in as f32 * el.speed_multiplier).round() as u32)
                        .clamp(1, pkt_in.saturating_sub(1).max(1));
                    let fast_rate = (95.0 / path_len).clamp(0.22, 0.85);
                    let slow_rate = (fast_rate * el.speed_multiplier.clamp(0.22, 0.72)).clamp(0.08, 0.55);
                    let in_col = Color32::from_rgb(56, 189, 248);
                    let out_col = Color32::from_rgb(239, 68, 68);
                    // 1. Incoming steady packets (0.0 -> 0.5)
                    for k in 0..pkt_in {
                        let frac = (now_sec * fast_rate + edge_phase + k as f32 / pkt_in as f32).rem_euclid(1.0);
                        let t = frac * 0.5;
                        if let Some(pw) = rustflow_renderer::sample_polyline_at(&world_pts, t) {
                            let ps = world_to_screen(canvas_rect, app, pw);
                            painter.circle_filled(ps, r * 1.65, Color32::from_rgba_unmultiplied(in_col.r(), in_col.g(), in_col.b(), 65));
                            painter.circle_filled(ps, r, in_col);
                            painter.circle_filled(ps, (r * 0.38).max(1.0), Color32::WHITE);
                        }
                    }
                    // 2. Gentle pulsing choke / throttle ring at midpoint (t = 0.5)
                    if let Some(mw) = rustflow_renderer::sample_polyline_at(&world_pts, 0.5) {
                        let ms = world_to_screen(canvas_rect, app, mw);
                        let pulse = 0.78 + 0.22 * (now_sec * 3.5 + edge_phase * 5.0).sin().abs();
                        let cr = (r * 1.45 * pulse).max(4.5);
                        painter.circle_filled(ms, cr + 2.5, Color32::from_rgba_unmultiplied(239, 68, 68, 55));
                        painter.circle_stroke(ms, cr, Stroke::new(1.8_f32, Color32::from_rgb(248, 113, 113)));
                    }
                    // 3. Throttled slower, sparser packets (0.5 -> 1.0)
                    for k in 0..pkt_out {
                        let frac = (now_sec * slow_rate + edge_phase + k as f32 / pkt_out as f32).rem_euclid(1.0);
                        let t = 0.5 + frac * 0.5;
                        if let Some(pw) = rustflow_renderer::sample_polyline_at(&world_pts, t) {
                            let ps = world_to_screen(canvas_rect, app, pw);
                            let sr = (r * 0.85).max(2.4);
                            painter.circle_filled(ps, sr * 1.7, Color32::from_rgba_unmultiplied(out_col.r(), out_col.g(), out_col.b(), 65));
                            painter.circle_filled(ps, sr, out_col);
                            painter.circle_filled(ps, (sr * 0.38).max(1.0), Color32::WHITE);
                        }
                    }
                } else {
                    let pkt_count = log_pkts;
                    let rate = (90.0 * speed_factor / path_len).clamp(0.12, 0.85);
                    let pcol = if el.is_redirect {
                        Color32::from_rgb(245, 158, 11)
                    } else {
                        Color32::from_rgb(16, 185, 129)
                    };
                    for k in 0..pkt_count {
                        let t = (now_sec * rate + edge_phase + k as f32 / pkt_count as f32).rem_euclid(1.0);
                        if let Some(pw) = rustflow_renderer::sample_polyline_at(&world_pts, t) {
                            let ps = world_to_screen(canvas_rect, app, pw);
                            painter.circle_filled(
                                ps,
                                r * 1.8,
                                Color32::from_rgba_unmultiplied(pcol.r(), pcol.g(), pcol.b(), 65),
                            );
                            painter.circle_filled(ps, r, pcol);
                            painter.circle_filled(ps, (r * 0.4).max(1.1), Color32::WHITE);
                        }
                    }
                }
            } else {
                let ls = if matches!(edge.line_style, BorderStyle::None) {
                    BorderStyle::Solid
                } else {
                    edge.line_style
                };
                draw_stroked_polyline(painter, &screen_pts, stroke, ls, 0.0);
            }
        }
    }
    }
    // Live TPS / Network Latency pill on edge when capacity or latency simulation is active on this wire
    // Zoom-out LOD: hide edge text pills at far zoom (< 42%) unless selected; compact unit labels below 65%
    if let Some(el) = cap_edge_load {
        let has_tps = el.tps > 0.01;
        let has_lat = el.latency_ms > 0.1;
        let raw_zoom = app.bridge.viewport.zoom;
        let screen_wire_len: f32 = screen_pts.windows(2).map(|w| w[0].distance(w[1])).sum();
        let show_edge_pill = if raw_zoom < 0.42 && !is_selected {
            false
        } else {
            el.overloaded
                || el.is_redirect
                || has_lat
                || (has_tps && (is_selected || (raw_zoom >= 0.52 && screen_wire_len >= 76.0)))
        };
        if show_edge_pill && (has_tps || has_lat) {
        if let Some(mid_w) = rustflow_renderer::sample_polyline_at(&world_pts, 0.5) {
            let zoom = raw_zoom.max(0.05);
            let z = zoom.clamp(0.35, 1.8);
            let compact_edge = raw_zoom < 0.65 && !is_selected;
            let eu_sp = if compact_edge { "" } else { " " };
            let eu_txt = if compact_edge { "" } else { el.unit.label() };
            let font_id = FontId::proportional((8.6 * z).round().clamp(5.5, 11.0));
            let lat_suffix = if has_lat {
                format!(" +{}", format_latency_ms(el.latency_ms))
            } else {
                String::new()
            };
            let (edge_icon, left_txt, right_txt, accent, bg) = if !has_tps && has_lat {
                let (ac, bgc) = if el.latency_ms >= 100.0 {
                    (Color32::from_rgb(251, 191, 36), Color32::from_rgba_unmultiplied(120, 53, 15, 236))
                } else {
                    (Color32::from_rgb(167, 139, 250), Color32::from_rgba_unmultiplied(30, 27, 75, 232))
                };
                (3u8, format!("+{}", format_latency_ms(el.latency_ms)), None, ac, bgc)
            } else if el.overloaded {
                let degraded = (el.tps * el.speed_multiplier).round();
                (
                    2u8,
                    format_compact_load(el.tps),
                    Some(format!("{}{eu_sp}{eu_txt}{lat_suffix}", format_compact_load(degraded))),
                    Color32::from_rgb(248, 113, 113),
                    Color32::from_rgba_unmultiplied(127, 29, 29, 238),
                )
            } else if el.is_redirect {
                (
                    1u8,
                    format!("{}{eu_sp}{eu_txt}{lat_suffix}", format_compact_load(el.tps)),
                    None,
                    Color32::from_rgb(251, 191, 36),
                    Color32::from_rgba_unmultiplied(120, 53, 15, 236),
                )
            } else {
                (
                    0u8,
                    format!("{}{eu_sp}{eu_txt}{lat_suffix}", format_compact_load(el.tps)),
                    None,
                    Color32::from_rgb(56, 189, 248),
                    Color32::from_rgba_unmultiplied(15, 23, 42, 224),
                )
            };
            let left_galley = painter.layout_no_wrap(left_txt, font_id.clone(), Color32::WHITE);
            let right_galley = right_txt.map(|rt| painter.layout_no_wrap(rt, font_id, Color32::WHITE));
            let icon_w = (9.5 * z).clamp(7.0, 11.0);
            let arrow_gap_w = if right_galley.is_some() { (11.0 * z).clamp(8.0, 13.0) } else { 0.0_f32 };
            let right_w = right_galley.as_ref().map(|g| g.size().x).unwrap_or(0.0);
            let text_h = left_galley
                .size()
                .y
                .max(right_galley.as_ref().map(|g| g.size().y).unwrap_or(0.0));
            let pad = Vec2::new((4.5 * z).clamp(3.0, 5.5), (1.8 * z).clamp(1.2, 2.5));
            let bar_extra = if el.overloaded { (4.0 * z).clamp(3.0, 5.0) } else { 0.0_f32 };
            let pill_size = Vec2::new(
                pad.x + icon_w + 2.5 + left_galley.size().x + arrow_gap_w + right_w + pad.x,
                text_h + pad.y * 2.0 + bar_extra,
            );

            // Smart collision-avoiding placement along the wire so adjacent edge TPS pills never overlap
            // each other, edge labels, or symbol cards!
            let has_lbl = !edge.label.trim().is_empty();
            let want_below = edge.label_style.offset_y <= 0.0;
            let lbl_half = (edge.label_style.font_size * zoom * 0.55).clamp(8.0, 22.0);
            let candidate_ts: &[f32] = &[0.50, 0.34, 0.66, 0.24, 0.76];
            let candidate_sides: &[f32] = if has_lbl {
                &[1.0, -1.0]
            } else {
                &[0.0, 1.0, -1.0]
            };

            let mut best_center = world_to_screen(canvas_rect, app, mid_w);
            let mut best_penalty = f32::INFINITY;

            'search: for &ct in candidate_ts {
                let Some(cw) = rustflow_renderer::sample_polyline_at(&world_pts, ct) else {
                    continue;
                };
                let cs = world_to_screen(canvas_rect, app, cw);
                let p_prev = rustflow_renderer::sample_polyline_at(&world_pts, (ct - 0.05).max(0.0))
                    .map(|p| world_to_screen(canvas_rect, app, p))
                    .unwrap_or(cs);
                let p_next = rustflow_renderer::sample_polyline_at(&world_pts, (ct + 0.05).min(1.0))
                    .map(|p| world_to_screen(canvas_rect, app, p))
                    .unwrap_or(cs);
                let dir = p_next - p_prev;
                let len = dir.length();
                let (mut nx, mut ny) = if len > 0.5 {
                    (-dir.y / len, dir.x / len)
                } else {
                    (0.0, 1.0)
                };
                if ny.abs() >= nx.abs() {
                    if (want_below && ny < 0.0) || (!want_below && ny > 0.0) {
                        nx = -nx;
                        ny = -ny;
                    }
                } else if (want_below && nx < 0.0) || (!want_below && nx > 0.0) {
                    nx = -nx;
                    ny = -ny;
                }
                let perp_extent = if ny.abs() >= nx.abs() {
                    pill_size.y * 0.5 + if has_lbl { lbl_half + 9.0 } else { 11.0 }
                } else {
                    pill_size.x * 0.5 + 14.0
                };

                for &side in candidate_sides {
                    let cand_c = Pos2::new(
                        cs.x + nx * perp_extent * side,
                        cs.y + ny * perp_extent * side,
                    );
                    let cand_rect = EguiRect::from_center_size(cand_c, pill_size);
                    let w0 = super::screen_to_world(canvas_rect, app, cand_rect.min - Vec2::splat(3.0));
                    let w1 = super::screen_to_world(canvas_rect, app, cand_rect.max + Vec2::splat(3.0));
                    let wr = Rect::new(
                        w0.x.min(w1.x),
                        w0.y.min(w1.y),
                        (w1.x - w0.x).abs(),
                        (w1.y - w0.y).abs(),
                    );

                    // Compute overlap penalty against placed pills/labels and visible nodes
                    let mut penalty = (ct - 0.50).abs() * 2.0 + side.abs() * 0.5;
                    for pr in placed_labels.iter() {
                        let ox = (wr.right().min(pr.right()) - wr.x.max(pr.x)).max(0.0);
                        let oy = (wr.bottom().min(pr.bottom()) - wr.y.max(pr.y)).max(0.0);
                        if ox > 0.0 && oy > 0.0 {
                            penalty += 1000.0 + ox * oy;
                        }
                    }
                    for n in app.bridge.scene.nodes() {
                        if !n.visible || matches!(n.shape, ShapeKind::Section | ShapeKind::IsoPlatform) {
                            continue;
                        }
                        let nb = n.bounds.expand(8.0);
                        let ox = (wr.right().min(nb.right()) - wr.x.max(nb.x)).max(0.0);
                        let oy = (wr.bottom().min(nb.bottom()) - wr.y.max(nb.y)).max(0.0);
                        if ox > 0.0 && oy > 0.0 {
                            penalty += 500.0 + ox * oy;
                        }
                    }

                    if penalty < best_penalty {
                        best_penalty = penalty;
                        best_center = cand_c;
                        if penalty < 3.0 {
                            break 'search;
                        }
                    }
                }
            }

            let pill = EguiRect::from_center_size(best_center, pill_size);
            painter.rect_filled(pill, CornerRadius::same(6), bg);
            painter.rect_stroke(
                pill,
                CornerRadius::same(6),
                Stroke::new(1.0_f32, accent),
                egui::StrokeKind::Inside,
            );
            let text_mid_y = pill.min.y + pad.y + text_h * 0.5;
            let eic = Pos2::new(pill.min.x + pad.x + icon_w * 0.45, text_mid_y);
            match edge_icon {
                3 => {
                    // Vector clock icon for wire network latency
                    let cr = (icon_w * 0.38).clamp(2.6, 4.0);
                    painter.circle_stroke(eic, cr, Stroke::new(1.15_f32, accent));
                    painter.line_segment([eic, Pos2::new(eic.x, eic.y - cr * 0.6)], Stroke::new(1.1_f32, Color32::WHITE));
                    painter.line_segment([eic, Pos2::new(eic.x + cr * 0.55, eic.y + cr * 0.15)], Stroke::new(1.1_f32, Color32::WHITE));
                }
                2 => {
                    // Red warning triangle for degraded/slow edge
                    painter.add(egui::Shape::convex_polygon(
                        vec![
                            Pos2::new(eic.x, eic.y - 4.0),
                            Pos2::new(eic.x + 4.0, eic.y + 3.2),
                            Pos2::new(eic.x - 4.0, eic.y + 3.2),
                        ],
                        accent,
                        Stroke::NONE,
                    ));
                }
                1 => {
                    // Amber redirect diagonal arrow
                    painter.line_segment([Pos2::new(eic.x - 3.5, eic.y + 2.5), Pos2::new(eic.x + 3.0, eic.y - 2.5)], Stroke::new(1.4_f32, accent));
                    painter.line_segment([Pos2::new(eic.x + 0.2, eic.y - 2.5), Pos2::new(eic.x + 3.0, eic.y - 2.5)], Stroke::new(1.4_f32, accent));
                    painter.line_segment([Pos2::new(eic.x + 3.0, eic.y - 2.5), Pos2::new(eic.x + 3.0, eic.y + 0.3)], Stroke::new(1.4_f32, accent));
                }
                _ => {
                    // Cyan active flow dot
                    painter.circle_filled(eic, 3.0, accent);
                }
            }
            let left_x = pill.min.x + pad.x + icon_w + 3.0;
            let left_w = left_galley.size().x;
            painter.galley(Pos2::new(left_x, pill.min.y + pad.y), left_galley, Color32::WHITE);
            if let Some(rg) = right_galley {
                // Draw crisp vector degrade arrow between incoming and degraded throughput
                let ax0 = left_x + left_w + 2.5;
                let ax1 = left_x + left_w + arrow_gap_w - 2.5;
                let ay = text_mid_y;
                painter.line_segment([Pos2::new(ax0, ay), Pos2::new(ax1, ay)], Stroke::new(1.3_f32, accent));
                painter.line_segment([Pos2::new(ax1 - 2.8, ay - 2.4), Pos2::new(ax1, ay)], Stroke::new(1.3_f32, accent));
                painter.line_segment([Pos2::new(ax1 - 2.8, ay + 2.4), Pos2::new(ax1, ay)], Stroke::new(1.3_f32, accent));
                painter.galley(
                    Pos2::new(left_x + left_w + arrow_gap_w, pill.min.y + pad.y),
                    rg,
                    Color32::WHITE,
                );
            }
            if el.overloaded {
                // Visual reduction meter bar at bottom of edge pill (full track = incoming, filled = remaining %)
                let track = EguiRect::from_min_max(
                    Pos2::new(pill.min.x + 5.0, pill.max.y - 5.0),
                    Pos2::new(pill.max.x - 5.0, pill.max.y - 2.0),
                );
                painter.rect_filled(track, CornerRadius::same(2), Color32::from_rgba_unmultiplied(0, 0, 0, 105));
                let rem_w = (track.width() * el.speed_multiplier.clamp(0.08, 1.0)).max(3.0);
                let fill_r = EguiRect::from_min_size(track.min, Vec2::new(rem_w, 3.0));
                painter.rect_filled(fill_r, CornerRadius::same(2), accent);
            }

            // Reserve TPS pill bounds in placed_labels so smart edge label placement never overlaps it
            let w_min = super::screen_to_world(canvas_rect, app, pill.min - Vec2::splat(4.0));
            let w_max = super::screen_to_world(canvas_rect, app, pill.max + Vec2::splat(4.0));
            placed_labels.push(Rect::new(
                w_min.x.min(w_max.x),
                w_min.y.min(w_max.y),
                (w_max.x - w_min.x).abs(),
                (w_max.y - w_min.y).abs(),
            ));
        }
        }
    }

    // Keep ErrorShake / WarningAlert corner badges permanently visible while the edge animation is active
    // (between packet hits, progress=1.0 keeps the badge alive with a gentle halo pulse; on impact, progress<1.0 wins).
    if is_animated && is_persistent_corner_hit(edge.hit_effect) {
        if let Some(&impact_pos) = screen_pts.last() {
            pending_hits.push(PendingHitEffect {
                target_node: edge.target_node,
                effect: edge.hit_effect,
                color,
                progress: 1.0,
                impact_pos,
            });
        }
    }

    let arrow_color = if !user_anim_override && cap_edge_load.is_some() {
        let el = cap_edge_load.unwrap();
        if el.overloaded {
            Color32::from_rgb(220, 38, 38)
        } else if el.is_redirect {
            Color32::from_rgb(217, 119, 6)
        } else {
            color
        }
    } else {
        match &edge.animation {
            EdgeAnimation::ErrorPacket { .. } => {
                let pulse = 0.65 + 0.35 * (now_sec * 5.0 + edge_phase * 6.0).sin().abs();
                Color32::from_rgba_unmultiplied(220, 38, 38, (255.0 * pulse) as u8)
            }
            EdgeAnimation::WarningIssue { .. } => Color32::from_rgb(217, 119, 6),
            EdgeAnimation::NeonBeam { color: pcol, .. }
            | EdgeAnimation::DataPackets { color: pcol, .. }
            | EdgeAnimation::PulseParticles { color: pcol, .. } => {
                if is_selected {
                    color
                } else {
                    to_color32(*pcol)
                }
            }
            _ => color,
        }
    };
    if let Some((tip, prev)) = find_end_tangent(&screen_pts) {
        draw_arrowhead(
            painter,
            tip,
            prev,
            arrow_color,
            edge.arrow,
            app.bridge.viewport.zoom,
        );
    }
    if matches!(edge.arrow, EdgeArrowStyle::TwoWay) {
        if let Some((tip, next)) = find_start_tangent(&screen_pts) {
            draw_arrowhead(
                painter,
                tip,
                next,
                arrow_color,
                EdgeArrowStyle::OneWay,
                app.bridge.viewport.zoom,
            );
        }
    }

    if !edge.label.is_empty() && app.editing_edge != Some(edge.id) {
        let ls = edge.label_style.clone();
        let label_text = edge.label.clone();
        let zoom = app.bridge.viewport.zoom.max(0.05);
        let raw_font_px = ls.font_size * zoom;
        if raw_font_px < 5.5 {
            if raw_font_px >= 1.6 && screen_pts.len() >= 2 {
                let mid = screen_pts[screen_pts.len() / 2];
                draw_text_skeleton(
                    painter,
                    Pos2::new(mid.x, mid.y + ls.offset_y * zoom),
                    Align2::CENTER_CENTER,
                    label_text.chars().count(),
                    raw_font_px,
                    38.0,
                    to_color32(ls.text_color),
                );
            }
        } else {
        let font_px = if raw_font_px > 24.0 {
            ((raw_font_px * 0.5).round() * 2.0).clamp(6.0, 96.0)
        } else {
            raw_font_px.round().clamp(6.0, 24.0)
        };
        if matches!(ls.placement, rustflow_core::EdgeLabelPlacement::AlongPath) {
            let fast = app.is_interacting();
            draw_curved_edge_label(
                painter,
                &mut app.glyph_cache,
                &screen_pts,
                &label_text,
                font_px,
                ls.position.clamp(0.08, 0.92),
                ls.offset_y * zoom,
                to_color32(ls.text_color),
                to_color32(ls.bg_color),
                ls.show_bg,
                fast,
            );
        } else {
            let galley = painter.layout_no_wrap(
                label_text,
                FontId::proportional(font_px),
                to_color32(ls.text_color),
            );
            let gsize = galley.size();
            let pill_size = gsize + Vec2::new((14.0 * zoom).clamp(3.0, 24.0), (7.0 * zoom).clamp(1.5, 14.0));
            let pose_world_center = if app.is_interacting() {
                rustflow_renderer::sample_polyline_at(&world_pts, ls.position.clamp(0.08, 0.92))
            } else {
                rustflow_renderer::resolve_smart_edge_label_pose(
                    &app.bridge.scene,
                    &world_pts,
                    ls.placement,
                    ls.position,
                    ls.offset_y,
                    pill_size.x / zoom,
                    pill_size.y / zoom,
                    placed_labels,
                )
                .map(|p| p.world_center)
            };
            if let Some(world_center) = pose_world_center {
                let mid = world_to_screen(canvas_rect, app, world_center);
                let pill = EguiRect::from_center_size(mid, pill_size);
                if ls.show_bg {
                    let cr = (4.0 * zoom).clamp(1.0, 8.0);
                    painter.rect_filled(pill, cr, to_color32(ls.bg_color));
                    painter.rect_stroke(pill, cr, Stroke::new((1.0 * zoom).clamp(0.5, 2.0), color), egui::StrokeKind::Inside);
                }
                painter.galley(
                    Pos2::new(mid.x - gsize.x * 0.5, mid.y - gsize.y * 0.5),
                    galley,
                    to_color32(ls.text_color),
                );
            }
        }
        }
    }

    if is_selected {
        let (wp_handles, mid_handles) = edge_control_handles(app, canvas_rect, edge_idx, &world_pts);
        for (_, _, mpos) in mid_handles {
            painter.circle_filled(mpos, 4.5, Color32::from_rgba_unmultiplied(14, 165, 233, 195));
            painter.circle_stroke(mpos, 4.5, Stroke::new(1.1_f32, Color32::WHITE));
        }
        // Draggable start & end anchor handles (filled emerald = pinned, hollow = Adaptive Auto)
        let edge_ref = &app.bridge.scene.edges()[edge_idx];
        let src_is_adaptive = edge_ref.source_port.is_none() && edge_ref.source_anchor.is_none();
        let dst_is_adaptive = edge_ref.target_port.is_none() && edge_ref.target_anchor.is_none();
        if let Some(&first_w) = world_pts.first() {
            let p = world_to_screen(canvas_rect, app, first_w);
            let fill = if src_is_adaptive { Color32::WHITE } else { Color32::from_rgb(16, 185, 129) };
            let stroke_col = if src_is_adaptive { Color32::from_rgb(16, 185, 129) } else { Color32::WHITE };
            painter.circle_filled(p, 5.5, fill);
            painter.circle_stroke(p, 5.5, Stroke::new(1.8_f32, stroke_col));
        }
        if let Some(&last_w) = world_pts.last() {
            let p = world_to_screen(canvas_rect, app, last_w);
            let fill = if dst_is_adaptive { Color32::WHITE } else { Color32::from_rgb(16, 185, 129) };
            let stroke_col = if dst_is_adaptive { Color32::from_rgb(16, 185, 129) } else { Color32::WHITE };
            painter.circle_filled(p, 5.5, fill);
            painter.circle_stroke(p, 5.5, Stroke::new(1.8_f32, stroke_col));
        }
        for (_, wpos) in wp_handles {
            painter.circle_filled(wpos, 5.5, Color32::WHITE);
            painter.circle_stroke(wpos, 5.5, Stroke::new(1.8_f32, Color32::from_rgb(0, 0, 160)));
        }
    }
    app.scratch_screen_pts = screen_pts;
    is_animated
}

fn edge_control_handles(
    app: &BohatDrawApp,
    canvas_rect: EguiRect,
    edge_idx: usize,
    world_pts: &[Point],
) -> (Vec<(usize, Pos2)>, Vec<(usize, Point, Pos2)>) {
    let mut wp_handles = Vec::new();
    let mut mid_handles = Vec::new();
    let Some(edge) = app.bridge.scene.edges().get(edge_idx) else {
        return (wp_handles, mid_handles);
    };
    let Some((start, end, ..)) = app.bridge.scene.edge_endpoints(edge) else {
        return (wp_handles, mid_handles);
    };
    if edge.waypoints.is_empty() {
        if let Some(mid_w) = rustflow_renderer::sample_polyline_at(world_pts, 0.5) {
            mid_handles.push((0, mid_w, world_to_screen(canvas_rect, app, mid_w)));
        }
    } else {
        for (i, &pt) in edge.waypoints.iter().enumerate() {
            wp_handles.push((i, world_to_screen(canvas_rect, app, pt)));
        }
        let mut chain = Vec::with_capacity(edge.waypoints.len() + 2);
        chain.push(start);
        chain.extend_from_slice(&edge.waypoints);
        chain.push(end);
        for i in 0..(chain.len() - 1) {
            let a = chain[i];
            let b = chain[i + 1];
            if a.distance_to(b) >= 28.0 {
                let mid_w = Point::new((a.x + b.x) * 0.5, (a.y + b.y) * 0.5);
                mid_handles.push((i, mid_w, world_to_screen(canvas_rect, app, mid_w)));
            }
        }
    }
    (wp_handles, mid_handles)
}

pub(super) enum EdgeHandleHit {
    SourceEnd(EdgeId),
    TargetEnd(EdgeId),
    Waypoint(EdgeId, usize),
    Midpoint(EdgeId, usize, Point),
}

pub(super) fn hit_test_selected_edge_handle(
    app: &BohatDrawApp,
    canvas_rect: EguiRect,
    screen_pos: Pos2,
) -> Option<EdgeHandleHit> {
    for &eid in &app.bridge.selection.selected_edges {
        if let Some(edge_idx) = app.bridge.scene.edges().iter().position(|e| e.id == eid) {
            let world_pts = tessellate_edge_path(&app.bridge.scene, &app.bridge.scene.edges()[edge_idx]);
            if let Some(&first_w) = world_pts.first() {
                if world_to_screen(canvas_rect, app, first_w).distance(screen_pos) <= 10.5 {
                    return Some(EdgeHandleHit::SourceEnd(eid));
                }
            }
            if let Some(&last_w) = world_pts.last() {
                if world_to_screen(canvas_rect, app, last_w).distance(screen_pos) <= 10.5 {
                    return Some(EdgeHandleHit::TargetEnd(eid));
                }
            }
            let (wp_handles, mid_handles) = edge_control_handles(app, canvas_rect, edge_idx, &world_pts);
            for (i, pos) in wp_handles {
                if pos.distance(screen_pos) <= 10.0 {
                    return Some(EdgeHandleHit::Waypoint(eid, i));
                }
            }
            for (insert_idx, mid_w, pos) in mid_handles {
                if pos.distance(screen_pos) <= 9.5 {
                    return Some(EdgeHandleHit::Midpoint(eid, insert_idx, mid_w));
                }
            }
        }
    }
    None
}

fn sample_screen_path_at_dist(pts: &[Pos2], dist: f32) -> (Pos2, f32) {
    let mut acc = 0.0_f32;
    for w in pts.windows(2) {
        let seg = w[1] - w[0];
        let len = seg.length();
        if len < 1e-4 {
            continue;
        }
        if acc + len >= dist {
            let frac = ((dist - acc) / len).clamp(0.0, 1.0);
            let pos = w[0] + seg * frac;
            let angle = seg.y.atan2(seg.x);
            return (pos, angle);
        }
        acc += len;
    }
    let last = *pts.last().unwrap_or(&Pos2::ZERO);
    let prev = pts.get(pts.len().saturating_sub(2)).copied().unwrap_or(last);
    let seg = last - prev;
    (last, seg.y.atan2(seg.x))
}

#[allow(clippy::too_many_arguments)]
fn draw_curved_edge_label(
    painter: &Painter,
    glyph_cache: &mut std::collections::HashMap<(char, u16, Color32), (std::sync::Arc<egui::Galley>, f32)>,
    screen_pts: &[Pos2],
    label: &str,
    font_px: f32,
    t_pos: f32,
    offset_y: f32,
    text_color: Color32,
    bg_color: Color32,
    show_bg: bool,
    fast_mode: bool,
) {
    if screen_pts.len() < 2
        || label.is_empty()
        || !font_px.is_finite()
        || !t_pos.is_finite()
        || !offset_y.is_finite()
    {
        return;
    }
    let mut path: Vec<Pos2> = screen_pts.to_vec();
    let first = path[0];
    let Some(&last) = path.last() else {
        return;
    };
    if !first.x.is_finite() || !first.y.is_finite() || !last.x.is_finite() || !last.y.is_finite() {
        return;
    }
    let reversed = last.x < first.x - 1.0 || ((last.x - first.x).abs() <= 1.0 && last.y > first.y);
    if reversed {
        path.reverse();
    }
    let effective_t = if reversed { 1.0 - t_pos } else { t_pos };

    let total_len: f32 = path.windows(2).map(|w| w[0].distance(w[1])).sum();
    if !total_len.is_finite() || total_len < 12.0 {
        return;
    }

    let font_key = (font_px * 2.0).round().clamp(16.0, 120.0) as u16;
    let snapped_px = font_key as f32 * 0.5;
    let font_id = FontId::proportional(snapped_px);
    let mid_dist = effective_t * total_len;
    let est_half = (label.len() as f32 * snapped_px * 0.28).min(total_len * 0.45);
    let (_, ang_a) = sample_screen_path_at_dist(&path, (mid_dist - est_half).max(0.0));
    let (_, ang_b) = sample_screen_path_at_dist(&path, (mid_dist + est_half).min(total_len));
    let is_nearly_flat = (ang_b - ang_a).abs() < 0.05;

    if fast_mode || is_nearly_flat {
        let galley = painter.layout_no_wrap(label.to_string(), font_id, text_color);
        let gs = galley.size();
        let lift = gs.y * 0.55 + 5.0 - offset_y;
        let (p, ang) = sample_screen_path_at_dist(&path, mid_dist);
        let nx = ang.sin();
        let ny = -ang.cos();
        let center = Pos2::new(p.x + nx * lift, p.y + ny * lift);
        let (sin_a, cos_a) = ang.sin_cos();
        if show_bg {
            let half_w = gs.x * 0.5 + 5.0;
            let p0 = Pos2::new(center.x - cos_a * half_w, center.y - sin_a * half_w);
            let p1 = Pos2::new(center.x + cos_a * half_w, center.y + sin_a * half_w);
            painter.line_segment([p0, p1], Stroke::new(gs.y + 4.0, bg_color));
        }
        let dx = -gs.x * 0.5;
        let dy = -gs.y * 0.5;
        let text_pos = Pos2::new(
            center.x + dx * cos_a - dy * sin_a,
            center.y + dx * sin_a + dy * cos_a,
        );
        let tshape = egui::epaint::TextShape::new(text_pos, galley, text_color).with_angle(ang);
        painter.add(egui::Shape::Text(tshape));
        return;
    }

    if glyph_cache.len() > 2048 {
        glyph_cache.clear();
    }
    let mut glyphs = Vec::with_capacity(label.len());
    let mut total_w = 0.0_f32;
    let mut max_h = snapped_px;
    for ch in label.chars() {
        let entry = glyph_cache.entry((ch, font_key, text_color)).or_insert_with(|| {
            let g = painter.layout_no_wrap(ch.to_string(), font_id.clone(), text_color);
            let w = g.size().x.max(snapped_px * 0.32);
            (g, w)
        });
        max_h = max_h.max(entry.0.size().y);
        glyphs.push((entry.0.clone(), entry.1));
        total_w += entry.1;
    }

    let start_dist = (effective_t * total_len - total_w * 0.5)
        .clamp(6.0, (total_len - total_w - 6.0).max(0.0));
    let lift = max_h * 0.55 + 5.0 - offset_y;

    if show_bg {
        let ribbon_steps = ((total_w / 10.0).ceil() as usize).clamp(3, 18);
        let mut ribbon_pts = Vec::with_capacity(ribbon_steps + 1);
        for i in 0..=ribbon_steps {
            let d = (start_dist - 5.0 + (total_w + 10.0) * (i as f32 / ribbon_steps as f32))
                .clamp(0.0, total_len);
            let (p, ang) = sample_screen_path_at_dist(&path, d);
            let nx = ang.sin();
            let ny = -ang.cos();
            ribbon_pts.push(Pos2::new(p.x + nx * lift, p.y + ny * lift));
        }
        painter.add(egui::Shape::line(
            ribbon_pts,
            Stroke::new(max_h + 4.0, bg_color),
        ));
    }

    let mut cursor = 0.0_f32;
    for (galley, cw) in glyphs {
        let d = (start_dist + cursor + cw * 0.5).clamp(0.0, total_len);
        let (p, ang) = sample_screen_path_at_dist(&path, d);
        let nx = ang.sin();
        let ny = -ang.cos();
        let center = Pos2::new(p.x + nx * lift, p.y + ny * lift);
        let (sin_a, cos_a) = ang.sin_cos();
        let gs = galley.size();
        let dx = -gs.x * 0.5;
        let dy = -gs.y * 0.5;
        let text_pos = Pos2::new(
            center.x + dx * cos_a - dy * sin_a,
            center.y + dx * sin_a + dy * cos_a,
        );
        let tshape = egui::epaint::TextShape::new(text_pos, galley, text_color).with_angle(ang);
        painter.add(egui::Shape::Text(tshape));
        cursor += cw;
    }
}

pub(super) fn draw_remote_cursors(painter: &Painter, canvas_rect: EguiRect, app: &BohatDrawApp) {
    for peer in &app.collab.peers {
        if app.collab.client_id.as_deref() == Some(peer.id.as_str()) {
            continue;
        }
        if let Some([wx, wy]) = peer.cursor {
            let pos = world_to_screen(canvas_rect, app, Point::new(wx, wy));
            let col = Color32::from_rgb(239, 68, 68);
            painter.circle_filled(pos, 4.5, col);
            painter.text(
                pos + Vec2::new(8.0, -4.0),
                Align2::LEFT_CENTER,
                &peer.name,
                FontId::proportional(11.0),
                col,
            );
        }
    }
}

