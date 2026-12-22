use std::collections::{HashMap, HashSet, VecDeque};

use eframe::egui::{self, Color32, Margin, RichText, Stroke, Vec2};
use rustflow_core::{EdgeId, NodeId, Point, Rect, SceneGraph, ShapeKind, StoryStep};

use crate::app::BohatDrawApp;

/// Automatically generates a multi-step presentation story from the diagram's
/// Sections (left-to-right tiers) or topological flow waves (when no sections exist).
pub fn auto_generate_story_steps(scene: &mut SceneGraph) -> usize {
    let nodes = scene.nodes().to_vec();
    let edges = scene.edges().to_vec();
    if nodes.is_empty() {
        return 0;
    }

    let mut steps: Vec<StoryStep> = Vec::new();

    // Step 1: Full Architecture Overview
    let id0 = scene.allocate_id();
    steps.push(StoryStep {
        id: id0,
        title: "Overview".to_string(),
        notes: "High-level view of the complete architecture.".to_string(),
        focus_nodes: Vec::new(),
        focus_edges: Vec::new(),
        dim_others: false,
        camera_pan: None,
        camera_zoom: None,
        camera_3d: None,
    });

    // Check for Section containers (tier-based architectures & templates)
    let mut sections: Vec<_> = nodes
        .iter()
        .filter(|n| n.visible && (n.is_section || matches!(n.shape, ShapeKind::Section)))
        .collect();
    sections.sort_by(|a, b| {
        a.bounds
            .x
            .partial_cmp(&b.bounds.x)
            .unwrap_or(std::cmp::Ordering::Equal)
            .then_with(|| {
                a.bounds
                    .y
                    .partial_cmp(&b.bounds.y)
                    .unwrap_or(std::cmp::Ordering::Equal)
            })
    });

    if !sections.is_empty() {
        for sec in sections {
            let mut focus_nodes: Vec<NodeId> = vec![sec.id];
            for n in &nodes {
                if !n.visible || n.id == sec.id {
                    continue;
                }
                let inside = n.parent_id == Some(sec.id)
                    || (n.bounds.center().x >= sec.bounds.x
                        && n.bounds.center().x <= sec.bounds.right()
                        && n.bounds.center().y >= sec.bounds.y
                        && n.bounds.center().y <= sec.bounds.bottom());
                if inside {
                    focus_nodes.push(n.id);
                }
            }
            let focus_set: HashSet<NodeId> = focus_nodes.iter().copied().collect();
            let focus_edges: Vec<EdgeId> = edges
                .iter()
                .filter(|e| focus_set.contains(&e.source_node) || focus_set.contains(&e.target_node))
                .map(|e| e.id)
                .collect();
            let title = if sec.title.trim().is_empty() {
                format!("Tier {}", steps.len())
            } else {
                sec.title.trim().to_string()
            };
            let member_names: Vec<String> = nodes
                .iter()
                .filter(|n| n.id != sec.id && focus_set.contains(&n.id) && !n.title.trim().is_empty())
                .take(4)
                .map(|n| n.title.trim().to_string())
                .collect();
            let notes = if member_names.is_empty() {
                format!("Focus on {title}.")
            } else {
                format!("Components: {}", member_names.join(", "))
            };
            let sid = scene.allocate_id();
            steps.push(StoryStep {
                id: sid,
                title,
                notes,
                focus_nodes,
                focus_edges,
                dim_others: true,
                camera_pan: None,
                camera_zoom: None,
                camera_3d: None,
            });
        }
    } else {
        // Topological BFS waves from entry nodes (in-degree 0)
        let visible_ids: HashSet<NodeId> = nodes.iter().filter(|n| n.visible).map(|n| n.id).collect();
        let mut in_deg: HashMap<NodeId, usize> = visible_ids.iter().map(|&id| (id, 0)).collect();
        let mut adj: HashMap<NodeId, Vec<NodeId>> = HashMap::new();
        for e in &edges {
            if visible_ids.contains(&e.source_node) && visible_ids.contains(&e.target_node) && e.source_node != e.target_node {
                *in_deg.entry(e.target_node).or_insert(0) += 1;
                adj.entry(e.source_node).or_default().push(e.target_node);
            }
        }
        let mut queue: VecDeque<NodeId> = in_deg
            .iter()
            .filter(|(_, &d)| d == 0)
            .map(|(&id, _)| id)
            .collect();
        if queue.is_empty() {
            if let Some(first) = nodes.iter().find(|n| n.visible) {
                queue.push_back(first.id);
            }
        }
        let mut visited: HashSet<NodeId> = HashSet::new();
        let mut wave_idx = 1usize;
        while !queue.is_empty() && steps.len() < 12 {
            let mut wave: Vec<NodeId> = Vec::new();
            let count = queue.len();
            for _ in 0..count {
                if let Some(id) = queue.pop_front() {
                    if visited.insert(id) {
                        wave.push(id);
                    }
                }
            }
            if wave.is_empty() {
                break;
            }
            for &id in &wave {
                if let Some(nexts) = adj.get(&id) {
                    for &nx in nexts {
                        if !visited.contains(&nx) {
                            queue.push_back(nx);
                        }
                    }
                }
            }
            let wave_set: HashSet<NodeId> = wave.iter().copied().collect();
            let focus_edges: Vec<EdgeId> = edges
                .iter()
                .filter(|e| wave_set.contains(&e.source_node) || wave_set.contains(&e.target_node))
                .map(|e| e.id)
                .collect();
            let names: Vec<String> = nodes
                .iter()
                .filter(|n| wave_set.contains(&n.id) && !n.title.trim().is_empty())
                .take(3)
                .map(|n| n.title.trim().to_string())
                .collect();
            let title = if names.len() == 1 {
                names[0].clone()
            } else {
                format!("Stage {wave_idx}")
            };
            let notes = if names.is_empty() {
                format!("Stage {wave_idx} flow.")
            } else {
                format!("Active: {}", names.join(" -> "))
            };
            let sid = scene.allocate_id();
            steps.push(StoryStep {
                id: sid,
                title,
                notes,
                focus_nodes: wave,
                focus_edges,
                dim_others: true,
                camera_pan: None,
                camera_zoom: None,
                camera_3d: None,
            });
            wave_idx += 1;
        }
    }

    let n = steps.len();
    scene.story_steps = steps;
    n
}

/// Computes the target `(pan, zoom)` to smoothly frame a `StoryStep` within `canvas_rect`.
pub fn apply_story_step(app: &mut BohatDrawApp, idx: usize, canvas_size: Vec2) {
    let len = app.bridge.scene.story_steps.len();
    if len == 0 {
        return;
    }
    let idx = idx.min(len - 1);
    app.active_story_step = idx;
    app.story_autoplay_elapsed = 0.0;

    let step = app.bridge.scene.story_steps[idx].clone();
    if let Some(want_3d) = step.camera_3d {
        app.camera_3d.enabled = want_3d;
    }

    if let (Some(pan), Some(zoom)) = (step.camera_pan, step.camera_zoom) {
        app.story_cam_target = Some((pan, zoom.clamp(0.15, 4.0)));
        return;
    }

    // Auto-frame focus_nodes (or all visible nodes if focus_nodes is empty)
    let mut min_x = f32::INFINITY;
    let mut min_y = f32::INFINITY;
    let mut max_x = f32::NEG_INFINITY;
    let mut max_y = f32::NEG_INFINITY;
    let has_focus = !step.focus_nodes.is_empty();
    let focus_set: HashSet<NodeId> = step.focus_nodes.iter().copied().collect();

    for n in app.bridge.scene.nodes() {
        if !n.visible {
            continue;
        }
        if has_focus && !focus_set.contains(&n.id) {
            continue;
        }
        min_x = min_x.min(n.bounds.x);
        min_y = min_y.min(n.bounds.y);
        max_x = max_x.max(n.bounds.right());
        max_y = max_y.max(n.bounds.bottom());
    }

    if !min_x.is_finite() || !max_x.is_finite() {
        return;
    }

    let bounds = Rect::new(min_x, min_y, (max_x - min_x).max(60.0), (max_y - min_y).max(60.0));
    let pad_x = 96.0_f32;
    let pad_y = if app.presenting { 148.0_f32 } else { 96.0_f32 };
    let avail_w = (canvas_size.x - pad_x).max(120.0);
    let avail_h = (canvas_size.y - pad_y).max(120.0);
    let target_zoom = (avail_w / bounds.width)
        .min(avail_h / bounds.height)
        .clamp(0.22, 1.85);
    let cx = bounds.x + bounds.width * 0.5;
    let cy = bounds.y + bounds.height * 0.5;
    let pan_x = canvas_size.x * 0.5 - cx * target_zoom;
    let pan_y = (canvas_size.y - if app.presenting { 52.0 } else { 0.0 }) * 0.5 - cy * target_zoom;
    app.story_cam_target = Some((Point::new(pan_x, pan_y), target_zoom));

    // Broadcast live step to room collaborators when presenting
    if app.presenting && app.collab.connected {
        app.collab.send(&rustflow_collab_protocol::ClientMsg::PresentStep {
            active: true,
            step_index: idx,
        });
    }
}

/// Returns `(focus_nodes, focus_edges)` if spotlight dimming should be active right now.
pub fn active_spotlight_filter(app: &BohatDrawApp) -> Option<(HashSet<NodeId>, HashSet<EdgeId>)> {
    let following_remote = app.collab.active_presenter.is_some() && app.collab.follow_presenter;
    if !app.presenting && !app.story_panel_open && !following_remote {
        return None;
    }
    let step = app.bridge.scene.story_steps.get(app.active_story_step)?;
    if !step.dim_others || (step.focus_nodes.is_empty() && step.focus_edges.is_empty()) {
        return None;
    }
    let fnodes: HashSet<NodeId> = step.focus_nodes.iter().copied().collect();
    let mut fedges: HashSet<EdgeId> = step.focus_edges.iter().copied().collect();
    if fedges.is_empty() && !fnodes.is_empty() {
        for e in app.bridge.scene.edges() {
            if fnodes.contains(&e.source_node) || fnodes.contains(&e.target_node) {
                fedges.insert(e.id);
            }
        }
    }
    Some((fnodes, fedges))
}

/// Authoring drawer for creating, ordering, and previewing interactive Story Steps.
pub fn render_story_panel(app: &mut BohatDrawApp, ctx: &egui::Context) {
    if !app.story_panel_open || app.presenting || app.embed_mode {
        return;
    }

    let is_dark = matches!(app.theme_mode, rustflow_core::ThemeMode::Dark);
    let panel_bg = if is_dark {
        Color32::from_rgb(28, 32, 42)
    } else {
        Color32::from_rgb(248, 250, 252)
    };
    let card_bg = if is_dark {
        Color32::from_rgb(38, 43, 56)
    } else {
        Color32::WHITE
    };
    let border = if is_dark {
        Color32::from_rgb(64, 72, 92)
    } else {
        Color32::from_rgb(203, 213, 225)
    };
    let muted = if is_dark {
        Color32::from_rgb(148, 163, 184)
    } else {
        Color32::from_rgb(100, 116, 139)
    };

    let canvas_size = Vec2::new(
        app.bridge.viewport.screen_width.max(400.0),
        app.bridge.viewport.screen_height.max(300.0),
    );

    let screen_w = ctx.screen_rect().width();
    let is_phone = screen_w <= 640.0;
    let panel_w = if is_phone {
        (screen_w * 0.84).clamp(220.0, 320.0)
    } else {
        276.0
    };

    egui::SidePanel::right("story_slides_panel")
        .resizable(!is_phone)
        .default_width(panel_w)
        .min_width(210.0)
        .max_width(380.0)
        .frame(
            egui::Frame::new()
                .fill(panel_bg)
                .stroke(Stroke::new(1.0_f32, border))
                .inner_margin(Margin::same(10)),
        )
        .show(ctx, |ui| {
            ui.horizontal(|ui| {
                ui.label(RichText::new("Story / Presentation").size(13.5).strong());
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if ui.small_button("X").on_hover_text("Close Story panel").clicked() {
                        app.story_panel_open = false;
                    }
                });
            });
            ui.label(
                RichText::new("Build click-through architecture walkthroughs with smooth zoom & spotlight.")
                    .size(10.5)
                    .color(muted),
            );
            ui.add_space(6.0);

            // Top action bar: Present + Auto-Generate + Add Step
            ui.horizontal(|ui| {
                let has_steps = !app.bridge.scene.story_steps.is_empty();
                if ui
                    .add_enabled(
                        has_steps,
                        egui::Button::new(RichText::new("Present").size(11.5).strong().color(Color32::WHITE))
                            .fill(Color32::from_rgb(37, 99, 235)),
                    )
                    .on_hover_text("Start full-bleed interactive presentation")
                    .clicked()
                {
                    app.presenting = true;
                    app.story_panel_open = false;
                    apply_story_step(app, app.active_story_step, canvas_size);
                }
                if ui
                    .button("+ Step")
                    .on_hover_text("Capture current selection & view as a new step")
                    .clicked()
                {
                    app.push_undo();
                    let sid = app.bridge.scene.allocate_id();
                    let sel_nodes = app.bridge.selection.selected_nodes.clone();
                    let mut sel_edges = app.bridge.selection.selected_edges.clone();
                    if sel_edges.is_empty() && !sel_nodes.is_empty() {
                        let set: HashSet<NodeId> = sel_nodes.iter().copied().collect();
                        sel_edges = app
                            .bridge
                            .scene
                            .edges()
                            .iter()
                            .filter(|e| set.contains(&e.source_node) || set.contains(&e.target_node))
                            .map(|e| e.id)
                            .collect();
                    }
                    let step_num = app.bridge.scene.story_steps.len() + 1;
                    let title = if sel_nodes.len() == 1 {
                        app.bridge
                            .scene
                            .get_node(sel_nodes[0])
                            .map(|n| n.title.clone())
                            .filter(|t| !t.trim().is_empty())
                            .unwrap_or_else(|| format!("Step {step_num}"))
                    } else if sel_nodes.is_empty() {
                        format!("Step {step_num}: Overview")
                    } else {
                        format!("Step {step_num}")
                    };
                    let dim_others = !sel_nodes.is_empty() || !sel_edges.is_empty();
                    app.bridge.scene.story_steps.push(StoryStep {
                        id: sid,
                        title,
                        notes: String::new(),
                        focus_nodes: sel_nodes,
                        focus_edges: sel_edges,
                        dim_others,
                        camera_pan: None,
                        camera_zoom: None,
                        camera_3d: None,
                    });
                    let new_idx = app.bridge.scene.story_steps.len() - 1;
                    apply_story_step(app, new_idx, canvas_size);
                    app.broadcast_scene_snapshot();
                }
                if ui
                    .button("Auto")
                    .on_hover_text("Auto-generate steps from diagram sections / flow")
                    .clicked()
                {
                    app.push_undo();
                    let count = auto_generate_story_steps(&mut app.bridge.scene);
                    if count > 0 {
                        apply_story_step(app, 0, canvas_size);
                        app.broadcast_scene_snapshot();
                        app.set_status(format!("Generated {count} presentation steps"));
                    } else {
                        app.set_status("Add some nodes first to auto-generate steps");
                    }
                }
            });

            // Copy Shareable Presentation Link
            if !app.bridge.scene.story_steps.is_empty() {
                ui.add_space(4.0);
                if ui
                    .small_button("Copy Present Link (?present=1)")
                    .on_hover_text("Share a live link that opens straight into Presentation Mode")
                    .clicked()
                {
                    let room = app.collab_room_input.trim();
                    let url = if !room.is_empty() && app.collab.connected {
                        format!("{}&present=1", crate::platform::share_room_url(room))
                    } else {
                        "https://draw.bohat.info/?present=1".to_string()
                    };
                    ui.ctx().copy_text(url);
                    app.set_status("Copied interactive Presentation link");
                }
            }

            ui.separator();

            if app.bridge.scene.story_steps.is_empty() {
                ui.add_space(12.0);
                ui.label(
                    RichText::new("No steps yet.\nClick \"Auto\" to build a walkthrough from your diagram in 1 click, or select nodes and click \"+ Step\".")
                        .size(11.5)
                        .color(muted),
                );
                return;
            }

            let step_count = app.bridge.scene.story_steps.len();
            if app.active_story_step >= step_count {
                app.active_story_step = step_count - 1;
            }

            let mut select_idx: Option<usize> = None;
            let mut move_up: Option<usize> = None;
            let mut move_down: Option<usize> = None;
            let mut delete_idx: Option<usize> = None;
            let mut update_focus_idx: Option<usize> = None;
            let mut capture_cam_idx: Option<usize> = None;
            let mut clear_cam_idx: Option<usize> = None;
            let mut changed = false;

            egui::ScrollArea::vertical()
                .auto_shrink([false, false])
                .show(ui, |ui| {
                    for idx in 0..step_count {
                        let is_active = idx == app.active_story_step;
                        let frame_stroke = if is_active {
                            Stroke::new(1.5_f32, Color32::from_rgb(37, 99, 235))
                        } else {
                            Stroke::new(1.0_f32, border)
                        };
                        egui::Frame::new()
                            .fill(card_bg)
                            .stroke(frame_stroke)
                            .corner_radius(6.0)
                            .inner_margin(Margin::same(8))
                            .show(ui, |ui| {
                                ui.horizontal(|ui| {
                                    let badge_bg = if is_active {
                                        Color32::from_rgb(37, 99, 235)
                                    } else {
                                        Color32::from_rgb(100, 116, 139)
                                    };
                                    let btn = egui::Button::new(
                                        RichText::new(format!("{}", idx + 1))
                                            .size(10.5)
                                            .strong()
                                            .color(Color32::WHITE),
                                    )
                                    .fill(badge_bg)
                                    .corner_radius(10.0);
                                    if ui.add_sized([22.0, 20.0], btn).clicked() {
                                        select_idx = Some(idx);
                                    }
                                    if let Some(step) = app.bridge.scene.story_steps.get_mut(idx) {
                                        if ui
                                            .add(
                                                egui::TextEdit::singleline(&mut step.title)
                                                    .desired_width(135.0)
                                                    .hint_text("Step title"),
                                            )
                                            .changed()
                                        {
                                            changed = true;
                                        }
                                    }
                                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                                        if ui
                                            .small_button(RichText::new("x").color(Color32::from_rgb(220, 38, 38)))
                                            .on_hover_text("Delete step")
                                            .clicked()
                                        {
                                            delete_idx = Some(idx);
                                        }
                                        if idx + 1 < step_count && ui.small_button("v").on_hover_text("Move down").clicked() {
                                            move_down = Some(idx);
                                        }
                                        if idx > 0 && ui.small_button("^").on_hover_text("Move up").clicked() {
                                            move_up = Some(idx);
                                        }
                                    });
                                });

                                if is_active {
                                    ui.add_space(4.0);
                                    if let Some(step) = app.bridge.scene.story_steps.get_mut(idx) {
                                        if ui
                                            .add(
                                                egui::TextEdit::multiline(&mut step.notes)
                                                    .desired_rows(2)
                                                    .desired_width(f32::INFINITY)
                                                    .hint_text("Speaker notes / callout shown while presenting..."),
                                            )
                                            .changed()
                                        {
                                            changed = true;
                                        }
                                        ui.add_space(4.0);
                                        ui.horizontal(|ui| {
                                            if ui.checkbox(&mut step.dim_others, "Spotlight").changed() {
                                                changed = true;
                                            }
                                            ui.label(
                                                RichText::new(format!("{} nodes", step.focus_nodes.len()))
                                                    .size(10.5)
                                                    .color(muted),
                                            );
                                        });
                                        ui.horizontal_wrapped(|ui| {
                                            if ui
                                                .small_button("Use Selection")
                                                .on_hover_text("Set spotlight focus to currently selected nodes/edges")
                                                .clicked()
                                            {
                                                update_focus_idx = Some(idx);
                                            }
                                            if ui
                                                .small_button("Lock View")
                                                .on_hover_text("Save current pan & zoom for this step")
                                                .clicked()
                                            {
                                                capture_cam_idx = Some(idx);
                                            }
                                            if step.camera_pan.is_some()
                                                && ui
                                                    .small_button("Auto View")
                                                    .on_hover_text("Auto-frame focused nodes")
                                                    .clicked()
                                            {
                                                clear_cam_idx = Some(idx);
                                            }
                                        });
                                    }
                                } else {
                                    let focus_len = app.bridge.scene.story_steps[idx].focus_nodes.len();
                                    let sub = if focus_len == 0 {
                                        "Overview (all nodes)".to_string()
                                    } else {
                                        format!("Focus: {focus_len} nodes")
                                    };
                                    if ui
                                        .add(
                                            egui::Label::new(RichText::new(sub).size(10.0).color(muted))
                                                .sense(egui::Sense::click()),
                                        )
                                        .clicked()
                                    {
                                        select_idx = Some(idx);
                                    }
                                }
                            });
                        ui.add_space(5.0);
                    }
                });

            if let Some(i) = select_idx {
                apply_story_step(app, i, canvas_size);
            }
            if let Some(i) = move_up {
                app.push_undo();
                app.bridge.scene.story_steps.swap(i, i - 1);
                app.active_story_step = i - 1;
                changed = true;
            }
            if let Some(i) = move_down {
                app.push_undo();
                app.bridge.scene.story_steps.swap(i, i + 1);
                app.active_story_step = i + 1;
                changed = true;
            }
            if let Some(i) = delete_idx {
                app.push_undo();
                app.bridge.scene.story_steps.remove(i);
                if app.active_story_step >= app.bridge.scene.story_steps.len() && app.active_story_step > 0 {
                    app.active_story_step -= 1;
                }
                changed = true;
            }
            if let Some(i) = update_focus_idx {
                app.push_undo();
                let sel_nodes = app.bridge.selection.selected_nodes.clone();
                let mut sel_edges = app.bridge.selection.selected_edges.clone();
                if sel_edges.is_empty() && !sel_nodes.is_empty() {
                    let set: HashSet<NodeId> = sel_nodes.iter().copied().collect();
                    sel_edges = app
                        .bridge
                        .scene
                        .edges()
                        .iter()
                        .filter(|e| set.contains(&e.source_node) || set.contains(&e.target_node))
                        .map(|e| e.id)
                        .collect();
                }
                if let Some(step) = app.bridge.scene.story_steps.get_mut(i) {
                    step.focus_nodes = sel_nodes;
                    step.focus_edges = sel_edges;
                    step.dim_others = !step.focus_nodes.is_empty() || !step.focus_edges.is_empty();
                }
                apply_story_step(app, i, canvas_size);
                changed = true;
            }
            if let Some(i) = capture_cam_idx {
                app.push_undo();
                let pan = app.bridge.viewport.pan;
                let zoom = app.bridge.viewport.zoom;
                let is_3d = app.camera_3d.enabled;
                if let Some(step) = app.bridge.scene.story_steps.get_mut(i) {
                    step.camera_pan = Some(pan);
                    step.camera_zoom = Some(zoom);
                    step.camera_3d = Some(is_3d);
                }
                changed = true;
                app.set_status("Saved camera view for this step");
            }
            if let Some(i) = clear_cam_idx {
                app.push_undo();
                if let Some(step) = app.bridge.scene.story_steps.get_mut(i) {
                    step.camera_pan = None;
                    step.camera_zoom = None;
                    step.camera_3d = None;
                }
                apply_story_step(app, i, canvas_size);
                changed = true;
            }
            if changed {
                app.broadcast_scene_snapshot();
            }
        });
}

/// Full-bleed floating Presentation HUD (Prev / Next / Dots / Notes / Auto-Play / Fullscreen / Exit).
pub fn render_presentation_hud(app: &mut BohatDrawApp, ctx: &egui::Context) {
    if !app.presenting {
        return;
    }

    let step_count = app.bridge.scene.story_steps.len();
    if step_count == 0 {
        app.presenting = false;
        return;
    }
    if app.active_story_step >= step_count {
        app.active_story_step = step_count - 1;
    }

    let canvas_size = Vec2::new(
        app.bridge.viewport.screen_width.max(400.0),
        app.bridge.viewport.screen_height.max(300.0),
    );

    // Keyboard navigation while presenting
    let (go_next, go_prev, exit_key) = ctx.input(|i| {
        let next = i.key_pressed(egui::Key::ArrowRight)
            || i.key_pressed(egui::Key::Space)
            || i.key_pressed(egui::Key::Enter)
            || i.key_pressed(egui::Key::PageDown);
        let prev = i.key_pressed(egui::Key::ArrowLeft)
            || i.key_pressed(egui::Key::Backspace)
            || i.key_pressed(egui::Key::PageUp);
        let esc = i.key_pressed(egui::Key::Escape);
        (next, prev, esc)
    });

    if exit_key {
        app.presenting = false;
        app.story_autoplay = false;
        app.story_cam_target = None;
        if app.collab.connected {
            app.collab.send(&rustflow_collab_protocol::ClientMsg::PresentStep {
                active: false,
                step_index: 0,
            });
        }
        return;
    }
    if go_next {
        let next_idx = (app.active_story_step + 1) % step_count;
        apply_story_step(app, next_idx, canvas_size);
    } else if go_prev {
        let prev_idx = if app.active_story_step == 0 {
            step_count - 1
        } else {
            app.active_story_step - 1
        };
        apply_story_step(app, prev_idx, canvas_size);
    }

    // Optional Auto-Play timer (4.5s per step)
    if app.story_autoplay {
        let dt = ctx.input(|i| i.stable_dt.clamp(0.001, 0.1)) as f64;
        app.story_autoplay_elapsed += dt;
        if app.story_autoplay_elapsed >= 4.5 {
            let next_idx = (app.active_story_step + 1) % step_count;
            apply_story_step(app, next_idx, canvas_size);
        }
        ctx.request_repaint();
    }

    let cur_step = app.bridge.scene.story_steps[app.active_story_step].clone();
    let screen_w = ctx.screen_rect().width();
    let is_phone = screen_w <= 640.0;

    // Floating Speaker Notes card above the bottom bar
    if !cur_step.notes.trim().is_empty() {
        let notes_y = if is_phone { -92.0 } else { -68.0 };
        egui::Area::new(egui::Id::new("presentation_notes_card"))
            .anchor(egui::Align2::CENTER_BOTTOM, Vec2::new(0.0, notes_y))
            .order(egui::Order::Foreground)
            .show(ctx, |ui| {
                egui::Frame::new()
                    .fill(Color32::from_rgba_unmultiplied(15, 23, 42, 224))
                    .stroke(Stroke::new(1.0_f32, Color32::from_rgba_unmultiplied(148, 163, 184, 90)))
                    .corner_radius(10.0)
                    .inner_margin(Margin::symmetric(12, 7))
                    .show(ui, |ui| {
                        ui.set_max_width((screen_w - 28.0).clamp(220.0, 540.0));
                        ui.label(
                            RichText::new(cur_step.notes.trim())
                                .size(if is_phone { 11.5 } else { 12.5 })
                                .color(Color32::from_rgb(241, 245, 249)),
                        );
                    });
            });
    }

    // Bottom dark-glass Presentation Control Bar
    let mut jump_to: Option<usize> = None;
    let mut exit_now = false;

    egui::Area::new(egui::Id::new("presentation_hud_bar"))
        .anchor(egui::Align2::CENTER_BOTTOM, Vec2::new(0.0, -10.0))
        .order(egui::Order::Foreground)
        .show(ctx, |ui| {
            egui::Frame::new()
                .fill(Color32::from_rgba_unmultiplied(15, 23, 42, 238))
                .stroke(Stroke::new(1.2_f32, Color32::from_rgba_unmultiplied(96, 165, 250, 140)))
                .corner_radius(14.0)
                .shadow(egui::epaint::Shadow {
                    offset: [0, 4],
                    blur: 16,
                    spread: 0,
                    color: Color32::from_black_alpha(90),
                })
                .inner_margin(Margin::symmetric(if is_phone { 8 } else { 12 }, 6))
                .show(ui, |ui| {
                    ui.set_max_width((screen_w - 16.0).max(240.0));
                    if is_phone {
                        ui.vertical_centered(|ui| {
                            ui.spacing_mut().item_spacing.y = 4.0;
                            ui.label(
                                RichText::new(format!(
                                    "{}/{}  {}",
                                    app.active_story_step + 1,
                                    step_count,
                                    cur_step.title
                                ))
                                .size(11.5)
                                .strong()
                                .color(Color32::WHITE),
                            );
                            ui.horizontal(|ui| {
                                ui.spacing_mut().item_spacing.x = 6.0;
                                if ui
                                    .add(
                                        egui::Button::new(RichText::new("< Prev").size(11.0).strong().color(Color32::WHITE))
                                            .fill(Color32::from_rgb(30, 41, 59)),
                                    )
                                    .clicked()
                                {
                                    jump_to = Some(if app.active_story_step == 0 {
                                        step_count - 1
                                    } else {
                                        app.active_story_step - 1
                                    });
                                }
                                if ui
                                    .add(
                                        egui::Button::new(RichText::new("Next >").size(11.0).strong().color(Color32::WHITE))
                                            .fill(Color32::from_rgb(37, 99, 235)),
                                    )
                                    .clicked()
                                {
                                    jump_to = Some((app.active_story_step + 1) % step_count);
                                }
                                let auto_lbl = if app.story_autoplay { "Pause" } else { "Auto" };
                                if ui
                                    .selectable_label(
                                        app.story_autoplay,
                                        RichText::new(auto_lbl).size(10.5).color(Color32::WHITE),
                                    )
                                    .clicked()
                                {
                                    app.story_autoplay = !app.story_autoplay;
                                    app.story_autoplay_elapsed = 0.0;
                                }
                                if ui
                                    .small_button(RichText::new("Full").size(10.5).color(Color32::from_rgb(203, 213, 225)))
                                    .clicked()
                                {
                                    crate::platform::toggle_browser_fullscreen();
                                }
                                if ui
                                    .small_button(RichText::new("Exit").size(10.5).color(Color32::from_rgb(248, 113, 113)))
                                    .clicked()
                                {
                                    exit_now = true;
                                }
                            });
                        });
                    } else {
                    ui.horizontal(|ui| {
                        ui.spacing_mut().item_spacing.x = 8.0;

                        if ui
                            .add(
                                egui::Button::new(RichText::new("< Prev").size(11.5).strong().color(Color32::WHITE))
                                    .fill(Color32::from_rgb(30, 41, 59)),
                            )
                            .clicked()
                        {
                            jump_to = Some(if app.active_story_step == 0 {
                                step_count - 1
                            } else {
                                app.active_story_step - 1
                            });
                        }

                        ui.label(
                            RichText::new(format!(
                                "{}/{}  {}",
                                app.active_story_step + 1,
                                step_count,
                                cur_step.title
                            ))
                            .size(12.5)
                            .strong()
                            .color(Color32::WHITE),
                        );

                        // Clickable step dots
                        if step_count <= 14 {
                            for i in 0..step_count {
                                let active = i == app.active_story_step;
                                let (r, resp) = ui.allocate_exact_size(Vec2::splat(12.0), egui::Sense::click());
                                ui.painter().circle_filled(
                                    r.center(),
                                    if active { 4.5 } else { 3.0 },
                                    if active {
                                        Color32::from_rgb(59, 130, 246)
                                    } else {
                                        Color32::from_rgb(100, 116, 139)
                                    },
                                );
                                if resp
                                    .on_hover_text(&app.bridge.scene.story_steps[i].title)
                                    .clicked()
                                {
                                    jump_to = Some(i);
                                }
                            }
                        }

                        if ui
                            .add(
                                egui::Button::new(RichText::new("Next >").size(11.5).strong().color(Color32::WHITE))
                                    .fill(Color32::from_rgb(37, 99, 235)),
                            )
                            .clicked()
                        {
                            jump_to = Some((app.active_story_step + 1) % step_count);
                        }

                        ui.separator();

                        let auto_lbl = if app.story_autoplay { "Pause" } else { "Auto" };
                        if ui
                            .selectable_label(
                                app.story_autoplay,
                                RichText::new(auto_lbl).size(11.0).color(Color32::WHITE),
                            )
                            .on_hover_text("Auto-advance every 4.5s")
                            .clicked()
                        {
                            app.story_autoplay = !app.story_autoplay;
                            app.story_autoplay_elapsed = 0.0;
                        }

                        if ui
                            .small_button(RichText::new("Full").size(11.0).color(Color32::from_rgb(203, 213, 225)))
                            .on_hover_text("Toggle Browser Fullscreen")
                            .clicked()
                        {
                            if cfg!(target_arch = "wasm32") {
                                crate::platform::toggle_browser_fullscreen();
                            } else {
                                app.studio_fullscreen = !app.studio_fullscreen;
                                ctx.send_viewport_cmd(egui::ViewportCommand::Fullscreen(
                                    app.studio_fullscreen,
                                ));
                            }
                        }

                        if ui
                            .small_button(RichText::new("Exit").size(11.0).color(Color32::from_rgb(248, 113, 113)))
                            .on_hover_text("Exit Presentation (Esc)")
                            .clicked()
                        {
                            exit_now = true;
                        }
                    });
                    }
                });
        });

    if let Some(i) = jump_to {
        apply_story_step(app, i, canvas_size);
    }
    if exit_now {
        app.presenting = false;
        app.story_autoplay = false;
        app.story_cam_target = None;
        if app.collab.connected {
            app.collab.send(&rustflow_collab_protocol::ClientMsg::PresentStep {
                active: false,
                step_index: 0,
            });
        }
    }
}

/// Floating pill shown to collaborators when another user in the room is presenting.
pub fn render_follow_presenter_pill(app: &mut BohatDrawApp, ctx: &egui::Context) {
    let Some((_, presenter_name, step_idx)) = app.collab.active_presenter.clone() else {
        return;
    };
    let mut toggle_follow = false;
    let mut snap_now = false;
    egui::Area::new(egui::Id::new("follow_presenter_pill"))
        .anchor(egui::Align2::CENTER_TOP, Vec2::new(0.0, 52.0))
        .order(egui::Order::Foreground)
        .show(ctx, |ui| {
            egui::Frame::new()
                .fill(Color32::from_rgba_unmultiplied(15, 23, 42, 230))
                .stroke(Stroke::new(1.0_f32, Color32::from_rgba_unmultiplied(59, 130, 246, 150)))
                .corner_radius(14.0)
                .inner_margin(Margin::symmetric(12, 5))
                .show(ui, |ui| {
                    ui.horizontal(|ui| {
                        ui.spacing_mut().item_spacing.x = 8.0;
                        let lbl = if app.collab.follow_presenter {
                            format!("Following {presenter_name} (Step {})", step_idx + 1)
                        } else {
                            format!("{presenter_name} is presenting (Step {})", step_idx + 1)
                        };
                        ui.label(RichText::new(lbl).size(11.5).strong().color(Color32::WHITE));
                        let btn_txt = if app.collab.follow_presenter {
                            "Unfollow"
                        } else {
                            "Follow"
                        };
                        if ui
                            .small_button(
                                RichText::new(btn_txt)
                                    .size(11.0)
                                    .strong()
                                    .color(Color32::from_rgb(147, 197, 253)),
                            )
                            .clicked()
                        {
                            toggle_follow = true;
                            if !app.collab.follow_presenter {
                                snap_now = true;
                            }
                        }
                    });
                });
        });
    if toggle_follow {
        app.collab.follow_presenter = !app.collab.follow_presenter;
    }
    if snap_now {
        let sz = Vec2::new(
            app.bridge.viewport.screen_width.max(400.0),
            app.bridge.viewport.screen_height.max(300.0),
        );
        apply_story_step(app, step_idx, sz);
    }
}
