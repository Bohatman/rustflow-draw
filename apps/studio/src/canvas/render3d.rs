use crate::app::BohatDrawApp;
use crate::theme::{draw_symbol_icon_glyph, symbol_icon_accent, to_color32};
use egui::{Align2, Color32, FontId, Painter, Pos2, Rect as EguiRect, Shape, Stroke, Vec2};
use rustflow_core::{
    BorderStyle, Camera3D, ColorRgba, EdgeAnimation, EdgeArrowStyle, Node, NodeId,
    NodeStatusEffect, Point, Port, PortId, PortSide, ProjectionMode, ShapeKind, ThemeMode, Vec3,
};
use rustflow_renderer::tessellate_edge_path;

use super::node_supports_body;
use super::render::{draw_arrowhead, draw_stroked_polyline, find_end_tangent, PendingHitEffect};

#[inline]
fn canvas_center_local(canvas_rect: EguiRect) -> Point {
    Point::new(canvas_rect.width() * 0.5, canvas_rect.height() * 0.5)
}

pub(super) fn project_3d(
    canvas_rect: EguiRect,
    app: &BohatDrawApp,
    w: Vec3,
) -> Option<(Pos2, f32, f32)> {
    let center = canvas_center_local(canvas_rect);
    let (pt, depth, scale) = app.camera_3d.project(w, &app.bridge.viewport, center)?;
    Some((
        Pos2::new(canvas_rect.min.x + pt.x, canvas_rect.min.y + pt.y),
        depth,
        scale,
    ))
}

pub(super) fn unproject_3d_plane(
    canvas_rect: EguiRect,
    app: &BohatDrawApp,
    screen_pos: Pos2,
    plane_z: f32,
) -> Option<Point> {
    let center = canvas_center_local(canvas_rect);
    let local = Point::new(
        screen_pos.x - canvas_rect.min.x,
        screen_pos.y - canvas_rect.min.y,
    );
    app.camera_3d
        .unproject_to_plane_z(local, plane_z, &app.bridge.viewport, center)
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Node3DForm {
    Box,
    Cylinder,
    FlatDisk,
    ServerTower,
    FirewallWall,
    Shield,
    HexHub,
    Cloud,
    Diamond,
    Triangle,
    Parallelogram,
    ManualInput,
    OffPage,
    DelayCapsule,
    FoldedNote,
    BevelDevice,
    Laptop,
    UserDisc,
    ActorFigure,
}

fn node_3d_form(node: &Node) -> Node3DForm {
    if let Some(icon) = node.icon {
        use rustflow_core::SymbolShape;
        return match icon.canonical_shape() {
            SymbolShape::Cylinder => Node3DForm::Cylinder,
            SymbolShape::ServerSquare => Node3DForm::ServerTower,
            SymbolShape::Shield => Node3DForm::Shield,
            SymbolShape::Hexagon => Node3DForm::HexHub,
            SymbolShape::Cloud => Node3DForm::Cloud,
            SymbolShape::Diamond => Node3DForm::Diamond,
            SymbolShape::Circle => Node3DForm::UserDisc,
            SymbolShape::RoundedSquare => Node3DForm::BevelDevice,
        };
    }

    match node.shape {
        ShapeKind::Cylinder | ShapeKind::IsoDatabase => Node3DForm::Cylinder,
        ShapeKind::IsoDisk | ShapeKind::IsoRouter | ShapeKind::TimerEvent | ShapeKind::Interface => {
            Node3DForm::FlatDisk
        }
        ShapeKind::Server | ShapeKind::IsoServer => Node3DForm::ServerTower,
        ShapeKind::Firewall | ShapeKind::IsoFirewall => Node3DForm::FirewallWall,
        ShapeKind::Shield => Node3DForm::Shield,
        ShapeKind::Hexagon | ShapeKind::IsoLoadBalancer => Node3DForm::HexHub,
        ShapeKind::Cloud | ShapeKind::IsoCloud => Node3DForm::Cloud,
        ShapeKind::Diamond | ShapeKind::GatewayXor | ShapeKind::GatewayParallel => {
            Node3DForm::Diamond
        }
        ShapeKind::Triangle => Node3DForm::Triangle,
        ShapeKind::Parallelogram => Node3DForm::Parallelogram,
        ShapeKind::ManualInput => Node3DForm::ManualInput,
        ShapeKind::OffPage => Node3DForm::OffPage,
        ShapeKind::Delay | ShapeKind::Queue => Node3DForm::DelayCapsule,
        ShapeKind::Note | ShapeKind::Document => Node3DForm::FoldedNote,
        ShapeKind::Actor => Node3DForm::ActorFigure,
        ShapeKind::Ellipse => Node3DForm::UserDisc,
        ShapeKind::IsoLaptop => Node3DForm::Laptop,
        ShapeKind::MobileScreen | ShapeKind::BrowserWindow | ShapeKind::Callout => {
            Node3DForm::BevelDevice
        }
        _ => Node3DForm::Box,
    }
}

pub(super) fn effective_node_height_3d(node: &Node) -> f32 {
    if node.style.height_3d > 0.5 {
        node.style.height_3d
    } else if node.style.depth_25d > 0.5 {
        node.style.depth_25d
    } else if matches!(node.shape, ShapeKind::Section) {
        6.0
    } else if matches!(node.shape, ShapeKind::TextBox) {
        2.0
    } else if matches!(node.shape, ShapeKind::IsoPlatform) {
        10.0
    } else if matches!(node.shape, ShapeKind::IsoCube) {
        node.bounds.width.min(node.bounds.height).clamp(36.0, 72.0) * 0.72
    } else {
        match node_3d_form(node) {
            Node3DForm::ServerTower => 48.0,
            Node3DForm::FirewallWall => 38.0,
            Node3DForm::Cylinder => 38.0,
            Node3DForm::Shield => 34.0,
            Node3DForm::Diamond => 28.0,
            Node3DForm::HexHub => 26.0,
            Node3DForm::Triangle | Node3DForm::Parallelogram | Node3DForm::ManualInput | Node3DForm::OffPage => 24.0,
            Node3DForm::Cloud => 22.0,
            Node3DForm::DelayCapsule | Node3DForm::FoldedNote => 20.0,
            Node3DForm::BevelDevice => 18.0,
            Node3DForm::Laptop => 10.0,
            Node3DForm::FlatDisk => 14.0,
            Node3DForm::UserDisc => 18.0,
            Node3DForm::ActorFigure => 12.0,
            Node3DForm::Box => 24.0,
        }
    }
}

pub(super) fn effective_layer_depth_3d(layer: &rustflow_core::SymbolLayer, base_h: f32) -> f32 {
    if layer.depth > 0.5 {
        layer.depth
    } else {
        (base_h * 0.5).max(10.0)
    }
}

/// True top height of a node in 3D space, accounting for extruded custom layers
/// that may rise above the node's base height via `z_offset + depth`.
pub(super) fn effective_node_top_height_3d(node: &Node) -> f32 {
    let base_h = effective_node_height_3d(node);
    let mut top = base_h;
    for layer in &node.custom_layers {
        let lh = effective_layer_depth_3d(layer, base_h);
        top = top.max(layer.z_offset + lh);
    }
    top
}

pub(super) fn node_z_handle_screen_pos(
    canvas_rect: EguiRect,
    app: &BohatDrawApp,
    node: &Node,
) -> Option<Pos2> {
    let c = node_3d_body_rect(node).center();
    let h = effective_node_top_height_3d(node) * app.camera_3d.blend;
    let z = node.style.elevation_z * app.camera_3d.blend + h + 22.0;
    project_3d(canvas_rect, app, Vec3::new(c.x, c.y, z)).map(|(p, _, _)| p)
}

pub(super) fn port_handle_screen_pos_3d(
    canvas_rect: EguiRect,
    app: &BohatDrawApp,
    node: &Node,
    port: &Port,
) -> Option<(Pos2, Pos2)> {
    let mut draw_bounds = node.bounds;
    if matches!(node.shape, ShapeKind::Collapsible) && node.collapsed {
        draw_bounds.height = 34.0;
    }
    let p = port.world_position(&draw_bounds);
    let z = (node.style.elevation_z + effective_node_height_3d(node) * 0.5) * app.camera_3d.blend;
    let (edge_s, _, _) = project_3d(canvas_rect, app, Vec3::new(p.x, p.y, z))?;
    let out_dist = (16.0 / app.bridge.viewport.zoom.max(0.25)).clamp(8.0, 26.0);
    let (ox, oy) = match port.side {
        PortSide::Top => (0.0, -out_dist),
        PortSide::Right => (out_dist, 0.0),
        PortSide::Bottom => (0.0, out_dist),
        PortSide::Left => (-out_dist, 0.0),
    };
    let (handle_s, _, _) = project_3d(canvas_rect, app, Vec3::new(p.x + ox, p.y + oy, z))?;
    Some((edge_s, handle_s))
}

pub(super) fn node_title_screen_pos_3d(
    canvas_rect: EguiRect,
    app: &BohatDrawApp,
    node: &Node,
) -> Option<(Pos2, f32)> {
    use rustflow_core::NodeTextPosition;
    let blend = app.camera_3d.blend.clamp(0.0, 1.0);
    let z0 = node.style.elevation_z.max(0.0) * blend;
    let z_top = z0 + effective_node_top_height_3d(node) * blend;
    let b = node.bounds;
    let c = b.center();
    let (base_p, scale) = match node.text_style.position {
        NodeTextPosition::Auto => {
            if node.icon.is_some()
                || (node.shape.is_isometric_25d() && !matches!(node.shape, ShapeKind::IsoPlatform))
            {
                let (lbl_c, _, sc) = project_3d(canvas_rect, app, Vec3::new(c.x, b.bottom() - 4.0, z0))?;
                let fsz = (node.text_style.font_size * sc).clamp(2.5, 96.0);
                (Pos2::new(lbl_c.x, lbl_c.y + fsz * 0.45), sc)
            } else {
                let (top_c, _, sc) = project_3d(canvas_rect, app, Vec3::new(c.x, c.y, z_top))?;
                (top_c, sc)
            }
        }
        NodeTextPosition::Center => {
            let (top_c, _, sc) = project_3d(canvas_rect, app, Vec3::new(c.x, c.y, z_top))?;
            (top_c, sc)
        }
        NodeTextPosition::Top => {
            let (p, _, sc) = project_3d(canvas_rect, app, Vec3::new(c.x, b.y + b.height * 0.20, z_top))?;
            (p, sc)
        }
        NodeTextPosition::Bottom => {
            let (p, _, sc) = project_3d(canvas_rect, app, Vec3::new(c.x, b.bottom() - b.height * 0.16, z_top))?;
            (p, sc)
        }
        NodeTextPosition::Above => {
            let (p, _, sc) = project_3d(canvas_rect, app, Vec3::new(c.x, b.y - 12.0, z_top))?;
            let fsz = (node.text_style.font_size * sc).clamp(2.5, 96.0);
            (Pos2::new(p.x, p.y - fsz * 0.55), sc)
        }
        NodeTextPosition::Below => {
            let (p, _, sc) = project_3d(canvas_rect, app, Vec3::new(c.x, b.bottom() + 8.0, z0))?;
            let fsz = (node.text_style.font_size * sc).clamp(2.5, 96.0);
            (Pos2::new(p.x, p.y + fsz * 0.55), sc)
        }
        NodeTextPosition::Left => {
            let (p, _, sc) = project_3d(canvas_rect, app, Vec3::new(b.x - 10.0, c.y, z_top))?;
            (p, sc)
        }
        NodeTextPosition::Right => {
            let (p, _, sc) = project_3d(canvas_rect, app, Vec3::new(b.right() + 10.0, c.y, z_top))?;
            (p, sc)
        }
    };
    let font_size = (node.text_style.font_size * scale).clamp(2.5, 96.0);
    let pos = Pos2::new(
        base_p.x + node.text_style.offset_x * scale,
        base_p.y + node.text_style.offset_y * scale,
    );
    Some((pos, font_size))
}

/// Returns `(projected_top_bounding_rect, top_right_badge_corner, perspective_scale)` for 3D hit effects.
pub(super) fn node_top_screen_bounds_3d(
    canvas_rect: EguiRect,
    app: &BohatDrawApp,
    node: &Node,
) -> Option<(EguiRect, Pos2, f32)> {
    let blend = app.camera_3d.blend.clamp(0.0, 1.0);
    let base_z = node.style.elevation_z.max(0.0);
    let base_h = effective_node_height_3d(node);
    let top_h = effective_node_top_height_3d(node);
    let z_top = (base_z + top_h) * blend;
    let footprint = node_footprint_points(node);
    let mut min_x = f32::INFINITY;
    let mut min_y = f32::INFINITY;
    let mut max_x = f32::NEG_INFINITY;
    let mut max_y = f32::NEG_INFINITY;
    let mut top_right: Option<Pos2> = None;
    for &p in &footprint {
        let (sp, _, _) = project_3d(canvas_rect, app, Vec3::new(p.x, p.y, z_top))?;
        min_x = min_x.min(sp.x);
        min_y = min_y.min(sp.y);
        max_x = max_x.max(sp.x);
        max_y = max_y.max(sp.y);
        if top_right.is_none_or(|tr| (sp.x - sp.y) > (tr.x - tr.y)) {
            top_right = Some(sp);
        }
    }
    if !node.custom_layers.is_empty() {
        let b = node.bounds;
        for layer in &node.custom_layers {
            let lr = rustflow_core::Rect::new(
                b.x + layer.x * b.width,
                b.y + layer.y * b.height,
                (layer.w * b.width).max(4.0),
                (layer.h * b.height).max(4.0),
            );
            let lz1 = (base_z + layer.z_offset + effective_layer_depth_3d(layer, base_h)) * blend;
            for &p in &shape_footprint_points(&layer.shape, lr) {
                if let Some((sp, _, _)) = project_3d(canvas_rect, app, Vec3::new(p.x, p.y, lz1)) {
                    min_x = min_x.min(sp.x);
                    min_y = min_y.min(sp.y);
                    max_x = max_x.max(sp.x);
                    max_y = max_y.max(sp.y);
                    if top_right.is_none_or(|tr| (sp.x - sp.y) > (tr.x - tr.y)) {
                        top_right = Some(sp);
                    }
                }
            }
        }
    }
    if !min_x.is_finite() {
        return None;
    }
    let body_c = node_3d_body_rect(node).center();
    let (_, _, scale) = project_3d(canvas_rect, app, Vec3::new(body_c.x, body_c.y, z_top))?;
    let srect = EguiRect::from_min_max(Pos2::new(min_x, min_y), Pos2::new(max_x, max_y));
    let corner = top_right.unwrap_or(Pos2::new(srect.max.x, srect.min.y));
    Some((srect, corner, scale))
}

/// Effective world bounds of the 3D object itself: for symbol-icon nodes and 2.5D models
/// (except full-area IsoPlatform), the 3D object sits cleanly above the title label.
fn node_3d_body_rect(node: &Node) -> rustflow_core::Rect {
    let b = node.bounds;
    if node.icon.is_some()
        || (node.shape.is_isometric_25d() && !matches!(node.shape, ShapeKind::IsoPlatform))
    {
        let side = b.width.min(b.height * 0.76).max(28.0);
        let cx = b.center().x;
        let cy = b.y + side * 0.5 + 2.0;
        rustflow_core::Rect::new(cx - side * 0.5, cy - side * 0.5, side, side)
    } else {
        b
    }
}

fn shape_footprint_points(shape: &ShapeKind, b: rustflow_core::Rect) -> Vec<Point> {
    let x0 = b.x;
    let y0 = b.y;
    let x1 = b.right();
    let y1 = b.bottom();
    let cx = b.center().x;
    let cy = b.center().y;
    match shape {
        ShapeKind::Diamond | ShapeKind::GatewayXor | ShapeKind::GatewayParallel => vec![
            Point::new(cx, y0),
            Point::new(x1, cy),
            Point::new(cx, y1),
            Point::new(x0, cy),
        ],
        ShapeKind::Triangle => vec![
            Point::new(cx, y0),
            Point::new(x1, y1),
            Point::new(x0, y1),
        ],
        ShapeKind::Parallelogram => {
            let skew = b.width * 0.20;
            vec![
                Point::new(x0 + skew, y0),
                Point::new(x1, y0),
                Point::new(x1 - skew, y1),
                Point::new(x0, y1),
            ]
        }
        ShapeKind::Hexagon | ShapeKind::IsoLoadBalancer => {
            let inset = b.width * 0.22;
            vec![
                Point::new(x0 + inset, y0),
                Point::new(x1 - inset, y0),
                Point::new(x1, cy),
                Point::new(x1 - inset, y1),
                Point::new(x0 + inset, y1),
                Point::new(x0, cy),
            ]
        }
        ShapeKind::Shield => {
            let inset = b.width * 0.14;
            vec![
                Point::new(x0, y0 + b.height * 0.14),
                Point::new(cx, y0),
                Point::new(x1, y0 + b.height * 0.14),
                Point::new(x1 - inset * 0.5, y0 + b.height * 0.68),
                Point::new(cx, y1),
                Point::new(x0 + inset * 0.5, y0 + b.height * 0.68),
            ]
        }
        ShapeKind::Ellipse
        | ShapeKind::Cylinder
        | ShapeKind::IsoDatabase
        | ShapeKind::IsoDisk
        | ShapeKind::IsoRouter
        | ShapeKind::Cloud
        | ShapeKind::IsoCloud => {
            let segs = 16;
            let rx = b.width * 0.5;
            let ry = b.height * 0.5;
            (0..segs)
                .map(|i| {
                    let a = (i as f32 / segs as f32) * std::f32::consts::TAU;
                    Point::new(cx + a.cos() * rx, cy + a.sin() * ry)
                })
                .collect()
        }
        _ => vec![
            Point::new(x0, y0),
            Point::new(x1, y0),
            Point::new(x1, y1),
            Point::new(x0, y1),
        ],
    }
}

fn node_footprint_points(node: &Node) -> Vec<Point> {
    let b = node_3d_body_rect(node);
    let x0 = b.x;
    let y0 = b.y;
    let x1 = b.right();
    let y1 = b.bottom();
    let cx = b.center().x;
    let cy = b.center().y;
    match node_3d_form(node) {
        Node3DForm::Diamond => vec![
            Point::new(cx, y0),
            Point::new(x1, cy),
            Point::new(cx, y1),
            Point::new(x0, cy),
        ],
        Node3DForm::Triangle => vec![
            Point::new(cx, y0),
            Point::new(x1, y1),
            Point::new(x0, y1),
        ],
        Node3DForm::Parallelogram => {
            let skew = b.width * 0.18;
            vec![
                Point::new(x0 + skew, y0),
                Point::new(x1, y0),
                Point::new(x1 - skew, y1),
                Point::new(x0, y1),
            ]
        }
        Node3DForm::ManualInput => vec![
            Point::new(x0, y0 + b.height * 0.22),
            Point::new(x1, y0),
            Point::new(x1, y1),
            Point::new(x0, y1),
        ],
        Node3DForm::OffPage => vec![
            Point::new(x0, y0),
            Point::new(x1, y0),
            Point::new(x1, y0 + b.height * 0.65),
            Point::new(cx, y1),
            Point::new(x0, y0 + b.height * 0.65),
        ],
        Node3DForm::DelayCapsule => {
            let rx = b.width * 0.26;
            let ry = b.height * 0.5;
            let arc_cx = x1 - rx;
            let mut pts = vec![Point::new(x0, y0), Point::new(arc_cx, y0)];
            for i in 1..8 {
                let a = -std::f32::consts::FRAC_PI_2 + (i as f32) * std::f32::consts::PI / 8.0;
                pts.push(Point::new(arc_cx + rx * a.cos(), cy + ry * a.sin()));
            }
            pts.push(Point::new(arc_cx, y1));
            pts.push(Point::new(x0, y1));
            pts
        }
        Node3DForm::FoldedNote => {
            let fold = (b.width.min(b.height) * 0.24).clamp(10.0, 24.0);
            vec![
                Point::new(x0, y0),
                Point::new(x1 - fold, y0),
                Point::new(x1, y0 + fold),
                Point::new(x1, y1),
                Point::new(x0, y1),
            ]
        }
        Node3DForm::HexHub => {
            let inset = b.width * 0.23;
            vec![
                Point::new(x0 + inset, y0),
                Point::new(x1 - inset, y0),
                Point::new(x1, cy),
                Point::new(x1 - inset, y1),
                Point::new(x0 + inset, y1),
                Point::new(x0, cy),
            ]
        }
        Node3DForm::Shield => {
            let inset = b.width * 0.14;
            vec![
                Point::new(x0, y0 + b.height * 0.12),
                Point::new(cx, y0),
                Point::new(x1, y0 + b.height * 0.12),
                Point::new(x1 - inset * 0.5, y0 + b.height * 0.68),
                Point::new(cx, y1),
                Point::new(x0 + inset * 0.5, y0 + b.height * 0.68),
            ]
        }
        Node3DForm::Cylinder | Node3DForm::FlatDisk | Node3DForm::UserDisc | Node3DForm::ActorFigure => {
            let scale_r = if matches!(node_3d_form(node), Node3DForm::ActorFigure) { 0.36 } else { 0.46 };
            let rx = b.width * scale_r;
            let ry = b.height * scale_r;
            let segs = 16usize;
            (0..segs)
                .map(|i| {
                    let a = (i as f32) * std::f32::consts::TAU / (segs as f32);
                    Point::new(cx + rx * a.cos(), cy + ry * a.sin())
                })
                .collect()
        }
        Node3DForm::Cloud => {
            let rx = b.width * 0.49;
            let ry = b.height * 0.36;
            let segs = 14usize;
            (0..segs)
                .map(|i| {
                    let a = (i as f32) * std::f32::consts::TAU / (segs as f32);
                    Point::new(cx + rx * a.cos(), cy + ry * a.sin())
                })
                .collect()
        }
        Node3DForm::ServerTower => {
            let hw = b.width * 0.40;
            let hh = b.height * 0.40;
            vec![
                Point::new(cx - hw, cy - hh),
                Point::new(cx + hw, cy - hh),
                Point::new(cx + hw, cy + hh),
                Point::new(cx - hw, cy + hh),
            ]
        }
        Node3DForm::FirewallWall => {
            let hw = b.width * 0.46;
            let hh = b.height * 0.24;
            vec![
                Point::new(cx - hw, cy - hh),
                Point::new(cx + hw, cy - hh),
                Point::new(cx + hw, cy + hh),
                Point::new(cx - hw, cy + hh),
            ]
        }
        Node3DForm::BevelDevice | Node3DForm::Laptop => {
            let ch = (b.width.min(b.height) * 0.18).clamp(5.0, 18.0);
            vec![
                Point::new(x0 + ch, y0),
                Point::new(x1 - ch, y0),
                Point::new(x1, y0 + ch),
                Point::new(x1, y1 - ch),
                Point::new(x1 - ch, y1),
                Point::new(x0 + ch, y1),
                Point::new(x0, y1 - ch),
                Point::new(x0, y0 + ch),
            ]
        }
        Node3DForm::Box => vec![
            Point::new(x0, y0),
            Point::new(x1, y0),
            Point::new(x1, y1),
            Point::new(x0, y1),
        ],
    }
}

fn point_in_polygon(pt: Pos2, poly: &[Pos2]) -> bool {
    let n = poly.len();
    if n < 3 {
        return false;
    }
    let mut inside = false;
    let mut j = n - 1;
    for i in 0..n {
        let pi = poly[i];
        let pj = poly[j];
        let dy = pj.y - pi.y;
        if ((pi.y > pt.y) != (pj.y > pt.y))
            && dy.abs() > 1e-7
            && (pt.x < (pj.x - pi.x) * (pt.y - pi.y) / dy + pi.x)
        {
            inside = !inside;
        }
        j = i;
    }
    inside
}

fn side_quad_is_front(b0: Pos2, b1: Pos2, t0: Pos2) -> bool {
    let cross = (b1.x - b0.x) * (t0.y - b0.y) - (b1.y - b0.y) * (t0.x - b0.x);
    cross > 1.5 && (b1 - b0).length_sq() > 0.5 && (t0 - b0).length_sq() > 0.5
}

pub(super) fn hit_test_node_3d(
    canvas_rect: EguiRect,
    app: &BohatDrawApp,
    screen_pos: Pos2,
) -> Option<NodeId> {
    let blend = app.camera_3d.blend;
    let mut candidates: Vec<(usize, bool, f32, i32, NodeId)> = Vec::new();
    for (idx, node) in app.bridge.scene.nodes().iter().enumerate() {
        if !node.visible {
            continue;
        }
        let c = node.bounds.center();
        let z_mid = (node.style.elevation_z + effective_node_top_height_3d(node) * 0.5) * blend;
        if let Some((_, depth, _)) = project_3d(canvas_rect, app, Vec3::new(c.x, c.y, z_mid)) {
            let is_sec = node.is_section
                || matches!(node.shape, ShapeKind::Section | ShapeKind::IsoPlatform);
            candidates.push((idx, is_sec, depth, node.z_index, node.id));
        }
    }
    // Front-to-back: non-sections first, then highest camera depth first.
    candidates.sort_by(|a, b| {
        a.1.cmp(&b.1)
            .then_with(|| b.2.total_cmp(&a.2))
            .then_with(|| b.3.cmp(&a.3))
            .then_with(|| b.4.cmp(&a.4))
    });

    for (idx, _, _, _, nid) in candidates {
        let node = &app.bridge.scene.nodes()[idx];
        let base_h = effective_node_height_3d(node);
        let z0 = node.style.elevation_z * blend;
        let z1 = z0 + base_h * blend;

        // 1. Test extruded custom layers (may rise above base height via z_offset + depth)
        if !node.custom_layers.is_empty() {
            let b = node.bounds;
            for layer in &node.custom_layers {
                let lr = rustflow_core::Rect::new(
                    b.x + layer.x * b.width,
                    b.y + layer.y * b.height,
                    (layer.w * b.width).max(4.0),
                    (layer.h * b.height).max(4.0),
                );
                let lz0 = z0 + layer.z_offset * blend;
                let lz1 = lz0 + effective_layer_depth_3d(layer, base_h) * blend;
                let l_foot = shape_footprint_points(&layer.shape, lr);
                let mut l_bot = Vec::with_capacity(l_foot.len());
                let mut l_top = Vec::with_capacity(l_foot.len());
                let mut ok = true;
                for &p in &l_foot {
                    if let (Some((bp, _, _)), Some((tp, _, _))) = (
                        project_3d(canvas_rect, app, Vec3::new(p.x, p.y, lz0)),
                        project_3d(canvas_rect, app, Vec3::new(p.x, p.y, lz1)),
                    ) {
                        l_bot.push(bp);
                        l_top.push(tp);
                    } else {
                        ok = false;
                        break;
                    }
                }
                if !ok || l_top.len() < 3 {
                    continue;
                }
                if point_in_polygon(screen_pos, &l_top) {
                    return Some(nid);
                }
                let ln = l_foot.len();
                for i in 0..ln {
                    let j = (i + 1) % ln;
                    let quad = [l_bot[i], l_bot[j], l_top[j], l_top[i]];
                    if point_in_polygon(screen_pos, &quad) {
                        return Some(nid);
                    }
                }
            }
        }

        // 2. Test projected image top face (covers full node.bounds at z1 + 0.5)
        if node.image_data.is_some() || app.image_textures.contains_key(&node.id) {
            let b = node.bounds;
            if let (Some((p_tl, _, _)), Some((p_tr, _, _)), Some((p_br, _, _)), Some((p_bl, _, _))) = (
                project_3d(canvas_rect, app, Vec3::new(b.x, b.y, z1 + 0.5)),
                project_3d(canvas_rect, app, Vec3::new(b.right(), b.y, z1 + 0.5)),
                project_3d(canvas_rect, app, Vec3::new(b.right(), b.bottom(), z1 + 0.5)),
                project_3d(canvas_rect, app, Vec3::new(b.x, b.bottom(), z1 + 0.5)),
            ) {
                let img_quad = [p_tl, p_tr, p_br, p_bl];
                if point_in_polygon(screen_pos, &img_quad) {
                    return Some(nid);
                }
            }
        }

        // 3. Test base prism top face and side quads
        let footprint = node_footprint_points(node);
        let mut bot_s = Vec::with_capacity(footprint.len());
        let mut top_s = Vec::with_capacity(footprint.len());
        let mut all_ok = true;
        for &p in &footprint {
            if let (Some((bp, _, _)), Some((tp, _, _))) = (
                project_3d(canvas_rect, app, Vec3::new(p.x, p.y, z0)),
                project_3d(canvas_rect, app, Vec3::new(p.x, p.y, z1)),
            ) {
                bot_s.push(bp);
                top_s.push(tp);
            } else {
                all_ok = false;
                break;
            }
        }
        if !all_ok || top_s.len() < 3 {
            continue;
        }
        if point_in_polygon(screen_pos, &top_s) {
            return Some(nid);
        }
        let n = footprint.len();
        for i in 0..n {
            let j = (i + 1) % n;
            let quad = [bot_s[i], bot_s[j], top_s[j], top_s[i]];
            if point_in_polygon(screen_pos, &quad) {
                return Some(nid);
            }
        }
    }
    None
}

fn draw_ground_grid_3d(painter: &Painter, canvas_rect: EguiRect, app: &BohatDrawApp) {
    let center = canvas_center_local(canvas_rect);
    let pivot = app.bridge.viewport.screen_to_world(center);
    let step = (app.bridge.viewport.grid_size.max(20.0) * 2.0).clamp(40.0, 120.0);
    let base_x = (pivot.x / step).floor() * step;
    let base_y = (pivot.y / step).floor() * step;
    let half_cells = 14i32;
    let max_dist = (half_cells as f32) * step;

    let (line_rgb, major_rgb) = match app.theme_mode {
        ThemeMode::Dark => ((100u8, 116u8, 139u8), (148u8, 163u8, 184u8)),
        _ => ((148u8, 163u8, 184u8), (100u8, 116u8, 139u8)),
    };

    for i in -half_cells..=half_cells {
        let wx = base_x + (i as f32) * step;
        let is_major = ((wx / step).round() as i32).rem_euclid(4) == 0;
        let dist_frac = ((wx - pivot.x).abs() / max_dist).clamp(0.0, 1.0);
        let fade = (1.0 - dist_frac * dist_frac).max(0.0);
        let alpha = ((if is_major { 88.0 } else { 46.0 }) * fade) as u8;
        if alpha < 4 {
            continue;
        }
        let rgb = if is_major { major_rgb } else { line_rgb };
        let col = Color32::from_rgba_unmultiplied(rgb.0, rgb.1, rgb.2, alpha);
        let stroke = Stroke::new(if is_major { 1.1_f32 } else { 0.8_f32 }, col);
        let y_start = base_y - max_dist;
        let y_end = base_y + max_dist;
        let segs = 6;
        let mut prev: Option<Pos2> = None;
        for s in 0..=segs {
            let t = s as f32 / segs as f32;
            let wy = y_start + (y_end - y_start) * t;
            let cur = project_3d(canvas_rect, app, Vec3::new(wx, wy, 0.0)).map(|(p, _, _)| p);
            if let (Some(a), Some(b)) = (prev, cur) {
                painter.line_segment([a, b], stroke);
            }
            prev = cur;
        }
    }

    for j in -half_cells..=half_cells {
        let wy = base_y + (j as f32) * step;
        let is_major = ((wy / step).round() as i32).rem_euclid(4) == 0;
        let dist_frac = ((wy - pivot.y).abs() / max_dist).clamp(0.0, 1.0);
        let fade = (1.0 - dist_frac * dist_frac).max(0.0);
        let alpha = ((if is_major { 88.0 } else { 46.0 }) * fade) as u8;
        if alpha < 4 {
            continue;
        }
        let rgb = if is_major { major_rgb } else { line_rgb };
        let col = Color32::from_rgba_unmultiplied(rgb.0, rgb.1, rgb.2, alpha);
        let stroke = Stroke::new(if is_major { 1.1_f32 } else { 0.8_f32 }, col);
        let x_start = base_x - max_dist;
        let x_end = base_x + max_dist;
        let segs = 6;
        let mut prev: Option<Pos2> = None;
        for s in 0..=segs {
            let t = s as f32 / segs as f32;
            let wx = x_start + (x_end - x_start) * t;
            let cur = project_3d(canvas_rect, app, Vec3::new(wx, wy, 0.0)).map(|(p, _, _)| p);
            if let (Some(a), Some(b)) = (prev, cur) {
                painter.line_segment([a, b], stroke);
            }
            prev = cur;
        }
    }
}

fn draw_ground_shadows_and_pins(painter: &Painter, canvas_rect: EguiRect, app: &BohatDrawApp) {
    let blend = app.camera_3d.blend;
    let shadow_alpha = match app.theme_mode {
        ThemeMode::Dark => 85u8,
        _ => 34u8,
    };
    let shadow_col = Color32::from_rgba_unmultiplied(15, 23, 42, shadow_alpha);

    for node in app.bridge.scene.nodes() {
        if !node.visible || node.is_section || matches!(node.shape, ShapeKind::Section) {
            continue;
        }
        let footprint = node_footprint_points(node);
        let elev = node.style.elevation_z * blend;
        let off = 6.0 + elev * 0.14;
        let mut poly = Vec::with_capacity(footprint.len());
        let mut ok = true;
        for &p in &footprint {
            if let Some((sp, _, _)) = project_3d(canvas_rect, app, Vec3::new(p.x + off, p.y + off, 0.0)) {
                poly.push(sp);
            } else {
                ok = false;
                break;
            }
        }
        if ok && poly.len() >= 3 {
            painter.add(Shape::convex_polygon(poly, shadow_col, Stroke::NONE));
        }

        if node.style.elevation_z > 1.0 {
            let c = node.bounds.center();
            if let (Some((p0, _, _)), Some((p1, _, _))) = (
                project_3d(canvas_rect, app, Vec3::new(c.x, c.y, 0.0)),
                project_3d(canvas_rect, app, Vec3::new(c.x, c.y, elev)),
            ) {
                let pin_col = Color32::from_rgba_unmultiplied(56, 189, 248, 130);
                draw_stroked_polyline(
                    painter,
                    &[p0, p1],
                    Stroke::new(1.2_f32, pin_col),
                    BorderStyle::Dashed,
                    0.0,
                );
                painter.circle_filled(p0, 3.0, Color32::from_rgba_unmultiplied(56, 189, 248, 175));
            }
        }
    }
}

fn sample_screen_polyline_at(pts: &[Pos2], t: f32) -> Option<(Pos2, Vec2)> {
    if pts.len() < 2 {
        return None;
    }
    let mut total = 0.0_f32;
    for w in pts.windows(2) {
        total += w[0].distance(w[1]);
    }
    if total < 1e-4 {
        return Some((pts[0], Vec2::X));
    }
    let target = total * t.clamp(0.0, 1.0);
    let mut acc = 0.0_f32;
    for w in pts.windows(2) {
        let seg = w[0].distance(w[1]);
        if acc + seg >= target || seg < 1e-5 {
            let local_t = if seg > 1e-5 {
                ((target - acc) / seg).clamp(0.0, 1.0)
            } else {
                0.0
            };
            let pos = Pos2::new(
                w[0].x + (w[1].x - w[0].x) * local_t,
                w[0].y + (w[1].y - w[0].y) * local_t,
            );
            let dir = (w[1] - w[0]).normalized();
            return Some((pos, dir));
        }
        acc += seg;
    }
    let last = pts[pts.len() - 1];
    let prev = pts[pts.len() - 2];
    Some((last, (last - prev).normalized()))
}

fn draw_edges_3d(
    painter: &Painter,
    canvas_rect: EguiRect,
    app: &BohatDrawApp,
    now_sec: f32,
    pending_hits: &mut Vec<PendingHitEffect>,
) -> bool {
    let mut has_anim = false;
    let blend = app.camera_3d.blend;
    let zoom = app.bridge.viewport.zoom;

    for edge in app.bridge.scene.edges() {
        if !app.bridge.scene.is_edge_visible(edge) {
            continue;
        }
        let pts_2d = tessellate_edge_path(&app.bridge.scene, edge);
        if pts_2d.len() < 2 {
            continue;
        }
        let z_src_base = app
            .bridge
            .scene
            .get_node(edge.source_node)
            .map(|n| n.style.elevation_z.max(0.0))
            .unwrap_or(0.0);
        let z_dst_base = app
            .bridge
            .scene
            .get_node(edge.target_node)
            .map(|n| n.style.elevation_z.max(0.0))
            .unwrap_or(0.0);
        let z_src = app
            .bridge
            .scene
            .get_node(edge.source_node)
            .map(|n| (n.style.elevation_z.max(0.0) + effective_node_height_3d(n) * 0.36) * blend)
            .unwrap_or(0.0);
        let z_dst = app
            .bridge
            .scene
            .get_node(edge.target_node)
            .map(|n| (n.style.elevation_z.max(0.0) + effective_node_height_3d(n) * 0.36) * blend)
            .unwrap_or(0.0);
        // Physical grounded cable tray floor: drops down onto the floor / lower tier instead of floating!
        let z_floor = (z_src_base.min(z_dst_base) + 2.2) * blend;

        // Resample path smoothly so short straight edges still get clean physical drop/rise transitions
        let mut dense_2d: Vec<Point> = Vec::with_capacity(pts_2d.len().max(24));
        let mut total_2d = 0.0_f32;
        for w in pts_2d.windows(2) {
            total_2d += w[0].distance_to(w[1]);
        }
        if total_2d > 1e-3 && pts_2d.len() < 20 {
            let steps = 24usize;
            for s in 0..=steps {
                let u = s as f32 / steps as f32;
                if let Some(pt) = rustflow_renderer::sample_polyline_at(&pts_2d, u) {
                    dense_2d.push(pt);
                }
            }
        } else {
            dense_2d.extend_from_slice(&pts_2d);
        }

        let mut shadow_pts: Vec<Pos2> = Vec::with_capacity(dense_2d.len());
        let mut screen_pts: Vec<Pos2> = Vec::with_capacity(dense_2d.len());
        let mut acc = 0.0_f32;
        let ramp = if total_2d > 56.0 { 0.14_f32 } else { 0.32_f32 };
        for (i, &p) in dense_2d.iter().enumerate() {
            if i > 0 {
                acc += dense_2d[i - 1].distance_to(p);
            }
            let t = if total_2d > 1e-4 {
                (acc / total_2d).clamp(0.0, 1.0)
            } else {
                0.0
            };
            // Smooth physical wire profile: exits port -> drops down to floor tray -> runs grounded -> rises into target port
            let z = if total_2d <= 36.0 {
                let base_z = z_src + (z_dst - z_src) * t;
                let sag = (3.5 * blend) * 4.0 * t * (1.0 - t);
                (base_z - sag).max(z_floor)
            } else if t < ramp {
                let u = t / ramp;
                let s = 0.5 - 0.5 * (u * std::f32::consts::PI).cos();
                z_src + (z_floor - z_src) * s
            } else if t > 1.0 - ramp {
                let u = (t - (1.0 - ramp)) / ramp;
                let s = 0.5 - 0.5 * (u * std::f32::consts::PI).cos();
                z_floor + (z_dst - z_floor) * s
            } else {
                z_floor
            };
            if let Some((sp, _, _)) = project_3d(canvas_rect, app, Vec3::new(p.x, p.y, 0.0)) {
                shadow_pts.push(sp);
            }
            if let Some((sp, _, _)) = project_3d(canvas_rect, app, Vec3::new(p.x, p.y, z)) {
                screen_pts.push(sp);
            }
        }
        if screen_pts.len() < 2 {
            continue;
        }

        // Ground contact shadow directly underneath the physical wire
        if shadow_pts.len() >= 2 {
            let sh_col = Color32::from_rgba_unmultiplied(15, 23, 42, 42);
            painter.add(Shape::line(shadow_pts, Stroke::new(3.2_f32, sh_col)));
        }

        let is_selected = app.bridge.selection.selected_edges.contains(&edge.id);
        let color = if is_selected {
            Color32::from_rgb(37, 99, 235)
        } else {
            to_color32(edge.stroke)
        };
        let stroke_w = ((edge.stroke_width + 0.8) * zoom).clamp(2.0, 7.0);
        if is_selected {
            painter.add(Shape::line(
                screen_pts.clone(),
                Stroke::new(stroke_w + 4.5_f32, Color32::from_rgba_unmultiplied(59, 130, 246, 75)),
            ));
        }

        // Helper closure to paint a physical 3D cylindrical insulated cable (dark sheath + body + glossy highlight)
        let draw_physical_wire = |pts: &[Pos2], w: f32, col: Color32, style: BorderStyle, phase: f32| {
            let jacket = Color32::from_rgba_unmultiplied(
                (col.r() as f32 * 0.42) as u8,
                (col.g() as f32 * 0.42) as u8,
                (col.b() as f32 * 0.42) as u8,
                col.a(),
            );
            draw_stroked_polyline(painter, pts, Stroke::new(w + 2.2_f32, jacket), style, phase);
            draw_stroked_polyline(painter, pts, Stroke::new(w, col), style, phase);
            if matches!(style, BorderStyle::Solid) {
                let hi_pts: Vec<Pos2> = pts.iter().map(|p| Pos2::new(p.x - 0.65, p.y - 0.75)).collect();
                painter.add(Shape::line(
                    hi_pts,
                    Stroke::new((w * 0.34).max(0.8), Color32::from_rgba_unmultiplied(255, 255, 255, 115)),
                ));
            }
        };

        // 3D connector plug / socket collars at both endpoints
        for &end_pt in [screen_pts.first(), screen_pts.last()].into_iter().flatten() {
            let plug_r = (stroke_w * 0.72).clamp(2.4, 5.2);
            painter.circle_filled(end_pt, plug_r + 1.0, Color32::from_rgb(30, 41, 59));
            painter.circle_filled(end_pt, plug_r * 0.68, color);
        }

        let base_line_style = if matches!(edge.line_style, BorderStyle::None) {
            BorderStyle::Solid
        } else {
            edge.line_style
        };
        let is_animated = !matches!(edge.animation, EdgeAnimation::None);
        if is_animated {
            has_anim = true;
        }

        let edge_phase = ((edge.id % 17) as f32) * 0.13;
        let mut path_len_px = 0.0_f32;
        for w in screen_pts.windows(2) {
            path_len_px += w[0].distance(w[1]);
        }
        let path_len_px = path_len_px.max(1.0);

        let flow_controlled = app.edge_is_flow_controlled(edge);
        if flow_controlled {
            has_anim = true;
            match &edge.animation {
                EdgeAnimation::MarchingAnts { speed, reverse, .. } => {
                    let active = app.linked_flow.packets.iter().any(|p| p.edge_id == edge.id && p.delay <= 0.0);
                    let phase = if active {
                        let dir = if *reverse { 1.0 } else { -1.0 };
                        now_sec * (*speed).max(10.0) * dir
                    } else {
                        0.0
                    };
                    draw_physical_wire(&screen_pts, stroke_w, color, BorderStyle::Dashed, phase);
                }
                EdgeAnimation::ErrorPacket { .. } => {
                    draw_physical_wire(&screen_pts, stroke_w + 0.5, Color32::from_rgb(220, 38, 38), base_line_style, 0.0);
                }
                EdgeAnimation::WarningIssue { .. } => {
                    draw_physical_wire(&screen_pts, stroke_w, Color32::from_rgb(217, 119, 6), base_line_style, 0.0);
                }
                _ => {
                    draw_physical_wire(&screen_pts, stroke_w, color, base_line_style, 0.0);
                }
            }
            for pkt in &app.linked_flow.packets {
                if pkt.edge_id != edge.id || pkt.delay > 0.0 {
                    continue;
                }
                let t = pkt.progress.clamp(0.0, 1.0);
                let pcol = to_color32(pkt.color);
                match &edge.animation {
                    EdgeAnimation::DataPackets { .. } => {
                        let half_span = (6.5 / path_len_px).clamp(0.015, 0.07);
                        if let (Some((s0, _)), Some((s1, _))) = (
                            sample_screen_polyline_at(&screen_pts, (t - half_span).clamp(0.0, 1.0)),
                            sample_screen_polyline_at(&screen_pts, (t + half_span).clamp(0.0, 1.0)),
                        ) {
                            let pkt_w = (4.8 * zoom).clamp(2.8, 8.5);
                            painter.line_segment([s0, s1], Stroke::new(pkt_w + 2.8, Color32::from_rgba_unmultiplied(pcol.r(), pcol.g(), pcol.b(), 65)));
                            painter.line_segment([s0, s1], Stroke::new(pkt_w, pcol));
                            painter.circle_filled(s1, (pkt_w * 0.42).max(1.4), Color32::WHITE);
                        }
                    }
                    EdgeAnimation::NeonBeam { beam_length, .. } => {
                        let span = beam_length.clamp(0.08, 0.45);
                        let steps = 6usize;
                        for s in 0..steps {
                            let f0 = s as f32 / steps as f32;
                            let f1 = (s + 1) as f32 / steps as f32;
                            let t0 = (t - span * (1.0 - f0)).clamp(0.0, 1.0);
                            let t1 = (t - span * (1.0 - f1)).clamp(0.0, 1.0);
                            if t1 > t0 + 1e-4 {
                                if let (Some((s0, _)), Some((s1, _))) = (
                                    sample_screen_polyline_at(&screen_pts, t0),
                                    sample_screen_polyline_at(&screen_pts, t1),
                                ) {
                                    let a = (240.0 * f1 * f1).round() as u8;
                                    painter.line_segment([s0, s1], Stroke::new(stroke_w + 4.0, Color32::from_rgba_unmultiplied(pcol.r(), pcol.g(), pcol.b(), a / 3)));
                                    painter.line_segment([s0, s1], Stroke::new(stroke_w + 1.4, Color32::from_rgba_unmultiplied(pcol.r(), pcol.g(), pcol.b(), a)));
                                }
                            }
                        }
                        if let Some((pos, _)) = sample_screen_polyline_at(&screen_pts, t) {
                            painter.circle_filled(pos, (stroke_w + 1.6).clamp(2.2, 5.5), Color32::WHITE);
                        }
                    }
                    EdgeAnimation::ErrorPacket { .. } => {
                        if let Some((pos, _)) = sample_screen_polyline_at(&screen_pts, t) {
                            let r = (5.5 * zoom).clamp(4.0, 9.5);
                            painter.circle_filled(pos, r, Color32::from_rgb(220, 38, 38));
                            painter.circle_stroke(pos, r, Stroke::new(1.1_f32, Color32::WHITE));
                            let xr = r * 0.45;
                            let xst = Stroke::new(1.5_f32, Color32::WHITE);
                            painter.line_segment([Pos2::new(pos.x - xr, pos.y - xr), Pos2::new(pos.x + xr, pos.y + xr)], xst);
                            painter.line_segment([Pos2::new(pos.x + xr, pos.y - xr), Pos2::new(pos.x - xr, pos.y + xr)], xst);
                        }
                    }
                    EdgeAnimation::WarningIssue { .. } => {
                        if let Some((pos, _)) = sample_screen_polyline_at(&screen_pts, t) {
                            let r = (5.2 * zoom).clamp(3.8, 9.0);
                            let tri = vec![
                                Pos2::new(pos.x, pos.y - r),
                                Pos2::new(pos.x + r * 0.9, pos.y + r * 0.72),
                                Pos2::new(pos.x - r * 0.9, pos.y + r * 0.72),
                            ];
                            painter.add(Shape::convex_polygon(tri, Color32::from_rgb(245, 158, 11), Stroke::NONE));
                        }
                    }
                    EdgeAnimation::MarchingAnts { .. } => {
                        let half_span = (8.0 / path_len_px).clamp(0.015, 0.08);
                        if let (Some((s0, _)), Some((s1, _))) = (
                            sample_screen_polyline_at(&screen_pts, (t - half_span).clamp(0.0, 1.0)),
                            sample_screen_polyline_at(&screen_pts, (t + half_span).clamp(0.0, 1.0)),
                        ) {
                            painter.line_segment([s0, s1], Stroke::new(stroke_w + 2.2, Color32::from_rgba_unmultiplied(pcol.r(), pcol.g(), pcol.b(), 210)));
                        }
                    }
                    _ => {
                        if let Some((pos, _)) = sample_screen_polyline_at(&screen_pts, t) {
                            let r = (pkt.radius * zoom).clamp(2.8, 9.0);
                            painter.circle_filled(
                                pos,
                                r * 1.85,
                                Color32::from_rgba_unmultiplied(pcol.r(), pcol.g(), pcol.b(), 68),
                            );
                            painter.circle_filled(pos, r, pcol);
                            painter.circle_filled(
                                pos,
                                (r * 0.42).max(1.2),
                                Color32::from_rgba_unmultiplied(255, 255, 255, 225),
                            );
                        }
                    }
                }
            }
        } else {
        match &edge.animation {
            EdgeAnimation::None => {
                draw_physical_wire(&screen_pts, stroke_w, color, base_line_style, 0.0);
            }
            EdgeAnimation::MarchingAnts {
                speed,
                dash_length: _,
                gap_length: _,
                reverse,
            } => {
                let dir = if *reverse { 1.0 } else { -1.0 };
                let phase = now_sec * (*speed).max(10.0) * dir;
                draw_physical_wire(&screen_pts, stroke_w, color, BorderStyle::Dashed, phase);
            }
            EdgeAnimation::PulseParticles {
                speed,
                particle_count,
                radius,
                color: pcol,
            } => {
                draw_physical_wire(&screen_pts, stroke_w, color, base_line_style, 0.0);
                let count = (*particle_count).clamp(1, 12);
                let rate = ((*speed).max(15.0) * zoom / path_len_px).clamp(0.15, 1.8);
                let base_col = to_color32(*pcol);
                let base_r = (*radius * zoom).clamp(2.5, 8.5);
                for i in 0..count {
                    let t = (now_sec * rate + edge_phase + i as f32 / count as f32).rem_euclid(1.0);
                    if let Some((pos, _)) = sample_screen_polyline_at(&screen_pts, t) {
                        painter.circle_filled(
                            pos,
                            base_r * 1.6,
                            Color32::from_rgba_unmultiplied(base_col.r(), base_col.g(), base_col.b(), 70),
                        );
                        painter.circle_filled(pos, base_r, base_col);
                    }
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
                }
            }
            EdgeAnimation::DataPackets {
                speed,
                packet_count,
                color: pcol,
            } => {
                draw_physical_wire(&screen_pts, stroke_w, color, base_line_style, 0.0);
                let count = (*packet_count).clamp(1, 10);
                let rate = ((*speed).max(15.0) * zoom / path_len_px).clamp(0.15, 1.6);
                let base_col = to_color32(*pcol);
                let pkt_len = (10.0 * zoom).clamp(6.0, 18.0);
                let pkt_w = (4.5 * zoom).clamp(2.8, 8.0);
                for i in 0..count {
                    let t = (now_sec * rate + edge_phase + i as f32 / count as f32).rem_euclid(1.0);
                    if let Some((pos, dir)) = sample_screen_polyline_at(&screen_pts, t) {
                        let a = pos - dir * (pkt_len * 0.5);
                        let b = pos + dir * (pkt_len * 0.5);
                        painter.line_segment([a, b], Stroke::new(pkt_w, base_col));
                    }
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
                }
            }
            EdgeAnimation::NeonBeam {
                speed,
                beam_length,
                color: pcol,
            } => {
                let base_col = to_color32(*pcol);
                painter.add(Shape::line(
                    screen_pts.clone(),
                    Stroke::new(
                        stroke_w + 3.0_f32,
                        Color32::from_rgba_unmultiplied(base_col.r(), base_col.g(), base_col.b(), 55),
                    ),
                ));
                draw_stroked_polyline(
                    painter,
                    &screen_pts,
                    Stroke::new(stroke_w, base_col),
                    base_line_style,
                    0.0,
                );
                let rate = ((*speed).max(20.0) * zoom / path_len_px).clamp(0.15, 1.6);
                let head_t = (now_sec * rate + edge_phase).rem_euclid(1.0);
                let frac = (*beam_length / 260.0).clamp(0.08, 0.35);
                let mut beam_pts = Vec::with_capacity(8);
                for k in 0..=7 {
                    let u = (head_t - frac * (k as f32 / 7.0)).clamp(0.0, 1.0);
                    if let Some((p, _)) = sample_screen_polyline_at(&screen_pts, u) {
                        beam_pts.push(p);
                    }
                }
                if beam_pts.len() >= 2 {
                    painter.add(Shape::line(beam_pts, Stroke::new(stroke_w + 2.0_f32, Color32::WHITE)));
                }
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
            }
            EdgeAnimation::ErrorPacket { .. } => {
                // Match 2D: static broken red alert line (no flow movement) with gently pulsing red X at midpoint
                let pulse = 0.65 + 0.35 * (now_sec * 5.0 + edge_phase * 6.0).sin().abs();
                let err_col = Color32::from_rgba_unmultiplied(220, 38, 38, (255.0 * pulse) as u8);
                draw_stroked_polyline(
                    painter,
                    &screen_pts,
                    Stroke::new(stroke_w + 0.4, err_col),
                    base_line_style,
                    0.0,
                );
                if let Some((pos, _)) = sample_screen_polyline_at(&screen_pts, 0.5) {
                    let r = (6.0 * zoom).clamp(4.5, 10.5);
                    painter.circle_filled(
                        pos,
                        r * 1.45,
                        Color32::from_rgba_unmultiplied(220, 38, 38, (80.0 * pulse) as u8),
                    );
                    painter.circle_filled(pos, r, Color32::from_rgb(220, 38, 38));
                    painter.circle_stroke(pos, r, Stroke::new(1.2_f32, Color32::WHITE));
                    let d = r * 0.45;
                    painter.line_segment(
                        [Pos2::new(pos.x - d, pos.y - d), Pos2::new(pos.x + d, pos.y + d)],
                        Stroke::new(1.6_f32, Color32::WHITE),
                    );
                    painter.line_segment(
                        [Pos2::new(pos.x + d, pos.y - d), Pos2::new(pos.x - d, pos.y + d)],
                        Stroke::new(1.6_f32, Color32::WHITE),
                    );
                }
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
            }
            EdgeAnimation::WarningIssue {
                speed,
                packet_count,
            } => {
                let warn_col = Color32::from_rgb(245, 158, 11);
                draw_stroked_polyline(
                    painter,
                    &screen_pts,
                    Stroke::new(stroke_w, warn_col),
                    base_line_style,
                    -now_sec * 24.0,
                );
                let count = (*packet_count).clamp(1, 6);
                let rate = ((*speed).max(16.0) * zoom / path_len_px).clamp(0.15, 1.4);
                for i in 0..count {
                    let raw_t = (now_sec * rate + edge_phase + i as f32 / count as f32).rem_euclid(1.0);
                    let t = (raw_t + (raw_t * std::f32::consts::TAU * 3.0).sin() * 0.02).clamp(0.0, 1.0);
                    if let Some((pos, _)) = sample_screen_polyline_at(&screen_pts, t) {
                        let r = (6.0 * zoom).clamp(4.5, 9.5);
                        let tri = vec![
                            Pos2::new(pos.x, pos.y - r),
                            Pos2::new(pos.x + r * 0.9, pos.y + r * 0.72),
                            Pos2::new(pos.x - r * 0.9, pos.y + r * 0.72),
                        ];
                        painter.add(Shape::convex_polygon(tri, warn_col, Stroke::NONE));
                    }
                    if !matches!(edge.hit_effect, rustflow_core::NodeHitEffect::None) && raw_t < 0.36 {
                        if let Some(&impact_pos) = screen_pts.last() {
                            pending_hits.push(PendingHitEffect {
                                target_node: edge.target_node,
                                effect: edge.hit_effect,
                                color: warn_col,
                                progress: raw_t / 0.36,
                                impact_pos,
                            });
                        }
                    }
                }
            }
        }
        }

        // Arrowheads
        if !matches!(edge.arrow, EdgeArrowStyle::None) {
            if let Some((tip, prev)) = find_end_tangent(&screen_pts) {
                draw_arrowhead(painter, tip, prev, color, edge.arrow, zoom);
            }
            if matches!(edge.arrow, EdgeArrowStyle::TwoWay) {
                let rev: Vec<Pos2> = screen_pts.iter().rev().copied().collect();
                if let Some((tip, prev)) = find_end_tangent(&rev) {
                    draw_arrowhead(painter, tip, prev, color, EdgeArrowStyle::OneWay, zoom);
                }
            }
        }

        // Edge label
        if !edge.label.trim().is_empty() && app.editing_edge != Some(edge.id) {
            let ls = &edge.label_style;
            let t = ls.position.clamp(0.08, 0.92);
            if let Some((mid_s, _)) = sample_screen_polyline_at(&screen_pts, t) {
                let font_px = (ls.font_size * zoom).clamp(2.5, 96.0);
                let text_col = to_color32(ls.text_color);
                if ls.show_bg {
                    let est_w = (edge.label.chars().count() as f32) * font_px * 0.56 + 12.0;
                    let pill = EguiRect::from_center_size(mid_s, Vec2::new(est_w.max(24.0), font_px + 6.0));
                    painter.rect_filled(pill, 4.0, to_color32(ls.bg_color));
                    painter.rect_stroke(
                        pill,
                        4.0,
                        Stroke::new(0.8_f32, Color32::from_rgba_unmultiplied(color.r(), color.g(), color.b(), 140)),
                        egui::StrokeKind::Inside,
                    );
                }
                if font_px >= 5.5 {
                    painter.text(
                        mid_s,
                        Align2::CENTER_CENTER,
                        &edge.label,
                        FontId::proportional(font_px.round().clamp(6.0, 72.0)),
                        text_col,
                    );
                }
            }
        }
    }
    has_anim
}

fn color_with_opacity(c: ColorRgba, opacity: f32) -> Color32 {
    let a = (c.a * opacity).clamp(0.0, 1.0);
    to_color32(ColorRgba::new(c.r, c.g, c.b, a))
}

fn draw_status_badge_3d(painter: &Painter, pos: Pos2, effect: NodeStatusEffect, scale: f32, now_sec: f32) {
    let blink = (now_sec * 4.5).sin() * 0.5 + 0.5;
    let r = (7.5 * scale).clamp(5.0, 12.0);
    match effect {
        NodeStatusEffect::None => {}
        NodeStatusEffect::ErrorBlink => {
            let halo_a = (45.0 + 115.0 * blink) as u8;
            painter.circle_filled(pos, r * (1.2 + 0.35 * blink), Color32::from_rgba_unmultiplied(239, 68, 68, halo_a));
            painter.circle_filled(pos, r, Color32::from_rgb(220, 38, 38));
            let d = r * 0.42;
            painter.line_segment(
                [Pos2::new(pos.x - d, pos.y - d), Pos2::new(pos.x + d, pos.y + d)],
                Stroke::new(1.6_f32, Color32::WHITE),
            );
            painter.line_segment(
                [Pos2::new(pos.x + d, pos.y - d), Pos2::new(pos.x - d, pos.y + d)],
                Stroke::new(1.6_f32, Color32::WHITE),
            );
        }
        NodeStatusEffect::WarningBlink => {
            let halo_a = (45.0 + 115.0 * blink) as u8;
            painter.circle_filled(pos, r * (1.2 + 0.35 * blink), Color32::from_rgba_unmultiplied(245, 158, 11, halo_a));
            let tri = vec![
                Pos2::new(pos.x, pos.y - r * 1.05),
                Pos2::new(pos.x + r * 0.95, pos.y + r * 0.78),
                Pos2::new(pos.x - r * 0.95, pos.y + r * 0.78),
            ];
            painter.add(Shape::convex_polygon(tri, Color32::from_rgb(245, 158, 11), Stroke::NONE));
            painter.line_segment(
                [Pos2::new(pos.x, pos.y - r * 0.45), Pos2::new(pos.x, pos.y + r * 0.18)],
                Stroke::new(1.5_f32, Color32::from_rgb(24, 24, 27)),
            );
            painter.circle_filled(Pos2::new(pos.x, pos.y + r * 0.46), (r * 0.14).max(1.0), Color32::from_rgb(24, 24, 27));
        }
    }
}

#[allow(clippy::too_many_arguments)]
fn draw_node_3d(
    painter: &Painter,
    canvas_rect: EguiRect,
    app: &BohatDrawApp,
    node: &Node,
    is_selected: bool,
    is_hovered: bool,
    hovered_port: Option<(NodeId, PortId)>,
    pointer_pos: Option<Pos2>,
    now_sec: f32,
) {
    let blend = app.camera_3d.blend.clamp(0.0, 1.0);
    let footprint = node_footprint_points(node);
    let z0 = node.style.elevation_z.max(0.0) * blend;
    let h = effective_node_height_3d(node) * blend;
    let z1 = z0 + h;

    let mut bot_s = Vec::with_capacity(footprint.len());
    let mut top_s = Vec::with_capacity(footprint.len());
    for &p in &footprint {
        let Some((bp, _, _)) = project_3d(canvas_rect, app, Vec3::new(p.x, p.y, z0)) else {
            return;
        };
        let Some((tp, _, _)) = project_3d(canvas_rect, app, Vec3::new(p.x, p.y, z1)) else {
            return;
        };
        bot_s.push(bp);
        top_s.push(tp);
    }
    if top_s.len() < 3 {
        return;
    }

    let form = node_3d_form(node);
    // Color 3D objects authentically:
    // - Symbol-icon nodes use their brand accent color
    // - 2.5D Isometric models use their signature 2.5D palette when fill is default white
    let is_default_white = node.style.fill.r > 0.94 && node.style.fill.g > 0.94 && node.style.fill.b > 0.94;
    let is_default_stroke = (node.style.stroke.r - 0.82).abs() < 0.03
        && (node.style.stroke.g - 0.85).abs() < 0.03
        && (node.style.stroke.b - 0.90).abs() < 0.03;
    let base_fill = if let Some(icon) = node.icon {
        if is_default_white {
            let ac = symbol_icon_accent(icon);
            ColorRgba::new(
                ac.r() as f32 / 255.0,
                ac.g() as f32 / 255.0,
                ac.b() as f32 / 255.0,
                1.0,
            )
        } else {
            node.style.fill
        }
    } else if node.shape.is_isometric_25d() && is_default_white {
        let (r, g, b) = match node.shape {
            ShapeKind::IsoServer => (71.0, 85.0, 105.0),
            ShapeKind::IsoDatabase => (59.0, 130.0, 246.0),
            ShapeKind::IsoPlatform => (165.0, 180.0, 252.0),
            ShapeKind::IsoRouter => (14.0, 165.0, 233.0),
            ShapeKind::IsoLoadBalancer => (16.0, 185.0, 129.0),
            ShapeKind::IsoFirewall => (239.0, 68.0, 68.0),
            ShapeKind::IsoDisk => (100.0, 116.0, 139.0),
            ShapeKind::IsoLaptop => (59.0, 130.0, 246.0),
            ShapeKind::IsoCloud => (125.0, 211.0, 252.0),
            _ => (99.0, 102.0, 241.0), // IsoCube
        };
        ColorRgba::new(r / 255.0, g / 255.0, b / 255.0, node.style.fill.a)
    } else {
        node.style.fill
    };
    let stroke_col = if let Some(icon) = node.icon {
        if is_default_stroke {
            let ac = if is_default_white {
                symbol_icon_accent(icon)
            } else {
                to_color32(node.style.fill)
            };
            Color32::from_rgba_unmultiplied(
                (ac.r() as f32 * 0.62) as u8,
                (ac.g() as f32 * 0.62) as u8,
                (ac.b() as f32 * 0.62) as u8,
                (220.0 * node.style.opacity.clamp(0.08, 1.0)) as u8,
            )
        } else {
            color_with_opacity(node.style.stroke, node.style.opacity)
        }
    } else if node.shape.is_isometric_25d() && is_default_white {
        Color32::from_rgba_unmultiplied(
            (base_fill.r * 255.0 * 0.55) as u8,
            (base_fill.g * 255.0 * 0.55) as u8,
            (base_fill.b * 255.0 * 0.55) as u8,
            230,
        )
    } else {
        color_with_opacity(node.style.stroke, node.style.opacity)
    };
    let stroke_w = (node.style.stroke_width * app.bridge.viewport.zoom).clamp(0.8, 4.0);
    let is_cylinder = matches!(
        form,
        Node3DForm::Cylinder | Node3DForm::FlatDisk | Node3DForm::UserDisc | Node3DForm::ActorFigure | Node3DForm::Cloud | Node3DForm::DelayCapsule
    );
    let is_server = matches!(form, Node3DForm::ServerTower);
    let is_firewall = matches!(form, Node3DForm::FirewallWall);

    let hide_outer_shell = !node.custom_layers.is_empty() && node.image_data.is_none();

    // 1. Backface-culled shaded side faces
    let n = footprint.len();
    for i in 0..n {
        if hide_outer_shell {
            break;
        }
        let j = (i + 1) % n;
        let b0 = bot_s[i];
        let b1 = bot_s[j];
        let t1 = top_s[j];
        let t0 = top_s[i];
        if !side_quad_is_front(b0, b1, t0) {
            continue;
        }
        let a = footprint[i];
        let b = footprint[j];
        let normal = Vec3::new(b.y - a.y, -(b.x - a.x), 0.0).normalized();
        let shaded = Camera3D::shade_face(base_fill, normal);
        let side_col = color_with_opacity(shaded, node.style.opacity);
        let side_stroke = if is_cylinder {
            Stroke::NONE
        } else {
            Stroke::new(stroke_w * 0.85, stroke_col)
        };
        painter.add(Shape::convex_polygon(vec![b0, b1, t1, t0], side_col, Stroke::NONE));
        if side_stroke != Stroke::NONE {
            painter.line_segment([b0, b1], side_stroke);
            painter.line_segment([b1, t1], side_stroke);
            painter.line_segment([t1, t0], side_stroke);
            painter.line_segment([t0, b0], side_stroke);
        }

        // Server rack horizontal lines & status LEDs on front-facing side faces
        if is_server && h > 18.0 {
            let slots = 3;
            for s in 1..=slots {
                let frac = s as f32 / (slots as f32 + 1.0);
                let lp0 = Pos2::new(
                    b0.x + (t0.x - b0.x) * frac,
                    b0.y + (t0.y - b0.y) * frac,
                );
                let lp1 = Pos2::new(
                    b1.x + (t1.x - b1.x) * frac,
                    b1.y + (t1.y - b1.y) * frac,
                );
                let l_start = Pos2::new(lp0.x + (lp1.x - lp0.x) * 0.12, lp0.y + (lp1.y - lp0.y) * 0.12);
                let l_end = Pos2::new(lp0.x + (lp1.x - lp0.x) * 0.72, lp0.y + (lp1.y - lp0.y) * 0.72);
                painter.line_segment(
                    [l_start, l_end],
                    Stroke::new(1.1_f32, Color32::from_rgba_unmultiplied(15, 23, 42, 110)),
                );
                let led_p = Pos2::new(lp0.x + (lp1.x - lp0.x) * 0.85, lp0.y + (lp1.y - lp0.y) * 0.85);
                let led_col = if matches!(node.shape, ShapeKind::IsoFirewall) {
                    Color32::from_rgb(249, 115, 22)
                } else if s == 1 {
                    Color32::from_rgb(34, 197, 94)
                } else {
                    Color32::from_rgb(56, 189, 248)
                };
                painter.circle_filled(led_p, 2.2, led_col);
            }
        }

        // Firewall brick masonry mortar lines on front-facing side faces
        if is_firewall && h > 14.0 {
            let mortar = Stroke::new(1.0_f32, Color32::from_rgba_unmultiplied(255, 255, 255, 115));
            for row in 1..=3 {
                let frac = row as f32 / 4.0;
                let p0 = Pos2::new(b0.x + (t0.x - b0.x) * frac, b0.y + (t0.y - b0.y) * frac);
                let p1 = Pos2::new(b1.x + (t1.x - b1.x) * frac, b1.y + (t1.y - b1.y) * frac);
                painter.line_segment([p0, p1], mortar);
            }
        }
    }

    // Subtle horizontal disk rings for 3D cylinders (Database / Storage / Cache)
    if matches!(form, Node3DForm::Cylinder) && h > 10.0 {
        for ring_t in [0.33_f32, 0.66_f32] {
            let zr = z0 + h * ring_t;
            let mut ring_pts = Vec::with_capacity(n + 1);
            for i in 0..n {
                let j = (i + 1) % n;
                if side_quad_is_front(bot_s[i], bot_s[j], top_s[i]) {
                    if let (Some((p0, _, _)), Some((p1, _, _))) = (
                        project_3d(canvas_rect, app, Vec3::new(footprint[i].x, footprint[i].y, zr)),
                        project_3d(canvas_rect, app, Vec3::new(footprint[j].x, footprint[j].y, zr)),
                    ) {
                        ring_pts.push((p0, p1));
                    }
                }
            }
            for (p0, p1) in ring_pts {
                painter.line_segment(
                    [p0, p1],
                    Stroke::new(0.9_f32, Color32::from_rgba_unmultiplied(stroke_col.r(), stroke_col.g(), stroke_col.b(), 110)),
                );
            }
        }
    }

    // 2. Top face
    let top_shaded = Camera3D::shade_face(base_fill, Vec3::new(0.0, 0.0, 1.0));
    let top_col = color_with_opacity(top_shaded, node.style.opacity);
    let top_stroke = if is_selected {
        Stroke::new(2.2_f32, Color32::from_rgb(37, 99, 235))
    } else if is_hovered {
        Stroke::new(1.8_f32, Color32::from_rgb(59, 130, 246))
    } else {
        Stroke::new(stroke_w, stroke_col)
    };
    if !hide_outer_shell {
        painter.add(Shape::convex_polygon(top_s.clone(), top_col, top_stroke));
    }

    // Sculpted 3D cloud puffs on top for Cloud / CDN / Globe nodes
    if matches!(form, Node3DForm::Cloud) {
        let c = node_3d_body_rect(node).center();
        let w = node_3d_body_rect(node).width;
        let bh = node_3d_body_rect(node).height;
        for (ox, oy, rad_f, z_off) in [
            (-w * 0.18, -bh * 0.04, 0.24_f32, h * 0.35),
            (w * 0.18, -bh * 0.02, 0.22_f32, h * 0.30),
            (0.0, -bh * 0.08, 0.28_f32, h * 0.50),
        ] {
            if let Some((cp, _, sc)) = project_3d(canvas_rect, app, Vec3::new(c.x + ox, c.y + oy, z1 + z_off)) {
                let r = (w.min(bh) * rad_f * sc).clamp(6.0, 34.0);
                painter.circle_filled(cp, r, top_col);
                painter.circle_stroke(cp, r, Stroke::new(0.8_f32, Color32::from_rgba_unmultiplied(stroke_col.r(), stroke_col.g(), stroke_col.b(), 110)));
            }
        }
    }

    // 3D shape-specific structural details for 2.5D Isometric, UML, BPMN, Flowchart & Wireframe shapes
    let b = node.bounds;
    match node.shape {
        ShapeKind::IsoLaptop => {
            // Standing angled 3D laptop screen rising from back edge of the keyboard base
            let lb = node_3d_body_rect(node);
            let sx0 = lb.x + lb.width * 0.10;
            let sx1 = lb.right() - lb.width * 0.10;
            let sy_base = lb.y + lb.height * 0.18;
            let sy_top = lb.y - lb.height * 0.06;
            let sh = (lb.height * 0.68).clamp(24.0, 56.0) * blend;
            if let (Some((p0, _, _)), Some((p1, _, _)), Some((p2, _, _)), Some((p3, _, _))) = (
                project_3d(canvas_rect, app, Vec3::new(sx0, sy_base, z1)),
                project_3d(canvas_rect, app, Vec3::new(sx1, sy_base, z1)),
                project_3d(canvas_rect, app, Vec3::new(sx1, sy_top, z1 + sh)),
                project_3d(canvas_rect, app, Vec3::new(sx0, sy_top, z1 + sh)),
            ) {
                painter.add(Shape::convex_polygon(
                    vec![p0, p1, p2, p3],
                    Color32::from_rgb(30, 41, 59),
                    Stroke::new(1.4_f32, stroke_col),
                ));
                let inset = |a: Pos2, c: Pos2| Pos2::new(a.x + (c.x - a.x) * 0.10, a.y + (c.y - a.y) * 0.10);
                let sc = Pos2::new((p0.x + p1.x + p2.x + p3.x) * 0.25, (p0.y + p1.y + p2.y + p3.y) * 0.25);
                painter.add(Shape::convex_polygon(
                    vec![inset(p0, sc), inset(p1, sc), inset(p2, sc), inset(p3, sc)],
                    Color32::from_rgb(56, 189, 248),
                    Stroke::NONE,
                ));
            }
        }
        ShapeKind::Actor => {
            // Standing 3D humanoid figure (torso + head sphere) rising above the circular pedestal
            let c = b.center();
            let fig_h = (b.height * 0.55).clamp(22.0, 48.0) * blend;
            if let (Some((base_p, _, sc)), Some((sh_p, _, _)), Some((hd_p, _, _))) = (
                project_3d(canvas_rect, app, Vec3::new(c.x, c.y, z1)),
                project_3d(canvas_rect, app, Vec3::new(c.x, c.y, z1 + fig_h * 0.62)),
                project_3d(canvas_rect, app, Vec3::new(c.x, c.y, z1 + fig_h)),
            ) {
                let fig_unit = (fig_h / 44.0).max(0.4) * sc;
                let torso_w = (12.0 * fig_unit).max(1.5);
                let head_r = (8.0 * fig_unit).max(1.2);
                let body_col = color_with_opacity(Camera3D::shade_face(base_fill, Vec3::new(0.0, -0.4, 0.9)), node.style.opacity);
                painter.add(Shape::convex_polygon(
                    vec![
                        Pos2::new(base_p.x - torso_w * 0.75, base_p.y),
                        Pos2::new(base_p.x + torso_w * 0.75, base_p.y),
                        Pos2::new(sh_p.x + torso_w * 0.45, sh_p.y),
                        Pos2::new(sh_p.x - torso_w * 0.45, sh_p.y),
                    ],
                    body_col,
                    Stroke::new(1.1_f32, stroke_col),
                ));
                painter.circle_filled(hd_p, head_r, top_col);
                painter.circle_stroke(hd_p, head_r, Stroke::new(1.1_f32, stroke_col));
            }
        }
        ShapeKind::Package => {
            // Raised 3D UML folder tab on top-left
            let tx1 = b.x + b.width * 0.42;
            let ty1 = b.y + b.height * 0.22;
            let th = 7.0 * blend;
            if let (Some((p0, _, _)), Some((p1, _, _)), Some((p2, _, _)), Some((p3, _, _))) = (
                project_3d(canvas_rect, app, Vec3::new(b.x, b.y, z1 + th)),
                project_3d(canvas_rect, app, Vec3::new(tx1, b.y, z1 + th)),
                project_3d(canvas_rect, app, Vec3::new(tx1, ty1, z1 + th)),
                project_3d(canvas_rect, app, Vec3::new(b.x, ty1, z1 + th)),
            ) {
                painter.add(Shape::convex_polygon(vec![p0, p1, p2, p3], top_col, Stroke::new(1.1_f32, stroke_col)));
            }
        }
        ShapeKind::Component => {
            // Two protruding 3D UML component side tabs on the left edge
            for frac in [0.28_f32, 0.62_f32] {
                let ty0 = b.y + b.height * frac;
                let ty1 = ty0 + b.height * 0.16;
                let tx0 = b.x - 8.0;
                let tx1 = b.x + 8.0;
                if let (Some((p0, _, _)), Some((p1, _, _)), Some((p2, _, _)), Some((p3, _, _))) = (
                    project_3d(canvas_rect, app, Vec3::new(tx0, ty0, z1 + 3.0 * blend)),
                    project_3d(canvas_rect, app, Vec3::new(tx1, ty0, z1 + 3.0 * blend)),
                    project_3d(canvas_rect, app, Vec3::new(tx1, ty1, z1 + 3.0 * blend)),
                    project_3d(canvas_rect, app, Vec3::new(tx0, ty1, z1 + 3.0 * blend)),
                ) {
                    painter.add(Shape::convex_polygon(vec![p0, p1, p2, p3], top_col, Stroke::new(1.1_f32, stroke_col)));
                }
            }
        }
        ShapeKind::Note | ShapeKind::Document => {
            // Crisp dog-eared folded corner crease on top-right
            let fold = (b.width.min(b.height) * 0.24).clamp(10.0, 24.0);
            if let (Some((p0, _, _)), Some((p1, _, _)), Some((p2, _, _))) = (
                project_3d(canvas_rect, app, Vec3::new(b.right() - fold, b.y, z1)),
                project_3d(canvas_rect, app, Vec3::new(b.right(), b.y + fold, z1)),
                project_3d(canvas_rect, app, Vec3::new(b.right() - fold, b.y + fold, z1)),
            ) {
                let fold_col = color_with_opacity(Camera3D::shade_face(base_fill, Vec3::new(0.4, 0.4, 0.5)), node.style.opacity);
                painter.add(Shape::convex_polygon(vec![p0, p1, p2], fold_col, Stroke::new(1.0_f32, stroke_col)));
            }
        }
        ShapeKind::GatewayXor | ShapeKind::GatewayParallel => {
            let c = b.center();
            if let Some((cp, _, sc)) = project_3d(canvas_rect, app, Vec3::new(c.x, c.y, z1)) {
                let r = (b.width.min(b.height) * 0.22 * sc).clamp(6.0, 18.0);
                let gst = Stroke::new((2.2 * sc).clamp(1.4, 3.5), stroke_col);
                if matches!(node.shape, ShapeKind::GatewayXor) {
                    painter.line_segment([Pos2::new(cp.x - r, cp.y - r), Pos2::new(cp.x + r, cp.y + r)], gst);
                    painter.line_segment([Pos2::new(cp.x + r, cp.y - r), Pos2::new(cp.x - r, cp.y + r)], gst);
                } else {
                    painter.line_segment([Pos2::new(cp.x - r, cp.y), Pos2::new(cp.x + r, cp.y)], gst);
                    painter.line_segment([Pos2::new(cp.x, cp.y - r), Pos2::new(cp.x, cp.y + r)], gst);
                }
            }
        }
        ShapeKind::TimerEvent => {
            let c = b.center();
            if let Some((cp, _, sc)) = project_3d(canvas_rect, app, Vec3::new(c.x, c.y, z1)) {
                let r = (b.width.min(b.height) * 0.30 * sc).clamp(7.0, 22.0);
                painter.circle_stroke(cp, r, Stroke::new(1.2_f32, stroke_col));
                painter.line_segment([cp, Pos2::new(cp.x, cp.y - r * 0.65)], Stroke::new(1.5_f32, stroke_col));
                painter.line_segment([cp, Pos2::new(cp.x + r * 0.50, cp.y + r * 0.20)], Stroke::new(1.3_f32, stroke_col));
            }
        }
        ShapeKind::IsoDisk | ShapeKind::Interface => {
            let br = node_3d_body_rect(node);
            let c = br.center();
            if let Some((cp, _, sc)) = project_3d(canvas_rect, app, Vec3::new(c.x, c.y, z1)) {
                let r = (br.width.min(br.height) * 0.18 * sc).clamp(4.0, 16.0);
                let col = if matches!(node.shape, ShapeKind::IsoDisk) { Color32::WHITE } else { stroke_col };
                painter.circle_stroke(cp, r, Stroke::new(1.5_f32, col));
                if matches!(node.shape, ShapeKind::IsoDisk) {
                    painter.circle_filled(cp, (r * 0.35).max(1.8), col);
                }
            }
        }
        ShapeKind::IsoRouter | ShapeKind::IsoLoadBalancer => {
            let br = node_3d_body_rect(node);
            let c = br.center();
            if let Some((cp, _, sc)) = project_3d(canvas_rect, app, Vec3::new(c.x, c.y, z1)) {
                let r = (br.width.min(br.height) * 0.25 * sc).clamp(6.0, 18.0);
                let ast = Stroke::new(1.8_f32, Color32::WHITE);
                painter.line_segment([Pos2::new(cp.x - r, cp.y), Pos2::new(cp.x + r, cp.y)], ast);
                painter.line_segment([Pos2::new(cp.x, cp.y - r * 0.7), Pos2::new(cp.x, cp.y + r * 0.7)], ast);
            }
            if matches!(node.shape, ShapeKind::IsoRouter) {
                let ant_h = 20.0 * blend;
                for ox in [-br.width * 0.24, br.width * 0.24] {
                    let ay = br.y + br.height * 0.22;
                    if let (Some((p0, _, _)), Some((p1, _, _))) = (
                        project_3d(canvas_rect, app, Vec3::new(c.x + ox, ay, z1)),
                        project_3d(canvas_rect, app, Vec3::new(c.x + ox, ay, z1 + ant_h)),
                    ) {
                        painter.line_segment([p0, p1], Stroke::new(1.8_f32, Color32::from_rgb(30, 41, 59)));
                        painter.circle_filled(p1, 2.2, Color32::from_rgb(56, 189, 248));
                    }
                }
            }
        }
        ShapeKind::BrowserWindow => {
            // Top chrome bar + 3 dots on top face
            let bar_y = b.y + (b.height * 0.20).clamp(12.0, 22.0);
            if let (Some((p0, _, _)), Some((p1, _, _))) = (
                project_3d(canvas_rect, app, Vec3::new(b.x + 6.0, bar_y, z1)),
                project_3d(canvas_rect, app, Vec3::new(b.right() - 6.0, bar_y, z1)),
            ) {
                painter.line_segment([p0, p1], Stroke::new(1.0_f32, stroke_col));
            }
            for (idx, col) in [
                Color32::from_rgb(239, 68, 68),
                Color32::from_rgb(245, 158, 11),
                Color32::from_rgb(34, 197, 94),
            ]
            .into_iter()
            .enumerate()
            {
                if let Some((dp, _, sc)) = project_3d(
                    canvas_rect,
                    app,
                    Vec3::new(b.x + 14.0 + idx as f32 * 10.0, b.y + 8.0, z1),
                ) {
                    painter.circle_filled(dp, (2.4 * sc).clamp(1.5, 4.0), col);
                }
            }
        }
        ShapeKind::Subprocess => {
            for dx in [b.width * 0.12, b.width * 0.88] {
                if let (Some((p0, _, _)), Some((p1, _, _))) = (
                    project_3d(canvas_rect, app, Vec3::new(b.x + dx, b.y, z1)),
                    project_3d(canvas_rect, app, Vec3::new(b.x + dx, b.bottom(), z1)),
                ) {
                    painter.line_segment([p0, p1], Stroke::new(1.1_f32, stroke_col));
                }
            }
        }
        _ => {}
    }

    // 2b. Uploaded image texture projected cleanly onto the 3D top face (ImageNode or Custom Image Symbol)
    if let Some(tex) = app.image_textures.get(&node.id) {
        let b = node.bounds;
        let pad_x = (b.width * 0.04).clamp(2.0, 8.0);
        let pad_y = (b.height * 0.04).clamp(2.0, 8.0);
        if let (Some((p_tl, _, _)), Some((p_tr, _, _)), Some((p_br, _, _)), Some((p_bl, _, _))) = (
            project_3d(canvas_rect, app, Vec3::new(b.x + pad_x, b.y + pad_y, z1 + 0.5)),
            project_3d(canvas_rect, app, Vec3::new(b.right() - pad_x, b.y + pad_y, z1 + 0.5)),
            project_3d(canvas_rect, app, Vec3::new(b.right() - pad_x, b.bottom() - pad_y, z1 + 0.5)),
            project_3d(canvas_rect, app, Vec3::new(b.x + pad_x, b.bottom() - pad_y, z1 + 0.5)),
        ) {
            let mut mesh = egui::Mesh::with_texture(tex.id());
            mesh.vertices.push(egui::epaint::Vertex { pos: p_tl, uv: Pos2::new(0.0, 0.0), color: Color32::WHITE });
            mesh.vertices.push(egui::epaint::Vertex { pos: p_tr, uv: Pos2::new(1.0, 0.0), color: Color32::WHITE });
            mesh.vertices.push(egui::epaint::Vertex { pos: p_br, uv: Pos2::new(1.0, 1.0), color: Color32::WHITE });
            mesh.vertices.push(egui::epaint::Vertex { pos: p_bl, uv: Pos2::new(0.0, 1.0), color: Color32::WHITE });
            mesh.add_triangle(0, 1, 2);
            mesh.add_triangle(0, 2, 3);
            painter.add(Shape::mesh(mesh));
        }
    }

    // 2c. Custom multi-layer symbols extruded as stacked 3D prisms on top of the node
    let base_h_unblended = effective_node_height_3d(node);
    if !node.custom_layers.is_empty() {
        let b = node.bounds;
        for layer in &node.custom_layers {
            let lr = rustflow_core::Rect::new(
                b.x + layer.x * b.width,
                b.y + layer.y * b.height,
                (layer.w * b.width).max(4.0),
                (layer.h * b.height).max(4.0),
            );
            let lz0 = z0 + layer.z_offset * blend;
            let lh = effective_layer_depth_3d(layer, base_h_unblended) * blend;
            let lz1 = lz0 + lh;
            let l_foot = shape_footprint_points(&layer.shape, lr);
            let mut l_bot = Vec::with_capacity(l_foot.len());
            let mut l_top = Vec::with_capacity(l_foot.len());
            let mut ok = true;
            for &p in &l_foot {
                if let (Some((bp, _, _)), Some((tp, _, _))) = (
                    project_3d(canvas_rect, app, Vec3::new(p.x, p.y, lz0)),
                    project_3d(canvas_rect, app, Vec3::new(p.x, p.y, lz1)),
                ) {
                    l_bot.push(bp);
                    l_top.push(tp);
                } else {
                    ok = false;
                    break;
                }
            }
            if !ok || l_top.len() < 3 {
                continue;
            }
            let l_stroke_w = (if layer.stroke_width > 0.1 { layer.stroke_width } else { 1.4 } * app.bridge.viewport.zoom).clamp(0.8, 3.5);
            let l_stroke_c = color_with_opacity(layer.stroke, node.style.opacity);
            let ln = l_foot.len();
            for i in 0..ln {
                let j = (i + 1) % ln;
                if !side_quad_is_front(l_bot[i], l_bot[j], l_top[i]) {
                    continue;
                }
                let a = l_foot[i];
                let bp = l_foot[j];
                let normal = Vec3::new(bp.y - a.y, -(bp.x - a.x), 0.0).normalized();
                let shaded = Camera3D::shade_face(layer.fill, normal);
                let side_col = color_with_opacity(shaded, node.style.opacity);
                let lb0 = l_bot[i];
                let lb1 = l_bot[j];
                let lt1 = l_top[j];
                let lt0 = l_top[i];
                let ls = Stroke::new(l_stroke_w * 0.75, l_stroke_c);
                painter.add(Shape::convex_polygon(
                    vec![lb0, lb1, lt1, lt0],
                    side_col,
                    Stroke::NONE,
                ));
                painter.line_segment([lb0, lb1], ls);
                painter.line_segment([lb1, lt1], ls);
                painter.line_segment([lt1, lt0], ls);
                painter.line_segment([lt0, lb0], ls);
            }
            let top_shaded = Camera3D::shade_face(layer.fill, Vec3::new(0.0, 0.0, 1.0));
            let top_col = color_with_opacity(top_shaded, node.style.opacity);
            painter.add(Shape::convex_polygon(l_top, top_col, Stroke::new(l_stroke_w, l_stroke_c)));
        }
    }

    // Selection glow ring at the true top z (accounting for extruded custom layers)
    let z_top_true = z0 + effective_node_top_height_3d(node) * blend;
    if is_selected {
        let mut glow_ring = if (z_top_true - z1).abs() > 0.25 {
            let mut pts = Vec::with_capacity(footprint.len() + 1);
            for &p in &footprint {
                if let Some((sp, _, _)) = project_3d(canvas_rect, app, Vec3::new(p.x, p.y, z_top_true)) {
                    pts.push(sp);
                }
            }
            pts
        } else {
            top_s.clone()
        };
        if glow_ring.len() >= 3 {
            glow_ring.push(glow_ring[0]);
            painter.add(Shape::line(
                glow_ring,
                Stroke::new(4.0_f32, Color32::from_rgba_unmultiplied(59, 130, 246, 75)),
            ));
        }
    }

    // 3. Top-face glyph (directly on the 3D symbol with NO square badge), title below, and status badge
    let body_rect = node_3d_body_rect(node);
    let body_c = body_rect.center();
    if let Some((top_c, _, scale)) = project_3d(canvas_rect, app, Vec3::new(body_c.x, body_c.y, z1)) {
        let font_size = (node.text_style.font_size * scale).clamp(2.5, 96.0);
        let text_col = to_color32(node.text_style.color);
        let editing_title = app.editing_node == Some(node.id) && !app.editing_focus_body;

        let title_align = match node.text_style.position {
            rustflow_core::NodeTextPosition::Left => Align2::RIGHT_CENTER,
            rustflow_core::NodeTextPosition::Right => Align2::LEFT_CENTER,
            _ => Align2::CENTER_CENTER,
        };
        if let Some(icon) = node.icon {
            // Draw only the crisp white vector glyph directly onto the 3D symbol's top face (no square badge)
            let glyph_sz = (body_rect.width.min(body_rect.height) * 0.68 * scale).clamp(14.0, 88.0);
            let glyph_rect = EguiRect::from_center_size(top_c, Vec2::splat(glyph_sz));
            draw_symbol_icon_glyph(painter, glyph_rect, icon);

            if !editing_title && !node.title.trim().is_empty() {
                if let Some((tpos, fsz)) = node_title_screen_pos_3d(canvas_rect, app, node) {
                    if fsz >= 5.5 {
                        painter.text(
                            tpos,
                            title_align,
                            &node.title,
                            FontId::proportional(fsz.round().clamp(6.0, 72.0)),
                            text_col,
                        );
                    } else if fsz >= 1.6 {
                        let w = (node.title.chars().count() as f32 * fsz * 0.52).clamp(4.0, (body_rect.width * scale * 0.85).max(8.0));
                        let h = (fsz * 0.62).clamp(1.6, 3.6);
                        let sc = Color32::from_rgba_unmultiplied(text_col.r(), text_col.g(), text_col.b(), 110);
                        painter.rect_filled(EguiRect::from_center_size(tpos, Vec2::new(w, h)), 2.0, sc);
                    }
                }
            }
            if !matches!(node.style.status_effect, NodeStatusEffect::None) {
                if let Some((_, corner, _)) = node_top_screen_bounds_3d(canvas_rect, app, node) {
                    draw_status_badge_3d(painter, corner, node.style.status_effect, scale, now_sec);
                }
            }
        } else if node.shape.is_isometric_25d() && !matches!(node.shape, ShapeKind::IsoPlatform) {
            if !editing_title && !node.title.trim().is_empty() {
                if let Some((tpos, fsz)) = node_title_screen_pos_3d(canvas_rect, app, node) {
                    if fsz >= 5.5 {
                        painter.text(
                            tpos,
                            title_align,
                            &node.title,
                            FontId::proportional(fsz.round().clamp(6.0, 72.0)),
                            text_col,
                        );
                    } else if fsz >= 1.6 {
                        let w = (node.title.chars().count() as f32 * fsz * 0.52).clamp(4.0, (body_rect.width * scale * 0.85).max(8.0));
                        let h = (fsz * 0.62).clamp(1.6, 3.6);
                        let sc = Color32::from_rgba_unmultiplied(text_col.r(), text_col.g(), text_col.b(), 110);
                        painter.rect_filled(EguiRect::from_center_size(tpos, Vec2::new(w, h)), 2.0, sc);
                    }
                }
            }
            if !matches!(node.style.status_effect, NodeStatusEffect::None) {
                if let Some((_, corner, _)) = node_top_screen_bounds_3d(canvas_rect, app, node) {
                    draw_status_badge_3d(painter, corner, node.style.status_effect, scale, now_sec);
                }
            }
        } else {
            let has_body = node_supports_body(&node.shape) && !node.body.trim().is_empty();
            if !editing_title && !node.title.trim().is_empty() {
                let (base_tpos, fsz) = node_title_screen_pos_3d(canvas_rect, app, node)
                    .unwrap_or((top_c, font_size));
                if fsz >= 5.5 {
                    let title_pos = if has_body && matches!(node.text_style.position, rustflow_core::NodeTextPosition::Auto) {
                        Pos2::new(base_tpos.x, base_tpos.y - fsz * 0.55)
                    } else {
                        base_tpos
                    };
                    painter.text(
                        title_pos,
                        title_align,
                        &node.title,
                        FontId::proportional(fsz.round().clamp(6.0, 72.0)),
                        text_col,
                    );
                } else if fsz >= 1.6 {
                    let w = (node.title.chars().count() as f32 * fsz * 0.52).clamp(4.0, (body_rect.width * scale * 0.85).max(8.0));
                    let h = (fsz * 0.62).clamp(1.6, 3.6);
                    let sc = Color32::from_rgba_unmultiplied(text_col.r(), text_col.g(), text_col.b(), 110);
                    painter.rect_filled(EguiRect::from_center_size(base_tpos, Vec2::new(w, h)), 2.0, sc);
                }
            }
            if has_body {
                let raw_body_fsz = font_size * 0.80;
                if raw_body_fsz >= 6.0 {
                    let body_fsz = raw_body_fsz.round().clamp(6.0, 72.0);
                    let first_line = node.body.lines().next().unwrap_or("");
                    painter.text(
                        Pos2::new(top_c.x, top_c.y + font_size * 0.65),
                        Align2::CENTER_CENTER,
                        first_line,
                        FontId::proportional(body_fsz),
                        Color32::from_rgba_unmultiplied(text_col.r(), text_col.g(), text_col.b(), 195),
                    );
                }
            }
            if !matches!(node.style.status_effect, NodeStatusEffect::None) {
                let badge_pos = top_s
                    .iter()
                    .copied()
                    .max_by(|a, b| (a.x - a.y).total_cmp(&(b.x - b.y)))
                    .unwrap_or(top_c);
                draw_status_badge_3d(painter, badge_pos, node.style.status_effect, scale, now_sec);
            }
        }

        // 4. Cyan vertical Z-Elevation handle for selected node
        if is_selected {
            if let Some(handle_pos) = node_z_handle_screen_pos(canvas_rect, app, node) {
                let cyan = Color32::from_rgb(6, 182, 212);
                let cyan_dark = Color32::from_rgb(14, 116, 144);
                let is_dragging_this = app
                    .dragging_z_node
                    .is_some_and(|(id, _, _)| id == node.id);
                let is_hovering_handle = pointer_pos.is_some_and(|p| p.distance(handle_pos) <= 13.0);

                let stem_base = project_3d(canvas_rect, app, Vec3::new(body_c.x, body_c.y, z_top_true))
                    .map(|(p, _, _)| p)
                    .unwrap_or(top_c);
                painter.line_segment([stem_base, handle_pos], Stroke::new(2.0_f32, cyan));
                let r = if is_dragging_this || is_hovering_handle {
                    10.5_f32
                } else {
                    8.5_f32
                };
                painter.circle_filled(handle_pos, r, cyan);
                painter.circle_stroke(handle_pos, r, Stroke::new(1.5_f32, Color32::WHITE));
                // Up/Down chevron inside handle
                painter.line_segment(
                    [Pos2::new(handle_pos.x, handle_pos.y - 4.2), Pos2::new(handle_pos.x, handle_pos.y + 4.2)],
                    Stroke::new(1.5_f32, Color32::WHITE),
                );
                painter.line_segment(
                    [Pos2::new(handle_pos.x - 2.6, handle_pos.y - 1.8), Pos2::new(handle_pos.x, handle_pos.y - 4.4)],
                    Stroke::new(1.4_f32, Color32::WHITE),
                );
                painter.line_segment(
                    [Pos2::new(handle_pos.x + 2.6, handle_pos.y - 1.8), Pos2::new(handle_pos.x, handle_pos.y - 4.4)],
                    Stroke::new(1.4_f32, Color32::WHITE),
                );
                painter.line_segment(
                    [Pos2::new(handle_pos.x - 2.6, handle_pos.y + 1.8), Pos2::new(handle_pos.x, handle_pos.y + 4.4)],
                    Stroke::new(1.4_f32, Color32::WHITE),
                );
                painter.line_segment(
                    [Pos2::new(handle_pos.x + 2.6, handle_pos.y + 1.8), Pos2::new(handle_pos.x, handle_pos.y + 4.4)],
                    Stroke::new(1.4_f32, Color32::WHITE),
                );

                if is_dragging_this || is_hovering_handle {
                    let pill_txt = format!("Z: +{:.0}px", node.style.elevation_z);
                    let pill_rect = EguiRect::from_center_size(
                        Pos2::new(handle_pos.x, handle_pos.y - 20.0),
                        Vec2::new(72.0, 18.0),
                    );
                    painter.rect_filled(pill_rect, 6.0, cyan_dark);
                    painter.rect_stroke(
                        pill_rect,
                        6.0,
                        Stroke::new(1.0_f32, Color32::WHITE),
                        egui::StrokeKind::Inside,
                    );
                    painter.text(
                        pill_rect.center(),
                        Align2::CENTER_CENTER,
                        pill_txt,
                        FontId::proportional(10.0),
                        Color32::WHITE,
                    );
                }
            }
        }
    }

    // 5. Projected outward port handles when hovered, selected, or connecting (touch-friendly sizing)
    let is_touch_ui = canvas_rect.width() <= 900.0;
    if is_hovered || is_selected || app.connecting_from.is_some() {
        let r_idle = if is_touch_ui { 7.0_f32 } else { 4.2_f32 };
        let r_hot = if is_touch_ui { 9.0_f32 } else { 5.8_f32 };
        for port in &node.ports {
            if let Some((edge_s, handle_s)) = port_handle_screen_pos_3d(canvas_rect, app, node, port) {
                let is_hp = hovered_port == Some((node.id, port.id))
                    || app.connecting_from == Some((node.id, port.id));
                let pcol = if is_hp {
                    Color32::from_rgb(16, 185, 129)
                } else {
                    Color32::from_rgb(16, 185, 129)
                };
                painter.line_segment(
                    [edge_s, handle_s],
                    Stroke::new(if is_touch_ui { 1.6_f32 } else { 1.2_f32 }, Color32::from_rgba_unmultiplied(pcol.r(), pcol.g(), pcol.b(), 175)),
                );
                if is_hp {
                    painter.circle_filled(handle_s, r_hot + 3.5, Color32::from_rgba_unmultiplied(16, 185, 129, 75));
                    painter.circle_filled(handle_s, r_hot, pcol);
                    painter.circle_stroke(handle_s, r_hot, Stroke::new(1.8_f32, Color32::WHITE));
                } else {
                    if is_touch_ui {
                        painter.circle_filled(handle_s, r_idle + 2.5, Color32::from_rgba_unmultiplied(16, 185, 129, 45));
                    }
                    painter.circle_filled(handle_s, r_idle, Color32::from_rgba_unmultiplied(236, 253, 245, 248));
                    painter.circle_stroke(handle_s, r_idle, Stroke::new(if is_touch_ui { 1.8_f32 } else { 1.3_f32 }, pcol));
                }
            }
        }
    }
}

#[allow(clippy::too_many_arguments)]
pub(super) fn draw_scene_3d(
    painter: &Painter,
    canvas_rect: EguiRect,
    app: &BohatDrawApp,
    hovered_node: Option<NodeId>,
    hovered_port: Option<(NodeId, PortId)>,
    pointer_pos: Option<Pos2>,
    now_sec: f32,
    pending_hits: &mut Vec<PendingHitEffect>,
) -> bool {
    let mut has_visible_anim = false;

    // 1. 3D perspective ground grid on z = 0
    if app.show_grid {
        draw_ground_grid_3d(painter, canvas_rect, app);
    }

    // 2. Ground shadows & vertical drop-pins
    draw_ground_shadows_and_pins(painter, canvas_rect, app);

    // 3. Depth-sorted sections first (ground platforms)
    let blend = app.camera_3d.blend;
    let mut sections: Vec<(usize, f32, i32, NodeId)> = Vec::new();
    let mut regulars: Vec<(usize, f32, i32, NodeId)> = Vec::new();
    for (idx, node) in app.bridge.scene.nodes().iter().enumerate() {
        if !node.visible {
            continue;
        }
        if node.style.border_anim
            || !matches!(node.style.status_effect, NodeStatusEffect::None)
        {
            has_visible_anim = true;
        }
        let c = node.bounds.center();
        let z_mid = (node.style.elevation_z + effective_node_height_3d(node) * 0.5) * blend;
        let depth = project_3d(canvas_rect, app, Vec3::new(c.x, c.y, z_mid))
            .map(|(_, d, _)| d)
            .unwrap_or(-1e6);
        if node.is_section || matches!(node.shape, ShapeKind::Section) {
            sections.push((idx, depth, node.z_index, node.id));
        } else {
            regulars.push((idx, depth, node.z_index, node.id));
        }
    }
    let cmp_back_to_front = |a: &(usize, f32, i32, NodeId), b: &(usize, f32, i32, NodeId)| {
        a.1.total_cmp(&b.1)
            .then_with(|| a.2.cmp(&b.2))
            .then_with(|| a.3.cmp(&b.3))
    };
    sections.sort_by(cmp_back_to_front);
    regulars.sort_by(cmp_back_to_front);

    for &(idx, _, _, nid) in &sections {
        let node = &app.bridge.scene.nodes()[idx];
        let is_selected = app.bridge.selection.selected_nodes.contains(&nid);
        let is_hovered = hovered_node == Some(nid);
        draw_node_3d(
            painter,
            canvas_rect,
            app,
            node,
            is_selected,
            is_hovered,
            hovered_port,
            pointer_pos,
            now_sec,
        );
    }

    // 4. 3D arched edges
    if draw_edges_3d(painter, canvas_rect, app, now_sec, pending_hits) {
        has_visible_anim = true;
    }

    // 5. Depth-sorted regular 3D nodes back-to-front
    for &(idx, _, _, nid) in &regulars {
        let node = &app.bridge.scene.nodes()[idx];
        let is_selected = app.bridge.selection.selected_nodes.contains(&nid);
        let is_hovered = hovered_node == Some(nid);
        draw_node_3d(
            painter,
            canvas_rect,
            app,
            node,
            is_selected,
            is_hovered,
            hovered_port,
            pointer_pos,
            now_sec,
        );
    }

    has_visible_anim
}

pub(super) fn draw_3d_gizmo(ui: &mut egui::Ui, canvas_rect: EguiRect, app: &mut BohatDrawApp) {
    if canvas_rect.width() < 260.0 || canvas_rect.height() < 180.0 {
        return;
    }
    let panel_w = 188.0_f32;
    let pos = Pos2::new(canvas_rect.max.x - panel_w - 12.0, canvas_rect.min.y + 12.0);
    let is_dark = matches!(app.theme_mode, ThemeMode::Dark);
    let bg = if is_dark {
        Color32::from_rgba_unmultiplied(24, 28, 38, 224)
    } else {
        Color32::from_rgba_unmultiplied(248, 250, 252, 232)
    };
    let border = if is_dark {
        Color32::from_rgba_unmultiplied(100, 116, 139, 140)
    } else {
        Color32::from_rgba_unmultiplied(148, 163, 184, 170)
    };

    egui::Area::new(egui::Id::new("canvas_3d_gizmo_overlay"))
        .order(egui::Order::Foreground)
        .fixed_pos(pos)
        .show(ui.ctx(), |ui| {
            egui::Frame::new()
                .fill(bg)
                .stroke(Stroke::new(1.0_f32, border))
                .corner_radius(8.0)
                .inner_margin(egui::Margin::same(6))
                .show(ui, |ui| {
                    ui.set_width(panel_w - 12.0);
                    ui.horizontal(|ui| {
                        // Axis tripod (44x44)
                        let (tripod_rect, _) =
                            ui.allocate_exact_size(Vec2::splat(44.0), egui::Sense::hover());
                        let p = ui.painter();
                        let origin = tripod_rect.center();
                        let eyaw = app.camera_3d.effective_yaw();
                        let epitch = app.camera_3d.effective_pitch();
                        let (sy, cy) = eyaw.sin_cos();
                        let (sp, cp) = epitch.sin_cos();

                        let mut axes = [
                            ("X", Vec3::new(1.0, 0.0, 0.0), Color32::from_rgb(239, 68, 68)),
                            ("Y", Vec3::new(0.0, 1.0, 0.0), Color32::from_rgb(34, 197, 94)),
                            ("Z", Vec3::new(0.0, 0.0, 1.0), Color32::from_rgb(59, 130, 246)),
                        ]
                        .map(|(lbl, v, col)| {
                            let rx = v.x * cy - v.y * sy;
                            let ry = v.x * sy + v.y * cy;
                            let rz = v.z;
                            let cam_x = rx;
                            let cam_y = ry * cp - rz * sp;
                            let cam_z = ry * sp + rz * cp;
                            (lbl, cam_x, cam_y, cam_z, col)
                        });
                        axes.sort_by(|a, b| a.3.total_cmp(&b.3));
                        let len = 16.0_f32;
                        for (lbl, cx, cy_a, _, col) in axes {
                            let tip = Pos2::new(origin.x + cx * len, origin.y + cy_a * len);
                            p.line_segment([origin, tip], Stroke::new(2.0_f32, col));
                            p.circle_filled(tip, 2.2, col);
                            let lbl_pos = Pos2::new(origin.x + cx * (len + 6.5), origin.y + cy_a * (len + 6.5));
                            p.text(lbl_pos, Align2::CENTER_CENTER, lbl, FontId::proportional(9.0), col);
                        }
                        p.circle_filled(origin, 2.2, Color32::from_rgb(148, 163, 184));

                        ui.vertical(|ui| {
                            ui.label(
                                egui::RichText::new("3D View • RMB Orbit")
                                    .size(9.5)
                                    .strong()
                                    .color(if is_dark {
                                        Color32::from_rgb(203, 213, 225)
                                    } else {
                                        Color32::from_rgb(51, 65, 85)
                                    }),
                            );
                            ui.add_space(2.0);
                            ui.horizontal_wrapped(|ui| {
                                ui.spacing_mut().item_spacing = Vec2::new(3.0, 3.0);
                                let pill = |ui: &mut egui::Ui, lbl: &str, active: bool| -> bool {
                                    let fill = if active {
                                        Color32::from_rgb(37, 99, 235)
                                    } else if is_dark {
                                        Color32::from_rgb(51, 65, 85)
                                    } else {
                                        Color32::from_rgb(226, 232, 240)
                                    };
                                    let fg = if active || is_dark {
                                        Color32::WHITE
                                    } else {
                                        Color32::from_rgb(30, 41, 59)
                                    };
                                    ui.add(
                                        egui::Button::new(egui::RichText::new(lbl).size(9.5).color(fg))
                                            .fill(fill)
                                            .corner_radius(4.0)
                                            .min_size(Vec2::new(26.0, 17.0)),
                                    )
                                    .clicked()
                                };
                                if pill(ui, "2D", !app.camera_3d.enabled) {
                                    app.camera_3d.enabled = false;
                                }
                                let is_iso = app.camera_3d.enabled
                                    && app.camera_3d.projection == ProjectionMode::Orthographic;
                                if pill(ui, "Iso", is_iso) {
                                    app.camera_3d.reset_isometric();
                                }
                                let is_persp = app.camera_3d.enabled
                                    && app.camera_3d.projection == ProjectionMode::Perspective
                                    && (app.camera_3d.yaw - (-0.55)).abs() < 0.25;
                                if pill(ui, "Persp", is_persp) {
                                    app.camera_3d.reset_perspective();
                                }
                                if pill(ui, "Front", app.camera_3d.enabled && app.camera_3d.yaw.abs() < 0.1) {
                                    app.camera_3d.set_front();
                                }
                                if pill(
                                    ui,
                                    "Side",
                                    app.camera_3d.enabled
                                        && (app.camera_3d.yaw - (-std::f32::consts::FRAC_PI_2)).abs() < 0.1,
                                ) {
                                    app.camera_3d.set_side();
                                }
                            });
                        });
                    });
                });
        });
}
