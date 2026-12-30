#![allow(unused_imports)]
use crate::app::{BohatDrawApp, CanvasBgStyle, ResizeHandle};
use crate::theme::{canvas_bg_color, draw_symbol_icon, symbol_icon_accent, to_color32};
use egui::{Align2, Color32, CornerRadius, FontId, Painter, Pos2, Rect as EguiRect, Sense, Stroke, Vec2};
use rustflow_collab_protocol::ClientMsg;
use rustflow_core::{
    BorderStyle, Edge, EdgeAnchor, EdgeAnimation, EdgeArrowStyle, EdgeId, EdgeKind, Node, NodeId,
    Point, PortId, PortSide, Rect, ShapeKind,
};
use rustflow_renderer::{
    tessellate_cubic_bezier, tessellate_edge_path, tessellate_self_loop,
    tessellate_smooth_step_oriented,
};

use super::{node_supports_body, port_handle_screen_pos, rect_to_screen, screen_to_world, world_to_screen};
use super::minimap::{minimap_rects, minimap_restore_pill_rect, pan_viewport_from_minimap};
use super::render::{EdgeHandleHit, hit_test_selected_edge_handle};
use super::render3d;

fn hit_test_edge_over_node(
    app: &BohatDrawApp,
    world_pt: Point,
    tol: f32,
    hit_nid: Option<NodeId>,
) -> Option<EdgeId> {
    let hit_node = hit_nid.and_then(|nid| app.bridge.scene.get_node(nid));
    let hit_is_bg = hit_node.is_some_and(|n| {
        n.is_section || matches!(n.shape, ShapeKind::Section | ShapeKind::IsoPlatform)
    });
    let hit_rank = hit_node.map(super::node_layer_rank);
    let mut best: Option<((u8, i32, NodeId), EdgeId)> = None;
    for edge in app.bridge.scene.edges() {
        if !app.bridge.scene.is_edge_visible(edge) {
            continue;
        }
        let pts = tessellate_edge_path(&app.bridge.scene, edge);
        let mut hit = false;
        for w in pts.windows(2) {
            if dist_point_to_segment(world_pt, w[0], w[1]) <= tol {
                hit = true;
                break;
            }
        }
        if !hit {
            continue;
        }
        let erank = super::edge_layer_rank(&app.bridge.scene, edge);
        let wins = match (hit_nid, hit_rank) {
            (None, _) => true,
            (Some(nid), Some(nrank)) => {
                if !hit_is_bg && (edge.source_node == nid || edge.target_node == nid) {
                    false
                } else {
                    hit_is_bg || erank > nrank
                }
            }
            _ => false,
        };
        if wins && best.is_none_or(|(br, _)| erank >= br) {
            best = Some((erank, edge.id));
        }
    }
    best.map(|(_, eid)| eid)
}

fn dist_point_to_segment(p: Point, a: Point, b: Point) -> f32 {
    let abx = b.x - a.x;
    let aby = b.y - a.y;
    let len_sq = abx * abx + aby * aby;
    if len_sq < 1e-6 {
        return p.distance_to(a);
    }
    let t = (((p.x - a.x) * abx + (p.y - a.y) * aby) / len_sq).clamp(0.0, 1.0);
    p.distance_to(Point::new(a.x + abx * t, a.y + aby * t))
}

pub(super) fn hit_test_port(app: &BohatDrawApp, canvas_rect: EguiRect, screen_pos: Pos2) -> Option<(NodeId, PortId)> {
    let is_3d = app.camera_3d.is_active();
    let is_touch_ui = canvas_rect.width() <= 900.0;
    // Resize handles on the selection border always take priority over nearby ports in 2D
    if !is_3d && hit_test_resize_handle(app, canvas_rect, screen_pos).is_some() {
        return None;
    }
    let hit_r_3d = if is_touch_ui { 20.0_f32 } else { 10.5_f32 };
    let hit_r_2d = if is_touch_ui { 16.0_f32 } else { 8.0_f32 };
    let reveal_margin = if is_touch_ui {
        30.0_f32
    } else if app.connecting_from.is_some() {
        26.0_f32
    } else {
        24.0_f32
    };

    let direct_nid = if is_3d {
        render3d::hit_test_node_3d(canvas_rect, app, screen_pos)
    } else {
        let wp = screen_to_world(canvas_rect, app, screen_pos);
        app.bridge.scene.hit_test_node(wp)
    };
    let single_sel_nid = if app.bridge.selection.selected_nodes.len() == 1 {
        app.bridge.selection.selected_nodes.first().copied()
    } else {
        None
    };

    let mut best: Option<(u8, f32, NodeId, PortId)> = None;
    for node in app.bridge.scene.nodes().iter().rev() {
        if !node.visible {
            continue;
        }
        let is_bg = node.is_section
            || matches!(node.shape, ShapeKind::Section | ShapeKind::IsoPlatform);
        let is_single_sel = single_sel_nid == Some(node.id);
        let is_direct = direct_nid == Some(node.id);

        if is_3d {
            // In 3D, ignore background container ports unless selected or directly hovered.
            if is_bg && !is_single_sel && !is_direct {
                continue;
            }
            let priority: u8 = if app.connecting_from.is_some() {
                if is_direct { 0 } else if !is_bg { 1 } else { 2 }
            } else if is_single_sel {
                0
            } else if is_direct {
                1
            } else if !is_bg {
                2
            } else {
                3
            };
            for port in &node.ports {
                if app.connecting_from == Some((node.id, port.id)) {
                    continue;
                }
                if let Some((_, handle_s)) =
                    render3d::port_handle_screen_pos_3d(canvas_rect, app, node, port)
                {
                    let d = handle_s.distance(screen_pos);
                    if d <= hit_r_3d
                        && best.is_none_or(|(bp, bd, ..)| priority < bp || (priority == bp && d < bd))
                    {
                        best = Some((priority, d, node.id, port.id));
                    }
                }
            }
        } else {
            let mut draw_bounds = node.bounds;
            if matches!(node.shape, ShapeKind::Collapsible) && node.collapsed {
                draw_bounds.height = 34.0;
            }
            let srect = rect_to_screen(canvas_rect, app, draw_bounds);
            let near_node = !is_bg && srect.expand(reveal_margin).contains(screen_pos);
            // Only hit-test ports that are actually visible/relevant on screen.
            if !(is_single_sel || is_direct || near_node) {
                continue;
            }
            // If cursor is directly over another non-background node, don't let an unselected
            // neighboring node's outward port steal the click.
            if !is_single_sel && !is_direct {
                if let Some(dnid) = direct_nid {
                    let direct_is_bg = app.bridge.scene.get_node(dnid).is_some_and(|dn| {
                        dn.is_section
                            || matches!(dn.shape, ShapeKind::Section | ShapeKind::IsoPlatform)
                    });
                    if !direct_is_bg {
                        continue;
                    }
                }
            }
            let priority: u8 = if app.connecting_from.is_some() {
                if is_direct { 0 } else if !is_bg { 1 } else { 2 }
            } else if is_single_sel {
                0
            } else if is_direct {
                1
            } else if !is_bg {
                2
            } else {
                3
            };
            for port in &node.ports {
                if app.connecting_from == Some((node.id, port.id)) {
                    continue;
                }
                let (_, handle_s) = port_handle_screen_pos(canvas_rect, app, &draw_bounds, port);
                let d = handle_s.distance(screen_pos);
                if d <= hit_r_2d
                    && best.is_none_or(|(bp, bd, ..)| priority < bp || (priority == bp && d < bd))
                {
                    best = Some((priority, d, node.id, port.id));
                }
            }
        }
    }
    best.map(|(_, _, nid, pid)| (nid, pid))
}

pub(super) fn resolve_connect_target(
    app: &BohatDrawApp,
    canvas_rect: EguiRect,
    screen_pos: Pos2,
    world_pt: Point,
    src_nid: NodeId,
    src_pid: PortId,
) -> Option<(NodeId, Option<PortId>, Option<EdgeAnchor>, Point)> {
    // 1. Exact visible port handle under cursor always wins.
    if let Some((pnid, ppid)) = hit_test_port(app, canvas_rect, screen_pos) {
        if !(pnid == src_nid && ppid == src_pid) {
            if let Some(pt) = app
                .bridge
                .scene
                .get_node(pnid)
                .and_then(|n| n.port_position(ppid))
            {
                return Some((pnid, Some(ppid), None, pt));
            }
        }
    }

    // 2. Directly hovering/dropping on a target node:
    //    - Near the perimeter → dynamic smooth perimeter anchor anywhere on the border
    //      (with gentle magnetic snap to center / quarters).
    //    - Inside the core → Adaptive Auto mode (automatically picks best side & fans out
    //      multiple edges when symbols move).
    let is_3d = app.camera_3d.is_active();
    let direct_nid = if is_3d {
        render3d::hit_test_node_3d(canvas_rect, app, screen_pos)
    } else {
        app.bridge.scene.hit_test_node(world_pt)
    };
    if let Some(dst_nid) = direct_nid.filter(|&id| id != src_nid) {
        if let Some(dn) = app.bridge.scene.get_node(dst_nid) {
            let is_bg = dn.is_section
                || matches!(dn.shape, ShapeKind::Section | ShapeKind::IsoPlatform);
            if !is_bg {
                let srect = rect_to_screen(canvas_rect, app, dn.bounds);
                let border_band = (srect.width().min(srect.height()) * 0.24).clamp(10.0, 22.0);
                let inner = srect.shrink(border_band);
                let in_core = !is_3d && inner.is_positive() && inner.contains(screen_pos);
                if in_core {
                    // Adaptive Auto: preview where the adaptive side will land
                    let src_c = app
                        .bridge
                        .scene
                        .get_node(src_nid)
                        .map(|sn| sn.bounds.center())
                        .unwrap_or(world_pt);
                    let dx = src_c.x - dn.bounds.center().x;
                    let dy = src_c.y - dn.bounds.center().y;
                    let hw = (dn.bounds.width * 0.5).max(16.0);
                    let hh = (dn.bounds.height * 0.5).max(16.0);
                    let side = if dx.abs() / hw >= dy.abs() / hh {
                        if dx >= 0.0 { PortSide::Right } else { PortSide::Left }
                    } else if dy >= 0.0 {
                        PortSide::Bottom
                    } else {
                        PortSide::Top
                    };
                    let pt = EdgeAnchor { side, offset: 0.5 }.world_position(&dn.bounds);
                    return Some((dst_nid, None, None, pt));
                } else {
                    let anchor = EdgeAnchor::from_point_on_rect(&dn.bounds, world_pt, true);
                    let pt = anchor.world_position(&dn.bounds);
                    return Some((dst_nid, None, Some(anchor), pt));
                }
            }
        }
    }

    // 3. Fallback: tight magnetic snap to the nearest nearby port.
    let snap_r = (if canvas_rect.width() <= 900.0 { 36.0 } else { 18.0 })
        / app.bridge.viewport.zoom.max(0.1);
    app.bridge
        .scene
        .resolve_connection_target_from_port(world_pt, snap_r, src_nid, src_pid)
        .map(|(nid, pid, pt)| (nid, pid, None, pt))
}

fn hit_test_z_handle_3d(app: &BohatDrawApp, canvas_rect: EguiRect, screen_pos: Pos2) -> Option<(NodeId, f32)> {
    if !app.camera_3d.is_active() {
        return None;
    }
    for &nid in &app.bridge.selection.selected_nodes {
        if let Some(node) = app.bridge.scene.get_node(nid) {
            if !node.visible || node.locked {
                continue;
            }
            if let Some(hpos) = render3d::node_z_handle_screen_pos(canvas_rect, app, node) {
                if hpos.distance(screen_pos) <= 13.0 {
                    return Some((nid, node.style.elevation_z));
                }
            }
        }
    }
    None
}

fn pan_canvas_delta(app: &mut BohatDrawApp, delta: Vec2) {
    if app.camera_3d.is_active() {
        let (sy, cy) = app.camera_3d.effective_yaw().sin_cos();
        let cp = app.camera_3d.effective_pitch().cos().max(0.22);
        let sx = delta.x;
        let sy_d = delta.y / cp;
        let wx = sx * cy + sy_d * sy;
        let wy = -sx * sy + sy_d * cy;
        app.bridge.pan(wx, wy);
    } else {
        app.bridge.pan(delta.x, delta.y);
    }
}

pub(super) fn handle_canvas_input(
    app: &mut BohatDrawApp,
    ui: &mut egui::Ui,
    response: &egui::Response,
    canvas_rect: EguiRect,
) {
    let (
        scroll_delta,
        zoom_delta,
        pointer_pos,
        pointer_delta,
        modifiers,
        primary_down,
        primary_pressed,
        middle_down,
        secondary_down,
        secondary_pressed,
        secondary_released,
        space_down,
        dt,
        toggle_3d,
    ) = ui.input(|i| {
        let cmd = i.modifiers.ctrl || i.modifiers.command;
        (
            i.raw_scroll_delta,
            i.zoom_delta(),
            i.pointer.latest_pos().or(i.pointer.hover_pos()),
            i.pointer.delta(),
            i.modifiers,
            i.pointer.primary_down(),
            i.pointer.primary_pressed(),
            i.pointer.middle_down(),
            i.pointer.secondary_down(),
            i.pointer.secondary_pressed(),
            i.pointer.secondary_released(),
            i.key_down(egui::Key::Space),
            i.stable_dt.clamp(0.001, 0.05),
            cmd && i.key_pressed(egui::Key::Num3),
        )
    });

    if ui.input(|i| i.key_pressed(egui::Key::Escape)) {
        if app.sketch_pad_fullscreen {
            app.sketch_pad_fullscreen = false;
            app.set_status("Exited Sketch Pad fullscreen");
        } else if app.drawing_pad_node.is_some() {
            app.drawing_pad_node = None;
            app.active_sketch_stroke = None;
            app.active_sketch_pressures = None;
            app.sketch_eraser_snapshot_pushed = false;
            app.set_status("Exited Sketch Pad draw mode");
        } else if app.connecting_from.is_some() {
            app.connecting_from = None;
            app.tap_connecting = false;
            app.set_status("Connection cancelled");
        }
    }

    if toggle_3d
        && app.editing_node.is_none()
        && app.editing_edge.is_none()
        && !ui.ctx().wants_keyboard_input()
    {
        app.camera_3d.enabled = !app.camera_3d.enabled;
        app.set_status(if app.camera_3d.enabled {
            "3D View enabled (Right-drag or Alt+Drag to orbit)"
        } else {
            "Switched to 2D View"
        });
    }

    let is_3d = app.camera_3d.is_active();

    // Active SketchPad freehand drawing / erasing capture
    if let Some(pad_id) = app.drawing_pad_node {
        let pad_info = app.bridge.scene.get_node(pad_id).and_then(|n| {
            if matches!(n.shape, ShapeKind::SketchPad) && !n.locked {
                let body = n.sketch_pad_body_rect();
                let ref_sz = if n.sketch_ref_size[0] > 1.0 && n.sketch_ref_size[1] > 1.0 {
                    n.sketch_ref_size
                } else {
                    [body.width.max(1.0), body.height.max(1.0)]
                };
                Some((n.bounds, body, ref_sz))
            } else {
                None
            }
        });
        if let Some((pad_bounds, body_world, ref_sz)) = pad_info {
            if !is_3d && !space_down && !middle_down && !secondary_down && !app.rmb_panning {
                let (pad_screen, body_screen) = if app.sketch_pad_fullscreen {
                    let ps = canvas_rect.shrink(6.0);
                    let hdr_h = 30.0_f32;
                    let tb_h = 36.0_f32;
                    let bs = EguiRect::from_min_max(
                        Pos2::new(ps.min.x + 8.0, (ps.min.y + hdr_h + tb_h + 6.0).min(ps.max.y - 16.0)),
                        Pos2::new(ps.max.x - 8.0, ps.max.y - 8.0),
                    );
                    (ps, bs)
                } else {
                    (
                        rect_to_screen(canvas_rect, app, pad_bounds),
                        rect_to_screen(canvas_rect, app, body_world),
                    )
                };
                // Aspect-preserving fit rect inside body_screen so strokes never stretch on resize/fullscreen
                let fit_scale = (body_screen.width() / ref_sz[0]).min(body_screen.height() / ref_sz[1]);
                let fit_w = (ref_sz[0] * fit_scale).max(1.0);
                let fit_h = (ref_sz[1] * fit_scale).max(1.0);
                let fit_screen = EguiRect::from_center_size(body_screen.center(), Vec2::new(fit_w, fit_h));

                let cur_pos = ui.input(|i| i.pointer.latest_pos().or(i.pointer.hover_pos()));
                let primary_down = ui.input(|i| i.pointer.primary_down());

                let pointer_on_canvas = response.hovered();

                if pointer_on_canvas {
                    if let Some(pos) = cur_pos {
                        if body_screen.contains(pos) {
                            ui.ctx().set_cursor_icon(egui::CursorIcon::Crosshair);
                        }
                    }
                }

                let norm_from_screen = |pos: Pos2| -> [f32; 2] {
                    let nx = (pos.x - fit_screen.min.x) / fit_screen.width().max(1.0);
                    let ny = (pos.y - fit_screen.min.y) / fit_screen.height().max(1.0);
                    [nx, ny]
                };

                if primary_pressed && pointer_on_canvas {
                    if let Some(pos) = cur_pos {
                        if body_screen.contains(pos) {
                            if app.sketch_eraser_mode {
                                let erase_r = (app.sketch_pen_width * 2.2 + 10.0).max(12.0);
                                let mut removed = false;
                                if let Some(n) = app.bridge.scene.get_node(pad_id) {
                                    removed = n.sketch_strokes.iter().any(|s| {
                                        s.points.iter().any(|&[nx, ny]| {
                                            let sp = Pos2::new(
                                                fit_screen.min.x + nx * fit_screen.width(),
                                                fit_screen.min.y + ny * fit_screen.height(),
                                            );
                                            sp.distance(pos) <= erase_r
                                        })
                                    });
                                }
                                if removed {
                                    if !app.sketch_eraser_snapshot_pushed {
                                        app.push_undo();
                                        app.sketch_eraser_snapshot_pushed = true;
                                    }
                                    if let Some(n) = app.bridge.scene.get_node_mut(pad_id) {
                                        n.sketch_strokes.retain(|s| {
                                            !s.points.iter().any(|&[nx, ny]| {
                                                let sp = Pos2::new(
                                                    fit_screen.min.x + nx * fit_screen.width(),
                                                    fit_screen.min.y + ny * fit_screen.height(),
                                                );
                                                sp.distance(pos) <= erase_r
                                            })
                                        });
                                    }
                                }
                            } else {
                                let now_sec = ui.input(|i| i.time);
                                let (hw_p, is_hw) = crate::platform::current_pointer_pressure();
                                let init_p = if !app.sketch_pressure_enabled {
                                    0.65
                                } else if is_hw {
                                    hw_p.clamp(0.08, 1.0)
                                } else {
                                    0.62
                                };
                                app.active_sketch_stroke = Some(vec![norm_from_screen(pos)]);
                                app.active_sketch_pressures = Some(vec![init_p]);
                                app.active_sketch_last_pt_time = now_sec;
                            }
                            return;
                        } else if !app.sketch_pad_fullscreen && canvas_rect.contains(pos) && !pad_screen.contains(pos) {
                            app.drawing_pad_node = None;
                            app.active_sketch_stroke = None;
                            app.active_sketch_pressures = None;
                            app.sketch_eraser_snapshot_pushed = false;
                        }
                    }
                } else if primary_down {
                    if let Some(pos) = cur_pos {
                        if app.sketch_eraser_mode && body_screen.contains(pos) {
                            let erase_r = (app.sketch_pen_width * 2.2 + 10.0).max(12.0);
                            let mut removed = false;
                            if let Some(n) = app.bridge.scene.get_node(pad_id) {
                                removed = n.sketch_strokes.iter().any(|s| {
                                    s.points.iter().any(|&[nx, ny]| {
                                        let sp = Pos2::new(
                                            fit_screen.min.x + nx * fit_screen.width(),
                                            fit_screen.min.y + ny * fit_screen.height(),
                                        );
                                        sp.distance(pos) <= erase_r
                                    })
                                });
                            }
                            if removed {
                                if !app.sketch_eraser_snapshot_pushed {
                                    app.push_undo();
                                    app.sketch_eraser_snapshot_pushed = true;
                                }
                                if let Some(n) = app.bridge.scene.get_node_mut(pad_id) {
                                    n.sketch_strokes.retain(|s| {
                                        !s.points.iter().any(|&[nx, ny]| {
                                            let sp = Pos2::new(
                                                fit_screen.min.x + nx * fit_screen.width(),
                                                fit_screen.min.y + ny * fit_screen.height(),
                                            );
                                            sp.distance(pos) <= erase_r
                                        })
                                    });
                                }
                            }
                            return;
                        } else if let Some(pts) = &mut app.active_sketch_stroke {
                            let next = norm_from_screen(pos);
                            let dist_px = pts.last().map_or(99.0_f32, |&[lx, ly]| {
                                let lp = Pos2::new(
                                    fit_screen.min.x + lx * fit_screen.width(),
                                    fit_screen.min.y + ly * fit_screen.height(),
                                );
                                let np = Pos2::new(
                                    fit_screen.min.x + next[0] * fit_screen.width(),
                                    fit_screen.min.y + next[1] * fit_screen.height(),
                                );
                                lp.distance(np)
                            });
                            if dist_px >= 1.8 {
                                pts.push(next);
                                let now_sec = ui.input(|i| i.time);
                                let dt = (now_sec - app.active_sketch_last_pt_time).clamp(0.004, 0.25) as f32;
                                app.active_sketch_last_pt_time = now_sec;
                                let (hw_p, is_hw) = crate::platform::current_pointer_pressure();
                                let p_vec = app.active_sketch_pressures.get_or_insert_with(Vec::new);
                                let prev_p = p_vec.last().copied().unwrap_or(0.62);
                                let next_p = if !app.sketch_pressure_enabled {
                                    0.65
                                } else if is_hw {
                                    (prev_p * 0.28 + hw_p.clamp(0.08, 1.0) * 0.72).clamp(0.08, 1.0)
                                } else {
                                    let speed = dist_px / dt; // px/sec
                                    let vel_p = (0.95 - (speed / 1200.0) * 0.67).clamp(0.24, 0.95);
                                    (prev_p * 0.58 + vel_p * 0.42).clamp(0.24, 0.95)
                                };
                                p_vec.push(next_p);
                                // Stream live mid-stroke progress to collaborators (~20 Hz)
                                if app.collab.connected && now_sec - app.last_sketch_live_sent_at >= 0.05 {
                                    app.last_sketch_live_sent_at = now_sec;
                                    let c = app.sketch_pen_color;
                                    app.collab.send(&rustflow_collab_protocol::ClientMsg::SketchLive {
                                        node_id: pad_id,
                                        stroke: Some(rustflow_collab_protocol::LiveSketchPayload {
                                            points: pts.clone(),
                                            pressures: if app.sketch_pressure_enabled {
                                                p_vec.clone()
                                            } else {
                                                Vec::new()
                                            },
                                            color: [c.r, c.g, c.b, c.a],
                                            width: app.sketch_pen_width,
                                            pen_style: app.sketch_pen_style.label().to_string(),
                                        }),
                                    });
                                }
                            }
                            return;
                        }
                    }
                } else {
                    if let Some(mut pts) = app.active_sketch_stroke.take() {
                        let mut pressures = app.active_sketch_pressures.take().unwrap_or_default();
                        if app.collab.connected {
                            app.collab.send(&rustflow_collab_protocol::ClientMsg::SketchLive {
                                node_id: pad_id,
                                stroke: None,
                            });
                        }
                        if !pts.is_empty() {
                            if pts.len() == 1 {
                                let p0 = pts[0];
                                pts.push([(p0[0] + 0.003).min(0.996), (p0[1] + 0.003).min(0.996)]);
                                let pr = pressures.first().copied().unwrap_or(0.65);
                                pressures = vec![pr, pr];
                            }
                            if !app.sketch_pressure_enabled {
                                pressures.clear();
                            }
                            app.push_undo();
                            if let Some(n) = app.bridge.scene.get_node_mut(pad_id) {
                                if n.sketch_ref_size[0] <= 1.0 || n.sketch_ref_size[1] <= 1.0 {
                                    n.sketch_ref_size = ref_sz;
                                }
                                n.sketch_strokes.push(rustflow_core::SketchStroke {
                                    points: pts,
                                    pressures,
                                    color: app.sketch_pen_color,
                                    width: app.sketch_pen_width,
                                    pen_style: app.sketch_pen_style,
                                });
                            }
                            app.broadcast_scene_snapshot();
                        }
                        return;
                    }
                    if app.sketch_eraser_snapshot_pushed {
                        app.sketch_eraser_snapshot_pushed = false;
                        app.broadcast_scene_snapshot();
                        return;
                    }
                }
            }
        } else {
            app.drawing_pad_node = None;
            app.active_sketch_stroke = None;
            app.sketch_eraser_snapshot_pushed = false;
        }
    }

    // Right-click drag (> 4 px): Orbit in 3D mode, Pan in 2D mode; Right-click tap (<= 4 px) = Context menu.
    if secondary_pressed {
        if app.tap_connecting && app.connecting_from.is_some() {
            app.connecting_from = None;
            app.tap_connecting = false;
            app.suppress_context_menu = true;
            app.set_status("Connection cancelled");
        } else {
            app.suppress_context_menu = false;
            if let Some(pos) = pointer_pos {
                if canvas_rect.contains(pos) {
                    app.rmb_press_origin = Some(pos);
                    app.rmb_panning = false;
                }
            }
        }
    }
    if secondary_down {
        if let (Some(origin), Some(cur)) = (app.rmb_press_origin, pointer_pos) {
            if !app.rmb_panning && origin.distance(cur) > 4.0 {
                app.rmb_panning = true;
                if is_3d {
                    app.orbiting_3d = true;
                } else {
                    app.panning = true;
                }
                app.suppress_context_menu = true;
                app.target_zoom = None;
                app.finish_inline_edit(true);
                app.finish_edge_inline_edit(true);
            }
            if app.rmb_panning {
                if pointer_delta.length_sq() > 0.0 {
                    if is_3d {
                        app.camera_3d.yaw -= pointer_delta.x * 0.008;
                        app.camera_3d.pitch =
                            (app.camera_3d.pitch + pointer_delta.y * 0.008).clamp(0.08, 1.48);
                    } else {
                        app.bridge.pan(pointer_delta.x, pointer_delta.y);
                    }
                }
                ui.ctx().set_cursor_icon(egui::CursorIcon::Grabbing);
            }
        }
    }
    if secondary_released {
        if app.rmb_panning {
            app.rmb_panning = false;
            app.panning = false;
            app.orbiting_3d = false;
            app.rmb_press_origin = None;
            ui.memory_mut(|m| m.close_popup());
        } else {
            app.rmb_press_origin = None;
            app.suppress_context_menu = false;
        }
    }

    // Visual cursor feedback for Space-hold temporary pan & active panning
    let space_pan_ready = space_down
        && app.editing_node.is_none()
        && app.editing_edge.is_none()
        && !ui.ctx().wants_keyboard_input();
    if app.panning || app.rmb_panning {
        ui.ctx().set_cursor_icon(egui::CursorIcon::Grabbing);
    } else if (space_pan_ready || app.hand_pan_mode)
        && pointer_pos.is_some_and(|p| canvas_rect.contains(p))
    {
        ui.ctx().set_cursor_icon(egui::CursorIcon::Grab);
    }

    if let Some(touch) = ui.input(|i| i.multi_touch()) {
        if touch.translation_delta.length_sq() > 0.1 {
            app.target_zoom = None;
            pan_canvas_delta(app, touch.translation_delta);
        }
        if (touch.zoom_delta - 1.0).abs() > 0.002 {
            app.target_zoom = None;
            app.last_zoom_at = app.last_time;
            let new_zoom = (app.bridge.viewport.zoom * touch.zoom_delta).clamp(0.15, 4.0);
            app.bridge.zoom_at(
                new_zoom,
                touch.center_pos.x - canvas_rect.min.x,
                touch.center_pos.y - canvas_rect.min.y,
            );
        }
    }

    if canvas_rect.width() > 480.0 && canvas_rect.height() > 340.0 {
        if app.show_minimap {
            let (mrect, inner, close_rect) = minimap_rects(canvas_rect);
            let in_minimap = pointer_pos.is_some_and(|p| mrect.contains(p));
            let in_close = pointer_pos.is_some_and(|p| close_rect.expand(3.0).contains(p));
            if app.dragging_minimap {
                if primary_down {
                    if let Some(pos) = pointer_pos {
                        app.target_zoom = None;
                        pan_viewport_from_minimap(app, inner, pos);
                    }
                    ui.ctx().set_cursor_icon(egui::CursorIcon::Grabbing);
                    return;
                } else {
                    app.dragging_minimap = false;
                }
            } else if in_minimap && !app.is_interacting() {
                if in_close {
                    ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
                    if primary_pressed {
                        app.show_minimap = false;
                        app.dragging_minimap = false;
                        return;
                    }
                } else {
                    ui.ctx().set_cursor_icon(egui::CursorIcon::Grab);
                    if primary_pressed {
                        if let Some(pos) = pointer_pos {
                            if inner.contains(pos) {
                                app.dragging_minimap = true;
                                app.target_zoom = None;
                                pan_viewport_from_minimap(app, inner, pos);
                            }
                        }
                        return;
                    }
                }
                if scroll_delta.y.abs() > 0.1 {
                    let factor = (1.0 + scroll_delta.y * 0.0025).clamp(0.8, 1.25);
                    let base = app
                        .target_zoom
                        .map(|(z, ..)| z)
                        .unwrap_or(app.bridge.viewport.zoom);
                    let target = (base * factor).clamp(0.15, 4.0);
                    app.target_zoom = Some((
                        target,
                        canvas_rect.width() * 0.5,
                        canvas_rect.height() * 0.5,
                    ));
                    return;
                }
            }
        } else if !app.is_interacting() {
            let pill = minimap_restore_pill_rect(canvas_rect);
            if pointer_pos.is_some_and(|p| pill.contains(p)) {
                ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
                if primary_pressed {
                    app.show_minimap = true;
                    return;
                }
            }
        }
    }

    if response.hovered() {
        if (zoom_delta - 1.0).abs() > 0.001 {
            if let Some(pos) = pointer_pos {
                app.last_zoom_at = app.last_time;
                let new_zoom = app.bridge.viewport.zoom * zoom_delta;
                app.bridge.zoom_at(
                    new_zoom,
                    pos.x - canvas_rect.min.x,
                    pos.y - canvas_rect.min.y,
                );
            }
        } else if scroll_delta.x.abs() > 0.1 || scroll_delta.y.abs() > 0.1 {
            if (modifiers.ctrl || modifiers.command) && scroll_delta.y.abs() > 0.1 {
                if let Some(pos) = pointer_pos {
                    let factor = (1.0 + scroll_delta.y * 0.0025).clamp(0.8, 1.25);
                    let base = app
                        .target_zoom
                        .map(|(z, ..)| z)
                        .unwrap_or(app.bridge.viewport.zoom);
                    let target = (base * factor).clamp(0.15, 4.0);
                    app.target_zoom = Some((
                        target,
                        pos.x - canvas_rect.min.x,
                        pos.y - canvas_rect.min.y,
                    ));
                }
            } else if modifiers.shift && scroll_delta.x.abs() < 0.1 && scroll_delta.y.abs() > 0.1 {
                // Shift + vertical wheel pans horizontally
                app.target_zoom = None;
                pan_canvas_delta(app, Vec2::new(scroll_delta.y, 0.0));
            } else {
                // Supports horizontal thumb wheels (e.g. Logitech MX Master 4), trackpads & vertical scroll
                app.target_zoom = None;
                pan_canvas_delta(app, scroll_delta);
            }
        }
    }

    if let Some(pos) = pointer_pos {
        if response.hovered() && !app.is_interacting() {
            if is_3d && hit_test_z_handle_3d(app, canvas_rect, pos).is_some() {
                ui.ctx().set_cursor_icon(egui::CursorIcon::ResizeVertical);
            } else if !is_3d {
                if let Some((_, handle, _)) = hit_test_resize_handle(app, canvas_rect, pos) {
                    ui.ctx().set_cursor_icon(resize_handle_cursor(handle));
                }
            }
        }
        if response.hovered() && app.collab.connected {
            let wp = if is_3d {
                render3d::unproject_3d_plane(canvas_rect, app, pos, 0.0)
                    .unwrap_or_else(|| screen_to_world(canvas_rect, app, pos))
            } else {
                screen_to_world(canvas_rect, app, pos)
            };
            app.maybe_send_cursor(wp);
        }
    }

    // Hold-tap (long-press ~380ms) on a symbol toggles multi-select (touch-friendly Shift+Click)
    {
        let (now, prim_pressed, prim_down, prim_released, ptr_pos) = ui.input(|i| {
            (
                i.time,
                i.pointer.primary_pressed(),
                i.pointer.primary_down(),
                i.pointer.primary_released(),
                i.pointer.interact_pos(),
            )
        });
        if prim_pressed && !secondary_down && !middle_down && !app.hand_pan_mode {
            app.long_press_fired = false;
            if let Some(pos) = ptr_pos {
                if canvas_rect.contains(pos) {
                    let wp = if is_3d {
                        render3d::unproject_3d_plane(canvas_rect, app, pos, 0.0)
                            .unwrap_or_else(|| screen_to_world(canvas_rect, app, pos))
                    } else {
                        screen_to_world(canvas_rect, app, pos)
                    };
                    let hit_nid = if is_3d {
                        render3d::hit_test_node_3d(canvas_rect, app, pos)
                    } else {
                        app.bridge.scene.hit_test_node(wp)
                    };
                    app.long_press_start = Some((now, pos, hit_nid));
                } else {
                    app.long_press_start = None;
                }
            }
        }
        if prim_down {
            if let Some((start_t, start_pos, hit_opt)) = app.long_press_start {
                let moved_far = ptr_pos.is_some_and(|p| p.distance(start_pos) > 8.0);
                if moved_far || app.dragging_nodes || app.resizing_node.is_some() || app.connecting_from.is_some() {
                    app.long_press_start = None;
                } else if !app.long_press_fired {
                    if now - start_t >= 0.38 {
                        app.long_press_fired = true;
                        app.long_press_start = None;
                        if let Some(nid) = hit_opt {
                            app.bridge.selection.select_node(nid, true);
                            app.expand_selection_to_groups();
                            let cnt = app.bridge.selection.selected_nodes.len();
                            app.set_status(format!(
                                "Hold-tap: {} selected{}",
                                cnt,
                                if cnt >= 2 { " (tap Group to combine)" } else { "" }
                            ));
                            ui.ctx().request_repaint();
                        }
                    } else {
                        ui.ctx().request_repaint_after(std::time::Duration::from_millis(50));
                    }
                }
            }
        }
        if prim_released {
            app.long_press_start = None;
        }
    }

    if response.double_clicked() {
        if let Some(pos) = response.interact_pointer_pos() {
            if !is_3d {
                if let Some(hit) = hit_test_selected_edge_handle(app, canvas_rect, pos) {
                    match hit {
                        EdgeHandleHit::Waypoint(eid, wp_idx) => {
                            app.push_undo();
                            if let Some(e) = app.bridge.scene.get_edge_mut(eid) {
                                if wp_idx < e.waypoints.len() {
                                    e.waypoints.remove(wp_idx);
                                }
                            }
                            app.broadcast_scene_snapshot();
                            return;
                        }
                        EdgeHandleHit::SourceEnd(eid) => {
                            app.push_undo();
                            if let Some(e) = app.bridge.scene.get_edge_mut(eid) {
                                e.source_port = None;
                                e.source_anchor = None;
                            }
                            app.broadcast_scene_snapshot();
                            app.set_status("Start anchor set to Adaptive Auto");
                            return;
                        }
                        EdgeHandleHit::TargetEnd(eid) => {
                            app.push_undo();
                            if let Some(e) = app.bridge.scene.get_edge_mut(eid) {
                                e.target_port = None;
                                e.target_anchor = None;
                            }
                            app.broadcast_scene_snapshot();
                            app.set_status("End anchor set to Adaptive Auto");
                            return;
                        }
                        EdgeHandleHit::Midpoint(..) => {}
                    }
                }
            }
            let wp = if is_3d {
                render3d::unproject_3d_plane(canvas_rect, app, pos, 0.0)
                    .unwrap_or_else(|| screen_to_world(canvas_rect, app, pos))
            } else {
                screen_to_world(canvas_rect, app, pos)
            };
            let hit_nid = if is_3d {
                render3d::hit_test_node_3d(canvas_rect, app, pos)
            } else {
                app.bridge.scene.hit_test_node(wp)
            };
            let edge_tol = (10.0 / app.bridge.viewport.zoom).max(6.0);
            if let Some(eid) = hit_test_edge_over_node(app, wp, edge_tol, hit_nid) {
                app.bridge.selection.clear();
                app.bridge.selection.selected_edges.push(eid);
                app.start_edge_inline_edit(eid);
                return;
            }
            let spawn_textbox_in_section = hit_nid.and_then(|nid| {
                let n = app.bridge.scene.get_node(nid)?;
                let is_sec = n.is_section || matches!(n.shape, ShapeKind::Section | ShapeKind::IsoPlatform);
                if is_sec && wp.y > n.bounds.y + 32.0 {
                    Some(nid)
                } else {
                    None
                }
            });
            if hit_nid.is_none() || spawn_textbox_in_section.is_some() {
                app.push_undo();
                let nid = app.bridge.scene.allocate_id();
                let mut tb = Node::new_shape(
                    nid,
                    "Text",
                    Rect::new(wp.x - 80.0, wp.y - 22.0, 160.0, 44.0),
                    ShapeKind::TextBox,
                );
                if let Some(sec_id) = spawn_textbox_in_section {
                    tb.parent_id = Some(sec_id);
                }
                let max_z = app
                    .bridge
                    .scene
                    .nodes()
                    .iter()
                    .map(|n| n.z_index)
                    .max()
                    .unwrap_or(0);
                tb.z_index = max_z.saturating_add(1);
                app.bridge.scene.insert_node(tb);
                app.bridge.selection.select_node(nid, false);
                app.start_inline_edit(nid, false);
                app.broadcast_scene_snapshot();
                return;
            }
            if let Some(nid) = hit_nid {
                let node_info = app.bridge.scene.get_node(nid).map(|n| {
                    (
                        n.locked,
                        matches!(n.shape, ShapeKind::SketchPad),
                        n.sketch_pad_body_rect(),
                    )
                });
                app.bridge.selection.select_node(nid, false);
                if let Some((is_locked, is_sketch_pad, body_rect)) = node_info {
                    if is_locked {
                        app.set_status("Item is locked — right-click to Unlock");
                    } else if is_sketch_pad
                        && wp.x >= body_rect.x
                        && wp.x <= body_rect.right()
                        && wp.y >= body_rect.y
                        && wp.y <= body_rect.bottom()
                    {
                        app.drawing_pad_node = Some(nid);
                        app.active_sketch_stroke = None;
                        app.sketch_eraser_snapshot_pushed = false;
                        app.set_status("Sketch Pad draw mode active (Esc or click outside to exit)");
                    } else {
                        app.start_inline_edit(nid, false);
                    }
                }
                return;
            }
        }
    }

    if response.drag_started() && !secondary_down && !app.rmb_panning {
        app.finish_inline_edit(true);
        app.finish_edge_inline_edit(true);
        if let Some(pos) = response.interact_pointer_pos() {
            let start_pos = ui.input(|i| i.pointer.press_origin()).unwrap_or(pos);
            let wp = if is_3d {
                render3d::unproject_3d_plane(canvas_rect, app, start_pos, 0.0)
                    .unwrap_or_else(|| screen_to_world(canvas_rect, app, start_pos))
            } else {
                screen_to_world(canvas_rect, app, start_pos)
            };
            if middle_down || space_pan_ready {
                app.panning = true;
                app.target_zoom = None;
            } else if is_3d && modifiers.alt {
                app.orbiting_3d = true;
                app.target_zoom = None;
            } else if let Some((znid, start_z)) = hit_test_z_handle_3d(app, canvas_rect, start_pos) {
                app.push_undo();
                app.dragging_z_node = Some((znid, start_z, start_pos.y));
            } else if !is_3d && hit_test_selected_edge_handle(app, canvas_rect, start_pos).is_some() {
                if let Some(hit) = hit_test_selected_edge_handle(app, canvas_rect, start_pos) {
                    app.push_undo();
                    match hit {
                        EdgeHandleHit::SourceEnd(eid) => {
                            app.dragging_edge_end = Some((eid, true));
                        }
                        EdgeHandleHit::TargetEnd(eid) => {
                            app.dragging_edge_end = Some((eid, false));
                        }
                        EdgeHandleHit::Waypoint(eid, wp_idx) => {
                            app.dragging_waypoint = Some((eid, wp_idx));
                        }
                        EdgeHandleHit::Midpoint(eid, insert_idx, mid_w) => {
                            if let Some(e) = app.bridge.scene.get_edge_mut(eid) {
                                let idx = insert_idx.min(e.waypoints.len());
                                e.waypoints.insert(idx, mid_w);
                                app.dragging_waypoint = Some((eid, idx));
                            }
                        }
                    }
                }
            } else if !is_3d && hit_test_resize_handle(app, canvas_rect, start_pos).is_some() {
                if let Some((rid, handle, orig_bounds)) =
                    hit_test_resize_handle(app, canvas_rect, start_pos)
                {
                    app.push_undo();
                    app.resizing_node = Some((rid, handle, orig_bounds));
                    app.drag_origin_world = wp;
                }
            } else if let Some((nid, pid)) = hit_test_port(app, canvas_rect, start_pos) {
                app.connecting_from = Some((nid, pid));
                app.tap_connecting = false;
            } else {
                let hit_nid = if is_3d {
                    render3d::hit_test_node_3d(canvas_rect, app, start_pos)
                } else {
                    app.bridge.scene.hit_test_node(wp)
                };
                let edge_tol = (10.0 / app.bridge.viewport.zoom).max(6.0);
                let hit_edge_over_bg = hit_test_edge_over_node(app, wp, edge_tol, hit_nid);
                if let Some(eid) = hit_edge_over_bg {
                    if !app.bridge.selection.selected_edges.contains(&eid) {
                        if !modifiers.shift {
                            app.bridge.selection.clear();
                        }
                        app.bridge.selection.selected_edges.push(eid);
                    }
                } else if let Some(nid) = hit_nid {
                    let hit_locked_bg = app.bridge.scene.get_node(nid).is_some_and(|n| {
                        n.locked
                            && (n.is_section
                                || matches!(n.shape, ShapeKind::Section | ShapeKind::IsoPlatform))
                    });
                    if hit_locked_bg {
                        if app.hand_pan_mode {
                            app.panning = true;
                        } else {
                            app.marquee_screen = Some((start_pos, pos));
                        }
                    } else if app.collab.locked_by_other(nid).is_some() {
                        let label = app
                            .bridge
                            .scene
                            .get_node(nid)
                            .map(|n| n.title.clone())
                            .unwrap_or_else(|| format!("Node {nid}"));
                        app.collab.send(&ClientMsg::DuelStart {
                            item_id: nid,
                            item_label: label,
                        });
                    } else {
                        if !app.bridge.selection.selected_nodes.contains(&nid) {
                            app.bridge.selection.select_node(nid, modifiers.shift);
                            if !modifiers.alt {
                                app.expand_selection_to_groups();
                            }
                        }
                        let mut moving_ids: Vec<NodeId> = Vec::new();
                        for &sid in &app.bridge.selection.selected_nodes {
                            if app.bridge.scene.get_node(sid).is_none_or(|n| n.locked) {
                                continue;
                            }
                            if !moving_ids.contains(&sid) {
                                moving_ids.push(sid);
                            }
                            for did in app.bridge.scene.descendant_ids(sid) {
                                if !moving_ids.contains(&did) {
                                    moving_ids.push(did);
                                }
                            }
                        }
                        let start_positions: Vec<(NodeId, Point)> = moving_ids
                            .into_iter()
                            .filter_map(|id| {
                                app.bridge
                                    .scene
                                    .get_node(id)
                                    .filter(|n| !n.locked)
                                    .map(|n| (id, Point::new(n.bounds.x, n.bounds.y)))
                            })
                            .collect();
                        if !start_positions.is_empty() {
                            let drag_origin = if is_3d {
                                let plane_z = app
                                    .bridge
                                    .scene
                                    .get_node(nid)
                                    .map(|n| n.style.elevation_z)
                                    .unwrap_or(0.0);
                                render3d::unproject_3d_plane(canvas_rect, app, start_pos, plane_z)
                                    .unwrap_or(wp)
                            } else {
                                wp
                            };
                            app.push_undo();
                            app.dragging_nodes = true;
                            app.drag_origin_world = drag_origin;
                            app.drag_start_positions = start_positions;
                            app.active_guides.clear();
                            app.active_symmetry_guides.clear();
                            app.collab.send(&ClientMsg::Lock { item_id: nid });
                        }
                    }
                } else if app.hand_pan_mode {
                    app.panning = true;
                } else {
                    app.marquee_screen = Some((pos, pos));
                }
            }
        }
    }

    if response.dragged() && !app.rmb_panning {
        let delta = response.drag_delta();
        if app.orbiting_3d {
            app.camera_3d.yaw -= delta.x * 0.008;
            app.camera_3d.pitch = (app.camera_3d.pitch + delta.y * 0.008).clamp(0.08, 1.48);
            ui.ctx().set_cursor_icon(egui::CursorIcon::Grabbing);
        } else if let Some((znid, start_z, start_y)) = app.dragging_z_node {
            if let Some(cur_pos) = pointer_pos.or(response.interact_pointer_pos()) {
                let new_z = (start_z + (start_y - cur_pos.y) / app.bridge.viewport.zoom.max(0.1))
                    .clamp(0.0, 320.0);
                if let Some(node) = app.bridge.scene.get_node_mut(znid) {
                    node.style.elevation_z = new_z;
                }
            }
            ui.ctx().set_cursor_icon(egui::CursorIcon::ResizeVertical);
        } else if app.panning {
            pan_canvas_delta(app, delta);
            ui.ctx().set_cursor_icon(egui::CursorIcon::Grabbing);
        } else if let Some((eid, is_source)) = app.dragging_edge_end {
            if let Some(cur_pos) = pointer_pos.or(response.interact_pointer_pos()) {
                let cur_w = screen_to_world(canvas_rect, app, cur_pos);
                let hit_nid = app.bridge.scene.hit_test_node(cur_w).filter(|&nid| {
                    app.bridge.scene.get_node(nid).is_some_and(|n| {
                        !(n.is_section
                            || matches!(n.shape, ShapeKind::Section | ShapeKind::IsoPlatform))
                    })
                });
                let cur_end_nid = app.bridge.scene.get_edge(eid).map(|e| {
                    if is_source { e.source_node } else { e.target_node }
                });
                let target_nid = hit_nid.or(cur_end_nid);
                if let Some(nid) = target_nid {
                    if let Some(bounds) = app.bridge.scene.get_node(nid).map(|n| n.bounds) {
                        let srect = rect_to_screen(canvas_rect, app, bounds);
                        let border_band =
                            (srect.width().min(srect.height()) * 0.26).clamp(10.0, 22.0);
                        let inner = srect.shrink(border_band);
                        let in_core = hit_nid == Some(nid)
                            && inner.is_positive()
                            && inner.contains(cur_pos);
                        let new_anchor = if in_core {
                            None
                        } else {
                            Some(EdgeAnchor::from_point_on_rect(&bounds, cur_w, !modifiers.alt))
                        };
                        if let Some(e) = app.bridge.scene.get_edge_mut(eid) {
                            if is_source {
                                e.source_node = nid;
                                e.source_port = None;
                                e.source_anchor = new_anchor;
                            } else {
                                e.target_node = nid;
                                e.target_port = None;
                                e.target_anchor = new_anchor;
                            }
                        }
                    }
                }
            }
            ui.ctx().set_cursor_icon(egui::CursorIcon::Crosshair);
        } else if let Some((eid, wp_idx)) = app.dragging_waypoint {
            if let Some(cur_pos) = pointer_pos.or(response.interact_pointer_pos()) {
                let mut cur_w = screen_to_world(canvas_rect, app, cur_pos);
                app.active_guides.clear();
                app.active_symmetry_guides.clear();

                let drag_speed = ui.input(|i| i.pointer.velocity().length());
                if !modifiers.alt && drag_speed < 420.0 {
                    let thresh = (4.5 / app.bridge.viewport.zoom).clamp(3.0, 7.0);
                    let sym_thresh = (5.5 / app.bridge.viewport.zoom).clamp(4.0, 9.0);
                    let mut best_x: Option<(f32, f32, bool)> = None;
                    let mut best_y: Option<(f32, f32, bool)> = None;
                    let mut best_sym_x: Option<(f32, f32, crate::app::SymmetryGuide)> = None;
                    let mut best_sym_y: Option<(f32, f32, crate::app::SymmetryGuide)> = None;

                    if let Some(edge) = app.bridge.scene.get_edge(eid) {
                        let src_pt = app.bridge.scene.get_node(edge.source_node).map(|n| {
                            edge.source_port
                                .and_then(|pid| n.port_position(pid))
                                .unwrap_or_else(|| n.bounds.center())
                        });
                        let dst_pt = app.bridge.scene.get_node(edge.target_node).map(|n| {
                            edge.target_port
                                .and_then(|pid| n.port_position(pid))
                                .unwrap_or_else(|| n.bounds.center())
                        });
                        let prev_pt = if wp_idx > 0 {
                            edge.waypoints.get(wp_idx - 1).copied()
                        } else {
                            src_pt
                        };
                        let next_pt = edge.waypoints.get(wp_idx + 1).copied().or(dst_pt);

                        // 1. Direct alignment to adjacent anchors (prev/next port or waypoint)
                        for anchor in [prev_pt, next_pt].into_iter().flatten() {
                            let dx = anchor.x - cur_w.x;
                            if dx.abs() <= thresh && best_x.is_none_or(|(bd, ..)| dx.abs() < bd) {
                                best_x = Some((dx.abs(), anchor.x, false));
                            }
                            let dy = anchor.y - cur_w.y;
                            if dy.abs() <= thresh && best_y.is_none_or(|(bd, ..)| dy.abs() < bd) {
                                best_y = Some((dy.abs(), anchor.y, false));
                            }
                        }

                        // 2. Symmetry midpoint between prev & next anchor
                        if let (Some(p0), Some(p1)) = (prev_pt, next_pt) {
                            let half_x = (p1.x - p0.x).abs() * 0.5;
                            if half_x >= 18.0 {
                                let mid_x = (p0.x + p1.x) * 0.5;
                                let ad = (mid_x - cur_w.x).abs();
                                let sc = ad * 0.7;
                                if ad <= sym_thresh && best_sym_x.is_none_or(|(bd, ..)| sc < bd) {
                                    best_sym_x = Some((
                                        sc,
                                        mid_x,
                                        crate::app::SymmetryGuide {
                                            is_vertical_axis: true,
                                            axis_coord: mid_x,
                                            cross_coord: cur_w.y,
                                            distance: half_x,
                                            axis_ref_cross: (p0.y + p1.y) * 0.5,
                                        },
                                    ));
                                }
                            }
                            let half_y = (p1.y - p0.y).abs() * 0.5;
                            if half_y >= 18.0 {
                                let mid_y = (p0.y + p1.y) * 0.5;
                                let ad = (mid_y - cur_w.y).abs();
                                let sc = ad * 0.7;
                                if ad <= sym_thresh && best_sym_y.is_none_or(|(bd, ..)| sc < bd) {
                                    best_sym_y = Some((
                                        sc,
                                        mid_y,
                                        crate::app::SymmetryGuide {
                                            is_vertical_axis: false,
                                            axis_coord: mid_y,
                                            cross_coord: cur_w.x,
                                            distance: half_y,
                                            axis_ref_cross: (p0.x + p1.x) * 0.5,
                                        },
                                    ));
                                }
                            }
                        }

                        // 3. Direct alignment & mirror symmetry against other edges' waypoints across hub/nearby node axes
                        let mut other_wps: Vec<Point> = Vec::new();
                        for oe in app.bridge.scene.edges() {
                            for (wi, &wp) in oe.waypoints.iter().enumerate() {
                                if oe.id == eid && wi == wp_idx {
                                    continue;
                                }
                                if (wp.x - cur_w.x).abs() <= 720.0 && (wp.y - cur_w.y).abs() <= 720.0 {
                                    other_wps.push(wp);
                                    let adx = (wp.x - cur_w.x).abs();
                                    if adx <= thresh && best_x.is_none_or(|(bd, ..)| adx < bd) {
                                        best_x = Some((adx, wp.x, true));
                                    }
                                    let ady = (wp.y - cur_w.y).abs();
                                    if ady <= thresh && best_y.is_none_or(|(bd, ..)| ady < bd) {
                                        best_y = Some((ady, wp.y, true));
                                    }
                                }
                            }
                        }

                        if !other_wps.is_empty() && app.bridge.scene.nodes().len() <= 60 {
                            let mut axis_centers: Vec<Point> = Vec::new();
                            for n in app.bridge.scene.nodes() {
                                if !n.visible {
                                    continue;
                                }
                                let nc = n.bounds.center();
                                if (nc.x - cur_w.x).abs() <= 720.0 && (nc.y - cur_w.y).abs() <= 720.0 {
                                    axis_centers.push(nc);
                                }
                            }
                            for &m in &axis_centers {
                                for &w in &other_wps {
                                    let dist_x = (m.x - w.x).abs();
                                    if (18.0..=650.0).contains(&dist_x) {
                                        let mirror_x = 2.0 * m.x - w.x;
                                        let ad = (mirror_x - cur_w.x).abs();
                                        let sc = ad * 0.62;
                                        if ad <= sym_thresh && best_sym_x.is_none_or(|(bd, ..)| sc < bd) {
                                            best_sym_x = Some((
                                                sc,
                                                mirror_x,
                                                crate::app::SymmetryGuide {
                                                    is_vertical_axis: true,
                                                    axis_coord: m.x,
                                                    cross_coord: cur_w.y,
                                                    distance: dist_x,
                                                    axis_ref_cross: m.y,
                                                },
                                            ));
                                        }
                                    }
                                    let dist_y = (m.y - w.y).abs();
                                    if (18.0..=650.0).contains(&dist_y) {
                                        let mirror_y = 2.0 * m.y - w.y;
                                        let ad = (mirror_y - cur_w.y).abs();
                                        let sc = ad * 0.62;
                                        if ad <= sym_thresh && best_sym_y.is_none_or(|(bd, ..)| sc < bd) {
                                            best_sym_y = Some((
                                                sc,
                                                mirror_y,
                                                crate::app::SymmetryGuide {
                                                    is_vertical_axis: false,
                                                    axis_coord: m.y,
                                                    cross_coord: cur_w.x,
                                                    distance: dist_y,
                                                    axis_ref_cross: m.x,
                                                },
                                            ));
                                        }
                                    }
                                }
                            }
                        }
                    }

                    let use_sym_x = match (best_sym_x, best_x) {
                        (Some((ss, ..)), Some((as_, ..))) => ss < as_,
                        (Some(_), None) => true,
                        _ => false,
                    };
                    let use_sym_y = match (best_sym_y, best_y) {
                        (Some((ss, ..)), Some((as_, ..))) => ss < as_,
                        (Some(_), None) => true,
                        _ => false,
                    };

                    if use_sym_x {
                        if let Some((_, sx, mut sg)) = best_sym_x {
                            cur_w.x = sx;
                            if use_sym_y {
                                if let Some((_, sy, _)) = best_sym_y {
                                    sg.cross_coord = sy;
                                }
                            } else if let Some((_, sy, _)) = best_y {
                                sg.cross_coord = sy;
                            }
                            app.active_symmetry_guides.push(sg);
                        }
                    } else if let Some((_, sx, is_c)) = best_x {
                        cur_w.x = sx;
                        app.active_guides.push((true, sx, is_c));
                    }

                    if use_sym_y {
                        if let Some((_, sy, mut sg)) = best_sym_y {
                            cur_w.y = sy;
                            sg.cross_coord = cur_w.x;
                            app.active_symmetry_guides.push(sg);
                        }
                    } else if let Some((_, sy, is_c)) = best_y {
                        cur_w.y = sy;
                        app.active_guides.push((false, sy, is_c));
                    }
                }

                if let Some(e) = app.bridge.scene.get_edge_mut(eid) {
                    if let Some(pt) = e.waypoints.get_mut(wp_idx) {
                        *pt = cur_w;
                    }
                }
            }
            ui.ctx().set_cursor_icon(egui::CursorIcon::Grabbing);
        } else if let Some((rid, handle, orig)) = app.resizing_node {
            if let Some(cur_pos) = pointer_pos.or(response.interact_pointer_pos()) {
                let cur_w = screen_to_world(canvas_rect, app, cur_pos);
                let dx = cur_w.x - app.drag_origin_world.x;
                let dy = cur_w.y - app.drag_origin_world.y;
                let min_w = 40.0_f32;
                let min_h = 30.0_f32;
                let mut x0 = orig.x;
                let mut y0 = orig.y;
                let mut x1 = orig.x + orig.width;
                let mut y1 = orig.y + orig.height;
                match handle {
                    ResizeHandle::NW => {
                        x0 = (orig.x + dx).min(x1 - min_w);
                        y0 = (orig.y + dy).min(y1 - min_h);
                    }
                    ResizeHandle::N => {
                        y0 = (orig.y + dy).min(y1 - min_h);
                    }
                    ResizeHandle::NE => {
                        x1 = (orig.x + orig.width + dx).max(x0 + min_w);
                        y0 = (orig.y + dy).min(y1 - min_h);
                    }
                    ResizeHandle::E => {
                        x1 = (orig.x + orig.width + dx).max(x0 + min_w);
                    }
                    ResizeHandle::SE => {
                        x1 = (orig.x + orig.width + dx).max(x0 + min_w);
                        y1 = (orig.y + orig.height + dy).max(y0 + min_h);
                    }
                    ResizeHandle::S => {
                        y1 = (orig.y + orig.height + dy).max(y0 + min_h);
                    }
                    ResizeHandle::SW => {
                        x0 = (orig.x + dx).min(x1 - min_w);
                        y1 = (orig.y + orig.height + dy).max(y0 + min_h);
                    }
                    ResizeHandle::W => {
                        x0 = (orig.x + dx).min(x1 - min_w);
                    }
                }
                if modifiers.alt {
                    let cx = orig.x + orig.width * 0.5;
                    let cy = orig.y + orig.height * 0.5;
                    let half_w = ((x1 - x0) * 0.5).max(min_w * 0.5);
                    let half_h = ((y1 - y0) * 0.5).max(min_h * 0.5);
                    x0 = cx - half_w;
                    x1 = cx + half_w;
                    y0 = cy - half_h;
                    y1 = cy + half_h;
                }

                // Smart Resize Auto-Snap: snap moving edges AND match width/height of parallel sibling symbols
                app.active_guides.clear();
                app.active_symmetry_guides.clear();
                if !modifiers.alt {
                    let thresh = (6.0 / app.bridge.viewport.zoom).clamp(3.0, 10.0);
                    let moves_left = matches!(handle, ResizeHandle::W | ResizeHandle::NW | ResizeHandle::SW);
                    let moves_right = matches!(handle, ResizeHandle::E | ResizeHandle::NE | ResizeHandle::SE);
                    let moves_top = matches!(handle, ResizeHandle::N | ResizeHandle::NW | ResizeHandle::NE);
                    let moves_bottom = matches!(handle, ResizeHandle::S | ResizeHandle::SW | ResizeHandle::SE);
                    let self_is_section = app
                        .bridge
                        .scene
                        .get_node(rid)
                        .is_some_and(|n| n.is_section || matches!(n.shape, ShapeKind::Section));

                    // 1. Edge alignment snap (x0/x1 against sibling left/right, y0/y1 against sibling top/bottom)
                    let mut best_x_edge: Option<(f32, f32, f32, f32)> = None; // (dist, target_x, gy0, gy1)
                    let mut best_y_edge: Option<(f32, f32, f32, f32)> = None; // (dist, target_y, gx0, gx1)
                    // 2. Same-size (parallel width / height) match snap
                    let mut best_w_match: Option<(f32, f32, Rect)> = None; // (dist, target_w, other_bounds)
                    let mut best_h_match: Option<(f32, f32, Rect)> = None; // (dist, target_h, other_bounds)

                    let cur_w = (x1 - x0).max(min_w);
                    let cur_h = (y1 - y0).max(min_h);

                    for other in app.bridge.scene.nodes() {
                        if !other.visible || other.id == rid {
                            continue;
                        }
                        let other_is_section =
                            other.is_section || matches!(other.shape, ShapeKind::Section);
                        if other_is_section != self_is_section {
                            continue;
                        }
                        let ob = other.bounds;
                        if moves_left || moves_right {
                            let moving_x = if moves_right { x1 } else { x0 };
                            for &cand_x in &[ob.x, ob.right()] {
                                let d = (moving_x - cand_x).abs();
                                if d <= thresh && best_x_edge.is_none_or(|(bd, ..)| d < bd) {
                                    best_x_edge = Some((d, cand_x, y0.min(ob.y), y1.max(ob.bottom())));
                                }
                            }
                            let dw = (cur_w - ob.width).abs();
                            if dw <= thresh && best_w_match.is_none_or(|(bd, ..)| dw < bd) {
                                best_w_match = Some((dw, ob.width, ob));
                            }
                        }
                        if moves_top || moves_bottom {
                            let moving_y = if moves_bottom { y1 } else { y0 };
                            for &cand_y in &[ob.y, ob.bottom()] {
                                let d = (moving_y - cand_y).abs();
                                if d <= thresh && best_y_edge.is_none_or(|(bd, ..)| d < bd) {
                                    best_y_edge = Some((d, cand_y, x0.min(ob.x), x1.max(ob.right())));
                                }
                            }
                            let dh = (cur_h - ob.height).abs();
                            if dh <= thresh && best_h_match.is_none_or(|(bd, ..)| dh < bd) {
                                best_h_match = Some((dh, ob.height, ob));
                            }
                        }
                    }

                    if let Some((_, tx, _gy0, _gy1)) = best_x_edge {
                        if moves_right {
                            x1 = tx.max(x0 + min_w);
                        } else if moves_left {
                            x0 = tx.min(x1 - min_w);
                        }
                        app.active_guides.push((true, tx, false));
                    } else if let Some((_, tw, ob)) = best_w_match {
                        if moves_right {
                            x1 = x0 + tw.max(min_w);
                        } else if moves_left {
                            x0 = x1 - tw.max(min_w);
                        }
                        app.active_guides.push((true, if moves_right { x1 } else { x0 }, true));
                        app.active_guides.push((true, ob.right(), true));
                    }

                    if let Some((_, ty, _gx0, _gx1)) = best_y_edge {
                        if moves_bottom {
                            y1 = ty.max(y0 + min_h);
                        } else if moves_top {
                            y0 = ty.min(y1 - min_h);
                        }
                        app.active_guides.push((false, ty, false));
                    } else if let Some((_, th, ob)) = best_h_match {
                        if moves_bottom {
                            y1 = y0 + th.max(min_h);
                        } else if moves_top {
                            y0 = y1 - th.max(min_h);
                        }
                        app.active_guides.push((false, if moves_bottom { y1 } else { y0 }, true));
                        app.active_guides.push((false, ob.bottom(), true));
                    }
                }

                let nb = Rect::new(x0, y0, (x1 - x0).max(min_w), (y1 - y0).max(min_h));
                app.bridge.scene.resize_node(rid, nb, modifiers.shift);
                if let Some(nm) = app.bridge.scene.get_node_mut(rid) {
                    if matches!(nm.port_density, rustflow_core::PortDensity::Auto) {
                        nm.rebuild_ports();
                    }
                }
                ui.ctx().set_cursor_icon(resize_handle_cursor(handle));
            }
        } else if app.dragging_nodes {
            if let Some(cur_pos) = pointer_pos.or(response.interact_pointer_pos()) {
                let cur_w = if is_3d {
                    let plane_z = app
                        .drag_start_positions
                        .first()
                        .and_then(|&(pid, _)| app.bridge.scene.get_node(pid))
                        .map(|n| n.style.elevation_z)
                        .unwrap_or(0.0);
                    render3d::unproject_3d_plane(canvas_rect, app, cur_pos, plane_z)
                        .unwrap_or_else(|| screen_to_world(canvas_rect, app, cur_pos))
                } else {
                    screen_to_world(canvas_rect, app, cur_pos)
                };
                let mut dx = cur_w.x - app.drag_origin_world.x;
                let mut dy = cur_w.y - app.drag_origin_world.y;
                app.active_guides.clear();
                app.active_symmetry_guides.clear();

                let drag_speed = ui.input(|i| i.pointer.velocity().length());
                if !modifiers.alt && drag_speed < 380.0 {
                    if let Some(&(primary_id, primary_start)) = app.drag_start_positions.first() {
                        if let Some(pnode) = app.bridge.scene.get_node(primary_id) {
                            let pw = pnode.bounds.width;
                            let ph = pnode.bounds.height;
                            let raw_x = primary_start.x + dx;
                            let raw_y = primary_start.y + dy;
                            let thresh = (3.5 / app.bridge.viewport.zoom).clamp(2.5, 5.5);

                            let mut best_x: Option<(f32, f32, f32, bool)> = None;
                            let mut best_y: Option<(f32, f32, f32, bool)> = None;

                            if app.bridge.scene.nodes().len() <= 60 {
                                for other in app.bridge.scene.nodes() {
                                    if !other.visible
                                        || app.drag_start_positions.iter().any(|(id, _)| *id == other.id)
                                    {
                                        continue;
                                    }
                                    let ob = other.bounds;
                                    let close_y = (raw_y + ph * 0.5 - ob.center().y).abs() <= 420.0;
                                    let close_x = (raw_x + pw * 0.5 - ob.center().x).abs() <= 420.0;
                                    if close_y {
                                        let x_pairs = [
                                            (raw_x + pw * 0.5, ob.center().x, true),
                                            (raw_x, ob.x, false),
                                            (raw_x + pw, ob.right(), false),
                                        ];
                                        for (a, target, is_center) in x_pairs {
                                            let diff = target - a;
                                            let ad = diff.abs();
                                            let score = if is_center { ad * 0.7 } else { ad };
                                            if ad <= thresh && best_x.is_none_or(|(bd, ..)| score < bd) {
                                                best_x = Some((score, diff, target, is_center));
                                            }
                                        }
                                    }
                                    if close_x {
                                        let y_pairs = [
                                            (raw_y + ph * 0.5, ob.center().y, true),
                                            (raw_y, ob.y, false),
                                            (raw_y + ph, ob.bottom(), false),
                                        ];
                                        for (a, target, is_center) in y_pairs {
                                            let diff = target - a;
                                            let ad = diff.abs();
                                            let score = if is_center { ad * 0.7 } else { ad };
                                            if ad <= thresh && best_y.is_none_or(|(bd, ..)| score < bd) {
                                                best_y = Some((score, diff, target, is_center));
                                            }
                                        }
                                    }
                                }
                            }

                            for edge in app.bridge.scene.edges() {
                                let pair = if edge.source_node == primary_id
                                    && !app.drag_start_positions.iter().any(|(id, _)| *id == edge.target_node)
                                {
                                    Some((edge.source_port, edge.target_node, edge.target_port))
                                } else if edge.target_node == primary_id
                                    && !app.drag_start_positions.iter().any(|(id, _)| *id == edge.source_node)
                                {
                                    Some((edge.target_port, edge.source_node, edge.source_port))
                                } else {
                                    None
                                };
                                if let Some((my_pid, other_nid, other_pid)) = pair {
                                    if let Some(other_node) = app.bridge.scene.get_node(other_nid) {
                                        let my_rel = my_pid
                                            .and_then(|pid| pnode.port_position(pid))
                                            .map(|pt| Point::new(pt.x - pnode.bounds.x, pt.y - pnode.bounds.y))
                                            .unwrap_or_else(|| Point::new(pw * 0.5, ph * 0.5));
                                        let other_pt = other_pid
                                            .and_then(|pid| other_node.port_position(pid))
                                            .unwrap_or_else(|| other_node.bounds.center());
                                        let diff_x = other_pt.x - (raw_x + my_rel.x);
                                        let ad_x = diff_x.abs();
                                        let score_x = ad_x * 0.5;
                                        if ad_x <= thresh && best_x.is_none_or(|(bd, ..)| score_x < bd) {
                                            best_x = Some((score_x, diff_x, other_pt.x, true));
                                        }
                                        let diff_y = other_pt.y - (raw_y + my_rel.y);
                                        let ad_y = diff_y.abs();
                                        let score_y = ad_y * 0.5;
                                        if ad_y <= thresh && best_y.is_none_or(|(bd, ..)| score_y < bd) {
                                            best_y = Some((score_y, diff_y, other_pt.y, true));
                                        }
                                    }
                                }
                            }

                            // Symmetry / Mirror snap: snap to mirrored position across a center node (2*M - A)
                            // or exact midpoint between two sibling nodes ((A + M) / 2) on both X and Y axes.
                            let mut best_sym_x: Option<(f32, f32, crate::app::SymmetryGuide)> = None;
                            let mut best_sym_y: Option<(f32, f32, crate::app::SymmetryGuide)> = None;
                            if app.bridge.scene.nodes().len() <= 60 {
                                let raw_cx = raw_x + pw * 0.5;
                                let raw_cy = raw_y + ph * 0.5;
                                let sym_thresh = (5.0 / app.bridge.viewport.zoom).clamp(3.5, 8.0);
                                let mut nearby: Vec<Point> = Vec::new();
                                for other in app.bridge.scene.nodes() {
                                    if !other.visible
                                        || app.drag_start_positions.iter().any(|(id, _)| *id == other.id)
                                    {
                                        continue;
                                    }
                                    let oc = other.bounds.center();
                                    if (oc.x - raw_cx).abs() <= 720.0 && (oc.y - raw_cy).abs() <= 720.0 {
                                        nearby.push(oc);
                                    }
                                }
                                for i in 0..nearby.len() {
                                    let m = nearby[i];
                                    for j in 0..nearby.len() {
                                        if i == j {
                                            continue;
                                        }
                                        let a = nearby[j];
                                        // Horizontal mirror across m.x
                                        let dist_x = (m.x - a.x).abs();
                                        if (24.0..=650.0).contains(&dist_x)
                                            && (a.y - raw_cy).abs() <= 460.0
                                            && (m.y - raw_cy).abs() <= 560.0
                                        {
                                            let mirror_cx = 2.0 * m.x - a.x;
                                            let diff = mirror_cx - raw_cx;
                                            let ad = diff.abs();
                                            let score = ad * 0.65;
                                            if ad <= sym_thresh && best_sym_x.is_none_or(|(bd, ..)| score < bd) {
                                                best_sym_x = Some((
                                                    score,
                                                    diff,
                                                    crate::app::SymmetryGuide {
                                                        is_vertical_axis: true,
                                                        axis_coord: m.x,
                                                        cross_coord: raw_cy,
                                                        distance: dist_x,
                                                        axis_ref_cross: m.y,
                                                    },
                                                ));
                                            }
                                            if i < j {
                                                let half_x = dist_x * 0.5;
                                                if half_x >= 24.0 {
                                                    let mid_cx = (m.x + a.x) * 0.5;
                                                    let diff = mid_cx - raw_cx;
                                                    let ad = diff.abs();
                                                    let score = ad * 0.68;
                                                    if ad <= sym_thresh && best_sym_x.is_none_or(|(bd, ..)| score < bd) {
                                                        best_sym_x = Some((
                                                            score,
                                                            diff,
                                                            crate::app::SymmetryGuide {
                                                                is_vertical_axis: true,
                                                                axis_coord: mid_cx,
                                                                cross_coord: raw_cy,
                                                                distance: half_x,
                                                                axis_ref_cross: (m.y + a.y) * 0.5,
                                                            },
                                                        ));
                                                    }
                                                }
                                            }
                                        }
                                        // Vertical mirror across m.y
                                        let dist_y = (m.y - a.y).abs();
                                        if (24.0..=650.0).contains(&dist_y)
                                            && (a.x - raw_cx).abs() <= 460.0
                                            && (m.x - raw_cx).abs() <= 560.0
                                        {
                                            let mirror_cy = 2.0 * m.y - a.y;
                                            let diff = mirror_cy - raw_cy;
                                            let ad = diff.abs();
                                            let score = ad * 0.65;
                                            if ad <= sym_thresh && best_sym_y.is_none_or(|(bd, ..)| score < bd) {
                                                best_sym_y = Some((
                                                    score,
                                                    diff,
                                                    crate::app::SymmetryGuide {
                                                        is_vertical_axis: false,
                                                        axis_coord: m.y,
                                                        cross_coord: raw_cx,
                                                        distance: dist_y,
                                                        axis_ref_cross: m.x,
                                                    },
                                                ));
                                            }
                                            if i < j {
                                                let half_y = dist_y * 0.5;
                                                if half_y >= 24.0 {
                                                    let mid_cy = (m.y + a.y) * 0.5;
                                                    let diff = mid_cy - raw_cy;
                                                    let ad = diff.abs();
                                                    let score = ad * 0.68;
                                                    if ad <= sym_thresh && best_sym_y.is_none_or(|(bd, ..)| score < bd) {
                                                        best_sym_y = Some((
                                                            score,
                                                            diff,
                                                            crate::app::SymmetryGuide {
                                                                is_vertical_axis: false,
                                                                axis_coord: mid_cy,
                                                                cross_coord: raw_cx,
                                                                distance: half_y,
                                                                axis_ref_cross: (m.x + a.x) * 0.5,
                                                            },
                                                        ));
                                                    }
                                                }
                                            }
                                        }
                                    }
                                }
                            }

                            let use_sym_x = match (best_sym_x, best_x) {
                                (Some((ss, ..)), Some((as_, ..))) => ss < as_,
                                (Some(_), None) => true,
                                _ => false,
                            };
                            let use_sym_y = match (best_sym_y, best_y) {
                                (Some((ss, ..)), Some((as_, ..))) => ss < as_,
                                (Some(_), None) => true,
                                _ => false,
                            };

                            if use_sym_x {
                                if let Some((_, snap_dx, mut sg)) = best_sym_x {
                                    dx += snap_dx;
                                    if let Some((_, snap_dy, ..)) = if use_sym_y { None } else { best_y } {
                                        sg.cross_coord = raw_y + ph * 0.5 + snap_dy;
                                    } else if let Some((_, snap_dy, _)) = best_sym_y {
                                        if use_sym_y {
                                            sg.cross_coord = raw_y + ph * 0.5 + snap_dy;
                                        }
                                    }
                                    app.active_symmetry_guides.push(sg);
                                }
                            } else if let Some((_, snap_dx, guide_x, is_c)) = best_x {
                                dx += snap_dx;
                                app.active_guides.push((true, guide_x, is_c));
                            }

                            if use_sym_y {
                                if let Some((_, snap_dy, mut sg)) = best_sym_y {
                                    dy += snap_dy;
                                    sg.cross_coord = primary_start.x + dx + pw * 0.5;
                                    app.active_symmetry_guides.push(sg);
                                }
                            } else if let Some((_, snap_dy, guide_y, is_c)) = best_y {
                                dy += snap_dy;
                                app.active_guides.push((false, guide_y, is_c));
                            }
                        }
                    }
                }

                for i in 0..app.drag_start_positions.len() {
                    let (nid, start_pt) = app.drag_start_positions[i];
                    if let Some(node) = app.bridge.scene.get_node_mut(nid) {
                        if !node.locked {
                            node.bounds.x = start_pt.x + dx;
                            node.bounds.y = start_pt.y + dy;
                        }
                    }
                }
            }
        } else if let Some((start_s, _)) = app.marquee_screen {
            if let Some(cur) = response.interact_pointer_pos() {
                app.marquee_screen = Some((start_s, cur));
            }
        }
    }

    // Edge auto-pan when dragging nodes, waypoints, connectors, resizing, or marquee near canvas borders.
    let active_content_drag = app.dragging_nodes
        || app.dragging_waypoint.is_some()
        || app.dragging_edge_end.is_some()
        || app.resizing_node.is_some()
        || app.connecting_from.is_some()
        || app.marquee_screen.is_some();
    if active_content_drag {
        if let Some(pos) = pointer_pos {
            const EDGE_MARGIN: f32 = 30.0;
            const MAX_SPEED_PX_PER_SEC: f32 = 620.0;
            let mut vx = 0.0_f32;
            let mut vy = 0.0_f32;
            if pos.x < canvas_rect.min.x + EDGE_MARGIN {
                let t = ((canvas_rect.min.x + EDGE_MARGIN - pos.x) / EDGE_MARGIN).clamp(0.0, 1.5);
                vx = t * MAX_SPEED_PX_PER_SEC;
            } else if pos.x > canvas_rect.max.x - EDGE_MARGIN {
                let t = ((pos.x - (canvas_rect.max.x - EDGE_MARGIN)) / EDGE_MARGIN).clamp(0.0, 1.5);
                vx = -t * MAX_SPEED_PX_PER_SEC;
            }
            if pos.y < canvas_rect.min.y + EDGE_MARGIN {
                let t = ((canvas_rect.min.y + EDGE_MARGIN - pos.y) / EDGE_MARGIN).clamp(0.0, 1.5);
                vy = t * MAX_SPEED_PX_PER_SEC;
            } else if pos.y > canvas_rect.max.y - EDGE_MARGIN {
                let t = ((pos.y - (canvas_rect.max.y - EDGE_MARGIN)) / EDGE_MARGIN).clamp(0.0, 1.5);
                vy = -t * MAX_SPEED_PX_PER_SEC;
            }
            if vx.abs() > 0.1 || vy.abs() > 0.1 {
                let dx = vx * dt;
                let dy = vy * dt;
                pan_canvas_delta(app, Vec2::new(dx, dy));
                if let Some((ref mut start_s, _)) = app.marquee_screen {
                    start_s.x += dx;
                    start_s.y += dy;
                }
                ui.ctx().request_repaint();
            }
        }
    }

    if response.drag_stopped() || (!primary_down && !middle_down && !secondary_down && app.is_interacting()) {
        if !app.tap_connecting {
            if let Some((src_nid, src_pid)) = app.connecting_from.take() {
                if let Some(pos) = response.interact_pointer_pos().or(pointer_pos) {
                    let wp = if is_3d {
                        let plane_z = app
                            .bridge
                            .scene
                            .get_node(src_nid)
                            .map(|n| n.style.elevation_z)
                            .unwrap_or(0.0);
                        render3d::unproject_3d_plane(canvas_rect, app, pos, plane_z)
                            .unwrap_or_else(|| screen_to_world(canvas_rect, app, pos))
                    } else {
                        screen_to_world(canvas_rect, app, pos)
                    };
                    if let Some((dst_nid, dst_pid, dst_anchor, _)) =
                        resolve_connect_target(app, canvas_rect, pos, wp, src_nid, src_pid)
                    {
                        app.push_undo();
                        let eid = app.bridge.scene.allocate_id();
                        let mut edge = Edge::new_bezier(eid, src_nid, dst_nid);
                        edge.source_port = Some(src_pid);
                        edge.target_port = dst_pid;
                        edge.target_anchor = dst_anchor;
                        edge.kind = app.default_edge_kind;
                        edge.arrow = app.default_edge_arrow;
                        edge.animation = app.default_edge_animation(edge.stroke);
                        match edge.animation {
                            EdgeAnimation::ErrorPacket { .. } => {
                                edge.hit_effect = rustflow_core::NodeHitEffect::ErrorShake;
                            }
                            EdgeAnimation::WarningIssue { .. } => {
                                edge.hit_effect = rustflow_core::NodeHitEffect::WarningAlert;
                            }
                            _ => {}
                        }
                        app.bridge.scene.insert_edge(edge);
                        app.broadcast_scene_snapshot();
                    }
                }
            }
        }
        if app.dragging_nodes {
            if app.snap_to_grid
                && app.active_guides.is_empty()
                && app.active_symmetry_guides.is_empty()
                && !modifiers.alt
            {
                let g = app.bridge.viewport.grid_size.max(4.0);
                if let Some(&(primary_id, _)) = app.drag_start_positions.first() {
                    if let Some(n) = app.bridge.scene.get_node(primary_id) {
                        let sdx = (n.bounds.x / g).round() * g - n.bounds.x;
                        let sdy = (n.bounds.y / g).round() * g - n.bounds.y;
                        let moved: Vec<NodeId> =
                            app.drag_start_positions.iter().map(|(id, _)| *id).collect();
                        for mid in moved {
                            if let Some(mn) = app.bridge.scene.get_node(mid) {
                                app.bridge.scene.move_node_to(
                                    mid,
                                    Point::new(mn.bounds.x + sdx, mn.bounds.y + sdy),
                                );
                            }
                        }
                    }
                }
            }
            app.bridge.scene.rebuild_spatial_index();
            let ids = app.bridge.selection.selected_nodes.clone();
            for nid in ids {
                app.bridge.scene.auto_attach_to_section(nid);
            }
            app.broadcast_scene_snapshot();
        }
        if app.dragging_edge_end.take().is_some() {
            app.bridge.scene.rebuild_spatial_index();
            app.broadcast_scene_snapshot();
        }
        if let Some((eid, wp_idx)) = app.dragging_waypoint.take() {
            if app.snap_to_grid
                && app.active_guides.is_empty()
                && app.active_symmetry_guides.is_empty()
                && !modifiers.alt
            {
                let g = app.bridge.viewport.grid_size.max(4.0);
                if let Some(e) = app.bridge.scene.get_edge_mut(eid) {
                    if let Some(pt) = e.waypoints.get_mut(wp_idx) {
                        pt.x = (pt.x / g).round() * g;
                        pt.y = (pt.y / g).round() * g;
                    }
                }
            }
            app.broadcast_scene_snapshot();
        }
        if app.resizing_node.is_some() {
            app.broadcast_scene_snapshot();
        }
        if app.dragging_z_node.take().is_some() {
            app.broadcast_scene_snapshot();
        }
        if let Some((start_s, cur_s)) = app.marquee_screen.take() {
            let mrect = EguiRect::from_two_pos(start_s, cur_s);
            let w0 = if is_3d {
                render3d::unproject_3d_plane(canvas_rect, app, mrect.min, 0.0)
                    .unwrap_or_else(|| screen_to_world(canvas_rect, app, mrect.min))
            } else {
                screen_to_world(canvas_rect, app, mrect.min)
            };
            let w1 = if is_3d {
                render3d::unproject_3d_plane(canvas_rect, app, mrect.max, 0.0)
                    .unwrap_or_else(|| screen_to_world(canvas_rect, app, mrect.max))
            } else {
                screen_to_world(canvas_rect, app, mrect.max)
            };
            let wrect = Rect::new(
                w0.x.min(w1.x),
                w0.y.min(w1.y),
                (w1.x - w0.x).abs(),
                (w1.y - w0.y).abs(),
            );
            app.bridge.selection.clear();
            for n in app.bridge.scene.nodes() {
                if !n.visible || n.locked {
                    continue;
                }
                let hit = if is_3d {
                    wrect.intersects(&n.bounds)
                        || render3d::node_top_screen_bounds_3d(canvas_rect, app, n)
                            .is_some_and(|(srect, _, _)| mrect.intersects(srect))
                } else {
                    wrect.intersects(&n.bounds)
                };
                if hit {
                    app.bridge.selection.selected_nodes.push(n.id);
                }
            }
        }
        app.panning = false;
        app.orbiting_3d = false;
        app.dragging_z_node = None;
        app.rmb_panning = false;
        app.rmb_press_origin = None;
        app.dragging_nodes = false;
        app.drag_start_positions.clear();
        app.active_guides.clear();
        app.active_symmetry_guides.clear();
        app.resizing_node = None;
    }

    if response.clicked() {
        app.finish_inline_edit(true);
        if let Some(pos) = response.interact_pointer_pos() {
            let wp = if is_3d {
                render3d::unproject_3d_plane(canvas_rect, app, pos, 0.0)
                    .unwrap_or_else(|| screen_to_world(canvas_rect, app, pos))
            } else {
                screen_to_world(canvas_rect, app, pos)
            };

            // Tap-to-Connect (ideal for smartphones & touchscreens):
            // 1. If already armed, tapping any target port or node creates the edge immediately.
            // 2. If not armed, tapping a green port arms Tap-to-Connect mode.
            if app.tap_connecting {
                if let Some((src_nid, src_pid)) = app.connecting_from.take() {
                    app.tap_connecting = false;
                    let target = resolve_connect_target(app, canvas_rect, pos, wp, src_nid, src_pid)
                        .filter(|(dst_nid, _, _, _)| *dst_nid != src_nid)
                        .map(|(dst_nid, dst_pid, dst_anchor, _)| (dst_nid, dst_pid, dst_anchor));
                    if let Some((dst_nid, dst_pid, dst_anchor)) = target {
                        app.push_undo();
                        let eid = app.bridge.scene.allocate_id();
                        let mut edge = Edge::new_bezier(eid, src_nid, dst_nid);
                        edge.source_port = Some(src_pid);
                        edge.target_port = dst_pid;
                        edge.target_anchor = dst_anchor;
                        edge.kind = app.default_edge_kind;
                        edge.arrow = app.default_edge_arrow;
                        edge.animation = app.default_edge_animation(edge.stroke);
                        match edge.animation {
                            EdgeAnimation::ErrorPacket { .. } => {
                                edge.hit_effect = rustflow_core::NodeHitEffect::ErrorShake;
                            }
                            EdgeAnimation::WarningIssue { .. } => {
                                edge.hit_effect = rustflow_core::NodeHitEffect::WarningAlert;
                            }
                            _ => {}
                        }
                        app.bridge.scene.insert_edge(edge);
                        app.broadcast_scene_snapshot();
                        app.set_status("Connected!");
                    } else {
                        app.set_status("Connection cancelled");
                    }
                    return;
                }
                app.tap_connecting = false;
            } else if let Some((nid, pid)) = hit_test_port(app, canvas_rect, pos) {
                app.connecting_from = Some((nid, pid));
                app.tap_connecting = true;
                app.toast = None;
                return;
            }

            let hit_nid = if is_3d {
                render3d::hit_test_node_3d(canvas_rect, app, pos)
            } else {
                app.bridge.scene.hit_test_node(wp)
            };
            let edge_tol = (10.0 / app.bridge.viewport.zoom).max(6.0);
            let hit_edge_over_bg = hit_test_edge_over_node(app, wp, edge_tol, hit_nid);
            if let Some(eid) = hit_edge_over_bg {
                if modifiers.shift {
                    if let Some(idx) = app
                        .bridge
                        .selection
                        .selected_edges
                        .iter()
                        .position(|&id| id == eid)
                    {
                        app.bridge.selection.selected_edges.remove(idx);
                    } else {
                        app.bridge.selection.selected_edges.push(eid);
                    }
                } else {
                    app.bridge.selection.clear();
                    app.bridge.selection.selected_edges.push(eid);
                }
            } else if let Some(nid) = hit_nid {
                let mut toggled_special = false;
                // Check inline Scenario pills in a Scenario Boundary Section's header
                if app.bridge.scene.is_scenario_boundary(nid) {
                    if let Some(sec_node) = app.bridge.scene.get_node(nid) {
                        let b = sec_node.bounds;
                        let srect = EguiRect::from_min_max(
                            super::world_to_screen(canvas_rect, app, Point::new(b.x, b.y)),
                            super::world_to_screen(canvas_rect, app, Point::new(b.x + b.width, b.y + b.height)),
                        );
                        let zoom = app.bridge.viewport.zoom;
                        let header_h = (24.0 * zoom).clamp(4.0, 96.0);
                        if pos.y <= srect.min.y + header_h + 2.0 {
                            let pills = super::render::section_scenario_pill_rects(
                                srect,
                                header_h,
                                zoom,
                                nid,
                                &app.bridge.scene,
                            );
                            for (prect, _, _, _, action) in pills {
                                if prect.expand(2.0).contains(pos) {
                                    match action {
                                        super::render::SectionScenarioPillAction::SelectBase => {
                                            app.bridge.scene.switch_scope_scenario(nid, None);
                                            app.mark_dirty();
                                        }
                                        super::render::SectionScenarioPillAction::SelectScenario(sid) => {
                                            app.bridge.scene.switch_scope_scenario(nid, Some(&sid));
                                            app.mark_dirty();
                                        }
                                        super::render::SectionScenarioPillAction::AddScenario => {
                                            let n = app
                                                .bridge
                                                .scene
                                                .scenario_scope(nid)
                                                .map(|s| s.scenarios.len())
                                                .unwrap_or(0)
                                                + 1;
                                            app.bridge.scene.create_scope_scenario(nid, format!("Scenario {n}"), false);
                                            app.mark_dirty();
                                        }
                                    }
                                    toggled_special = true;
                                    break;
                                }
                            }
                        }
                    }
                }
                if !toggled_special {
                if let Some(node) = app.bridge.scene.get_node_mut(nid) {
                    if matches!(node.shape, ShapeKind::Collapsible) && wp.y <= node.bounds.y + 32.0 {
                        node.collapsed = !node.collapsed;
                        toggled_special = true;
                    } else if matches!(node.shape, ShapeKind::FolderTree) && wp.y > node.bounds.y + 24.0 {
                        let row_idx = ((wp.y - node.bounds.y - 26.0) / 20.0).floor() as usize;
                        let mut visible_idx = 0usize;
                        let mut hidden_depth: Option<u8> = None;
                        for item in &mut node.tree_items {
                            if let Some(hd) = hidden_depth {
                                if item.depth > hd {
                                    continue;
                                } else {
                                    hidden_depth = None;
                                }
                            }
                            if visible_idx == row_idx && item.is_folder {
                                item.expanded = !item.expanded;
                                toggled_special = true;
                                break;
                            }
                            if item.is_folder && !item.expanded {
                                hidden_depth = Some(item.depth);
                            }
                            visible_idx += 1;
                        }
                    }
                }
                }
                if !toggled_special {
                    if app.collab.locked_by_other(nid).is_some() {
                        let label = app
                            .bridge
                            .scene
                            .get_node(nid)
                            .map(|n| n.title.clone())
                            .unwrap_or_else(|| format!("Node {nid}"));
                        app.collab.send(&ClientMsg::DuelStart {
                            item_id: nid,
                            item_label: label,
                        });
                    } else {
                        if app.long_press_fired {
                            app.long_press_fired = false;
                            return;
                        }
                        app.bridge.selection.select_node(nid, modifiers.shift);
                        if !modifiers.alt {
                            app.expand_selection_to_groups();
                        }
                        app.collab.send(&ClientMsg::Lock { item_id: nid });
                    }
                }
            } else {
                app.bridge.selection.clear();
            }
        }
    }
}

pub(super) fn render_context_menu(app: &mut BohatDrawApp, response: &egui::Response, canvas_rect: EguiRect) {
    if app.rmb_panning || app.suppress_context_menu {
        return;
    }
    if response.secondary_clicked() {
        if let Some(pos) = response.interact_pointer_pos() {
            let is_3d = app.camera_3d.is_active();
            let wp = if is_3d {
                render3d::unproject_3d_plane(canvas_rect, app, pos, 0.0)
                    .unwrap_or_else(|| screen_to_world(canvas_rect, app, pos))
            } else {
                screen_to_world(canvas_rect, app, pos)
            };
            let hit_nid = if is_3d {
                render3d::hit_test_node_3d(canvas_rect, app, pos)
            } else {
                app.bridge.scene.hit_test_node(wp)
            };
            let edge_tol = (10.0 / app.bridge.viewport.zoom).max(6.0);
            let hit_edge_over_bg = hit_test_edge_over_node(app, wp, edge_tol, hit_nid);
            if let Some(eid) = hit_edge_over_bg {
                if !app.bridge.selection.selected_edges.contains(&eid) {
                    app.bridge.selection.clear();
                    app.bridge.selection.selected_edges.push(eid);
                }
            } else if let Some(nid) = hit_nid {
                if !app.bridge.selection.selected_nodes.contains(&nid) {
                    app.bridge.selection.select_node(nid, false);
                    app.expand_selection_to_groups();
                }
            } else {
                app.bridge.selection.clear();
            }
        }
    }
    response.context_menu(|ui| {
        if let Some(pos) = ui.input(|i| i.pointer.interact_pos()) {
            let is_3d = app.camera_3d.is_active();
            let wp = if is_3d {
                render3d::unproject_3d_plane(canvas_rect, app, pos, 0.0)
                    .unwrap_or_else(|| screen_to_world(canvas_rect, app, pos))
            } else {
                screen_to_world(canvas_rect, app, pos)
            };
            if app.bridge.selection.selected_nodes.is_empty()
                && app.bridge.selection.selected_edges.is_empty()
            {
                let hit_nid = if is_3d {
                    render3d::hit_test_node_3d(canvas_rect, app, pos)
                } else {
                    app.bridge.scene.hit_test_node(wp)
                };
                let edge_tol = (10.0 / app.bridge.viewport.zoom).max(6.0);
                let hit_edge_over_bg = hit_test_edge_over_node(app, wp, edge_tol, hit_nid);
                if let Some(eid) = hit_edge_over_bg {
                    app.bridge.selection.selected_edges.push(eid);
                } else if let Some(nid) = hit_nid {
                    app.bridge.selection.select_node(nid, false);
                    app.expand_selection_to_groups();
                }
            }
        }

        if !app.bridge.selection.selected_nodes.is_empty() {
            let ids = app.bridge.selection.selected_nodes.clone();
            let any_unlocked = ids
                .iter()
                .any(|&id| app.bridge.scene.get_node(id).is_some_and(|n| !n.locked));
            let all_locked = !any_unlocked;
            if all_locked {
                ui.label(format!("Item ({}) — Locked", ids.len()));
            } else {
                ui.label(format!("Item ({})", ids.len()));
            }
            ui.separator();
            if ids.len() == 1 && !all_locked && ui.button("Edit Text").clicked() {
                app.start_inline_edit(ids[0], false);
                ui.close_menu();
            }
            if ids.len() >= 2 && ui.button("Group (Ctrl+G)").clicked() {
                app.group_selected_nodes();
                ui.close_menu();
            }
            if app.selected_has_group() && ui.button("Ungroup (Ctrl+Shift+G)").clicked() {
                app.ungroup_selected_nodes();
                ui.close_menu();
            }
            let lock_label = match (ids.len(), any_unlocked) {
                (1, true) => "Lock Symbol",
                (1, false) => "Unlock Symbol",
                (_, true) => "Lock Selected",
                (_, false) => "Unlock Selected",
            };
            if ui.button(lock_label).clicked() {
                app.push_undo();
                let target_lock = any_unlocked;
                for &id in &ids {
                    if let Some(n) = app.bridge.scene.get_node_mut(id) {
                        n.locked = target_lock;
                    }
                }
                app.broadcast_scene_snapshot();
                app.set_status(if target_lock {
                    "Symbol locked"
                } else {
                    "Symbol unlocked"
                });
                ui.close_menu();
            }
            ui.menu_button("Layer Order", |ui| {
                if ui.button("Bring to Front").clicked() {
                    app.push_undo();
                    app.bridge.scene.bring_to_front(&ids);
                    app.broadcast_scene_snapshot();
                    ui.close_menu();
                }
                if ui.button("Bring Forward").clicked() {
                    app.push_undo();
                    app.bridge.scene.bring_forward(&ids);
                    app.broadcast_scene_snapshot();
                    ui.close_menu();
                }
                if ui.button("Send Backward").clicked() {
                    app.push_undo();
                    app.bridge.scene.send_backward(&ids);
                    app.broadcast_scene_snapshot();
                    ui.close_menu();
                }
                if ui.button("Send to Back").clicked() {
                    app.push_undo();
                    app.bridge.scene.send_to_back(&ids);
                    app.broadcast_scene_snapshot();
                    ui.close_menu();
                }
            });
            ui.menu_button("Border Style", |ui| {
                for (name, bs) in [
                    ("Solid", BorderStyle::Solid),
                    ("Dashed", BorderStyle::Dashed),
                    ("Dotted", BorderStyle::Dotted),
                    ("Dash-Dot", BorderStyle::DashDot),
                    ("Double", BorderStyle::Double),
                    ("None", BorderStyle::None),
                ] {
                    if ui.button(name).clicked() {
                        app.push_undo();
                        for &id in &ids {
                            if let Some(n) = app.bridge.scene.get_node_mut(id) {
                                n.style.border_style = bs;
                            }
                        }
                        app.broadcast_scene_snapshot();
                        ui.close_menu();
                    }
                }
            });
            if ui.button("Group into Section").clicked() {
                app.push_undo();
                app.bridge.scene.group_into_section(&ids, "Section");
                app.broadcast_scene_snapshot();
                ui.close_menu();
            }
            if ui.button("Detach from Section").clicked() {
                app.push_undo();
                app.bridge.scene.detach_from_parent(&ids);
                app.broadcast_scene_snapshot();
                ui.close_menu();
            }
            ui.menu_button("Status Blink", |ui| {
                use rustflow_core::NodeStatusEffect;
                for (lbl, st) in [
                    ("None (Off)", NodeStatusEffect::None),
                    ("Error Blink (X)", NodeStatusEffect::ErrorBlink),
                    ("Warning Blink (!)", NodeStatusEffect::WarningBlink),
                ] {
                    if ui.button(lbl).clicked() {
                        app.push_undo();
                        for &id in &ids {
                            if let Some(n) = app.bridge.scene.get_node_mut(id) {
                                n.style.status_effect = st;
                            }
                        }
                        app.broadcast_scene_snapshot();
                        ui.close_menu();
                    }
                }
            });
            if ui.button("Copy").clicked() {
                app.copy_selection(ui.ctx());
                ui.close_menu();
            }
            if ui.button("Duplicate").clicked() {
                app.duplicate_selection();
                ui.close_menu();
            }
            if ui.button("Delete").clicked() {
                app.delete_selection();
                ui.close_menu();
            }
            // Scenario Boundary toggle on Section or wrap around selected nodes
            let single_sec = if ids.len() == 1 {
                app.bridge.scene.get_node(ids[0]).and_then(|n| {
                    if n.is_section || matches!(n.shape, ShapeKind::Section) {
                        Some(n.id)
                    } else {
                        None
                    }
                })
            } else {
                None
            };
            if let Some(sec_id) = single_sec {
                let is_cur = app.bridge.scene.is_scenario_boundary(sec_id);
                let lbl = if is_cur {
                    "Disable Scenario Boundary"
                } else {
                    "Enable Scenario Boundary"
                };
                if ui.button(lbl).clicked() {
                    app.push_undo();
                    if is_cur {
                        app.bridge.scene.disable_scenario_boundary(sec_id);
                        app.set_status("Scenario Boundary disabled");
                    } else {
                        app.bridge.scene.enable_scenario_boundary(sec_id);
                        if app
                            .bridge
                            .scene
                            .scenario_scope(sec_id)
                            .is_some_and(|s| s.scenarios.is_empty())
                        {
                            app.bridge.scene.create_scope_scenario(sec_id, "Scenario 1", false);
                        }
                        app.set_status("Scenario Boundary enabled on section");
                    }
                    app.mark_dirty();
                    app.broadcast_scene_snapshot();
                    ui.close_menu();
                }
            } else if ui.button("Define Scenario Boundary Around Selection").clicked() {
                app.push_undo();
                let mut min_x = f32::INFINITY;
                let mut min_y = f32::INFINITY;
                let mut max_x = f32::NEG_INFINITY;
                let mut max_y = f32::NEG_INFINITY;
                for &id in &ids {
                    if let Some(n) = app.bridge.scene.get_node(id) {
                        min_x = min_x.min(n.bounds.x);
                        min_y = min_y.min(n.bounds.y);
                        max_x = max_x.max(n.bounds.x + n.bounds.width);
                        max_y = max_y.max(n.bounds.y + n.bounds.height);
                    }
                }
                if min_x.is_finite() {
                    let pad = 36.0;
                    let bounds = Rect::new(
                        min_x - pad,
                        min_y - pad - 22.0,
                        (max_x - min_x + pad * 2.0).max(260.0),
                        (max_y - min_y + pad * 2.0 + 22.0).max(180.0),
                    );
                    let sec_id = app.bridge.scene.allocate_id();
                    let sec = Node::new_shape(sec_id, "Scenario Zone", bounds, ShapeKind::Section);
                    app.bridge.scene.insert_node(sec);
                    // Only send behind non-section nodes so nested sections stay clickable above outer sections!
                    if app.bridge.scene.owner_scenario_scope_for_node(sec_id).is_none() {
                        app.bridge.scene.send_to_back(&[sec_id]);
                    }
                    app.bridge.scene.enable_scenario_boundary(sec_id);
                    app.bridge.scene.create_scope_scenario(sec_id, "Scenario 1", false);
                    app.mark_dirty();
                    app.broadcast_scene_snapshot();
                    app.set_status("Scenario Boundary created around selection");
                }
                ui.close_menu();
            }
            ui.separator();
        } else if let Some(&eid) = app.bridge.selection.selected_edges.first() {
            ui.label("Edge");
            ui.separator();
            if ui.button("Adaptive Auto Anchors").clicked() {
                app.push_undo();
                if let Some(e) = app.bridge.scene.get_edge_mut(eid) {
                    e.source_port = None;
                    e.source_anchor = None;
                    e.target_port = None;
                    e.target_anchor = None;
                }
                app.broadcast_scene_snapshot();
                app.set_status("Edge anchors set to Adaptive Auto");
                ui.close_menu();
            }
            ui.menu_button("Routing", |ui| {
                for (name, kind) in [
                    ("Bezier", EdgeKind::Bezier),
                    ("Smooth Step", EdgeKind::SmoothStep),
                    ("Straight", EdgeKind::Straight),
                    ("Orthogonal", EdgeKind::Orthogonal),
                ] {
                    if ui.button(name).clicked() {
                        if let Some(e) = app.bridge.scene.get_edge_mut(eid) {
                            e.kind = kind;
                        }
                        app.broadcast_scene_snapshot();
                        ui.close_menu();
                    }
                }
            });
            ui.menu_button("Arrowhead", |ui| {
                for (name, arr) in [
                    ("1-Way", EdgeArrowStyle::OneWay),
                    ("2-Way", EdgeArrowStyle::TwoWay),
                    ("None", EdgeArrowStyle::None),
                    ("Open", EdgeArrowStyle::Open),
                    ("Diamond", EdgeArrowStyle::Diamond),
                ] {
                    if ui.button(name).clicked() {
                        if let Some(e) = app.bridge.scene.get_edge_mut(eid) {
                            e.arrow = arr;
                        }
                        app.broadcast_scene_snapshot();
                        ui.close_menu();
                    }
                }
            });
            ui.menu_button("Animation", |ui| {
                if ui.button("Static").clicked() {
                    if let Some(e) = app.bridge.scene.get_edge_mut(eid) {
                        e.animation = EdgeAnimation::None;
                    }
                    ui.close_menu();
                }
                if ui.button("Marching Ants").clicked() {
                    if let Some(e) = app.bridge.scene.get_edge_mut(eid) {
                        e.animation = EdgeAnimation::MarchingAnts {
                            speed: 45.0,
                            dash_length: 8.0,
                            gap_length: 5.0,
                            reverse: false,
                        };
                    }
                    ui.close_menu();
                }
                if ui.button("Pulse Particles").clicked() {
                    if let Some(e) = app.bridge.scene.get_edge_mut(eid) {
                        e.animation = EdgeAnimation::PulseParticles {
                            speed: 65.0,
                            particle_count: 3,
                            radius: 4.0,
                            color: e.stroke,
                        };
                    }
                    ui.close_menu();
                }
                if ui.button("Data Packets").clicked() {
                    if let Some(e) = app.bridge.scene.get_edge_mut(eid) {
                        e.animation = EdgeAnimation::DataPackets {
                            speed: 58.0,
                            packet_count: 3,
                            color: e.stroke,
                        };
                    }
                    ui.close_menu();
                }
                if ui.button("Neon Beam").clicked() {
                    if let Some(e) = app.bridge.scene.get_edge_mut(eid) {
                        e.animation = EdgeAnimation::NeonBeam {
                            speed: 78.0,
                            beam_length: 0.22,
                            color: e.stroke,
                        };
                    }
                    ui.close_menu();
                }
                if ui.button("Error (5xx / Fail)").clicked() {
                    if let Some(e) = app.bridge.scene.get_edge_mut(eid) {
                        e.animation = EdgeAnimation::ErrorPacket {
                            speed: 55.0,
                            packet_count: 3,
                        };
                        e.hit_effect = rustflow_core::NodeHitEffect::ErrorShake;
                    }
                    ui.close_menu();
                }
                if ui.button("Issue (Lag / Warn)").clicked() {
                    if let Some(e) = app.bridge.scene.get_edge_mut(eid) {
                        e.animation = EdgeAnimation::WarningIssue {
                            speed: 42.0,
                            packet_count: 2,
                        };
                        e.hit_effect = rustflow_core::NodeHitEffect::WarningAlert;
                    }
                    ui.close_menu();
                }
            });
            ui.menu_button("Hit Effect", |ui| {
                use rustflow_core::NodeHitEffect;
                for (lbl, eff) in [
                    ("None (Off)", NodeHitEffect::None),
                    ("Pulse Glow", NodeHitEffect::PulseGlow),
                    ("Ripple Ring", NodeHitEffect::RippleRing),
                    ("Bounce", NodeHitEffect::Bounce),
                    ("Spark Burst", NodeHitEffect::SparkBurst),
                    ("Error Shake (X)", NodeHitEffect::ErrorShake),
                    ("Issue Alert (!)", NodeHitEffect::WarningAlert),
                ] {
                    if ui.button(lbl).clicked() {
                        if let Some(e) = app.bridge.scene.get_edge_mut(eid) {
                            e.hit_effect = eff;
                        }
                        ui.close_menu();
                    }
                }
            });
            let has_manual = app
                .bridge
                .scene
                .get_edge(eid)
                .is_some_and(|e| !e.waypoints.is_empty());
            if has_manual && ui.button("Reset to Auto Route").clicked() {
                app.push_undo();
                if let Some(e) = app.bridge.scene.get_edge_mut(eid) {
                    e.waypoints.clear();
                }
                app.broadcast_scene_snapshot();
                ui.close_menu();
            }
            if ui.button("Reverse Direction").clicked() {
                if let Some(e) = app.bridge.scene.get_edge_mut(eid) {
                    std::mem::swap(&mut e.source_node, &mut e.target_node);
                    std::mem::swap(&mut e.source_port, &mut e.target_port);
                }
                app.broadcast_scene_snapshot();
                ui.close_menu();
            }
            if ui.button("Delete Edge").clicked() {
                app.push_undo();
                app.bridge.scene.delete_edge_respecting_scenario(eid);
                app.bridge.selection.clear();
                app.broadcast_scene_snapshot();
                ui.close_menu();
            }
            ui.separator();
        }

        if ui.button("Paste").clicked() {
            app.paste_clipboard_with_text(None);
            ui.close_menu();
        }
        if app.bridge.selection.selected_nodes.is_empty()
            && app.bridge.selection.selected_edges.is_empty()
        {
            if ui.button("Define Scenario Boundary Here").clicked() {
                let wp = ui
                    .input(|i| i.pointer.interact_pos())
                    .map(|p| screen_to_world(canvas_rect, app, p))
                    .unwrap_or(Point::new(120.0, 120.0));
                app.push_undo();
                let bounds = Rect::new(wp.x - 240.0, wp.y - 160.0, 480.0, 320.0);
                let sec_id = app.bridge.scene.allocate_id();
                let sec = Node::new_shape(sec_id, "Scenario Zone", bounds, ShapeKind::Section);
                app.bridge.scene.insert_node(sec);
                if app.bridge.scene.owner_scenario_scope_for_node(sec_id).is_none() {
                    app.bridge.scene.send_to_back(&[sec_id]);
                }
                app.bridge.scene.enable_scenario_boundary(sec_id);
                app.bridge.scene.create_scope_scenario(sec_id, "Scenario 1", false);
                app.bridge.selection.select_node(sec_id, false);
                app.mark_dirty();
                app.broadcast_scene_snapshot();
                app.set_status("Scenario Boundary created — edit nodes inside to create scenarios");
                ui.close_menu();
            }
        }
        if ui.button("Copy as 2x PNG").clicked() {
            app.copy_diagram_png();
            ui.close_menu();
        }
        if ui.button("Copy as Animated GIF").clicked() {
            app.copy_diagram_gif();
            ui.close_menu();
        }
        if ui.button("Fit View").clicked() {
            app.fit_view();
            ui.close_menu();
        }
        let map_lbl = if app.show_minimap {
            "Hide Minimap"
        } else {
            "Show Minimap"
        };
        if ui.button(map_lbl).clicked() {
            app.show_minimap = !app.show_minimap;
            ui.close_menu();
        }
    });
}

pub(super) fn resize_handle_positions(r: EguiRect) -> [(ResizeHandle, Pos2); 8] {
    let cx = r.center().x;
    let cy = r.center().y;
    [
        (ResizeHandle::NW, Pos2::new(r.min.x, r.min.y)),
        (ResizeHandle::N, Pos2::new(cx, r.min.y)),
        (ResizeHandle::NE, Pos2::new(r.max.x, r.min.y)),
        (ResizeHandle::E, Pos2::new(r.max.x, cy)),
        (ResizeHandle::SE, Pos2::new(r.max.x, r.max.y)),
        (ResizeHandle::S, Pos2::new(cx, r.max.y)),
        (ResizeHandle::SW, Pos2::new(r.min.x, r.max.y)),
        (ResizeHandle::W, Pos2::new(r.min.x, cy)),
    ]
}

fn resize_handle_cursor(h: ResizeHandle) -> egui::CursorIcon {
    match h {
        ResizeHandle::NW | ResizeHandle::SE => egui::CursorIcon::ResizeNwSe,
        ResizeHandle::NE | ResizeHandle::SW => egui::CursorIcon::ResizeNeSw,
        ResizeHandle::N | ResizeHandle::S => egui::CursorIcon::ResizeVertical,
        ResizeHandle::E | ResizeHandle::W => egui::CursorIcon::ResizeHorizontal,
    }
}

fn hit_test_resize_handle(
    app: &BohatDrawApp,
    canvas_rect: EguiRect,
    pos: Pos2,
) -> Option<(NodeId, ResizeHandle, Rect)> {
    for &sid in &app.bridge.selection.selected_nodes {
        if let Some(n) = app.bridge.scene.get_node(sid) {
            if n.locked {
                continue;
            }
            let box_rect = rect_to_screen(canvas_rect, app, n.bounds).expand(3.0);
            let show_mid = box_rect.width() >= 48.0 && box_rect.height() >= 40.0;
            for (kind, hpos) in resize_handle_positions(box_rect) {
                if !show_mid
                    && matches!(
                        kind,
                        ResizeHandle::N | ResizeHandle::E | ResizeHandle::S | ResizeHandle::W
                    )
                {
                    continue;
                }
                let hit_r = if canvas_rect.width() <= 900.0 { 8.5_f32 } else { 6.5_f32 };
                if hpos.distance(pos) <= hit_r {
                    return Some((sid, kind, n.bounds));
                }
            }
        }
    }
    None
}

pub(super) fn render_selection_floating_bar(app: &mut BohatDrawApp, ui: &mut egui::Ui, canvas_rect: EguiRect) {
    // Dedicated in-pad horizontal Pen Toolbar when actively drawing inside a SketchPad node
    if let Some(pad_id) = app.drawing_pad_node {
        if let Some(pad) = app.bridge.scene.get_node(pad_id) {
            let (pad_screen, tb_pos, tb_width) = if app.sketch_pad_fullscreen {
                let ps = canvas_rect.shrink(6.0);
                (
                    ps,
                    Pos2::new(ps.min.x + 4.0, ps.min.y + 32.0),
                    (ps.width() - 8.0).max(200.0),
                )
            } else {
                let ps = rect_to_screen(canvas_rect, app, pad.bounds);
                let bs = rect_to_screen(canvas_rect, app, pad.sketch_pad_body_rect());
                let w = (ps.width() - 8.0)
                    .max(220.0)
                    .min((canvas_rect.width() - 16.0).max(220.0));
                let x = (ps.min.x + 4.0)
                    .clamp(canvas_rect.min.x + 6.0, (canvas_rect.max.x - w - 6.0).max(canvas_rect.min.x + 6.0));
                let y = (bs.min.y + 2.0)
                    .clamp(canvas_rect.min.y + 6.0, (canvas_rect.max.y - 38.0).max(canvas_rect.min.y + 6.0));
                (ps, Pos2::new(x, y), w)
            };
            let _ = pad_screen;
            let is_dark = matches!(app.theme_mode, rustflow_core::ThemeMode::Dark);
            let bg = if is_dark {
                Color32::from_rgba_unmultiplied(30, 34, 46, 248)
            } else {
                Color32::from_rgba_unmultiplied(248, 250, 252, 248)
            };
            let border = Color32::from_rgb(147, 197, 253);
            let mut undo_stroke = false;
            let mut clear_pad = false;
            let mut exit_draw = false;
            let mut toggle_pad_fs = false;
            let stroke_count = pad.sketch_strokes.len();
            egui::Area::new(egui::Id::new("sketch_pad_pen_toolbar"))
                .order(egui::Order::Foreground)
                .fixed_pos(tb_pos)
                .constrain_to(canvas_rect)
                .show(ui.ctx(), |ui| {
                    egui::Frame::new()
                        .fill(bg)
                        .stroke(Stroke::new(1.0_f32, border))
                        .corner_radius(egui::CornerRadius::same(7))
                        .shadow(egui::epaint::Shadow {
                            offset: [0, 2],
                            blur: 6,
                            spread: 0,
                            color: Color32::from_black_alpha(24),
                        })
                        .inner_margin(egui::Margin::symmetric(6, 3))
                        .show(ui, |ui| {
                            ui.set_width((tb_width - 14.0).max(160.0));
                            egui::ScrollArea::horizontal()
                                .id_salt("sketch_pad_pen_bar_scroll")
                                .scroll_bar_visibility(egui::scroll_area::ScrollBarVisibility::AlwaysHidden)
                                .show(ui, |ui| {
                                    ui.horizontal(|ui| {
                                        ui.spacing_mut().item_spacing.x = 4.0;
                                        for &style in rustflow_core::PenStyle::ALL {
                                            let active = !app.sketch_eraser_mode && app.sketch_pen_style == style;
                                            if ui.selectable_label(active, style.label()).clicked() {
                                                app.sketch_pen_style = style;
                                                app.sketch_eraser_mode = false;
                                            }
                                        }
                                        if ui.selectable_label(app.sketch_eraser_mode, "Eraser").clicked() {
                                            app.sketch_eraser_mode = !app.sketch_eraser_mode;
                                        }
                                        ui.separator();
                                        let inks = [
                                            ("Ink", Color32::from_rgb(15, 23, 42)),
                                            ("Blue", Color32::from_rgb(37, 99, 235)),
                                            ("Red", Color32::from_rgb(220, 38, 38)),
                                            ("Green", Color32::from_rgb(5, 150, 105)),
                                            ("Amber", Color32::from_rgb(217, 119, 6)),
                                            ("Purple", Color32::from_rgb(124, 58, 237)),
                                        ];
                                        for (name, c32) in inks {
                                            let (r, resp) = ui.allocate_exact_size(Vec2::splat(16.0), Sense::click());
                                            let is_cur = !app.sketch_eraser_mode
                                                && crate::theme::to_color32(app.sketch_pen_color) == c32;
                                            ui.painter().circle_filled(r.center(), 6.0, c32);
                                            ui.painter().circle_stroke(
                                                r.center(),
                                                if is_cur { 7.5 } else { 6.0 },
                                                Stroke::new(
                                                    if is_cur { 1.8_f32 } else { 0.9_f32 },
                                                    if is_cur {
                                                        Color32::from_rgb(37, 99, 235)
                                                    } else {
                                                        Color32::from_rgb(148, 163, 184)
                                                    },
                                                ),
                                            );
                                            if resp.on_hover_text(name).clicked() {
                                                app.sketch_pen_color = crate::theme::from_color32(c32);
                                                app.sketch_eraser_mode = false;
                                            }
                                        }
                                        ui.separator();
                                        for (lbl, sz) in [("S", 2.0_f32), ("M", 4.0), ("L", 7.5), ("XL", 13.0)] {
                                            let sel = (app.sketch_pen_width - sz).abs() < 0.8;
                                            if ui.selectable_label(sel, lbl).clicked() {
                                                app.sketch_pen_width = sz;
                                            }
                                        }
                                        if ui
                                            .selectable_label(app.sketch_pressure_enabled, "Press")
                                            .on_hover_text("Toggle stylus/velocity pressure sensitivity")
                                            .clicked()
                                        {
                                            app.sketch_pressure_enabled = !app.sketch_pressure_enabled;
                                        }
                                        ui.separator();
                                        if stroke_count > 0 && ui.small_button("Undo").clicked() {
                                            undo_stroke = true;
                                        }
                                        if stroke_count > 0 && ui.small_button("Clear").clicked() {
                                            clear_pad = true;
                                        }
                                        let fs_lbl = if app.sketch_pad_fullscreen { "Exit Full" } else { "Full" };
                                        if ui
                                            .selectable_label(app.sketch_pad_fullscreen, fs_lbl)
                                            .on_hover_text("Expand Sketch Pad to fill the canvas")
                                            .clicked()
                                        {
                                            toggle_pad_fs = true;
                                        }
                                        if ui
                                            .add(
                                                egui::Button::new(
                                                    egui::RichText::new("Done").size(11.0).strong().color(Color32::WHITE),
                                                )
                                                .fill(Color32::from_rgb(37, 99, 235)),
                                            )
                                            .clicked()
                                        {
                                            exit_draw = true;
                                        }
                                    });
                                });
                        });
                });
            if undo_stroke {
                app.push_undo();
                if let Some(n) = app.bridge.scene.get_node_mut(pad_id) {
                    n.sketch_strokes.pop();
                }
                app.broadcast_scene_snapshot();
            }
            if clear_pad {
                app.push_undo();
                if let Some(n) = app.bridge.scene.get_node_mut(pad_id) {
                    n.sketch_strokes.clear();
                }
                app.broadcast_scene_snapshot();
            }
            if toggle_pad_fs {
                app.sketch_pad_fullscreen = !app.sketch_pad_fullscreen;
            }
            if exit_draw {
                app.sketch_pad_fullscreen = false;
                app.drawing_pad_node = None;
                app.active_sketch_stroke = None;
                app.active_sketch_pressures = None;
                app.sketch_eraser_snapshot_pushed = false;
            }
            return;
        }
    }

    let mut sel_rect: Option<EguiRect> = None;
    for &nid in &app.bridge.selection.selected_nodes {
        if let Some(n) = app.bridge.scene.get_node(nid) {
            let sr = rect_to_screen(canvas_rect, app, n.bounds);
            sel_rect = Some(match sel_rect {
                Some(r) => r.union(sr),
                None => sr,
            });
        }
    }
    let has_nodes = !app.bridge.selection.selected_nodes.is_empty();
    let has_edges = !app.bridge.selection.selected_edges.is_empty();
    if !has_nodes && has_edges {
        if let Some(&eid) = app.bridge.selection.selected_edges.first() {
            if let Some(e) = app.bridge.scene.get_edge(eid) {
                let pts = tessellate_edge_path(&app.bridge.scene, e);
                if !pts.is_empty() {
                    let mid = world_to_screen(canvas_rect, app, pts[pts.len() / 2]);
                    sel_rect = Some(EguiRect::from_center_size(mid, Vec2::new(20.0, 20.0)));
                }
            }
        }
    }
    let Some(sr) = sel_rect else {
        return;
    };
    if !canvas_rect.intersects(sr.expand(40.0)) {
        return;
    }

    let bar_w = if has_nodes { 232.0 } else { 278.0 };
    let bar_h = 32.0;
    let px = (sr.center().x - bar_w * 0.5)
        .clamp(canvas_rect.min.x + 8.0, (canvas_rect.max.x - bar_w - 8.0).max(canvas_rect.min.x + 8.0));
    let above_y = sr.min.y - bar_h - 12.0;
    let py = if above_y >= canvas_rect.min.y + 8.0 {
        above_y
    } else {
        (sr.max.y + 12.0).min((canvas_rect.max.y - bar_h - 8.0).max(canvas_rect.min.y + 8.0))
    };

    let is_dark = matches!(app.theme_mode, rustflow_core::ThemeMode::Dark);
    let bg = if is_dark {
        Color32::from_rgba_unmultiplied(36, 40, 50, 242)
    } else {
        Color32::from_rgba_unmultiplied(255, 255, 255, 244)
    };
    let border = if is_dark {
        Color32::from_rgb(72, 78, 94)
    } else {
        Color32::from_rgb(208, 214, 226)
    };

    egui::Area::new(egui::Id::new("selection_quick_toolbar"))
        .order(egui::Order::Foreground)
        .constrain_to(canvas_rect.shrink(4.0))
        .fixed_pos(Pos2::new(px, py))
        .show(ui.ctx(), |ui| {
            egui::Frame::new()
                .fill(bg)
                .stroke(Stroke::new(1.0_f32, border))
                .corner_radius(egui::CornerRadius::same(8))
                .shadow(egui::epaint::Shadow {
                    offset: [0, 3],
                    blur: 10,
                    spread: 0,
                    color: Color32::from_black_alpha(32),
                })
                .inner_margin(egui::Margin::symmetric(6, 3))
                .show(ui, |ui| {
                    ui.horizontal(|ui| {
                        ui.spacing_mut().item_spacing.x = 4.0;
                        if has_nodes {
                            let quick_fills = [
                                ("White", Color32::WHITE),
                                ("Blue", Color32::from_rgb(219, 234, 254)),
                                ("Mint", Color32::from_rgb(209, 250, 229)),
                                ("Amber", Color32::from_rgb(254, 243, 199)),
                                ("Rose", Color32::from_rgb(255, 228, 230)),
                            ];
                            for (name, c32) in quick_fills {
                                let (r, resp) =
                                    ui.allocate_exact_size(Vec2::splat(16.0), Sense::click());
                                ui.painter().circle_filled(r.center(), 6.5, c32);
                                ui.painter().circle_stroke(
                                    r.center(),
                                    6.5,
                                    Stroke::new(1.0_f32, Color32::from_rgb(148, 163, 184)),
                                );
                                if resp.on_hover_text(format!("Fill: {name}")).clicked() {
                                    app.push_undo();
                                    let rgba = crate::theme::from_color32(c32);
                                    let ids = app.bridge.selection.selected_nodes.clone();
                                    for id in ids {
                                        if let Some(n) = app.bridge.scene.get_node_mut(id) {
                                            n.style.fill = rgba;
                                        }
                                    }
                                    app.broadcast_scene_snapshot();
                                }
                            }
                            ui.separator();
                            if app.bridge.selection.selected_nodes.len() == 1 {
                                let sel_nid = app.bridge.selection.selected_nodes[0];
                                if app
                                    .bridge
                                    .scene
                                    .get_node(sel_nid)
                                    .is_some_and(|n| matches!(n.shape, ShapeKind::SketchPad) && !n.locked)
                                {
                                    if ui
                                        .add(
                                            egui::Button::new(
                                                egui::RichText::new("Draw")
                                                    .size(11.0)
                                                    .strong()
                                                    .color(Color32::WHITE),
                                            )
                                            .fill(Color32::from_rgb(37, 99, 235)),
                                        )
                                        .on_hover_text("Draw inside this Sketch Pad")
                                        .clicked()
                                    {
                                        app.drawing_pad_node = Some(sel_nid);
                                        app.active_sketch_stroke = None;
                                        app.sketch_eraser_snapshot_pushed = false;
                                    }
                                }
                            }
                            if ui
                                .small_button("Dup")
                                .on_hover_text("Duplicate (Ctrl+D)")
                                .clicked()
                            {
                                app.duplicate_selection();
                            }
                            if ui
                                .small_button("Front")
                                .on_hover_text("Bring to Front")
                                .clicked()
                            {
                                app.push_undo();
                                let ids = app.bridge.selection.selected_nodes.clone();
                                app.bridge.scene.bring_to_front(&ids);
                                app.broadcast_scene_snapshot();
                            }
                            if ui
                                .small_button(
                                    egui::RichText::new("Del")
                                        .color(Color32::from_rgb(220, 38, 38)),
                                )
                                .on_hover_text("Delete (Del)")
                                .clicked()
                            {
                                app.delete_selection();
                            }
                        } else if let Some(&eid) = app.bridge.selection.selected_edges.first() {
                            ui.spacing_mut().item_spacing.x = 3.0;
                            let cur_anim = app.bridge.scene.get_edge(eid).map(|e| match e.animation {
                                EdgeAnimation::None => 0u8,
                                EdgeAnimation::MarchingAnts { .. } => 1u8,
                                EdgeAnimation::PulseParticles { .. } => 2u8,
                                EdgeAnimation::DataPackets { .. } => 3u8,
                                EdgeAnimation::NeonBeam { .. } => 4u8,
                                EdgeAnimation::ErrorPacket { .. } => 5u8,
                                EdgeAnimation::WarningIssue { .. } => 6u8,
                            }).unwrap_or(0);
                            let anim_items: [(u8, &str, Color32); 7] = [
                                (0, "Static (No Flow)", Color32::from_rgb(71, 85, 105)),
                                (1, "Marching Ants", Color32::from_rgb(37, 99, 235)),
                                (2, "Pulse Particles", Color32::from_rgb(14, 165, 233)),
                                (3, "Data Packets", Color32::from_rgb(16, 185, 129)),
                                (4, "Neon Beam", Color32::from_rgb(99, 102, 241)),
                                (5, "Error", Color32::from_rgb(220, 38, 38)),
                                (6, "Warning / Issue", Color32::from_rgb(217, 119, 6)),
                            ];
                            for (mode, tip, accent) in anim_items {
                                let active = cur_anim == mode;
                                let (r, resp) = ui.allocate_exact_size(Vec2::new(26.0, 24.0), Sense::click());
                                let p = ui.painter();
                                let btn_bg = if active {
                                    accent
                                } else if resp.hovered() {
                                    if is_dark { Color32::from_rgb(50, 58, 76) } else { Color32::from_rgb(239, 246, 255) }
                                } else if is_dark {
                                    Color32::from_rgb(42, 48, 62)
                                } else {
                                    Color32::from_rgb(248, 250, 252)
                                };
                                let btn_border = if active {
                                    accent
                                } else if resp.hovered() {
                                    accent
                                } else if is_dark {
                                    Color32::from_rgb(66, 76, 98)
                                } else {
                                    Color32::from_rgb(218, 224, 234)
                                };
                                p.rect_filled(r, 5.0, btn_bg);
                                p.rect_stroke(r, 5.0, Stroke::new(1.0_f32, btn_border), egui::StrokeKind::Inside);

                                let fg = if active {
                                    Color32::WHITE
                                } else if matches!(mode, 5 | 6) {
                                    accent
                                } else if is_dark {
                                    Color32::from_rgb(226, 232, 240)
                                } else {
                                    Color32::from_rgb(30, 41, 59)
                                };
                                let c = r.center();
                                let x0 = r.min.x + 5.0;
                                let x1 = r.max.x - 5.0;
                                match mode {
                                    0 => {
                                        // Solid line
                                        p.line_segment([Pos2::new(x0, c.y), Pos2::new(x1, c.y)], Stroke::new(1.8_f32, fg));
                                    }
                                    1 => {
                                        // Dashed ants
                                        p.line_segment([Pos2::new(x0, c.y), Pos2::new(x0 + 4.0, c.y)], Stroke::new(1.8_f32, fg));
                                        p.line_segment([Pos2::new(c.x - 2.0, c.y), Pos2::new(c.x + 2.0, c.y)], Stroke::new(1.8_f32, fg));
                                        p.line_segment([Pos2::new(x1 - 4.0, c.y), Pos2::new(x1, c.y)], Stroke::new(1.8_f32, fg));
                                    }
                                    2 => {
                                        // Pulse particles: thin line + 2 bright dots
                                        p.line_segment([Pos2::new(x0, c.y), Pos2::new(x1, c.y)], Stroke::new(1.1_f32, fg.gamma_multiply(0.55)));
                                        let dot_col = if active { Color32::WHITE } else { accent };
                                        p.circle_filled(Pos2::new(c.x - 3.5, c.y), 2.5, dot_col);
                                        p.circle_filled(Pos2::new(c.x + 4.0, c.y), 2.5, dot_col);
                                    }
                                    3 => {
                                        // Data packets: thin line + 2 capsules
                                        p.line_segment([Pos2::new(x0, c.y), Pos2::new(x1, c.y)], Stroke::new(1.0_f32, fg.gamma_multiply(0.45)));
                                        let cap_col = if active { Color32::WHITE } else { accent };
                                        p.rect_filled(EguiRect::from_center_size(Pos2::new(c.x - 3.5, c.y), Vec2::new(5.5, 3.6)), 1.5, cap_col);
                                        p.rect_filled(EguiRect::from_center_size(Pos2::new(c.x + 4.0, c.y), Vec2::new(5.5, 3.6)), 1.5, cap_col);
                                    }
                                    4 => {
                                        // Neon beam: glowing streak
                                        let bcol = if active { Color32::WHITE } else { accent };
                                        p.line_segment([Pos2::new(x0, c.y), Pos2::new(x1, c.y)], Stroke::new(4.2_f32, bcol.gamma_multiply(0.35)));
                                        p.line_segment([Pos2::new(x0 + 1.0, c.y), Pos2::new(x1 - 1.0, c.y)], Stroke::new(1.8_f32, bcol));
                                        p.circle_filled(Pos2::new(x1 - 1.5, c.y), 2.0, Color32::WHITE);
                                    }
                                    5 => {
                                        // Error circle + X
                                        p.circle_filled(c, 6.0, if active { Color32::WHITE } else { accent });
                                        let xc = if active { accent } else { Color32::WHITE };
                                        p.line_segment([Pos2::new(c.x - 2.6, c.y - 2.6), Pos2::new(c.x + 2.6, c.y + 2.6)], Stroke::new(1.5_f32, xc));
                                        p.line_segment([Pos2::new(c.x + 2.6, c.y - 2.6), Pos2::new(c.x - 2.6, c.y + 2.6)], Stroke::new(1.5_f32, xc));
                                    }
                                    _ => {
                                        // Warning triangle + !
                                        let tri_col = if active { Color32::WHITE } else { accent };
                                        let bang_col = if active { accent } else { Color32::WHITE };
                                        p.add(egui::Shape::convex_polygon(
                                            vec![
                                                Pos2::new(c.x, c.y - 5.8),
                                                Pos2::new(c.x + 6.2, c.y + 5.0),
                                                Pos2::new(c.x - 6.2, c.y + 5.0),
                                            ],
                                            tri_col,
                                            Stroke::NONE,
                                        ));
                                        p.line_segment([Pos2::new(c.x, c.y - 2.2), Pos2::new(c.x, c.y + 1.4)], Stroke::new(1.4_f32, bang_col));
                                        p.circle_filled(Pos2::new(c.x, c.y + 3.2), 0.9, bang_col);
                                    }
                                }

                                if resp.on_hover_text(tip).clicked() {
                                    app.push_undo();
                                    let eids = app.bridge.selection.selected_edges.clone();
                                    for id in eids {
                                        if let Some(e) = app.bridge.scene.get_edge_mut(id) {
                                            let st = e.stroke;
                                            e.animation = match mode {
                                                1 => EdgeAnimation::MarchingAnts {
                                                    speed: 45.0,
                                                    dash_length: 8.0,
                                                    gap_length: 5.0,
                                                    reverse: false,
                                                },
                                                2 => EdgeAnimation::PulseParticles {
                                                    speed: 65.0,
                                                    particle_count: 3,
                                                    radius: 4.0,
                                                    color: st,
                                                },
                                                3 => EdgeAnimation::DataPackets {
                                                    speed: 58.0,
                                                    packet_count: 3,
                                                    color: st,
                                                },
                                                4 => EdgeAnimation::NeonBeam {
                                                    speed: 78.0,
                                                    beam_length: 0.22,
                                                    color: st,
                                                },
                                                5 => {
                                                    e.hit_effect = rustflow_core::NodeHitEffect::ErrorShake;
                                                    EdgeAnimation::ErrorPacket {
                                                        speed: 55.0,
                                                        packet_count: 3,
                                                    }
                                                }
                                                6 => {
                                                    e.hit_effect = rustflow_core::NodeHitEffect::WarningAlert;
                                                    EdgeAnimation::WarningIssue {
                                                        speed: 42.0,
                                                        packet_count: 2,
                                                    }
                                                }
                                                _ => EdgeAnimation::None,
                                            };
                                        }
                                    }
                                    app.broadcast_scene_snapshot();
                                }
                            }
                            ui.separator();
                            // Compact visual Label icon button ("Aa")
                            let (lr, lresp) = ui.allocate_exact_size(Vec2::new(26.0, 24.0), Sense::click());
                            let lp = ui.painter();
                            let lbg = if lresp.hovered() {
                                if is_dark { Color32::from_rgb(50, 58, 76) } else { Color32::from_rgb(239, 246, 255) }
                            } else if is_dark {
                                Color32::from_rgb(42, 48, 62)
                            } else {
                                Color32::from_rgb(248, 250, 252)
                            };
                            let lfg = if is_dark { Color32::from_rgb(226, 232, 240) } else { Color32::from_rgb(30, 41, 59) };
                            lp.rect_filled(lr, 5.0, lbg);
                            lp.rect_stroke(lr, 5.0, Stroke::new(1.0_f32, border), egui::StrokeKind::Inside);
                            lp.text(lr.center(), egui::Align2::CENTER_CENTER, "Aa", egui::FontId::proportional(11.0), lfg);
                            if lresp.on_hover_text("Edit Edge Label").clicked() {
                                app.start_edge_inline_edit(eid);
                            }
                            // Compact visual Trash icon button (Delete)
                            let (dr, dresp) = ui.allocate_exact_size(Vec2::new(26.0, 24.0), Sense::click());
                            let dp = ui.painter();
                            let red = Color32::from_rgb(220, 38, 38);
                            let dbg = if dresp.hovered() {
                                red
                            } else if is_dark {
                                Color32::from_rgb(58, 30, 36)
                            } else {
                                Color32::from_rgb(254, 242, 242)
                            };
                            let dfg = if dresp.hovered() { Color32::WHITE } else { red };
                            dp.rect_filled(dr, 5.0, dbg);
                            dp.rect_stroke(dr, 5.0, Stroke::new(1.0_f32, red.gamma_multiply(0.55)), egui::StrokeKind::Inside);
                            let dc = dr.center();
                            dp.line_segment([Pos2::new(dc.x - 5.0, dc.y - 3.5), Pos2::new(dc.x + 5.0, dc.y - 3.5)], Stroke::new(1.3_f32, dfg));
                            dp.line_segment([Pos2::new(dc.x - 2.0, dc.y - 5.2), Pos2::new(dc.x + 2.0, dc.y - 5.2)], Stroke::new(1.3_f32, dfg));
                            dp.rect_stroke(
                                EguiRect::from_min_max(Pos2::new(dc.x - 3.8, dc.y - 3.0), Pos2::new(dc.x + 3.8, dc.y + 5.2)),
                                1.0,
                                Stroke::new(1.2_f32, dfg),
                                egui::StrokeKind::Inside,
                            );
                            if dresp.on_hover_text("Delete Edge (Del)").clicked() {
                                app.delete_selection();
                            }
                        }
                    });
                });
        });
}
