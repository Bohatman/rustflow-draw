#![allow(unused_imports)]
mod interaction;
mod minimap;
mod render;
mod render3d;

pub use render::draw_simple_layer_shape;
use interaction::{
    handle_canvas_input, hit_test_port, render_context_menu, render_selection_floating_bar,
    resolve_connect_target,
};
use minimap::{draw_minimap, draw_minimap_restore_pill};
use render::{
    draw_arrowhead, draw_canvas_background, draw_edge, draw_node, draw_node_hit_effects,
    draw_remote_cursors, draw_smart_guides, draw_stroked_polyline, find_end_tangent,
    node_title_screen_pos, PendingHitEffect,
};

use crate::app::{BohatDrawApp, CanvasBgStyle, ResizeHandle};
use crate::theme::{canvas_bg_color, draw_symbol_icon, symbol_icon_accent, to_color32};

pub(super) fn node_layer_rank(node: &Node) -> (u8, i32, NodeId) {
    let is_bg = node.is_section
        || matches!(node.shape, ShapeKind::Section | ShapeKind::IsoPlatform);
    let tier = if is_bg { 0 } else { 1 };
    (tier, node.z_index, node.id)
}

pub(super) fn edge_layer_rank(scene: &rustflow_core::SceneGraph, edge: &Edge) -> (u8, i32, NodeId) {
    let a = scene
        .get_node(edge.source_node)
        .map(node_layer_rank)
        .unwrap_or((0, i32::MIN, 0));
    let b = scene
        .get_node(edge.target_node)
        .map(node_layer_rank)
        .unwrap_or((0, i32::MIN, 0));
    a.max(b)
}

pub fn node_supports_body(shape: &ShapeKind) -> bool {
    matches!(
        shape,
        ShapeKind::ReactFlowCard
            | ShapeKind::Rectangle
            | ShapeKind::RoundedRect
            | ShapeKind::Note
            | ShapeKind::Document
            | ShapeKind::Collapsible
            | ShapeKind::BrowserWindow
            | ShapeKind::MobileScreen
            | ShapeKind::Callout
            | ShapeKind::Package
            | ShapeKind::Component
    )
}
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

pub fn world_to_screen(canvas_rect: EguiRect, app: &BohatDrawApp, pt: Point) -> Pos2 {
    let vp = &app.bridge.viewport;
    Pos2::new(
        canvas_rect.min.x + pt.x * vp.zoom + vp.pan.x,
        canvas_rect.min.y + pt.y * vp.zoom + vp.pan.y,
    )
}

pub fn screen_to_world(canvas_rect: EguiRect, app: &BohatDrawApp, pos: Pos2) -> Point {
    let vp = &app.bridge.viewport;
    Point::new(
        (pos.x - canvas_rect.min.x - vp.pan.x) / vp.zoom,
        (pos.y - canvas_rect.min.y - vp.pan.y) / vp.zoom,
    )
}

pub fn rect_to_screen(canvas_rect: EguiRect, app: &BohatDrawApp, r: Rect) -> EguiRect {
    let min = world_to_screen(canvas_rect, app, Point::new(r.x, r.y));
    let max = world_to_screen(canvas_rect, app, Point::new(r.right(), r.bottom()));
    EguiRect::from_min_max(min, max)
}

/// Interactive screen position of a node's connection port handle, offset outward from the
/// node border so it never overlaps the N/S/E/W resize handles on the selection box.
pub(super) fn port_handle_screen_pos(
    canvas_rect: EguiRect,
    app: &BohatDrawApp,
    draw_bounds: &Rect,
    port: &rustflow_core::Port,
) -> (Pos2, Pos2) {
    let edge_s = world_to_screen(canvas_rect, app, port.world_position(draw_bounds));
    // Place outward connect port handles well clear of the +3px selection border & resize handles
    let offset = if canvas_rect.width() <= 900.0 { 24.0_f32 } else { 18.0_f32 };
    let handle_s = match port.side {
        PortSide::Top => Pos2::new(edge_s.x, edge_s.y - offset),
        PortSide::Right => Pos2::new(edge_s.x + offset, edge_s.y),
        PortSide::Bottom => Pos2::new(edge_s.x, edge_s.y + offset),
        PortSide::Left => Pos2::new(edge_s.x - offset, edge_s.y),
    };
    (edge_s, handle_s)
}

pub fn render_canvas(app: &mut BohatDrawApp, ui: &mut egui::Ui) {
    let available = ui.available_size();
    let (response, painter) = ui.allocate_painter(available, Sense::click_and_drag());
    let canvas_rect = response.rect;
    app.bridge.viewport.screen_width = canvas_rect.width().max(1.0);
    app.bridge.viewport.screen_height = canvas_rect.height().max(1.0);
    if app.pending_fit_view {
        app.pending_fit_view = false;
        app.fit_view();
    }

    handle_canvas_input(app, ui, &response, canvas_rect);

    // Smoothly animate 3D camera blend (0.0 = 2D, 1.0 = 3D)
    let dt_3d = ui.input(|i| i.stable_dt.clamp(0.001, 0.05));
    let target_blend = if app.camera_3d.enabled { 1.0_f32 } else { 0.0_f32 };
    let mut transitioning_3d = false;
    if (app.camera_3d.blend - target_blend).abs() > 0.001 {
        let step = dt_3d * 7.5;
        if app.camera_3d.blend < target_blend {
            app.camera_3d.blend = (app.camera_3d.blend + step).min(1.0);
        } else {
            app.camera_3d.blend = (app.camera_3d.blend - step).max(0.0);
        }
        transitioning_3d = true;
    } else {
        app.camera_3d.blend = target_blend;
    }

    let is_3d = app.camera_3d.is_active();

    let bg = canvas_bg_color(app.theme_mode);
    painter.rect_filled(canvas_rect, 0.0, bg);

    if !is_3d && app.show_grid && !matches!(app.bg_style, CanvasBgStyle::None) {
        draw_canvas_background(&painter, canvas_rect, app, ui.ctx());
    }

    let now_sec = ui.input(|i| i.time);
    let now_f32 = app.anim_time;
    let pointer_pos = ui.input(|i| i.pointer.latest_pos().or(i.pointer.hover_pos()));
    let busy_dragging = app.dragging_nodes
        || app.panning
        || app.orbiting_3d
        || app.dragging_z_node.is_some()
        || app.resizing_node.is_some()
        || app.marquee_screen.is_some();
    let hovered_port = if busy_dragging {
        None
    } else {
        pointer_pos.and_then(|p| hit_test_port(app, canvas_rect, p))
    };
    if hovered_port.is_some() || app.connecting_from.is_some() {
        ui.ctx().set_cursor_icon(egui::CursorIcon::Crosshair);
    }
    let hovered_node = if busy_dragging {
        None
    } else if is_3d {
        hovered_port
            .map(|(nid, _)| nid)
            .or_else(|| pointer_pos.and_then(|p| render3d::hit_test_node_3d(canvas_rect, app, p)))
    } else {
        hovered_port.map(|(nid, _)| nid).or_else(|| {
            pointer_pos.and_then(|p| {
                app.bridge
                    .scene
                    .nodes()
                    .iter()
                    .filter(|n| n.visible && rect_to_screen(canvas_rect, app, n.bounds).expand(16.0).contains(p))
                    .max_by_key(|n| (n.z_index, n.id))
                    .map(|n| n.id)
            })
        })
    };

    app.recompute_capacity_sim();
    app.step_linked_flows(now_sec);
    let mut has_visible_anim = transitioning_3d || app.has_any_linked_flow() || app.has_any_capacity_sim();
    let mut pending_hits: Vec<PendingHitEffect> = Vec::new();
    for &(dst_nid, eid, effect, col, elapsed) in &app.linked_flow.recent_hits {
        let impact_w = app
            .bridge
            .scene
            .get_edge(eid)
            .and_then(|e| app.bridge.scene.edge_endpoints(e).map(|(_, p1, _, _)| p1))
            .or_else(|| app.bridge.scene.get_node(dst_nid).map(|n| n.bounds.center()));
        if let Some(wp) = impact_w {
            let impact_pos = if is_3d {
                let z = app
                    .bridge
                    .scene
                    .get_node(dst_nid)
                    .map(|n| (n.style.elevation_z + render3d::effective_node_height_3d(n) * 0.5) * app.camera_3d.blend)
                    .unwrap_or(0.0);
                render3d::project_3d(canvas_rect, app, rustflow_core::Vec3::new(wp.x, wp.y, z))
                    .map(|(p, _, _)| p)
                    .unwrap_or_else(|| world_to_screen(canvas_rect, app, wp))
            } else {
                world_to_screen(canvas_rect, app, wp)
            };
            pending_hits.push(PendingHitEffect {
                target_node: dst_nid,
                effect,
                color: to_color32(col),
                progress: (elapsed / 0.42).clamp(0.0, 1.0),
                impact_pos,
            });
        }
    }

    if is_3d {
        if render3d::draw_scene_3d(
            &painter,
            canvas_rect,
            app,
            hovered_node,
            hovered_port,
            pointer_pos,
            now_f32,
            &mut pending_hits,
        ) {
            has_visible_anim = true;
        }
        if !pending_hits.is_empty() {
            draw_node_hit_effects(&painter, canvas_rect, app, &pending_hits, now_f32);
        }
    } else {
        #[derive(Clone, Copy)]
        enum DrawItem {
            Node(usize),
            Edge(usize),
        }

        let nodes = app.bridge.scene.nodes();
        let edge_count = app.bridge.scene.edges().len();
        if app.edge_path_cache.len() > edge_count.saturating_mul(2).saturating_add(64) {
            app.edge_path_cache.clear();
        }

        let visible_node_count = nodes.iter().filter(|n| n.visible).count();
        let skip_shadows = app.is_interacting() || visible_node_count > 36;
        let cull_rect = canvas_rect.expand(48.0);

        let mut draw_items: Vec<((u8, i32, NodeId, u8, u64), DrawItem)> =
            Vec::with_capacity(visible_node_count + edge_count);
        for (idx, n) in nodes.iter().enumerate() {
            if !n.visible {
                continue;
            }
            let (tier, z, id) = node_layer_rank(n);
            draw_items.push(((tier, z, id, 0, id), DrawItem::Node(idx)));
        }
        for (edge_idx, edge) in app.bridge.scene.edges().iter().enumerate() {
            let (tier, z, id) = edge_layer_rank(&app.bridge.scene, edge);
            draw_items.push(((tier, z, id, 1, edge.id), DrawItem::Edge(edge_idx)));
        }
        draw_items.sort_by_key(|(key, _)| *key);

        let mut placed_labels: Vec<Rect> = Vec::with_capacity(edge_count);
        for (_, item) in draw_items {
            match item {
                DrawItem::Node(idx) => {
                    let node = &app.bridge.scene.nodes()[idx];
                    if !rect_to_screen(canvas_rect, app, node.bounds).intersects(cull_rect) {
                        continue;
                    }
                    if node.style.border_anim
                        || !matches!(node.style.status_effect, rustflow_core::NodeStatusEffect::None)
                    {
                        has_visible_anim = true;
                    }
                    let is_selected = app.bridge.selection.selected_nodes.contains(&node.id);
                    let is_hovered = hovered_node == Some(node.id);
                    draw_node(
                        &painter,
                        canvas_rect,
                        app,
                        node,
                        is_selected,
                        is_hovered,
                        hovered_port,
                        pointer_pos,
                        busy_dragging,
                        skip_shadows,
                        now_f32,
                    );
                }
                DrawItem::Edge(edge_idx) => {
                    if draw_edge(
                        &painter,
                        canvas_rect,
                        cull_rect,
                        app,
                        edge_idx,
                        now_f32,
                        &mut placed_labels,
                        &mut pending_hits,
                    ) {
                        has_visible_anim = true;
                    }
                }
            }
        }

        if !pending_hits.is_empty() {
            draw_node_hit_effects(&painter, canvas_rect, app, &pending_hits, now_f32);
        }

        // Subtle dashed group outline around any currently selected group(s)
        {
            let mut active_groups: Vec<u64> = Vec::new();
            for &sid in &app.bridge.selection.selected_nodes {
                if let Some(gid) = app.bridge.scene.get_node(sid).and_then(|n| n.group_id) {
                    if !active_groups.contains(&gid) {
                        active_groups.push(gid);
                    }
                }
            }
            for gid in active_groups {
                let mut g_rect: Option<EguiRect> = None;
                for n in app.bridge.scene.nodes() {
                    if n.visible && n.group_id == Some(gid) {
                        let sr = rect_to_screen(canvas_rect, app, n.bounds);
                        g_rect = Some(match g_rect {
                            Some(acc) => acc.union(sr),
                            None => sr,
                        });
                    }
                }
                if let Some(gr) = g_rect {
                    let pad = (8.0 * app.bridge.viewport.zoom).clamp(4.0, 14.0);
                    let outer = gr.expand(pad);
                    let gcol = Color32::from_rgb(15, 118, 110);
                    render::draw_rect_border(
                        &painter,
                        outer,
                        6.0,
                        Stroke::new(1.3_f32, gcol),
                        BorderStyle::Dashed,
                        0.0,
                    );
                    let badge_font = (9.5 * app.bridge.viewport.zoom).clamp(7.5, 11.5);
                    let gal = painter.layout_no_wrap(
                        "Group".to_string(),
                        FontId::proportional(badge_font),
                        Color32::WHITE,
                    );
                    let pill = EguiRect::from_min_size(
                        Pos2::new(outer.min.x, outer.min.y - gal.size().y - 4.0),
                        gal.size() + Vec2::new(8.0, 2.0),
                    );
                    painter.rect_filled(pill, CornerRadius::same(3), gcol);
                    painter.galley(pill.min + Vec2::new(4.0, 1.0), gal, Color32::WHITE);
                }
            }
        }
    }

    if (app.dragging_nodes || app.dragging_waypoint.is_some())
        && (!app.active_guides.is_empty() || !app.active_symmetry_guides.is_empty())
    {
        draw_smart_guides(&painter, canvas_rect, app);
    }

    if let Some((src_nid, src_pid)) = app.connecting_from {
        if let Some(src_node) = app.bridge.scene.get_node(src_nid) {
            let src_bounds = src_node.bounds;
            let src_z = (src_node.style.elevation_z
                + render3d::effective_node_height_3d(src_node) * 0.5)
                * app.camera_3d.blend;
            let start_w = src_node
                .port_position(src_pid)
                .unwrap_or_else(|| src_node.bounds.center());
            let start_side = src_node.port_side(src_pid).unwrap_or(PortSide::Right);
            if let Some(cur_pos) = pointer_pos {
                let cur_w = if is_3d {
                    render3d::unproject_3d_plane(canvas_rect, app, cur_pos, src_node.style.elevation_z)
                        .unwrap_or_else(|| screen_to_world(canvas_rect, app, cur_pos))
                } else {
                    screen_to_world(canvas_rect, app, cur_pos)
                };
                let snapped = resolve_connect_target(
                    app,
                    canvas_rect,
                    cur_pos,
                    cur_w,
                    src_nid,
                    src_pid,
                );
                let (end_w, end_z, end_side, is_self_target) =
                    if let Some((dst_nid, dst_pid, dst_anchor, pt)) = snapped {
                        let side = dst_anchor
                            .map(|a| a.side)
                            .or_else(|| {
                                dst_pid.and_then(|pid| {
                                    app.bridge.scene.get_node(dst_nid)?.port_side(pid)
                                })
                            })
                            .unwrap_or(PortSide::Left);
                    let dst_z = app
                        .bridge
                        .scene
                        .get_node(dst_nid)
                        .map(|n| {
                            (n.style.elevation_z + render3d::effective_node_height_3d(n) * 0.5)
                                * app.camera_3d.blend
                        })
                        .unwrap_or(0.0);
                    let snap_s = if is_3d {
                        render3d::project_3d(canvas_rect, app, rustflow_core::Vec3::new(pt.x, pt.y, dst_z))
                            .map(|(p, _, _)| p)
                            .unwrap_or_else(|| world_to_screen(canvas_rect, app, pt))
                    } else {
                        world_to_screen(canvas_rect, app, pt)
                    };
                    painter.circle_stroke(
                        snap_s,
                        9.0,
                        Stroke::new(2.0_f32, Color32::from_rgb(16, 185, 129)),
                    );
                    painter.circle_filled(snap_s, 4.5, Color32::from_rgb(16, 185, 129));
                    (pt, dst_z, side, dst_nid == src_nid)
                } else {
                    let dx = cur_w.x - start_w.x;
                    let dy = cur_w.y - start_w.y;
                    let inferred = if dx.abs() >= dy.abs() {
                        if dx >= 0.0 { PortSide::Left } else { PortSide::Right }
                    } else if dy >= 0.0 {
                        PortSide::Top
                    } else {
                        PortSide::Bottom
                    };
                    (cur_w, src_z, inferred, false)
                };
                let preview_w = if is_self_target {
                    tessellate_self_loop(
                        src_bounds,
                        start_w,
                        end_w,
                        start_side,
                        end_side,
                        app.default_edge_kind,
                    )
                } else {
                    match app.default_edge_kind {
                        EdgeKind::Straight => vec![start_w, end_w],
                        EdgeKind::Bezier => tessellate_cubic_bezier(start_w, end_w, start_side, end_side, 20),
                        EdgeKind::SmoothStep | EdgeKind::Orthogonal => {
                            tessellate_smooth_step_oriented(start_w, end_w, start_side, end_side)
                        }
                    }
                };
                let preview_s: Vec<Pos2> = if is_3d {
                    let denom = (preview_w.len().saturating_sub(1)).max(1) as f32;
                    preview_w
                        .iter()
                        .enumerate()
                        .filter_map(|(i, &p)| {
                            let t = i as f32 / denom;
                            let z = src_z + (end_z - src_z) * t + 24.0 * app.camera_3d.blend * 4.0 * t * (1.0 - t);
                            render3d::project_3d(canvas_rect, app, rustflow_core::Vec3::new(p.x, p.y, z))
                                .map(|(sp, _, _)| sp)
                        })
                        .collect()
                } else {
                    preview_w
                        .iter()
                        .map(|&p| world_to_screen(canvas_rect, app, p))
                        .collect()
                };
                let preview_col = if snapped.is_some() {
                    Color32::from_rgb(16, 185, 129)
                } else {
                    Color32::from_rgb(0, 0, 140)
                };
                draw_stroked_polyline(
                    &painter,
                    &preview_s,
                    Stroke::new(2.0_f32, preview_col),
                    BorderStyle::Dashed,
                    -now_f32 * 40.0,
                );
                if let Some((tip, prev)) = find_end_tangent(&preview_s) {
                    draw_arrowhead(
                        &painter,
                        tip,
                        prev,
                        preview_col,
                        app.default_edge_arrow,
                        app.bridge.viewport.zoom,
                    );
                }
            }
        }
    }

    if let Some((start_s, cur_s)) = app.marquee_screen {
        let mrect = EguiRect::from_two_pos(start_s, cur_s);
        painter.rect(
            mrect,
            0.0,
            Color32::from_rgba_unmultiplied(0, 0, 128, 28),
            Stroke::new(1.0_f32, Color32::from_rgb(0, 0, 128)),
            egui::StrokeKind::Inside,
        );
    }

    draw_remote_cursors(&painter, canvas_rect, app);

    if canvas_rect.width() > 480.0 && canvas_rect.height() > 340.0 {
        if app.show_minimap {
            draw_minimap(&painter, canvas_rect, app, pointer_pos);
        } else {
            draw_minimap_restore_pill(&painter, canvas_rect, pointer_pos);
        }
    }

    // First-run Quick-Start Card when canvas is empty (disappears as soon as any node is added)
    if app.bridge.scene.nodes().is_empty()
        && !app.show_welcome
        && !app.show_mermaid_modal
        && !app.show_symbol_studio
        && app.recovered_draft.is_none()
        && canvas_rect.width() >= 280.0
        && canvas_rect.height() >= 260.0
    {
        let is_dark = matches!(app.theme_mode, rustflow_core::ThemeMode::Dark);
        let card_bg = if is_dark {
            Color32::from_rgba_unmultiplied(23, 28, 40, 242)
        } else {
            Color32::from_rgba_unmultiplied(255, 255, 255, 244)
        };
        let card_border = if is_dark {
            Color32::from_rgb(56, 68, 92)
        } else {
            Color32::from_rgb(218, 224, 234)
        };
        let title_col = if is_dark {
            Color32::from_rgb(241, 245, 249)
        } else {
            Color32::from_rgb(15, 23, 42)
        };
        let sub_col = if is_dark {
            Color32::from_rgb(148, 163, 184)
        } else {
            Color32::from_rgb(100, 116, 139)
        };
        let mut launch_demo: Option<u8> = None;
        let card_w = (canvas_rect.width() - 32.0).clamp(248.0, 420.0);
        egui::Area::new(egui::Id::new("empty_canvas_quickstart_card"))
            .order(egui::Order::Middle)
            .fixed_pos(Pos2::new(
                canvas_rect.center().x - card_w * 0.5,
                (canvas_rect.center().y - 96.0).max(canvas_rect.min.y + 18.0),
            ))
            .show(ui.ctx(), |ui| {
                egui::Frame::new()
                    .fill(card_bg)
                    .stroke(Stroke::new(1.0_f32, card_border))
                    .corner_radius(egui::CornerRadius::same(12))
                    .shadow(egui::epaint::Shadow {
                        offset: [0, 6],
                        blur: 20,
                        spread: 0,
                        color: Color32::from_black_alpha(if is_dark { 60 } else { 18 }),
                    })
                    .inner_margin(egui::Margin::symmetric(18, 16))
                    .show(ui, |ui| {
                        ui.set_width(card_w - 36.0);
                        ui.vertical_centered(|ui| {
                            ui.label(
                                egui::RichText::new("Design Live 2D & 3D Architectures")
                                    .size(14.5)
                                    .strong()
                                    .color(title_col),
                            );
                            ui.add_space(4.0);
                            ui.label(
                                egui::RichText::new("Start from an interactive animated blueprint or drag any symbol onto the canvas.")
                                    .size(11.5)
                                    .color(sub_col),
                            );
                            ui.add_space(12.0);
                            let primary_btn = egui::Button::new(
                                egui::RichText::new("Try Live 3D + Flow Demo")
                                    .size(12.0)
                                    .strong()
                                    .color(Color32::WHITE),
                            )
                            .fill(Color32::from_rgb(37, 99, 235))
                            .corner_radius(7.0)
                            .min_size(Vec2::new((card_w - 48.0).min(240.0), 30.0));
                            if ui.add(primary_btn).clicked() {
                                launch_demo = Some(1);
                            }
                            ui.add_space(8.0);
                            ui.horizontal_wrapped(|ui| {
                                ui.spacing_mut().item_spacing = Vec2::new(6.0, 6.0);
                                if ui.button("AWS 3-Tier").clicked() {
                                    launch_demo = Some(2);
                                }
                                if ui.button("Kafka KRaft").clicked() {
                                    launch_demo = Some(3);
                                }
                                if ui.button("All Templates").clicked() {
                                    launch_demo = Some(4);
                                }
                            });
                        });
                    });
            });
        match launch_demo {
            Some(1) => {
                app.load_starter_template(
                    "Live 3D Flow Demo",
                    "flowchart LR\n  U((120k RPS)) ==>|HTTPS| GW[API Gateway]\n  GW ==>|Route| S1(Service Primary)\n  GW -.->|Failover| S2(Service Standby)\n  S1 ==> DB[(Postgres Primary)]\n  S2 ==> DB\n",
                );
                app.camera_3d.enabled = true;
                app.pending_fit_view = true;
            }
            Some(2) => {
                app.load_starter_template(
                    "AWS 3-Tier Web App",
                    "flowchart LR\n  U((Users)) -->|HTTPS| CF[CloudFront CDN]\n  CF --> ALB[Application LB]\n  subgraph VPC Public & App\n    ALB --> ECS1(ECS Service A)\n    ALB --> ECS2(ECS Service B)\n  end\n  subgraph Data Tier\n    ECS1 --> RDS[(RDS Postgres)]\n    ECS2 --> RDS\n    ECS1 -.->|Cache| RED[(ElastiCache Redis)]\n  end\n",
                );
                app.pending_fit_view = true;
            }
            Some(3) => {
                app.load_starter_template(
                    "Apache Kafka KRaft",
                    "flowchart LR\n  P1[Orders API] ==>|Events| K1[(Kafka Broker 1)]\n  P2[Payments API] ==>|Events| K2[(Kafka Broker 2)]\n  K1 ==> C1(Analytics Consumer)\n  K2 ==> C2(Ledger Consumer)\n  C1 --> DW[(ClickHouse)]\n  C2 --> PG[(Postgres)]\n",
                );
                app.pending_fit_view = true;
            }
            Some(4) => {
                app.show_palette = true;
                app.palette_tab = crate::app::PaletteTab::Templates;
            }
            _ => {}
        }
    }

    let show_connect_pill = app.tap_connecting && app.connecting_from.is_some();
    // Floating Diagram Scenario Switcher at top-left of canvas (one base diagram, multiple scenarios)
    if !app.presenting && !app.bridge.scene.nodes().is_empty() && !show_connect_pill {
        let is_dark = matches!(app.theme_mode, rustflow_core::ThemeMode::Dark);
        let active_id = app.bridge.scene.active_scenario_id.clone();
        let scenarios: Vec<(String, String, Option<rustflow_core::ColorRgba>)> = app
            .bridge
            .scene
            .scenarios
            .iter()
            .map(|s| (s.id.clone(), s.name.clone(), s.accent))
            .collect();
        let (ov_nodes, ov_edges) = app.bridge.scene.active_scenario_override_counts();
        let total_ov = ov_nodes + ov_edges;
        let bg = if is_dark {
            Color32::from_rgba_unmultiplied(15, 23, 42, 236)
        } else {
            Color32::from_rgba_unmultiplied(255, 255, 255, 244)
        };
        let border_col = if active_id.is_some() {
            Color32::from_rgb(124, 58, 237)
        } else if is_dark {
            Color32::from_rgb(51, 65, 85)
        } else {
            Color32::from_rgb(203, 213, 225)
        };
        let text_col = if is_dark {
            Color32::from_rgb(241, 245, 249)
        } else {
            Color32::from_rgb(15, 23, 42)
        };
        let rename_id = egui::Id::new("scenario_rename_open");
        let mut rename_open: bool = ui.ctx().data(|d| d.get_temp(rename_id).unwrap_or(false));
        let mut switch_to: Option<Option<String>> = None;
        let mut create_new: Option<bool> = None; // false = from Base, true = duplicate current
        let mut delete_id: Option<String> = None;
        let mut rename_target: Option<(String, String)> = None;

        egui::Area::new(egui::Id::new("scenario_switcher_hud"))
            .order(egui::Order::Foreground)
            .fixed_pos(Pos2::new(canvas_rect.min.x + 12.0, canvas_rect.min.y + 10.0))
            .show(ui.ctx(), |ui| {
                egui::Frame::new()
                    .fill(bg)
                    .stroke(Stroke::new(1.2_f32, border_col))
                    .corner_radius(egui::CornerRadius::same(12))
                    .shadow(egui::epaint::Shadow {
                        offset: [0, 2],
                        blur: 10,
                        spread: 0,
                        color: Color32::from_black_alpha(22),
                    })
                    .inner_margin(egui::Margin::symmetric(8, 4))
                    .show(ui, |ui| {
                        ui.horizontal(|ui| {
                            ui.spacing_mut().item_spacing.x = 4.0;
                            // Base pill
                            let base_sel = active_id.is_none();
                            let base_btn = egui::Button::new(
                                egui::RichText::new("Base")
                                    .size(11.0)
                                    .strong()
                                    .color(if base_sel { Color32::WHITE } else { text_col }),
                            )
                            .fill(if base_sel {
                                Color32::from_rgb(37, 99, 235)
                            } else {
                                Color32::TRANSPARENT
                            })
                            .corner_radius(egui::CornerRadius::same(8))
                            .min_size(Vec2::new(38.0, 22.0));
                            if ui
                                .add(base_btn)
                                .on_hover_text("Base diagram — layout & shared edits update all scenarios")
                                .clicked()
                                && !base_sel
                            {
                                switch_to = Some(None);
                                rename_open = false;
                            }

                            // Scenario pills
                            for (sid, sname, accent_opt) in &scenarios {
                                let is_sel = active_id.as_deref() == Some(sid.as_str());
                                let ac = accent_opt
                                    .map(to_color32)
                                    .unwrap_or(Color32::from_rgb(124, 58, 237));
                                if is_sel && rename_open {
                                    let mut buf = sname.clone();
                                    let te = ui.add(
                                        egui::TextEdit::singleline(&mut buf)
                                            .desired_width(96.0)
                                            .font(egui::FontId::proportional(11.0)),
                                    );
                                    if te.changed() {
                                        rename_target = Some((sid.clone(), buf));
                                    }
                                    if te.lost_focus() || ui.input(|i| i.key_pressed(egui::Key::Enter)) {
                                        rename_open = false;
                                    }
                                } else {
                                    let lbl = if is_sel && total_ov > 0 {
                                        format!("{sname} ({total_ov})")
                                    } else {
                                        sname.clone()
                                    };
                                    let btn = egui::Button::new(
                                        egui::RichText::new(lbl)
                                            .size(11.0)
                                            .strong()
                                            .color(if is_sel { Color32::WHITE } else { text_col }),
                                    )
                                    .fill(if is_sel { ac } else { Color32::TRANSPARENT })
                                    .stroke(if is_sel {
                                        Stroke::NONE
                                    } else {
                                        Stroke::new(1.0_f32, ac.gamma_multiply(0.5))
                                    })
                                    .corner_radius(egui::CornerRadius::same(8))
                                    .min_size(Vec2::new(36.0, 22.0));
                                    let resp = ui
                                        .add(btn)
                                        .on_hover_text("Scenario overlay — color, status, labels, TPS/latency & animations stay isolated here");
                                    if resp.clicked() && !is_sel {
                                        switch_to = Some(Some(sid.clone()));
                                        rename_open = false;
                                    } else if resp.double_clicked() && is_sel {
                                        rename_open = true;
                                    }
                                }
                            }

                            // + Scenario button
                            let add_btn = egui::Button::new(
                                egui::RichText::new("+ Scenario")
                                    .size(10.5)
                                    .strong()
                                    .color(Color32::from_rgb(124, 58, 237)),
                            )
                            .fill(Color32::from_rgba_unmultiplied(124, 58, 237, 20))
                            .stroke(Stroke::new(1.0_f32, Color32::from_rgba_unmultiplied(124, 58, 237, 90)))
                            .corner_radius(egui::CornerRadius::same(8))
                            .min_size(Vec2::new(62.0, 22.0));
                            if ui
                                .add(add_btn)
                                .on_hover_text("Create a new scenario overlay on this diagram")
                                .clicked()
                            {
                                create_new = Some(false);
                            }

                            // Active scenario actions (Rename, Duplicate, Delete)
                            if let Some(ref aid) = active_id {
                                if ui
                                    .small_button("Ren")
                                    .on_hover_text("Rename active scenario (or double-click pill)")
                                    .clicked()
                                {
                                    rename_open = !rename_open;
                                }
                                if ui
                                    .small_button("Dup")
                                    .on_hover_text("Duplicate active scenario")
                                    .clicked()
                                {
                                    create_new = Some(true);
                                }
                                if ui
                                    .small_button("x")
                                    .on_hover_text("Delete active scenario")
                                    .clicked()
                                {
                                    delete_id = Some(aid.clone());
                                    rename_open = false;
                                }
                            }
                        });
                    });
            });

        ui.ctx().data_mut(|d| d.insert_temp(rename_id, rename_open));
        if let Some((sid, new_name)) = rename_target {
            if let Some(sc) = app.bridge.scene.scenarios.iter_mut().find(|s| s.id == sid) {
                sc.name = new_name;
                app.mark_dirty();
            }
        }
        if let Some(target) = switch_to {
            app.bridge.scene.switch_scenario(target.as_deref());
            app.mark_dirty();
        }
        if let Some(dup) = create_new {
            let n = app.bridge.scene.scenarios.len() + 1;
            let name = if dup {
                let base_name = active_id
                    .as_deref()
                    .and_then(|aid| app.bridge.scene.scenarios.iter().find(|s| s.id == aid))
                    .map(|s| s.name.clone())
                    .unwrap_or_else(|| format!("Scenario {n}"));
                format!("{base_name} Copy")
            } else {
                format!("Scenario {n}")
            };
            app.bridge.scene.create_scenario(name, dup);
            app.mark_dirty();
        }
        if let Some(did) = delete_id {
            app.bridge.scene.delete_scenario(&did);
            app.mark_dirty();
        }
    }

    // Floating End-to-End (E2E) Latency HUD at top-center whenever any symbol or wire defines latency_ms
    if app.capacity_sim.has_latency && app.capacity_sim.max_e2e_ms > 0.1 && !show_connect_pill {
        let max_ms = app.capacity_sim.max_e2e_ms;
        let hops = app.capacity_sim.critical_hops;
        let is_dark = matches!(app.theme_mode, rustflow_core::ThemeMode::Dark);
        let accent = if max_ms >= 300.0 {
            Color32::from_rgb(239, 68, 68)
        } else if max_ms >= 100.0 {
            Color32::from_rgb(245, 158, 11)
        } else {
            Color32::from_rgb(16, 185, 129)
        };
        let hud_bg = if is_dark {
            Color32::from_rgba_unmultiplied(15, 23, 42, 238)
        } else {
            Color32::from_rgba_unmultiplied(255, 255, 255, 244)
        };
        let text_col = if is_dark {
            Color32::from_rgb(241, 245, 249)
        } else {
            Color32::from_rgb(15, 23, 42)
        };
        let ms_str = if max_ms >= 1000.0 {
            format!("{:.2}s", max_ms / 1000.0)
        } else {
            format!("{:.0}ms", max_ms)
        };
        egui::Area::new(egui::Id::new("e2e_latency_hud"))
            .order(egui::Order::Foreground)
            .anchor(
                egui::Align2::CENTER_TOP,
                Vec2::new(
                    canvas_rect.center().x - ui.ctx().screen_rect().center().x,
                    canvas_rect.min.y + 10.0 - ui.ctx().screen_rect().min.y,
                ),
            )
            .show(ui.ctx(), |ui| {
                egui::Frame::new()
                    .fill(hud_bg)
                    .stroke(Stroke::new(1.2_f32, accent))
                    .corner_radius(egui::CornerRadius::same(14))
                    .shadow(egui::epaint::Shadow {
                        offset: [0, 2],
                        blur: 10,
                        spread: 0,
                        color: Color32::from_black_alpha(26),
                    })
                    .inner_margin(egui::Margin::symmetric(12, 5))
                    .show(ui, |ui| {
                        ui.horizontal(|ui| {
                            ui.spacing_mut().item_spacing.x = 7.0;
                            let (cr, _) = ui.allocate_exact_size(Vec2::splat(13.0), Sense::hover());
                            let p = ui.painter();
                            let c = cr.center();
                            p.circle_stroke(c, 5.2, Stroke::new(1.5_f32, accent));
                            p.line_segment([c, Pos2::new(c.x, c.y - 3.2)], Stroke::new(1.3_f32, text_col));
                            p.line_segment([c, Pos2::new(c.x + 2.8, c.y + 0.8)], Stroke::new(1.3_f32, text_col));
                            ui.label(
                                egui::RichText::new(format!("E2E {ms_str}"))
                                    .size(12.0)
                                    .strong()
                                    .color(accent),
                            );
                            if hops > 1 {
                                ui.label(
                                    egui::RichText::new(format!("({hops} hops)"))
                                        .size(10.5)
                                        .color(if is_dark {
                                            Color32::from_rgb(148, 163, 184)
                                        } else {
                                            Color32::from_rgb(100, 116, 139)
                                        }),
                                );
                            }
                            let hl = app.capacity_sim.highlight_critical_path;
                            let btn = egui::Button::new(
                                egui::RichText::new("Path")
                                    .size(10.5)
                                    .strong()
                                    .color(if hl { Color32::WHITE } else { text_col }),
                            )
                            .fill(if hl {
                                Color32::from_rgb(124, 58, 237)
                            } else if is_dark {
                                Color32::from_rgb(30, 41, 59)
                            } else {
                                Color32::from_rgb(241, 245, 249)
                            })
                            .corner_radius(8.0);
                            if ui
                                .add(btn)
                                .on_hover_text("Highlight the slowest End-to-End critical path")
                                .clicked()
                            {
                                app.capacity_sim.highlight_critical_path = !hl;
                            }
                        });
                    });
            });
    }

    // Subtle frosted ice-blue floating Connection Mode pill with inline Cancel + X
    if show_connect_pill {
        let mut cancel_connect = false;
        let pill_y = canvas_rect.min.y + 10.0;
        let is_dark = matches!(app.theme_mode, rustflow_core::ThemeMode::Dark);
        let pill_bg = if is_dark {
            Color32::from_rgba_unmultiplied(30, 41, 59, 235)
        } else {
            Color32::from_rgba_unmultiplied(239, 246, 255, 244)
        };
        let pill_border = if is_dark {
            Color32::from_rgba_unmultiplied(96, 165, 250, 120)
        } else {
            Color32::from_rgb(191, 219, 254)
        };
        let pill_text = if is_dark {
            Color32::from_rgb(226, 232, 240)
        } else {
            Color32::from_rgb(30, 58, 138)
        };
        let pill_action = if is_dark {
            Color32::from_rgb(147, 197, 253)
        } else {
            Color32::from_rgb(29, 78, 216)
        };
        egui::Area::new(egui::Id::new("tap_connect_floating_pill"))
            .order(egui::Order::Foreground)
            .anchor(
                egui::Align2::CENTER_TOP,
                Vec2::new(
                    canvas_rect.center().x - ui.ctx().screen_rect().center().x,
                    pill_y - ui.ctx().screen_rect().min.y,
                ),
            )
            .show(ui.ctx(), |ui| {
                egui::Frame::new()
                    .fill(pill_bg)
                    .stroke(Stroke::new(1.0_f32, pill_border))
                    .corner_radius(egui::CornerRadius::same(12))
                    .shadow(egui::epaint::Shadow {
                        offset: [0, 2],
                        blur: 10,
                        spread: 0,
                        color: Color32::from_black_alpha(24),
                    })
                    .inner_margin(egui::Margin::symmetric(12, 6))
                    .show(ui, |ui| {
                        ui.horizontal(|ui| {
                            ui.spacing_mut().item_spacing.x = 6.0;
                            ui.label(
                                egui::RichText::new("Tap target to connect")
                                    .size(11.5)
                                    .color(pill_text),
                            );
                            ui.label(
                                egui::RichText::new("-")
                                    .size(11.0)
                                    .color(Color32::from_rgb(147, 197, 253)),
                            );
                            let cancel_resp = ui.add(
                                egui::Label::new(
                                    egui::RichText::new("Cancel")
                                        .size(11.5)
                                        .strong()
                                        .color(pill_action),
                                )
                                .sense(egui::Sense::click()),
                            );
                            let (xr, x_resp) =
                                ui.allocate_exact_size(Vec2::splat(16.0), egui::Sense::click());
                            let xs = Stroke::new(1.5_f32, pill_action);
                            let xc = xr.center();
                            ui.painter().line_segment(
                                [Pos2::new(xc.x - 3.5, xc.y - 3.5), Pos2::new(xc.x + 3.5, xc.y + 3.5)],
                                xs,
                            );
                            ui.painter().line_segment(
                                [Pos2::new(xc.x + 3.5, xc.y - 3.5), Pos2::new(xc.x - 3.5, xc.y + 3.5)],
                                xs,
                            );
                            if cancel_resp.clicked() || x_resp.clicked() {
                                cancel_connect = true;
                            }
                        });
                    });
            });
        if cancel_connect {
            app.connecting_from = None;
            app.tap_connecting = false;
        }
    } else if let Some((msg, until)) = app.toast.clone() {
        if now_sec <= until {
            let w = (msg.len() as f32 * 6.2 + 24.0).min(canvas_rect.width() - 32.0);
            let trect = EguiRect::from_center_size(
                Pos2::new(canvas_rect.center().x, canvas_rect.min.y + 20.0),
                Vec2::new(w, 24.0),
            );
            painter.rect_filled(trect, 12.0, Color32::from_rgba_unmultiplied(30, 41, 59, 206));
            painter.rect_stroke(
                trect,
                12.0,
                Stroke::new(1.0_f32, Color32::from_rgba_unmultiplied(148, 163, 184, 85)),
                egui::StrokeKind::Inside,
            );
            painter.text(
                trect.center(),
                Align2::CENTER_CENTER,
                msg,
                FontId::proportional(11.0),
                Color32::from_rgb(241, 245, 249),
            );
            ui.ctx().request_repaint();
        } else {
            app.toast = None;
        }
    }

    if is_3d {
        render3d::draw_3d_gizmo(ui, canvas_rect, app);
    }

    if let Some(edit_id) = app.editing_node {
        if let Some((bounds, shape, supports_body, title_pos, font_size, text_col)) = app
            .bridge
            .scene
            .get_node(edit_id)
            .map(|n| {
                let srect = rect_to_screen(canvas_rect, app, n.bounds);
                let zoom = app.bridge.viewport.zoom;
                let (tpos, fsz) = if is_3d {
                    render3d::node_title_screen_pos_3d(canvas_rect, app, n)
                        .unwrap_or_else(|| node_title_screen_pos(srect, n, zoom))
                } else if matches!(n.shape, ShapeKind::Section) {
                    let header_h = (24.0 * zoom).clamp(4.0, 96.0);
                    let fsz = (n.text_style.font_size.max(10.0) * zoom).clamp(2.5, 96.0);
                    (
                        Pos2::new(srect.min.x + (10.0 * zoom).clamp(2.0, 24.0), srect.min.y + header_h * 0.5),
                        fsz,
                    )
                } else if matches!(n.shape, ShapeKind::FolderTree) {
                    let header_h = (24.0 * zoom).clamp(4.0, 96.0);
                    let fsz = (12.0 * zoom).clamp(2.5, 96.0);
                    (
                        Pos2::new(srect.min.x + (8.0 * zoom).clamp(2.0, 20.0), srect.min.y + header_h * 0.5),
                        fsz,
                    )
                } else if matches!(n.shape, ShapeKind::SketchPad) {
                    let hdr_h = (26.0 * zoom).clamp(10.0, 42.0);
                    let fsz = (11.5 * zoom).clamp(3.0, 42.0);
                    (
                        Pos2::new(srect.min.x + (10.0 * zoom).clamp(3.0, 18.0), srect.min.y + hdr_h * 0.5),
                        fsz,
                    )
                } else {
                    node_title_screen_pos(srect, n, zoom)
                };
                (
                    n.bounds,
                    n.shape.clone(),
                    node_supports_body(&n.shape),
                    tpos,
                    fsz,
                    to_color32(n.text_style.color),
                )
            })
        {
            let srect = rect_to_screen(canvas_rect, app, bounds);
            let show_body = supports_body && app.editing_focus_body;
            let mut commit = false;
            let mut cancel = false;
            let mut open_advanced = false;
            let needs_focus = app.editing_needs_focus;
            let mut focused_now = false;

            if show_body {
                let editor_w = srect.width().clamp(200.0, 290.0);
                let est_h = 150.0_f32;
                let px = (srect.center().x - editor_w * 0.5).clamp(
                    canvas_rect.min.x + 8.0,
                    (canvas_rect.max.x - editor_w - 8.0).max(canvas_rect.min.x + 8.0),
                );
                let py = (srect.min.y - 4.0).clamp(
                    canvas_rect.min.y + 8.0,
                    (canvas_rect.max.y - est_h - 8.0).max(canvas_rect.min.y + 8.0),
                );
                egui::Area::new(egui::Id::new("inline_node_editor_advanced"))
                    .order(egui::Order::Foreground)
                    .fixed_pos(Pos2::new(px, py))
                    .show(ui.ctx(), |ui| {
                        egui::Frame::popup(ui.style())
                            .inner_margin(egui::Margin::same(6))
                            .show(ui, |ui| {
                                ui.set_width(editor_w);
                                if let Some(node) = app.bridge.scene.get_node_mut(edit_id) {
                                    let (enter_pressed, cmd_enter, esc_pressed) = ui.input(|i| {
                                        let enter = i.key_pressed(egui::Key::Enter);
                                        let cmd = i.modifiers.command || i.modifiers.ctrl;
                                        (enter, enter && cmd, i.key_pressed(egui::Key::Escape))
                                    });
                                    ui.label(egui::RichText::new("Title").small().strong());
                                    let title_resp = ui.add_sized(
                                        [editor_w, 24.0],
                                        egui::TextEdit::singleline(&mut node.title)
                                            .hint_text("Title..."),
                                    );
                                    ui.add_space(4.0);
                                    ui.label(egui::RichText::new("Body").small().strong());
                                    let body_resp = ui.add_sized(
                                        [editor_w, 66.0],
                                        egui::TextEdit::multiline(&mut node.body)
                                            .desired_rows(3)
                                            .hint_text("Body text..."),
                                    );
                                    if needs_focus {
                                        body_resp.request_focus();
                                        focused_now = true;
                                    }
                                    ui.add_space(4.0);
                                    ui.horizontal(|ui| {
                                        ui.label(
                                            egui::RichText::new("Ctrl+Enter: Done • Esc: Cancel")
                                                .small()
                                                .weak(),
                                        );
                                        ui.with_layout(
                                            egui::Layout::right_to_left(egui::Align::Center),
                                            |ui| {
                                                if ui.small_button("Done").clicked() {
                                                    commit = true;
                                                }
                                            },
                                        );
                                    });
                                    if cmd_enter || (enter_pressed && title_resp.has_focus()) {
                                        commit = true;
                                    }
                                    if esc_pressed {
                                        cancel = true;
                                    }
                                }
                            });
                    });
            } else {
                // Direct in-place frameless title editing right on top of the symbol text
                let left_aligned_header = !is_3d
                    && matches!(
                        shape,
                        ShapeKind::Section | ShapeKind::FolderTree | ShapeKind::SketchPad
                    );
                let editor_w = if left_aligned_header {
                    (srect.width() - 20.0).clamp(110.0, 420.0)
                } else {
                    (srect.width() + 36.0).clamp(110.0, 320.0)
                };
                let line_h = (font_size * 1.45).max(18.0);
                let px = if left_aligned_header {
                    title_pos.x
                } else {
                    title_pos.x - editor_w * 0.5
                };
                let py = title_pos.y - line_h * 0.5;
                egui::Area::new(egui::Id::new("inline_node_editor_direct"))
                    .order(egui::Order::Foreground)
                    .fixed_pos(Pos2::new(px, py))
                    .show(ui.ctx(), |ui| {
                        ui.set_width(editor_w);
                        if let Some(node) = app.bridge.scene.get_node_mut(edit_id) {
                            let (enter_pressed, esc_pressed) = ui.input(|i| {
                                (
                                    i.key_pressed(egui::Key::Enter),
                                    i.key_pressed(egui::Key::Escape),
                                )
                            });
                            let resp = ui.add_sized(
                                [editor_w, line_h],
                                egui::TextEdit::singleline(&mut node.title)
                                    .frame(false)
                                    .margin(egui::Margin::ZERO)
                                    .horizontal_align(if left_aligned_header {
                                        egui::Align::LEFT
                                    } else {
                                        egui::Align::Center
                                    })
                                    .font(egui::FontId::proportional(font_size))
                                    .text_color(text_col),
                            );
                            // Subtle underline directly beneath the edited text (no floating box)
                            let ul_y = resp.rect.max.y + 1.0;
                            let (ul_x0, ul_x1) = if left_aligned_header {
                                (resp.rect.min.x, (resp.rect.min.x + 140.0).min(resp.rect.max.x))
                            } else {
                                let ul_half = (resp.rect.width() * 0.38).clamp(24.0, 90.0);
                                (resp.rect.center().x - ul_half, resp.rect.center().x + ul_half)
                            };
                            ui.painter().line_segment(
                                [Pos2::new(ul_x0, ul_y), Pos2::new(ul_x1, ul_y)],
                                Stroke::new(
                                    1.2_f32,
                                    Color32::from_rgba_unmultiplied(59, 130, 246, 175),
                                ),
                            );
                            if needs_focus {
                                resp.request_focus();
                                focused_now = true;
                            }
                            if supports_body {
                                ui.add_space(4.0);
                                ui.horizontal(|ui| {
                                    let pill_w = 68.0_f32;
                                    let pad = ((editor_w - pill_w) * 0.5).max(0.0);
                                    ui.add_space(pad);
                                    let btn = egui::Button::new(
                                        egui::RichText::new("Advanced")
                                            .size(9.5)
                                            .color(Color32::from_rgb(51, 65, 85)),
                                    )
                                    .fill(Color32::from_rgba_unmultiplied(241, 245, 249, 235))
                                    .stroke(Stroke::new(
                                        0.8_f32,
                                        Color32::from_rgba_unmultiplied(148, 163, 184, 180),
                                    ))
                                    .corner_radius(8.0);
                                    if ui
                                        .add_sized([pill_w, 17.0], btn)
                                        .on_hover_text("Click to edit body text")
                                        .clicked()
                                    {
                                        open_advanced = true;
                                    }
                                });
                            }
                            if enter_pressed {
                                commit = true;
                            }
                            if esc_pressed {
                                cancel = true;
                            }
                        }
                    });
            }
            if focused_now {
                app.editing_needs_focus = false;
            }
            if open_advanced {
                app.editing_focus_body = true;
                app.editing_needs_focus = true;
            } else if commit {
                app.finish_inline_edit(true);
            } else if cancel {
                app.finish_inline_edit(false);
            }
        } else {
            app.finish_inline_edit(false);
        }
    }

    if let Some(edit_eid) = app.editing_edge {
        let edge_edit_info = app.bridge.scene.get_edge(edit_eid).and_then(|e| {
            let pts = tessellate_edge_path(&app.bridge.scene, e);
            if pts.len() < 2 {
                return None;
            }
            let zoom = app.bridge.viewport.zoom.max(0.1);
            let ls = &e.label_style;
            let font_px = (ls.font_size * zoom).clamp(8.5, 28.0);
            let t = ls.position.clamp(0.08, 0.92);
            let mut world_pt = rustflow_renderer::sample_polyline_at(&pts, t)
                .unwrap_or(pts[pts.len() / 2]);
            match ls.placement {
                rustflow_core::EdgeLabelPlacement::Above => {
                    world_pt.y -= (14.0 / zoom) + ls.offset_y.abs();
                }
                rustflow_core::EdgeLabelPlacement::Below => {
                    world_pt.y += (14.0 / zoom) + ls.offset_y.abs();
                }
                rustflow_core::EdgeLabelPlacement::Center
                | rustflow_core::EdgeLabelPlacement::AlongPath => {
                    world_pt.y += ls.offset_y;
                }
            }
            Some((
                world_to_screen(canvas_rect, app, world_pt),
                font_px,
                to_color32(ls.text_color),
                to_color32(ls.bg_color),
                ls.show_bg,
                to_color32(e.stroke),
            ))
        });
        if let Some((mid_s, font_px, text_col, bg_col, show_bg, stroke_col)) = edge_edit_info {
            let editor_w = 180.0_f32;
            let line_h = (font_px * 1.45).max(18.0);
            let px = mid_s.x - editor_w * 0.5;
            let py = mid_s.y - line_h * 0.5;
            let mut commit = false;
            let mut cancel = false;
            let needs_focus = app.editing_edge_needs_focus;
            let mut focused_now = false;
            egui::Area::new(egui::Id::new("inline_edge_editor_direct"))
                .order(egui::Order::Foreground)
                .fixed_pos(Pos2::new(px, py))
                .show(ui.ctx(), |ui| {
                    ui.set_width(editor_w);
                    if let Some(edge) = app.bridge.scene.get_edge_mut(edit_eid) {
                        let (enter_pressed, esc_pressed) = ui.input(|i| {
                            (
                                i.key_pressed(egui::Key::Enter),
                                i.key_pressed(egui::Key::Escape),
                            )
                        });
                        if show_bg {
                            let est_text_w = ((edge.label.chars().count().max(6) as f32) * font_px * 0.58 + 18.0)
                                .clamp(56.0, editor_w);
                            let pill = EguiRect::from_center_size(
                                Pos2::new(px + editor_w * 0.5, py + line_h * 0.5),
                                Vec2::new(est_text_w, line_h + 4.0),
                            );
                            ui.painter().rect_filled(pill, 4.0, bg_col);
                            ui.painter().rect_stroke(
                                pill,
                                4.0,
                                Stroke::new(1.0_f32, stroke_col),
                                egui::StrokeKind::Inside,
                            );
                        }
                        let resp = ui.add_sized(
                            [editor_w, line_h],
                            egui::TextEdit::singleline(&mut edge.label)
                                .frame(false)
                                .margin(egui::Margin::ZERO)
                                .horizontal_align(egui::Align::Center)
                                .font(egui::FontId::proportional(font_px))
                                .text_color(text_col)
                                .hint_text("Label..."),
                        );
                        let ul_y = resp.rect.max.y + 1.0;
                        let ul_half = (resp.rect.width() * 0.34).clamp(22.0, 72.0);
                        ui.painter().line_segment(
                            [
                                Pos2::new(resp.rect.center().x - ul_half, ul_y),
                                Pos2::new(resp.rect.center().x + ul_half, ul_y),
                            ],
                            Stroke::new(
                                1.2_f32,
                                Color32::from_rgba_unmultiplied(59, 130, 246, 175),
                            ),
                        );
                        if needs_focus {
                            resp.request_focus();
                            focused_now = true;
                        }
                        let clicked_outside = !needs_focus
                            && ui.input(|i| i.pointer.primary_pressed())
                            && ui
                                .input(|i| i.pointer.interact_pos())
                                .is_some_and(|p| !resp.rect.expand(6.0).contains(p));
                        if esc_pressed {
                            cancel = true;
                        } else if enter_pressed || (!needs_focus && resp.lost_focus()) || clicked_outside {
                            commit = true;
                        }
                    }
                });
            if focused_now {
                app.editing_edge_needs_focus = false;
            }
            if commit {
                app.finish_edge_inline_edit(true);
            } else if cancel {
                app.finish_edge_inline_edit(false);
            }
        } else {
            app.finish_edge_inline_edit(false);
        }
    }

    // Fullscreen SketchPad overlay (renders over the canvas before the in-pad pen toolbar)
    if app.sketch_pad_fullscreen && app.drawing_pad_node.is_some() {
        render::render_sketch_pad_fullscreen_overlay(app, &painter, canvas_rect);
    }

    // Floating quick-action mini-toolbar above selection (or SketchPad pen toolbar in draw mode)
    if (!app.is_interacting()
        && app.editing_node.is_none()
        && app.editing_edge.is_none()
        && (!app.bridge.selection.selected_nodes.is_empty()
            || !app.bridge.selection.selected_edges.is_empty()))
        || app.drawing_pad_node.is_some()
    {
        render_selection_floating_bar(app, ui, canvas_rect);
    }

    if let Some(drag) = app.dragging_stencil.clone() {
        let primary_down = ui.input(|i| i.pointer.primary_down());
        if let Some(cur_pos) = ui.input(|i| {
            i.pointer
                .latest_pos()
                .or(i.pointer.hover_pos())
                .or(i.pointer.interact_pos())
        }) {
            let overlay = ui.ctx().layer_painter(egui::LayerId::new(
                egui::Order::Tooltip,
                egui::Id::new("stencil_drag_ghost"),
            ));
            let gw = (drag.width * app.bridge.viewport.zoom).clamp(48.0, 220.0);
            let gh = (drag.height * app.bridge.viewport.zoom).clamp(36.0, 160.0);
            let grect = EguiRect::from_center_size(cur_pos, Vec2::new(gw, gh));
            if let Some(icon) = drag.icon {
                let ir = EguiRect::from_center_size(
                    Pos2::new(grect.center().x, grect.min.y + grect.height() * 0.40),
                    Vec2::splat((grect.width().min(grect.height() * 0.68)).clamp(24.0, 52.0)),
                );
                draw_symbol_icon(&overlay, ir, icon);
                overlay.text(
                    Pos2::new(grect.center().x, ir.max.y + 10.0),
                    Align2::CENTER_CENTER,
                    &drag.label,
                    FontId::proportional(11.0),
                    Color32::from_rgb(18, 22, 36),
                );
            } else {
                overlay.rect_filled(
                    grect,
                    4.0,
                    Color32::from_rgba_unmultiplied(236, 240, 255, 190),
                );
                overlay.rect_stroke(
                    grect,
                    4.0,
                    Stroke::new(1.5_f32, Color32::from_rgb(0, 0, 140)),
                    egui::StrokeKind::Inside,
                );
                overlay.text(
                    grect.center(),
                    Align2::CENTER_CENTER,
                    &drag.label,
                    FontId::proportional(11.5),
                    Color32::from_rgb(0, 0, 128),
                );
            }
            if !primary_down {
                if canvas_rect.contains(cur_pos) {
                    let wp = if is_3d {
                        render3d::unproject_3d_plane(canvas_rect, app, cur_pos, 0.0)
                            .unwrap_or_else(|| screen_to_world(canvas_rect, app, cur_pos))
                    } else {
                        screen_to_world(canvas_rect, app, cur_pos)
                    };
                    app.spawn_stencil_at_world(
                        &drag.label,
                        drag.width,
                        drag.height,
                        drag.shape,
                        drag.icon,
                        drag.layers,
                        wp,
                    );
                    if let Some(&new_id) = app.bridge.selection.selected_nodes.first() {
                        if let Some(node) = app.bridge.scene.get_node_mut(new_id) {
                            if drag.image_data.is_some() {
                                node.image_data = drag.image_data;
                            }
                            if drag.depth_25d > 0.0 {
                                node.style.depth_25d = drag.depth_25d;
                            }
                            if drag.height_3d > 0.0 {
                                node.style.height_3d = drag.height_3d;
                            }
                        }
                    }
                }
                app.dragging_stencil = None;
            }
        } else if !primary_down {
            app.dragging_stencil = None;
        }
    }

    render_context_menu(app, &response, canvas_rect);

    // With vsync=true, request_repaint() locks directly onto the display's exact VSync cadence
    // without missing the 16.67ms deadline (which a 16ms sleep timer can cause).
    // Skip repaint requests while browser tab is hidden to avoid background WebGL crashes.
    if !crate::platform::is_page_hidden()
        && (has_visible_anim
            || app.collab.active_duel.is_some()
            || app.bridge.active_transition.is_some())
    {
        ui.ctx().request_repaint();
    }
}

