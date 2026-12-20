#![allow(unused_imports)]
use crate::app::{
    BohatDrawApp, CanvasBgStyle, CustomStencil, DragStencilPayload, PaletteViewMode,
    StudioInspectorTab,
};
use crate::canvas::draw_simple_layer_shape;
use crate::theme::{
    desktop_bg_color, draw_eye_toggle, draw_lock_toggle, draw_platinum_titlebar, draw_prism_badge,
    draw_stencil_preview, draw_symbol_icon, from_color32, icon_button, platinum_window_frame,
    symbol_icon_accent, to_color32, ToolIcon, COLOR_SWATCHES,
};
use egui::{Align2, Color32, FontId, Frame, Margin, RichText, ScrollArea, Sense, Stroke, Vec2};
use rustflow_collab_protocol::ClientMsg;
use rustflow_core::{
    BorderStyle, EdgeAnimation, EdgeArrowStyle, EdgeKind, PortDensity, Rect, ShapeKind,
    SymbolLayer, ThemeMode,
};
use rustflow_layout::{
    align_nodes, distribute_nodes, layout_cascade_pile, layout_heap_pile, layout_overlap_stack,
    layout_separate_overlaps, AlignMode, DistributeAxis, LayoutAlgorithm,
};
use rustflow_ui_bridge::StencilCategory;


pub fn render_collab_and_duel_modals(app: &mut BohatDrawApp, ctx: &egui::Context) {
    if app.show_collab_modal {
        let mut open = app.show_collab_modal;
        egui::Window::new("Realtime Co-Editing Room")
            .open(&mut open)
            .resizable(false)
            .show(ctx, |ui| {
                ui.horizontal(|ui| {
                    ui.label("Name");
                    ui.text_edit_singleline(&mut app.collab.display_name);
                });
                ui.horizontal(|ui| {
                    ui.label("Room");
                    ui.text_edit_singleline(&mut app.collab_room_input);
                    if ui.small_button("New ID").on_hover_text("Generate new unique room ID").clicked() {
                        let fresh = crate::platform::generate_unique_room_id();
                        app.collab_room_input = fresh.clone();
                        app.collab_ws_url = crate::platform::default_ws_url(&fresh);
                    }
                });
                ui.horizontal(|ui| {
                    ui.label("Server WS");
                    ui.text_edit_singleline(&mut app.collab_ws_url);
                });
                ui.horizontal(|ui| {
                    if ui.button("Connect").clicked() {
                        let room = crate::platform::sanitize_room_id(app.collab_room_input.trim());
                        app.collab_room_input = room.clone();
                        let raw_ws = app.collab_ws_url.trim();
                        let url_res: Result<String, &'static str> = if raw_ws.is_empty() {
                            Ok(crate::platform::default_ws_url(&room))
                        } else if !(raw_ws.starts_with("ws://") || raw_ws.starts_with("wss://")) {
                            Err("WebSocket URL must start with ws:// or wss://")
                        } else if crate::platform::is_page_https() && raw_ws.starts_with("ws://") {
                            Err("HTTPS pages require a wss:// WebSocket URL")
                        } else {
                            let updated = match raw_ws.split_once('?') {
                                Some((base, query)) => {
                                    let mut params: Vec<String> = query
                                        .split('&')
                                        .filter(|p| !p.is_empty() && !p.starts_with("room="))
                                        .map(|p| p.to_string())
                                        .collect();
                                    params.push(format!("room={room}"));
                                    format!("{base}?{}", params.join("&"))
                                }
                                None => format!("{raw_ws}?room={room}"),
                            };
                            Ok(updated)
                        };
                        match url_res {
                            Ok(url) => {
                                app.collab_ws_url = url.clone();
                                app.collab.connect(&url, &room, ctx.clone());
                            }
                            Err(msg) => {
                                app.set_status(msg);
                            }
                        }
                    }
                    if app.collab.connected && ui.button("Disconnect").clicked() {
                        app.collab.disconnect();
                    }
                    if ui.button("Copy Link").clicked() {
                        let room = crate::platform::sanitize_room_id(app.collab_room_input.trim());
                        let share_url = crate::platform::share_room_url(&room);
                        ctx.copy_text(share_url.clone());
                        app.set_status(format!("Copied link: {share_url}"));
                    }
                    if ui
                        .button("Copy Embed")
                        .on_hover_text("Copy responsive <iframe> embed code for Notion, Confluence, or blogs")
                        .clicked()
                    {
                        let room = crate::platform::sanitize_room_id(app.collab_room_input.trim());
                        let snippet = crate::platform::embed_room_iframe(&room);
                        ctx.copy_text(snippet);
                        app.set_status("Copied <iframe> embed code");
                    }
                });
                ui.separator();
                ui.label(format!(
                    "Status: {} | Peers: {}",
                    if app.collab.connected { "Connected" } else { "Offline" },
                    app.collab.peers.len()
                ));
                for peer in &app.collab.peers {
                    ui.label(format!("- {} ({})", peer.name, peer.id));
                }
            });
        app.show_collab_modal = open;
    }

    if let Some(duel) = app.collab.active_duel.clone() {
        let is_participant = app
            .collab
            .client_id
            .as_deref()
            .is_some_and(|cid| cid == duel.challenger_id || cid == duel.defender_id);
        if is_participant {
            let mash_key =
                ctx.input(|i| i.key_pressed(egui::Key::Space) || i.key_pressed(egui::Key::Enter));
            if mash_key {
                app.collab.send(&ClientMsg::DuelMash {
                    item_id: duel.item_id,
                });
            }
            egui::Window::new("[DUEL] OWNERSHIP DUEL!")
                .anchor(egui::Align2::CENTER_CENTER, [0.0, 0.0])
                .collapsible(false)
                .resizable(false)
                .show(ctx, |ui| {
                    ui.heading(format!("Contesting: {}", duel.item_label));
                    ui.label(format!("Time left: {:.1}s", duel.remaining_ms as f32 / 1000.0));
                    ui.separator();
                    ui.horizontal(|ui| {
                        ui.strong(format!("{}: {}", duel.challenger_name, duel.challenger_taps));
                        ui.label("  VS  ");
                        ui.strong(format!("{}: {}", duel.defender_name, duel.defender_taps));
                    });
                    let total = (duel.challenger_taps + duel.defender_taps).max(1) as f32;
                    let ratio = duel.challenger_taps as f32 / total;
                    ui.add(egui::ProgressBar::new(ratio).text("Tug-of-War"));
                    ui.add_space(6.0);
                    if ui
                        .add_sized(
                            [240.0, 44.0],
                            egui::Button::new(
                                RichText::new("MASH! (Space / Enter / Click)")
                                    .strong()
                                    .color(Color32::WHITE),
                            )
                            .fill(Color32::from_rgb(220, 38, 38)),
                        )
                        .clicked()
                    {
                        app.collab.send(&ClientMsg::DuelMash {
                            item_id: duel.item_id,
                        });
                    }
                });
        } else {
            egui::Area::new(egui::Id::new("duel_spectator_banner"))
                .anchor(egui::Align2::CENTER_TOP, [0.0, 56.0])
                .interactable(false)
                .show(ctx, |ui| {
                    Frame::new()
                        .fill(Color32::from_rgba_unmultiplied(24, 24, 36, 228))
                        .stroke(Stroke::new(1.0_f32, Color32::from_rgb(220, 38, 38)))
                        .corner_radius(6)
                        .inner_margin(Margin::symmetric(12, 6))
                        .show(ui, |ui| {
                            ui.label(
                                RichText::new(format!(
                                    "[DUEL] {} ({}) vs {} ({}) — {} ({:.1}s)",
                                    duel.challenger_name,
                                    duel.challenger_taps,
                                    duel.defender_name,
                                    duel.defender_taps,
                                    duel.item_label,
                                    duel.remaining_ms as f32 / 1000.0
                                ))
                                .small()
                                .color(Color32::WHITE),
                            );
                        });
                });
        }
        ctx.request_repaint();
    }
}

pub fn render_extra_modals(app: &mut BohatDrawApp, ctx: &egui::Context) {
    if app.show_cmd_palette {
        let mut open = app.show_cmd_palette;
        let cmd_w = (ctx.screen_rect().width() - 44.0).clamp(240.0, 340.0);
        egui::Window::new("Command Palette (Ctrl+K)")
            .anchor(egui::Align2::CENTER_TOP, [0.0, 72.0])
            .collapsible(false)
            .open(&mut open)
            .show(ctx, |ui| {
                ui.add(
                    egui::TextEdit::singleline(&mut app.cmd_query)
                        .hint_text("Type a command or shape...")
                        .desired_width(cmd_w),
                );
                let q = app.cmd_query.trim().to_ascii_lowercase();
                ui.separator();
                ScrollArea::vertical().max_height(240.0).show(ui, |ui| {
                    let cmds = [
                        ("Fit View", "fit"),
                        ("Auto-Layout Hierarchical", "hier"),
                        ("Auto-Layout Grid", "grid"),
                        ("Copy as 2x PNG", "png"),
                        ("Copy as Animated GIF", "gif"),
                        ("New Blank Diagram", "new"),
                        ("Open Symbol Studio", "sym"),
                        ("Share Co-Op Room", "share"),
                    ];
                    for (label, id) in cmds {
                        if q.is_empty() || label.to_ascii_lowercase().contains(&q) {
                            if ui.button(label).clicked() {
                                match id {
                                    "fit" => app.fit_view(),
                                    "hier" => {
                                        app.push_undo();
                                        app.bridge.trigger_auto_layout(LayoutAlgorithm::Hierarchical, 0.35);
                                    }
                                    "grid" => {
                                        app.push_undo();
                                        app.bridge.trigger_auto_layout(LayoutAlgorithm::Grid, 0.35);
                                    }
                                    "png" => app.copy_diagram_png(),
                                    "gif" => app.copy_diagram_gif(),
                                    "new" => app.new_blank_diagram(),
                                    "sym" => app.show_symbol_studio = true,
                                    "share" => app.show_collab_modal = true,
                                    _ => {}
                                }
                                app.show_cmd_palette = false;
                            }
                        }
                    }
                    let items: Vec<_> = app.bridge.palette.search(&q).into_iter().take(12).cloned().collect();
                    for item in items {
                        if ui.button(format!("+ Add Shape: {}", item.label)).clicked() {
                            app.spawn_stencil_at_center(
                                &item.label,
                                item.default_width,
                                item.default_height,
                                item.shape.clone(),
                                item.icon,
                            );
                            app.show_cmd_palette = false;
                        }
                    }
                });
            });
        app.show_cmd_palette = open;
    }

    if app.show_shortcuts {
        let mut open = app.show_shortcuts;
        egui::Window::new("Keyboard Shortcuts")
            .open(&mut open)
            .resizable(false)
            .show(ctx, |ui| {
                for (k, d) in [
                    ("Double-click Node", "Inline rename title"),
                    ("Drag from Port Dot", "Connect edge (hover node to reveal ports)"),
                    ("Right-click Canvas/Item", "Context menu (Layers, Border, Copy PNG/GIF)"),
                    ("Ctrl/Cmd + S", "Save to same Google Drive file (or export JSON in Guest Mode)"),
                    ("Ctrl/Cmd + Z / Y", "Undo / Redo"),
                    ("Ctrl/Cmd + C / V / D", "Copy / Paste / Duplicate"),
                    ("Ctrl/Cmd + A", "Select All"),
                    ("Ctrl/Cmd + K", "Command Palette"),
                    ("Ctrl/Cmd + 1 / 0", "Fit Diagram to Screen"),
                    ("Space + Drag / Wheel", "Pan & Zoom Canvas"),
                    ("Arrows / Shift+Arrows", "Nudge Selection (2px / 10px)"),
                    ("Del / Backspace", "Delete Selection"),
                ] {
                    ui.horizontal(|ui| {
                        ui.strong(RichText::new(k).monospace());
                        ui.label("—");
                        ui.label(d);
                    });
                }
            });
        app.show_shortcuts = open;
    }

    if app.show_welcome {
        let mut open = app.show_welcome;
        egui::Window::new("Welcome to Bohat Draw.io (100% Rust)")
            .anchor(egui::Align2::CENTER_CENTER, [0.0, 0.0])
            .open(&mut open)
            .resizable(false)
            .show(ctx, |ui| {
                ui.horizontal(|ui| {
                    ui.label("Document Name");
                    ui.text_edit_singleline(&mut app.welcome_doc_name);
                });
                ui.add_space(4.0);
                ui.label("Choose a starting template:");
                ui.add_space(6.0);
                ui.horizontal(|ui| {
                    if ui.button("Blank Canvas").clicked() {
                        app.new_blank_diagram();
                        app.show_welcome = false;
                    }
                    if ui.button("Sample Architecture").clicked() {
                        app.load_demo_scene();
                        app.show_welcome = false;
                    }
                    if ui.button("Flowchart").clicked() {
                        app.load_flowchart_template();
                        app.show_welcome = false;
                    }
                });
            });
        app.show_welcome = open;
    }

    if app.show_symbol_studio {
        let mut open = app.show_symbol_studio;
        let title = if app.sym_editing_id.is_some() {
            "Symbol Studio — Edit Custom Symbol (2D / 2.5D / 3D)"
        } else {
            "Symbol Studio — Image & Multi-Layer Composer (2D / 2.5D / 3D)"
        };
        egui::Window::new(title)
            .open(&mut open)
            .resizable(false)
            .show(ctx, |ui| {
                ui.horizontal(|ui| {
                    ui.label("Name");
                    ui.add(egui::TextEdit::singleline(&mut app.sym_name).desired_width(140.0));
                    ui.label("W");
                    ui.add(egui::DragValue::new(&mut app.sym_w).range(40.0..=420.0));
                    ui.label("H");
                    ui.add(egui::DragValue::new(&mut app.sym_h).range(40.0..=320.0));
                    ui.label("2.5D");
                    ui.add(egui::DragValue::new(&mut app.sym_depth_25d).range(0.0..=48.0).speed(0.5));
                    ui.label("3D H");
                    ui.add(egui::DragValue::new(&mut app.sym_height_3d).range(4.0..=120.0).speed(1.0));
                });

                // Image upload + Drive persistence status row
                ui.horizontal(|ui| {
                    if ui.button("Upload Image (PNG/JPG/WebP)").clicked() {
                        app.trigger_symbol_image_upload(ctx);
                    }
                    if app.sym_image_bytes.is_some() {
                        let kb = app.sym_image_bytes.as_ref().map(|b| b.len() / 1024).unwrap_or(0);
                        ui.label(RichText::new(format!("Image attached ({kb} KB)")).color(Color32::from_rgb(22, 163, 74)).size(11.0));
                        if ui.small_button("Clear Image").clicked() {
                            app.sym_image_bytes = None;
                            app.sym_image_tex = None;
                        }
                    } else {
                        ui.label(RichText::new("Optional: upload an image or build from shapes").weak().size(10.5));
                    }
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        let sync_lbl = if app.inventory.user.is_some() {
                            RichText::new("Google Drive Auto-Sync ON").color(Color32::from_rgb(22, 163, 74)).size(10.5)
                        } else {
                            RichText::new("Local Storage (Sign in for Drive Sync)").weak().size(10.5)
                        };
                        ui.label(sync_lbl);
                    });
                });
                ui.separator();

                let shapes: [(&str, ShapeKind); 16] = [
                    ("Rounded", ShapeKind::RoundedRect),
                    ("Rect", ShapeKind::Rectangle),
                    ("Diamond", ShapeKind::Diamond),
                    ("Ellipse", ShapeKind::Ellipse),
                    ("Cylinder", ShapeKind::Cylinder),
                    ("Hexagon", ShapeKind::Hexagon),
                    ("Shield", ShapeKind::Shield),
                    ("Cloud", ShapeKind::Cloud),
                    ("Triangle", ShapeKind::Triangle),
                    ("Parallelogram", ShapeKind::Parallelogram),
                    ("Document", ShapeKind::Document),
                    ("2.5D Cube", ShapeKind::IsoCube),
                    ("2.5D Server", ShapeKind::IsoServer),
                    ("2.5D DB", ShapeKind::IsoDatabase),
                    ("2.5D Router", ShapeKind::IsoRouter),
                    ("2.5D Cloud", ShapeKind::IsoCloud),
                ];

                ui.horizontal(|ui| {
                    ui.vertical(|ui| {
                        ui.horizontal(|ui| {
                            ui.label(RichText::new("Interactive Canvas").strong().size(11.0));
                            ui.selectable_value(&mut app.sym_preview_dim, 0, "2D");
                            ui.selectable_value(&mut app.sym_preview_dim, 1, "2.5D");
                            ui.selectable_value(&mut app.sym_preview_dim, 2, "3D");
                        });
                        let (crect, cresp) = ui.allocate_exact_size(Vec2::new(260.0, 180.0), Sense::click_and_drag());
                        ui.painter().rect_filled(crect, 3.0, Color32::from_rgb(246, 247, 250));
                        ui.painter().rect_stroke(
                            crect,
                            3.0,
                            Stroke::new(1.0_f32, Color32::from_rgb(60, 60, 72)),
                            egui::StrokeKind::Inside,
                        );

                        if cresp.clicked() || cresp.drag_started() {
                            if let Some(pos) = cresp.interact_pointer_pos() {
                                let nx = (pos.x - crect.min.x) / crect.width();
                                let ny = (pos.y - crect.min.y) / crect.height();
                                let mut hit = None;
                                for (idx, l) in app.sym_layers.iter().enumerate().rev() {
                                    if nx >= l.x && nx <= l.x + l.w && ny >= l.y && ny <= l.y + l.h {
                                        hit = Some(idx);
                                        break;
                                    }
                                }
                                if let Some(h) = hit {
                                    app.sym_selected_layer = Some(h);
                                }
                            }
                        }

                        if cresp.dragged() {
                            if let Some(sel) = app.sym_selected_layer {
                                if let Some(layer) = app.sym_layers.get_mut(sel) {
                                    let d = cresp.drag_delta();
                                    layer.x = (layer.x + d.x / crect.width()).clamp(0.0, (1.0 - layer.w).max(0.0));
                                    layer.y = (layer.y + d.y / crect.height()).clamp(0.0, (1.0 - layer.h).max(0.0));
                                }
                            }
                        }

                        // Preview uploaded image (with 2.5D / 3D card depth if toggled)
                        if let Some(tex) = &app.sym_image_tex {
                            let pad = 16.0;
                            let mut img_rect = crect.shrink(pad);
                            if app.sym_preview_dim == 1 {
                                let d = (app.sym_depth_25d.max(10.0) * 0.45).clamp(4.0, 18.0);
                                let shadow = img_rect.translate(Vec2::new(d, d * 0.75));
                                ui.painter().rect_filled(shadow, 4.0, Color32::from_rgb(148, 163, 184));
                                img_rect = img_rect.translate(Vec2::new(-d * 0.3, -d * 0.25));
                            } else if app.sym_preview_dim == 2 {
                                // 3D tilted slab + top-face textured quad
                                let lift = (app.sym_height_3d * 0.35).clamp(6.0, 26.0);
                                let p_tl = egui::Pos2::new(crect.min.x + 42.0, crect.min.y + 38.0 - lift * 0.3);
                                let p_tr = egui::Pos2::new(crect.max.x - 18.0, crect.min.y + 52.0 - lift * 0.3);
                                let p_br = egui::Pos2::new(crect.max.x - 42.0, crect.max.y - 26.0 - lift * 0.3);
                                let p_bl = egui::Pos2::new(crect.min.x + 18.0, crect.max.y - 40.0 - lift * 0.3);
                                let b_bl = egui::Pos2::new(p_bl.x, p_bl.y + lift);
                                let b_br = egui::Pos2::new(p_br.x, p_br.y + lift);
                                let b_tr = egui::Pos2::new(p_tr.x, p_tr.y + lift);
                                ui.painter().add(egui::Shape::convex_polygon(
                                    vec![p_bl, p_br, b_br, b_bl],
                                    Color32::from_rgb(148, 163, 184),
                                    Stroke::new(1.0_f32, Color32::from_rgb(71, 85, 105)),
                                ));
                                ui.painter().add(egui::Shape::convex_polygon(
                                    vec![p_br, p_tr, b_tr, b_br],
                                    Color32::from_rgb(100, 116, 139),
                                    Stroke::new(1.0_f32, Color32::from_rgb(71, 85, 105)),
                                ));
                                let mut mesh = egui::Mesh::with_texture(tex.id());
                                mesh.vertices.push(egui::epaint::Vertex { pos: p_tl, uv: egui::Pos2::new(0.0, 0.0), color: Color32::WHITE });
                                mesh.vertices.push(egui::epaint::Vertex { pos: p_tr, uv: egui::Pos2::new(1.0, 0.0), color: Color32::WHITE });
                                mesh.vertices.push(egui::epaint::Vertex { pos: p_br, uv: egui::Pos2::new(1.0, 1.0), color: Color32::WHITE });
                                mesh.vertices.push(egui::epaint::Vertex { pos: p_bl, uv: egui::Pos2::new(0.0, 1.0), color: Color32::WHITE });
                                mesh.add_triangle(0, 1, 2);
                                mesh.add_triangle(0, 2, 3);
                                ui.painter().add(egui::Shape::mesh(mesh));
                            }
                            if app.sym_preview_dim != 2 {
                                ui.painter().image(
                                    tex.id(),
                                    img_rect,
                                    egui::Rect::from_min_max(egui::Pos2::ZERO, egui::Pos2::new(1.0, 1.0)),
                                    Color32::WHITE,
                                );
                            }
                        }

                        // Render shape layers in 2D / 2.5D / 3D preview mode
                        for (idx, layer) in app.sym_layers.iter().enumerate() {
                            let sw = if layer.stroke_width > 0.1 { layer.stroke_width } else { 1.8 };
                            let fill_c = to_color32(layer.fill);
                            let stroke_c = to_color32(layer.stroke);
                            if app.sym_preview_dim == 2 {
                                // Isometric 3D stacked slab preview
                                let iso_pt = |nx: f32, ny: f32, nz: f32| -> egui::Pos2 {
                                    let cx = crect.center().x;
                                    let cy = crect.center().y + 18.0;
                                    let ux = (nx - 0.5) * 145.0;
                                    let uy = (ny - 0.5) * 145.0;
                                    let sx = cx + (ux - uy) * 0.72;
                                    let sy = cy + (ux + uy) * 0.36 - nz * 0.72;
                                    egui::Pos2::new(sx, sy)
                                };
                                let z0 = layer.z_offset;
                                let lh = if layer.depth > 0.5 { layer.depth } else { (app.sym_height_3d * 0.5).max(12.0) };
                                let z1 = z0 + lh;
                                let x0 = layer.x;
                                let y0 = layer.y;
                                let x1 = layer.x + layer.w;
                                let y1 = layer.y + layer.h;
                                let shade = |c: Color32, f: f32| -> Color32 {
                                    Color32::from_rgba_unmultiplied(
                                        (c.r() as f32 * f).clamp(0.0, 255.0) as u8,
                                        (c.g() as f32 * f).clamp(0.0, 255.0) as u8,
                                        (c.b() as f32 * f).clamp(0.0, 255.0) as u8,
                                        c.a(),
                                    )
                                };
                                let top = vec![
                                    iso_pt(x0, y0, z1),
                                    iso_pt(x1, y0, z1),
                                    iso_pt(x1, y1, z1),
                                    iso_pt(x0, y1, z1),
                                ];
                                let left = vec![
                                    iso_pt(x0, y1, z1),
                                    iso_pt(x1, y1, z1),
                                    iso_pt(x1, y1, z0),
                                    iso_pt(x0, y1, z0),
                                ];
                                let right = vec![
                                    iso_pt(x1, y0, z1),
                                    iso_pt(x1, y1, z1),
                                    iso_pt(x1, y1, z0),
                                    iso_pt(x1, y0, z0),
                                ];
                                ui.painter().add(egui::Shape::convex_polygon(left, shade(fill_c, 0.78), Stroke::new(1.0_f32, stroke_c)));
                                ui.painter().add(egui::Shape::convex_polygon(right, shade(fill_c, 0.62), Stroke::new(1.0_f32, stroke_c)));
                                let sel_stroke = if app.sym_selected_layer == Some(idx) {
                                    Stroke::new(1.8_f32, Color32::from_rgb(220, 38, 38))
                                } else {
                                    Stroke::new(1.2_f32, stroke_c)
                                };
                                ui.painter().add(egui::Shape::convex_polygon(top, fill_c, sel_stroke));
                            } else {
                                let z_lift = if app.sym_preview_dim == 1 { layer.z_offset * 0.25 } else { 0.0 };
                                let lr = egui::Rect::from_min_size(
                                    egui::Pos2::new(
                                        crect.min.x + layer.x * crect.width(),
                                        crect.min.y + layer.y * crect.height() - z_lift,
                                    ),
                                    Vec2::new(
                                        (layer.w * crect.width()).max(6.0),
                                        (layer.h * crect.height()).max(6.0),
                                    ),
                                );
                                if app.sym_preview_dim == 1 {
                                    let ext = (if layer.depth > 0.5 { layer.depth } else { app.sym_depth_25d.max(10.0) } * 0.35).clamp(3.0, 16.0);
                                    let dark = Color32::from_rgba_unmultiplied(
                                        (fill_c.r() as f32 * 0.72) as u8,
                                        (fill_c.g() as f32 * 0.72) as u8,
                                        (fill_c.b() as f32 * 0.72) as u8,
                                        fill_c.a(),
                                    );
                                    draw_simple_layer_shape(
                                        ui.painter(),
                                        lr.translate(Vec2::new(ext, ext * 0.7)),
                                        &layer.shape,
                                        dark,
                                        Stroke::new(1.0_f32, stroke_c),
                                    );
                                }
                                draw_simple_layer_shape(
                                    ui.painter(),
                                    lr,
                                    &layer.shape,
                                    fill_c,
                                    Stroke::new(sw, stroke_c),
                                );
                                if app.sym_selected_layer == Some(idx) {
                                    ui.painter().rect_stroke(
                                        lr.expand(2.0),
                                        1.0,
                                        Stroke::new(1.2_f32, Color32::from_rgb(220, 38, 38)),
                                        egui::StrokeKind::Outside,
                                    );
                                }
                            }
                        }

                        ui.add_space(4.0);
                        ui.horizontal(|ui| {
                            egui::ComboBox::from_id_salt("sym_add_shape")
                                .width(110.0)
                                .selected_text(shapes[app.sym_shape_idx % shapes.len()].0)
                                .show_ui(ui, |ui| {
                                    for (idx, (lbl, _)) in shapes.iter().enumerate() {
                                        ui.selectable_value(&mut app.sym_shape_idx, idx, *lbl);
                                    }
                                });
                            if ui.button("+ Add Layer").clicked() {
                                let offset = ((app.sym_layers.len() % 5) as f32) * 0.05;
                                let next_z = (app.sym_layers.len() as f32) * 14.0;
                                app.sym_layers.push(SymbolLayer {
                                    shape: shapes[app.sym_shape_idx % shapes.len()].1.clone(),
                                    x: (0.18 + offset).min(0.58),
                                    y: (0.18 + offset).min(0.58),
                                    w: 0.44,
                                    h: 0.44,
                                    fill: from_color32(app.sym_fill),
                                    stroke: from_color32(app.sym_stroke),
                                    z_offset: next_z,
                                    depth: 18.0,
                                    stroke_width: 1.8,
                                });
                                app.sym_selected_layer = Some(app.sym_layers.len() - 1);
                            }
                        });
                    });

                    ui.separator();

                    ui.vertical(|ui| {
                        ui.label(RichText::new(format!("Layers ({})", app.sym_layers.len())).strong().size(11.0));
                        ui.horizontal(|ui| {
                            let sel = app.sym_selected_layer;
                            if ui.small_button("Up").clicked() {
                                if let Some(idx) = sel {
                                    if idx + 1 < app.sym_layers.len() {
                                        app.sym_layers.swap(idx, idx + 1);
                                        app.sym_selected_layer = Some(idx + 1);
                                    }
                                }
                            }
                            if ui.small_button("Down").clicked() {
                                if let Some(idx) = sel {
                                    if idx > 0 {
                                        app.sym_layers.swap(idx, idx - 1);
                                        app.sym_selected_layer = Some(idx - 1);
                                    }
                                }
                            }
                            if ui.small_button("Dup").clicked() {
                                if let Some(idx) = sel {
                                    if let Some(mut copy) = app.sym_layers.get(idx).cloned() {
                                        copy.x = (copy.x + 0.05).min((1.0 - copy.w).max(0.0));
                                        copy.y = (copy.y + 0.05).min((1.0 - copy.h).max(0.0));
                                        copy.z_offset = (copy.z_offset + 14.0).min(120.0);
                                        app.sym_layers.push(copy);
                                        app.sym_selected_layer = Some(app.sym_layers.len() - 1);
                                    }
                                }
                            }
                            if ui.small_button("Del").clicked() {
                                if let Some(idx) = sel {
                                    if app.sym_layers.len() > 1 || app.sym_image_bytes.is_some() {
                                        app.sym_layers.remove(idx);
                                        app.sym_selected_layer = if app.sym_layers.is_empty() {
                                            None
                                        } else {
                                            Some(idx.min(app.sym_layers.len() - 1))
                                        };
                                    }
                                }
                            }
                        });

                        ScrollArea::vertical().max_height(78.0).show(ui, |ui| {
                            for idx in (0..app.sym_layers.len()).rev() {
                                let lbl = format!("#{} {:?} (Z:{:.0})", idx + 1, app.sym_layers[idx].shape, app.sym_layers[idx].z_offset);
                                if ui.selectable_label(app.sym_selected_layer == Some(idx), lbl).clicked() {
                                    app.sym_selected_layer = Some(idx);
                                }
                            }
                        });

                        if let Some(sel) = app.sym_selected_layer {
                            if let Some(layer) = app.sym_layers.get_mut(sel) {
                                ui.separator();
                                ui.horizontal(|ui| {
                                    ui.label("Shape");
                                    let cur_lbl = shapes
                                        .iter()
                                        .find(|(_, s)| *s == layer.shape)
                                        .map(|(l, _)| *l)
                                        .unwrap_or("Custom");
                                    egui::ComboBox::from_id_salt("sym_edit_layer_shape")
                                        .width(105.0)
                                        .selected_text(cur_lbl)
                                        .show_ui(ui, |ui| {
                                            for (lbl, sk) in &shapes {
                                                if ui.selectable_label(layer.shape == *sk, *lbl).clicked() {
                                                    layer.shape = sk.clone();
                                                }
                                            }
                                        });
                                });
                                ui.add(egui::Slider::new(&mut layer.w, 0.08..=1.0).text("W"));
                                ui.add(egui::Slider::new(&mut layer.h, 0.08..=1.0).text("H"));
                                ui.add(egui::Slider::new(&mut layer.z_offset, 0.0..=120.0).text("Z Offset"));
                                ui.add(egui::Slider::new(&mut layer.depth, 0.0..=80.0).text("Depth"));
                                ui.horizontal(|ui| {
                                    ui.label("Fill");
                                    let mut fc = to_color32(layer.fill);
                                    if ui.color_edit_button_srgba(&mut fc).changed() {
                                        layer.fill = from_color32(fc);
                                    }
                                    ui.label("Stroke");
                                    let mut sc = to_color32(layer.stroke);
                                    if ui.color_edit_button_srgba(&mut sc).changed() {
                                        layer.stroke = from_color32(sc);
                                    }
                                });
                            }
                        }
                    });
                });

                ui.separator();
                ui.horizontal(|ui| {
                    let save_lbl = if app.sym_editing_id.is_some() {
                        "Update Symbol & Sync"
                    } else {
                        "Save Symbol to Palette & Sync"
                    };
                    if ui
                        .add(
                            egui::Button::new(RichText::new(save_lbl).color(Color32::WHITE))
                                .fill(Color32::from_rgb(0, 0, 128)),
                        )
                        .clicked()
                    {
                        use base64::Engine;
                        let base_shape = if app.sym_image_bytes.is_some() && app.sym_layers.is_empty() {
                            ShapeKind::ImageNode
                        } else {
                            app.sym_layers
                                .first()
                                .map(|l| l.shape.clone())
                                .unwrap_or(ShapeKind::RoundedRect)
                        };
                        let image_b64 = app
                            .sym_image_bytes
                            .as_ref()
                            .map(|b| base64::engine::general_purpose::STANDARD.encode(b));
                        let label = if app.sym_name.trim().is_empty() {
                            "Custom Symbol".to_string()
                        } else {
                            app.sym_name.trim().to_string()
                        };
                        let stencil_id = app
                            .sym_editing_id
                            .clone()
                            .unwrap_or_else(crate::platform::generate_unique_room_id);
                        let stencil = CustomStencil {
                            id: stencil_id.clone(),
                            label: label.clone(),
                            width: app.sym_w,
                            height: app.sym_h,
                            shape: base_shape.clone(),
                            layers: app.sym_layers.clone(),
                            image_b64,
                            depth_25d: app.sym_depth_25d,
                            height_3d: app.sym_height_3d,
                            updated_at: crate::platform::now_unix_ms(),
                            deleted: false,
                        };
                        match app.upsert_custom_stencil(stencil, ctx) {
                            Ok(()) => {
                                if let Some(nid) = app.sym_editing_node_id {
                                    if let Some(node) = app.bridge.scene.get_node_mut(nid) {
                                        node.title = label.clone();
                                        node.shape = base_shape;
                                        node.custom_layers = app.sym_layers.clone();
                                        node.image_data = app.sym_image_bytes.clone();
                                        node.style.depth_25d = app.sym_depth_25d;
                                        node.style.height_3d = app.sym_height_3d;
                                    }
                                    app.image_textures.remove(&nid);
                                    app.image_texture_hashes.remove(&nid);
                                    app.broadcast_scene_snapshot();
                                }
                                app.set_status(if app.inventory.user.is_some() {
                                    format!("Saved symbol '{label}' & syncing to Google Drive")
                                } else {
                                    format!("Saved symbol '{label}' locally")
                                });
                                app.show_symbol_studio = false;
                            }
                            Err(err) => {
                                app.set_status(err);
                            }
                        }
                    }

                    if let Some(nid) = app.sym_editing_node_id {
                        if ui.button("Apply to Canvas Node Only").clicked() {
                            if let Some(node) = app.bridge.scene.get_node_mut(nid) {
                                node.custom_layers = app.sym_layers.clone();
                                node.image_data = app.sym_image_bytes.clone();
                                node.style.depth_25d = app.sym_depth_25d;
                                node.style.height_3d = app.sym_height_3d;
                            }
                            app.image_textures.remove(&nid);
                            app.image_texture_hashes.remove(&nid);
                            app.broadcast_scene_snapshot();
                            app.set_status("Updated node layers/image on canvas");
                            app.show_symbol_studio = false;
                        }
                    }
                });
            });
        app.show_symbol_studio = open && app.show_symbol_studio;
    }

    if app.show_ai_modal {
        let mut open = app.show_ai_modal;
        let room_id = if app.collab.connected {
            app.collab.room_id.clone()
        } else if !app.collab_room_input.trim().is_empty() {
            app.collab_room_input.trim().to_string()
        } else {
            "ai-room".to_string()
        };
        let base_url = app.inventory.server_base.trim_end_matches('/').to_string();
        let mcp_url = format!("{base_url}/api/mcp");
        let draw_url = format!("{base_url}/api/ai/rooms/{room_id}/draw");
        let token_placeholder = app
            .ai_last_created_token
            .as_deref()
            .unwrap_or("<YOUR_AI_API_KEY>");

        let mcp_snippet = format!(
            "{{\n  \"mcpServers\": {{\n    \"bohat-draw\": {{\n      \"url\": \"{mcp_url}\"\n    }}\n  }}\n}}"
        );
        let curl_snippet = format!(
            "curl -X POST \"{draw_url}\" \\\n  -H \"Authorization: Bearer {token_placeholder}\" \\\n  -H \"Content-Type: application/json\" \\\n  -d '{{\"mode\":\"replace\",\"auto_layout\":true,\"nodes\":[{{\"key\":\"a\",\"title\":\"User\",\"icon\":\"Users\"}},{{\"key\":\"b\",\"title\":\"API Gateway\",\"icon\":\"AwsApiGateway\"}}],\"edges\":[{{\"from\":\"a\",\"to\":\"b\",\"label\":\"HTTPS\",\"animation\":\"Pulse\",\"hit_effect\":\"PulseGlow\"}}]}}'"
        );

        egui::Window::new("AI Connect (MCP & REST API)")
            .open(&mut open)
            .resizable(true)
            .default_width(560.0)
            .show(ctx, |ui| {
                egui::ScrollArea::vertical().max_height(520.0).show(ui, |ui| {
                    ui.label(
                        RichText::new("Let Claude, Cursor, Antigravity, ChatGPT, or any AI agent read & draw live into this canvas.")
                            .size(11.5)
                            .color(Color32::from_rgb(71, 85, 105)),
                    );
                    ui.add_space(6.0);

                    ui.horizontal(|ui| {
                        ui.label(RichText::new("Live Room ID:").strong());
                        ui.code(&room_id);
                        if ui.small_button("Copy Room ID").clicked() {
                            ctx.copy_text(room_id.clone());
                            app.set_status(format!("Copied Room ID: {room_id}"));
                        }
                        if !app.collab.connected && ui.small_button("Connect Live").clicked() {
                            let ws_url = crate::platform::default_ws_url(&room_id);
                            app.collab_room_input = room_id.clone();
                            app.collab_ws_url = ws_url.clone();
                            app.collab.connect(&ws_url, &room_id, ctx.clone());
                        }
                    });
                    ui.add_space(6.0);
                    ui.separator();

                    ui.label(RichText::new("1. AI API Key").strong());
                    if app.inventory.user.is_some() {
                        ui.horizontal(|ui| {
                            ui.label("Label");
                            ui.add(egui::TextEdit::singleline(&mut app.ai_key_label).desired_width(170.0));
                            if ui.button("Generate API Key").clicked() {
                                app.inventory.create_ai_token(app.ai_key_label.clone(), ctx.clone());
                            }
                            if ui.small_button("Refresh").clicked() {
                                app.inventory.fetch_ai_tokens(ctx.clone());
                            }
                        });
                        if let Some(secret) = app.ai_last_created_token.clone() {
                            ui.add_space(4.0);
                            egui::Frame::new()
                                .fill(Color32::from_rgb(236, 253, 245))
                                .stroke(Stroke::new(1.0_f32, Color32::from_rgb(16, 185, 129)))
                                .inner_margin(6.0)
                                .corner_radius(6.0)
                                .show(ui, |ui| {
                                    ui.label(
                                        RichText::new("New API Key (copy now — shown once):")
                                            .small()
                                            .strong()
                                            .color(Color32::from_rgb(6, 95, 70)),
                                    );
                                    ui.horizontal(|ui| {
                                        ui.code(&secret);
                                        if ui.small_button("Copy Key").clicked() {
                                            ctx.copy_text(secret.clone());
                                            app.set_status("Copied AI API Key");
                                        }
                                    });
                                });
                        }
                        if !app.ai_tokens.is_empty() {
                            ui.add_space(4.0);
                            let mut revoke_id: Option<String> = None;
                            for tok in &app.ai_tokens {
                                ui.horizontal(|ui| {
                                    ui.code(&tok.prefix);
                                    ui.label(&tok.label);
                                    if ui.small_button("Revoke").clicked() {
                                        revoke_id = Some(tok.id.clone());
                                    }
                                });
                            }
                            if let Some(rid) = revoke_id {
                                app.inventory.revoke_ai_token(rid, ctx.clone());
                            }
                        }
                    } else {
                        ui.label(
                            RichText::new("Sign in with Google (top-right) to generate & manage personal AI API keys.")
                                .small()
                                .color(Color32::from_rgb(180, 83, 9)),
                        );
                    }

                    ui.add_space(8.0);
                    ui.separator();
                    ui.horizontal(|ui| {
                        ui.label(RichText::new("2. Public MCP Server (No API Key Needed — Claude / Cursor / Antigravity)").strong());
                        if ui.small_button("Copy MCP JSON").clicked() {
                            ctx.copy_text(mcp_snippet.clone());
                            app.set_status("Copied MCP config JSON");
                        }
                    });
                    let mut mcp_ro = mcp_snippet.clone();
                    ui.add(
                        egui::TextEdit::multiline(&mut mcp_ro)
                            .font(egui::TextStyle::Monospace)
                            .desired_rows(8)
                            .desired_width(f32::INFINITY)
                            .interactive(true),
                    );
                    ui.label(
                        RichText::new("Tools: get_diagram_catalog, read_diagram, draw_diagram, patch_diagram, clear_diagram")
                            .small()
                            .color(Color32::from_rgb(100, 116, 139)),
                    );

                    ui.add_space(8.0);
                    ui.separator();
                    ui.horizontal(|ui| {
                        ui.label(RichText::new("3. Direct REST API (curl / OpenClaw / Agents)").strong());
                        if ui.small_button("Copy curl").clicked() {
                            ctx.copy_text(curl_snippet.clone());
                            app.set_status("Copied REST curl example");
                        }
                    });
                    let mut curl_ro = curl_snippet.clone();
                    ui.add(
                        egui::TextEdit::multiline(&mut curl_ro)
                            .font(egui::TextStyle::Monospace)
                            .desired_rows(5)
                            .desired_width(f32::INFINITY)
                            .interactive(true),
                    );
                });
            });
        app.show_ai_modal = open;
    }

    if app.show_template_preview {
        let mut open = app.show_template_preview;
        let is_dark = matches!(app.theme_mode, ThemeMode::Dark);
        let screen = ctx.screen_rect();
        let win_w = (screen.width() - 24.0).clamp(280.0, 760.0);
        let win_h = (screen.height() - 48.0).clamp(320.0, 520.0);
        let mut apply_request: Option<(String, String, bool)> = None;

        if let Some(tpl) = crate::templates::TEMPLATES
            .iter()
            .find(|t| t.id == app.selected_template_id)
        {
            if !tpl.variants.iter().any(|v| v.id == app.selected_variant_id) {
                if let Some(v0) = tpl.variants.first() {
                    app.selected_variant_id = v0.id.to_string();
                }
            }
            let accent = Color32::from_rgb(tpl.accent_rgb[0], tpl.accent_rgb[1], tpl.accent_rgb[2]);
            let teal = Color32::from_rgb(15, 118, 110);
            let muted = if is_dark {
                Color32::from_rgb(156, 163, 175)
            } else {
                Color32::from_rgb(100, 116, 139)
            };

            egui::Window::new(format!("Template Preview - {}", tpl.name))
                .open(&mut open)
                .resizable(true)
                .collapsible(false)
                .anchor(Align2::CENTER_CENTER, Vec2::ZERO)
                .default_size(Vec2::new(win_w, win_h))
                .show(ctx, |ui| {
                    // Version toggle strip
                    let mut active_note = "";
                    ui.horizontal_wrapped(|ui| {
                        ui.label(RichText::new("Version:").strong().size(11.5));
                        for var in tpl.variants {
                            let v_sel = app.selected_variant_id == var.id;
                            if v_sel {
                                active_note = var.architecture_note;
                            }
                            let btn = egui::Button::new(
                                RichText::new(var.short_label)
                                    .size(11.0)
                                    .strong()
                                    .color(if v_sel { Color32::WHITE } else { ui.visuals().text_color() }),
                            )
                            .fill(if v_sel { accent } else { ui.visuals().faint_bg_color })
                            .corner_radius(4.0);
                            if ui.add(btn).on_hover_text(var.label).clicked() {
                                app.selected_variant_id = var.id.to_string();
                                active_note = var.architecture_note;
                            }
                        }
                    });
                    if !active_note.is_empty() {
                        ui.label(RichText::new(active_note).size(10.5).color(muted));
                    }
                    ui.add_space(4.0);

                    // Build real preview scene
                    let mut preview_scene = rustflow_core::SceneGraph::new();
                    crate::templates::instantiate_template(
                        &mut preview_scene,
                        tpl.id,
                        &app.selected_variant_id,
                        app.template_config,
                        0.0,
                        0.0,
                    );
                    preview_scene.normalize_layer_order();

                    // Vector canvas area
                    let avail = ui.available_size();
                    let canvas_h = (avail.y - 44.0).max(160.0);
                    let (crect, _) = ui.allocate_exact_size(
                        Vec2::new(avail.x.max(200.0), canvas_h),
                        Sense::hover(),
                    );
                    let painter = ui.painter_at(crect);
                    let bg = if is_dark {
                        Color32::from_rgb(20, 24, 32)
                    } else {
                        Color32::from_rgb(248, 250, 252)
                    };
                    painter.rect_filled(crect, egui::CornerRadius::same(6), bg);
                    painter.rect_stroke(
                        crect,
                        egui::CornerRadius::same(6),
                        Stroke::new(1.0_f32, Color32::from_rgb(148, 163, 184)),
                        egui::StrokeKind::Inside,
                    );

                    if let Some(wb) = preview_scene.world_bounds() {
                        let pad = 22.0_f32;
                        let sx = ((crect.width() - pad * 2.0) / wb.width.max(1.0)).max(0.05);
                        let sy = ((crect.height() - pad * 2.0) / wb.height.max(1.0)).max(0.05);
                        let scale = sx.min(sy).min(1.15);
                        let ox = crect.center().x - (wb.x + wb.width * 0.5) * scale;
                        let oy = crect.center().y - (wb.y + wb.height * 0.5) * scale;
                        let map_pt = |wx: f32, wy: f32| egui::Pos2::new(ox + wx * scale, oy + wy * scale);
                        let map_rect = |r: Rect| {
                            egui::Rect::from_min_max(
                                map_pt(r.x, r.y),
                                map_pt(r.right(), r.bottom()),
                            )
                        };

                        // 1. Sections
                        for node in preview_scene.nodes() {
                            if !node.is_section && !matches!(node.shape, ShapeKind::Section) {
                                continue;
                            }
                            let nr = map_rect(node.bounds);
                            let sc = to_color32(node.style.stroke);
                            painter.rect_filled(
                                nr,
                                egui::CornerRadius::same(6),
                                Color32::from_rgba_unmultiplied(sc.r(), sc.g(), sc.b(), if is_dark { 30 } else { 20 }),
                            );
                            painter.rect_stroke(
                                nr,
                                egui::CornerRadius::same(6),
                                Stroke::new(1.2_f32, sc),
                                egui::StrokeKind::Inside,
                            );
                            painter.text(
                                egui::Pos2::new(nr.min.x + 6.0, nr.min.y + 4.0),
                                Align2::LEFT_TOP,
                                &node.title,
                                FontId::proportional((11.0 * scale).clamp(8.0, 12.0)),
                                sc,
                            );
                        }

                        // 2. Edges
                        for edge in preview_scene.edges() {
                            let Some(sn) = preview_scene.nodes().iter().find(|n| n.id == edge.source_node) else {
                                continue;
                            };
                            let Some(tn) = preview_scene.nodes().iter().find(|n| n.id == edge.target_node) else {
                                continue;
                            };
                            let a = map_pt(sn.bounds.center().x, sn.bounds.center().y);
                            let b = map_pt(tn.bounds.center().x, tn.bounds.center().y);
                            let ec = to_color32(edge.stroke);
                            painter.line_segment([a, b], Stroke::new((1.6 * scale).clamp(1.0, 2.2), ec));
                            if !edge.label.is_empty() && scale >= 0.42 {
                                let mid = egui::Pos2::new((a.x + b.x) * 0.5, (a.y + b.y) * 0.5);
                                let gal = painter.layout_no_wrap(
                                    edge.label.clone(),
                                    FontId::proportional((9.5 * scale).clamp(7.5, 10.5)),
                                    if is_dark { Color32::from_rgb(226, 232, 240) } else { Color32::from_rgb(30, 41, 59) },
                                );
                                let pill = egui::Rect::from_center_size(mid, gal.size() + Vec2::new(6.0, 2.0));
                                painter.rect_filled(
                                    pill,
                                    egui::CornerRadius::same(3),
                                    if is_dark {
                                        Color32::from_rgba_unmultiplied(15, 23, 42, 220)
                                    } else {
                                        Color32::from_rgba_unmultiplied(255, 255, 255, 225)
                                    },
                                );
                                painter.galley(pill.min + Vec2::new(3.0, 1.0), gal, Color32::WHITE);
                            }
                        }

                        // 3. Nodes (with stacked replica layers, icons, titles, and xN badges)
                        for node in preview_scene.nodes() {
                            if node.is_section || matches!(node.shape, ShapeKind::Section) {
                                continue;
                            }
                            let nr = map_rect(node.bounds);
                            let sc = to_color32(node.style.stroke);
                            let card_fill = if is_dark {
                                Color32::from_rgb(36, 42, 54)
                            } else {
                                Color32::WHITE
                            };
                            if node.instance_count > 1 {
                                let layers = (node.instance_count - 1).min(2);
                                let step = (4.5 * scale).clamp(2.0, 6.0);
                                for i in (1..=layers).rev() {
                                    let rr = nr.translate(Vec2::new(step * i as f32, -step * i as f32));
                                    painter.rect_filled(rr, egui::CornerRadius::same(4), card_fill);
                                    painter.rect_stroke(
                                        rr,
                                        egui::CornerRadius::same(4),
                                        Stroke::new(1.0_f32, Color32::from_rgba_unmultiplied(sc.r(), sc.g(), sc.b(), 170)),
                                        egui::StrokeKind::Inside,
                                    );
                                }
                            }
                            painter.rect_filled(nr, egui::CornerRadius::same(4), card_fill);
                            painter.rect_stroke(
                                nr,
                                egui::CornerRadius::same(4),
                                Stroke::new((1.5 * scale).clamp(1.0, 2.0), sc),
                                egui::StrokeKind::Inside,
                            );

                            let text_col = if is_dark {
                                Color32::from_rgb(241, 245, 249)
                            } else {
                                Color32::from_rgb(15, 23, 42)
                            };
                            let mut text_y = nr.center().y;
                            if let Some(icon) = node.icon {
                                let isz = (nr.height() * 0.34).clamp(10.0, 20.0);
                                let ir = egui::Rect::from_center_size(
                                    egui::Pos2::new(nr.center().x, nr.min.y + isz * 0.72 + 2.0),
                                    Vec2::splat(isz),
                                );
                                draw_symbol_icon(&painter, ir, icon);
                                text_y = ir.max.y + (nr.max.y - ir.max.y) * 0.38;
                            }
                            let t_font = FontId::proportional((11.5 * scale).clamp(7.5, 12.0));
                            painter.text(
                                egui::Pos2::new(nr.center().x, text_y),
                                Align2::CENTER_CENTER,
                                &node.title,
                                t_font,
                                text_col,
                            );
                            if !node.body.is_empty() && nr.height() >= 34.0 {
                                painter.text(
                                    egui::Pos2::new(nr.center().x, (text_y + 11.0 * scale).min(nr.max.y - 6.0)),
                                    Align2::CENTER_CENTER,
                                    &node.body,
                                    FontId::proportional((9.5 * scale).clamp(6.8, 10.0)),
                                    muted,
                                );
                            }
                            if node.instance_count > 1 {
                                let btxt = format!("x{}", node.instance_count);
                                let gal = painter.layout_no_wrap(
                                    btxt,
                                    FontId::proportional((9.5 * scale).clamp(8.0, 11.0)),
                                    Color32::WHITE,
                                );
                                let psz = gal.size() + Vec2::new(8.0, 3.0);
                                let pr = egui::Rect::from_min_size(
                                    egui::Pos2::new(nr.max.x - psz.x + 3.0, nr.min.y - psz.y * 0.45),
                                    psz,
                                );
                                painter.rect_filled(pr, egui::CornerRadius::same(6), teal);
                                painter.galley(pr.min + Vec2::new(4.0, 1.5), gal, Color32::WHITE);
                            }
                        }
                    }

                    ui.add_space(6.0);
                    ui.horizontal(|ui| {
                        if ui
                            .add(
                                egui::Button::new(
                                    RichText::new("+ Insert into Canvas")
                                        .strong()
                                        .color(Color32::WHITE),
                                )
                                .fill(teal),
                            )
                            .clicked()
                        {
                            apply_request = Some((
                                tpl.id.to_string(),
                                app.selected_variant_id.clone(),
                                true,
                            ));
                        }
                        if ui.button("Replace Canvas").clicked() {
                            apply_request = Some((
                                tpl.id.to_string(),
                                app.selected_variant_id.clone(),
                                false,
                            ));
                        }
                    });
                });
        }
        app.show_template_preview = open;
        if let Some((tid, vid, append)) = apply_request {
            app.apply_diagram_template(&tid, &vid, append);
            app.show_template_preview = false;
        }
    }

    if app.show_guide_tour {
        let steps: [(&str, &str, &str); 6] = [
            (
                "1. Welcome to Bohat Draw.io",
                "You start on a clean, blank canvas ready for architecture, cloud, or flowchart diagrams.\n\nUse the bottom tabs to add or switch between pages, or load a sample template anytime from File or Help.",
                "Tip: Press Ctrl+K anytime to open the Command Palette.",
            ),
            (
                "2. Symbols & Cloud Icons (Left Panel)",
                "Browse 165+ vector symbols including 76 AWS services (EC2, Lambda, MSK, Managed Flink, Bedrock...), 33 Azure services, GCP, Kubernetes, Docker, Standard Icons, and ISO Flowcharts.\n\nUse the filterable multi-select Category Box to pick one or multiple providers, and click or drag any symbol onto the canvas.",
                "Tip: Click '+ New' to build custom multi-layer symbols in Symbol Studio.",
            ),
            (
                "3. Smart Edges & Curved Labels",
                "Hover over any node to reveal connection ports, then drag from a port to another node to connect them.\n\nSelect an edge to switch routing (Bezier, Smooth, Ortho, Straight), arrowheads, flow animations (Marching Ants / Pulse Particles), or add curved Along-Path labels in the Text tab.",
                "Tip: Hold Alt while dragging a node to temporarily disable magnetic snapping.",
            ),
            (
                "4. Double-Click Editing & Right Inspector",
                "Double-click any node to edit both its Title and Body inline (double-click the top for Title, or lower area for Body).\n\nUse the Right Inspector tabs (Style, Text, Arrange, Layers) to style colors, border patterns, port density, align/distribute nodes, or drag-and-drop layers into Sections.",
                "Tip: Press Ctrl+Enter to save multiline body text, or Esc to cancel.",
            ),
            (
                "5. Interactive Minimap & Smooth Navigation",
                "Click or drag inside the bottom-right Minimap to pan across large diagrams, or scroll over it to zoom.\n\nOn the canvas: hold Space + drag (or middle-mouse drag) to pan, Ctrl + scroll to zoom around your cursor, and Ctrl+0 to Fit View.",
                "Tip: You can toggle Grid / Dots / Crosshair / Isometric backgrounds from the toolbar.",
            ),
            (
                "6. Export & Unique Realtime Co-Op Links",
                "Export crisp 2x PNGs, Animated GIFs (with Marching Ants & Pulse Particles), SVGs, or .drawio XML from the toolbar or File menu.\n\nClick 'Copy Link' in the toolbar to copy a unique shareable room link (?room=...) for live multi-cursor collaboration and Ownership Duels!",
                "Tip: Right-click 'Copy Link' to open Room Settings or mint a new Room ID.",
            ),
        ];
        let total = steps.len();
        let step = app.guide_tour_step.min(total - 1);
        let (title, body, tip) = steps[step];
        let mut open = app.show_guide_tour;
        let mut close_now = false;
        let tour_w = (ctx.screen_rect().width() - 28.0).clamp(276.0, 430.0);
        egui::Window::new("Bohat Draw.io — Guided Tour")
            .anchor(egui::Align2::CENTER_CENTER, [0.0, 0.0])
            .collapsible(false)
            .resizable(false)
            .fixed_size(Vec2::new(tour_w, 260.0))
            .open(&mut open)
            .show(ctx, |ui| {
                ui.add(
                    egui::ProgressBar::new((step + 1) as f32 / total as f32)
                        .text(format!("Step {} of {}", step + 1, total)),
                );
                ui.add_space(8.0);
                ui.label(
                    RichText::new(title)
                        .strong()
                        .size(15.0)
                        .color(Color32::from_rgb(0, 0, 128)),
                );
                ui.add_space(6.0);
                ui.label(RichText::new(body).size(12.0));
                ui.add_space(8.0);
                Frame::new()
                    .fill(Color32::from_rgb(236, 240, 252))
                    .stroke(Stroke::new(1.0_f32, Color32::from_rgb(160, 174, 212)))
                    .corner_radius(3)
                    .inner_margin(Margin::same(6))
                    .show(ui, |ui| {
                        ui.label(RichText::new(tip).small().color(Color32::from_rgb(24, 36, 86)));
                    });
                ui.add_space(10.0);

                ui.horizontal(|ui| {
                    if step == 0 && ui.button("Load Sample Architecture").clicked() {
                        app.load_demo_scene();
                    } else if step == 1 && ui.button("Show AWS Icons").clicked() {
                        app.show_palette = true;
                        app.palette_selected_cats = vec![StencilCategory::Aws];
                        app.palette_subgroup = None;
                    }
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if step + 1 < total {
                            if ui
                                .add(
                                    egui::Button::new(RichText::new("Next ->").color(Color32::WHITE))
                                        .fill(Color32::from_rgb(0, 0, 128)),
                                )
                                .clicked()
                            {
                                app.guide_tour_step = (step + 1).min(total - 1);
                            }
                        } else if ui
                            .add(
                                egui::Button::new(RichText::new("Finish").color(Color32::WHITE))
                                    .fill(Color32::from_rgb(0, 0, 128)),
                            )
                            .clicked()
                        {
                            close_now = true;
                        }
                        if step > 0 && ui.button("<- Back").clicked() {
                            app.guide_tour_step = step.saturating_sub(1);
                        }
                    });
                });
            });
        app.show_guide_tour = open && !close_now;
    }

    // Mermaid Flowchart Import / Export Modal
    if app.show_mermaid_modal {
        let mut open = app.show_mermaid_modal;
        let mw = (ctx.screen_rect().width() - 32.0).clamp(320.0, 560.0);
        egui::Window::new("Mermaid Flowchart — Import / Export")
            .anchor(Align2::CENTER_CENTER, [0.0, 0.0])
            .collapsible(false)
            .resizable(true)
            .default_size(Vec2::new(mw, 380.0))
            .open(&mut open)
            .show(ctx, |ui| {
                ui.label(
                    RichText::new(
                        "Paste Mermaid flowchart syntax (flowchart LR/TD, subgraph, -->, -.->, ==>, [], (), {}, [()], (())) or copy your current diagram as Mermaid:",
                    )
                    .size(11.0)
                    .weak(),
                );
                ui.add_space(6.0);
                ScrollArea::vertical().max_height(240.0).show(ui, |ui| {
                    ui.add(
                        egui::TextEdit::multiline(&mut app.mermaid_text)
                            .font(egui::TextStyle::Monospace)
                            .desired_rows(12)
                            .desired_width(f32::INFINITY),
                    );
                });
                if let Some(err) = &app.mermaid_error {
                    ui.add_space(4.0);
                    ui.label(RichText::new(err).small().color(Color32::from_rgb(220, 38, 38)));
                }
                ui.add_space(8.0);
                ui.horizontal(|ui| {
                    if ui
                        .add(
                            egui::Button::new(RichText::new("Import to Canvas").color(Color32::WHITE))
                                .fill(Color32::from_rgb(37, 99, 235)),
                        )
                        .clicked()
                    {
                        app.apply_mermaid_import();
                    }
                    if ui.button("Refresh from Canvas").clicked() {
                        app.mermaid_text =
                            rustflow_io_formats::export_mermaid_flowchart(&app.bridge.scene);
                        app.mermaid_error = None;
                    }
                    if ui.button("Copy Mermaid").clicked() {
                        ctx.copy_text(app.mermaid_text.clone());
                        app.set_status("Copied Mermaid flowchart to clipboard");
                    }
                });
            });
        app.show_mermaid_modal = open;
    }
}

