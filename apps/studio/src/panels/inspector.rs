#![allow(unused_imports)]
use crate::app::{
    parse_hex_color, parse_hex_color32, BohatDrawApp, CanvasBgStyle, CustomStencil,
    DragStencilPayload, PaletteViewMode, StudioInspectorTab,
};
use crate::canvas::draw_simple_layer_shape;
use crate::theme::{
    desktop_bg_color, draw_eye_toggle, draw_lock_toggle, draw_platinum_titlebar, draw_prism_badge,
    draw_stencil_preview, draw_symbol_icon, from_color32, icon_button, platinum_window_frame,
    symbol_icon_accent, to_color32, ToolIcon, COLOR_SWATCHES,
};
use egui::{Align2, Color32, FontId, Frame, Margin, RichText, ScrollArea, Sense, Stroke, Vec2};
use rustflow_collab_protocol::{AdminAppConfig, AdminCustomAnimation, ClientMsg};
use rustflow_core::{
    BorderStyle, ColorRgba, EdgeAnimation, EdgeArrowStyle, EdgeKind, PortDensity, Rect, ShapeKind,
    SymbolLayer, ThemeMode,
};
use rustflow_layout::{
    align_nodes, distribute_nodes, layout_cascade_pile, layout_heap_pile, layout_overlap_stack,
    layout_separate_overlaps, AlignMode, DistributeAxis, LayoutAlgorithm,
};
use rustflow_ui_bridge::StencilCategory;


fn is_edge_anim_disabled(cfg: &AdminAppConfig, key: &str) -> bool {
    cfg.disabled_edge_animations
        .iter()
        .any(|d| d.eq_ignore_ascii_case(key))
}

fn is_hit_anim_disabled(cfg: &AdminAppConfig, key: &str) -> bool {
    cfg.disabled_hit_animations
        .iter()
        .any(|d| d.eq_ignore_ascii_case(key))
}

pub fn custom_animation_to_edge_animation(
    preset: &AdminCustomAnimation,
    fallback_stroke: ColorRgba,
) -> EdgeAnimation {
    let mult = if preset.speed.is_finite() {
        preset.speed.clamp(0.1, 6.0)
    } else {
        1.0
    };
    let count = preset.count.clamp(1, 12);
    let color = parse_hex_color(&preset.color_hex).unwrap_or(fallback_stroke);
    match preset.kind.as_str() {
        "marching_ants" => EdgeAnimation::MarchingAnts {
            speed: (45.0 * mult).clamp(15.0, 120.0),
            dash_length: 8.0,
            gap_length: 5.0,
            reverse: false,
        },
        "pulse_particles" => EdgeAnimation::PulseParticles {
            speed: (65.0 * mult).clamp(20.0, 140.0),
            particle_count: count,
            radius: 4.0,
            color,
        },
        "data_packets" => EdgeAnimation::DataPackets {
            speed: (58.0 * mult).clamp(20.0, 140.0),
            packet_count: count,
            color,
        },
        "neon_beam" => EdgeAnimation::NeonBeam {
            speed: (78.0 * mult).clamp(25.0, 160.0),
            beam_length: 0.22,
            color,
        },
        "error" => EdgeAnimation::ErrorPacket {
            speed: (55.0 * mult).clamp(15.0, 120.0),
            packet_count: count,
        },
        "issue" => EdgeAnimation::WarningIssue {
            speed: (42.0 * mult).clamp(15.0, 100.0),
            packet_count: count,
        },
        _ => EdgeAnimation::PulseParticles {
            speed: (65.0 * mult).clamp(20.0, 140.0),
            particle_count: count,
            radius: 4.0,
            color,
        },
    }
}

fn custom_anim_preview_kind(kind: &str) -> AnimPreviewKind {
    match kind {
        "marching_ants" => AnimPreviewKind::Ants,
        "pulse_particles" => AnimPreviewKind::Pulse,
        "data_packets" => AnimPreviewKind::Packets,
        "neon_beam" => AnimPreviewKind::NeonBeam,
        "error" => AnimPreviewKind::Error,
        "issue" => AnimPreviewKind::Issue,
        _ => AnimPreviewKind::Pulse,
    }
}

fn edge_matches_custom_preset(
    anim: &EdgeAnimation,
    preset: &AdminCustomAnimation,
    fallback_stroke: ColorRgba,
) -> bool {
    let target = custom_animation_to_edge_animation(preset, fallback_stroke);
    match (anim, target) {
        (
            EdgeAnimation::MarchingAnts { speed: a, .. },
            EdgeAnimation::MarchingAnts { speed: b, .. },
        ) => (a - b).abs() < 0.5,
        (
            EdgeAnimation::PulseParticles {
                speed: sa,
                particle_count: ca,
                color: cola,
                ..
            },
            EdgeAnimation::PulseParticles {
                speed: sb,
                particle_count: cb,
                color: colb,
                ..
            },
        ) => {
            (sa - sb).abs() < 0.5
                && *ca == cb
                && (cola.r - colb.r).abs() < 0.02
                && (cola.g - colb.g).abs() < 0.02
                && (cola.b - colb.b).abs() < 0.02
        }
        (
            EdgeAnimation::DataPackets {
                speed: sa,
                packet_count: ca,
                color: cola,
            },
            EdgeAnimation::DataPackets {
                speed: sb,
                packet_count: cb,
                color: colb,
            },
        ) => {
            (sa - sb).abs() < 0.5
                && *ca == cb
                && (cola.r - colb.r).abs() < 0.02
                && (cola.g - colb.g).abs() < 0.02
                && (cola.b - colb.b).abs() < 0.02
        }
        (
            EdgeAnimation::NeonBeam {
                speed: sa,
                color: cola,
                ..
            },
            EdgeAnimation::NeonBeam {
                speed: sb,
                color: colb,
                ..
            },
        ) => {
            (sa - sb).abs() < 0.5
                && (cola.r - colb.r).abs() < 0.02
                && (cola.g - colb.g).abs() < 0.02
                && (cola.b - colb.b).abs() < 0.02
        }
        (
            EdgeAnimation::ErrorPacket {
                speed: sa,
                packet_count: ca,
            },
            EdgeAnimation::ErrorPacket {
                speed: sb,
                packet_count: cb,
            },
        ) => (sa - sb).abs() < 0.5 && *ca == cb,
        (
            EdgeAnimation::WarningIssue {
                speed: sa,
                packet_count: ca,
            },
            EdgeAnimation::WarningIssue {
                speed: sb,
                packet_count: cb,
            },
        ) => (sa - sb).abs() < 0.5 && *ca == cb,
        _ => false,
    }
}

fn inspector_card(ui: &mut egui::Ui, title: &str, add_contents: impl FnOnce(&mut egui::Ui)) {
    let card_inner_w = (ui.available_width() - 22.0).max(180.0);
    Frame::new()
        .fill(Color32::from_rgb(232, 233, 238))
        .stroke(Stroke::new(1.0_f32, Color32::from_rgb(156, 160, 174)))
        .corner_radius(3)
        .inner_margin(Margin::same(8))
        .show(ui, |ui| {
            ui.set_min_width(card_inner_w);
            ui.set_max_width(card_inner_w);
            ui.spacing_mut().slider_width = (card_inner_w - 116.0).clamp(70.0, 145.0);
            ui.spacing_mut().slider_rail_height = 10.0;
            ui.visuals_mut().slider_trailing_fill = true;
            ui.label(
                RichText::new(title)
                    .strong()
                    .size(11.5)
                    .color(Color32::from_rgb(20, 24, 38)),
            );
            ui.add_space(4.0);
            add_contents(ui);
        });
    ui.add_space(6.0);
}

fn seg_btn(ui: &mut egui::Ui, selected: bool, label: &str, width: f32) -> egui::Response {
    let btn = egui::Button::new(
        RichText::new(label)
            .size(11.0)
            .color(if selected { Color32::WHITE } else { Color32::from_rgb(22, 24, 32) }),
    )
    .fill(if selected {
        Color32::from_rgb(0, 0, 128)
    } else {
        Color32::from_rgb(242, 243, 247)
    });
    ui.add_sized([width, 24.0], btn)
}

#[derive(Clone, Copy)]
enum AnimPreviewKind {
    Static,
    Ants,
    Pulse,
    Packets,
    NeonBeam,
    Error,
    Issue,
    HitGlow,
    HitRipple,
    HitBounce,
    HitSpark,
    HitError,
    HitIssue,
}

fn anim_tile(
    ui: &mut egui::Ui,
    selected: bool,
    label: &str,
    tooltip: &str,
    preview: AnimPreviewKind,
    accent: Color32,
    width: f32,
) -> egui::Response {
    let (rect, resp) = ui.allocate_exact_size(Vec2::new(width, 28.0), Sense::click());
    if resp.hovered() {
        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
    }
    let painter = ui.painter();
    let bg = if selected {
        accent
    } else if resp.hovered() {
        Color32::from_rgb(235, 239, 248)
    } else {
        Color32::from_rgb(246, 247, 250)
    };
    let border = if selected {
        accent
    } else if resp.hovered() {
        Color32::from_rgb(130, 142, 168)
    } else {
        Color32::from_rgb(186, 192, 206)
    };
    painter.rect_filled(rect, 4.0, bg);
    painter.rect_stroke(rect, 4.0, Stroke::new(if selected { 1.4_f32 } else { 1.0_f32 }, border), egui::StrokeKind::Inside);

    let fg = if selected { Color32::WHITE } else { accent };
    let text_col = if selected { Color32::WHITE } else { Color32::from_rgb(24, 28, 38) };
    let ic = egui::Pos2::new(rect.min.x + 15.0, rect.center().y);
    let st = Stroke::new(1.6_f32, fg);

    match preview {
        AnimPreviewKind::Static => {
            painter.line_segment([egui::Pos2::new(ic.x - 8.0, ic.y), egui::Pos2::new(ic.x + 8.0, ic.y)], st);
        }
        AnimPreviewKind::Ants => {
            for dx in [-8.0_f32, -2.0, 4.0] {
                painter.line_segment([egui::Pos2::new(ic.x + dx, ic.y), egui::Pos2::new(ic.x + dx + 3.5, ic.y)], st);
            }
        }
        AnimPreviewKind::Pulse => {
            painter.line_segment(
                [egui::Pos2::new(ic.x - 8.0, ic.y), egui::Pos2::new(ic.x + 8.0, ic.y)],
                Stroke::new(1.0_f32, Color32::from_rgba_unmultiplied(fg.r(), fg.g(), fg.b(), 110)),
            );
            for (dx, r) in [(-5.0_f32, 2.0_f32), (0.5, 2.7), (6.0, 2.0)] {
                painter.circle_filled(egui::Pos2::new(ic.x + dx, ic.y), r, fg);
            }
        }
        AnimPreviewKind::Packets => {
            painter.line_segment(
                [egui::Pos2::new(ic.x - 8.0, ic.y), egui::Pos2::new(ic.x + 8.0, ic.y)],
                Stroke::new(1.0_f32, Color32::from_rgba_unmultiplied(fg.r(), fg.g(), fg.b(), 100)),
            );
            painter.line_segment([egui::Pos2::new(ic.x - 7.0, ic.y), egui::Pos2::new(ic.x - 2.0, ic.y)], Stroke::new(3.2_f32, fg));
            painter.line_segment([egui::Pos2::new(ic.x + 1.5, ic.y), egui::Pos2::new(ic.x + 6.5, ic.y)], Stroke::new(3.2_f32, fg));
        }
        AnimPreviewKind::NeonBeam => {
            painter.line_segment(
                [egui::Pos2::new(ic.x - 8.0, ic.y), egui::Pos2::new(ic.x + 7.0, ic.y)],
                Stroke::new(4.2_f32, Color32::from_rgba_unmultiplied(fg.r(), fg.g(), fg.b(), 75)),
            );
            painter.line_segment([egui::Pos2::new(ic.x - 6.0, ic.y), egui::Pos2::new(ic.x + 6.5, ic.y)], Stroke::new(1.8_f32, fg));
            painter.circle_filled(egui::Pos2::new(ic.x + 6.5, ic.y), 2.2, if selected { Color32::WHITE } else { fg });
        }
        AnimPreviewKind::Error => {
            painter.line_segment([egui::Pos2::new(ic.x - 8.0, ic.y), egui::Pos2::new(ic.x - 5.0, ic.y)], Stroke::new(1.3_f32, fg));
            painter.line_segment([egui::Pos2::new(ic.x + 5.0, ic.y), egui::Pos2::new(ic.x + 8.0, ic.y)], Stroke::new(1.3_f32, fg));
            painter.circle_filled(ic, 5.2, fg);
            let xcol = if selected { accent } else { Color32::WHITE };
            painter.line_segment([egui::Pos2::new(ic.x - 2.3, ic.y - 2.3), egui::Pos2::new(ic.x + 2.3, ic.y + 2.3)], Stroke::new(1.4_f32, xcol));
            painter.line_segment([egui::Pos2::new(ic.x + 2.3, ic.y - 2.3), egui::Pos2::new(ic.x - 2.3, ic.y + 2.3)], Stroke::new(1.4_f32, xcol));
        }
        AnimPreviewKind::Issue => {
            let tri = vec![
                egui::Pos2::new(ic.x, ic.y - 5.8),
                egui::Pos2::new(ic.x + 5.6, ic.y + 4.4),
                egui::Pos2::new(ic.x - 5.6, ic.y + 4.4),
            ];
            painter.add(egui::Shape::convex_polygon(tri, fg, Stroke::NONE));
            let ex = if selected { accent } else { Color32::from_rgb(24, 24, 27) };
            painter.line_segment([egui::Pos2::new(ic.x, ic.y - 2.4), egui::Pos2::new(ic.x, ic.y + 0.9)], Stroke::new(1.4_f32, ex));
            painter.circle_filled(egui::Pos2::new(ic.x, ic.y + 2.7), 0.9, ex);
        }
        AnimPreviewKind::HitGlow => {
            let r = egui::Rect::from_center_size(ic, Vec2::splat(11.0));
            painter.rect_filled(r.expand(2.2), 3.0, Color32::from_rgba_unmultiplied(fg.r(), fg.g(), fg.b(), 65));
            painter.rect_stroke(r, 2.0, Stroke::new(1.4_f32, fg), egui::StrokeKind::Inside);
        }
        AnimPreviewKind::HitRipple => {
            painter.circle_stroke(ic, 6.2, Stroke::new(1.1_f32, Color32::from_rgba_unmultiplied(fg.r(), fg.g(), fg.b(), 130)));
            painter.circle_stroke(ic, 3.3, Stroke::new(1.5_f32, fg));
        }
        AnimPreviewKind::HitBounce => {
            let r = egui::Rect::from_center_size(ic, Vec2::splat(9.5));
            painter.rect_stroke(r, 2.0, Stroke::new(1.5_f32, fg), egui::StrokeKind::Inside);
            painter.rect_stroke(r.expand(2.8), 3.0, Stroke::new(1.0_f32, Color32::from_rgba_unmultiplied(fg.r(), fg.g(), fg.b(), 120)), egui::StrokeKind::Outside);
        }
        AnimPreviewKind::HitSpark => {
            for k in 0..6 {
                let a = (k as f32) * std::f32::consts::TAU / 6.0;
                painter.line_segment(
                    [egui::Pos2::new(ic.x + a.cos() * 2.2, ic.y + a.sin() * 2.2), egui::Pos2::new(ic.x + a.cos() * 6.5, ic.y + a.sin() * 6.5)],
                    Stroke::new(1.3_f32, fg),
                );
            }
            painter.circle_filled(ic, 1.8, fg);
        }
        AnimPreviewKind::HitError => {
            painter.circle_filled(ic, 5.4, fg);
            let xcol = if selected { accent } else { Color32::WHITE };
            painter.line_segment([egui::Pos2::new(ic.x - 2.3, ic.y - 2.3), egui::Pos2::new(ic.x + 2.3, ic.y + 2.3)], Stroke::new(1.4_f32, xcol));
            painter.line_segment([egui::Pos2::new(ic.x + 2.3, ic.y - 2.3), egui::Pos2::new(ic.x - 2.3, ic.y + 2.3)], Stroke::new(1.4_f32, xcol));
        }
        AnimPreviewKind::HitIssue => {
            let tri = vec![
                egui::Pos2::new(ic.x, ic.y - 5.6),
                egui::Pos2::new(ic.x + 5.5, ic.y + 4.4),
                egui::Pos2::new(ic.x - 5.5, ic.y + 4.4),
            ];
            painter.add(egui::Shape::convex_polygon(tri, fg, Stroke::NONE));
            let ex = if selected { accent } else { Color32::from_rgb(24, 24, 27) };
            painter.line_segment([egui::Pos2::new(ic.x, ic.y - 2.3), egui::Pos2::new(ic.x, ic.y + 0.9)], Stroke::new(1.4_f32, ex));
            painter.circle_filled(egui::Pos2::new(ic.x, ic.y + 2.7), 0.9, ex);
        }
    }

    painter.text(
        egui::Pos2::new(rect.min.x + 29.0, rect.center().y),
        Align2::LEFT_CENTER,
        label,
        FontId::proportional(11.0),
        text_col,
    );

    resp.on_hover_text(tooltip)
}

pub fn render_inspector_panel(app: &mut BohatDrawApp, ctx: &egui::Context) {
    if !app.show_inspector {
        return;
    }
    let screen_w = ctx.screen_rect().width();
    let is_phone = screen_w <= 640.0;
    let (def_w, min_w, max_w) = if is_phone {
        (
            (screen_w * 0.82).clamp(210.0, 276.0),
            196.0,
            (screen_w * 0.88).clamp(220.0, 296.0),
        )
    } else {
        (304.0, 260.0, 380.0)
    };
    egui::SidePanel::right("inspector_panel")
        .default_width(def_w)
        .min_width(min_w)
        .max_width(max_w)
        .resizable(true)
        .show_separator_line(false)
        .frame(
            Frame::new()
                .fill(desktop_bg_color(app.theme_mode))
                .inner_margin(Margin {
                    left: 0,
                    right: 4,
                    top: 4,
                    bottom: 4,
                }),
        )
        .show(ctx, |ui| {
            let max_panel_w = ui.max_rect().width();
            ui.set_max_width(max_panel_w);
            platinum_window_frame(app.theme_mode).show(ui, |ui| {
                let frame_w = ui.available_width();
                ui.set_max_width(frame_w);
                ui.set_min_size(ui.available_size());
                ui.vertical(|ui| {
                    let badge = if app.bridge.selection.selected_nodes.len() > 1 {
                        format!("Multi ({})", app.bridge.selection.selected_nodes.len())
                    } else if !app.bridge.selection.selected_nodes.is_empty() {
                        "Node".to_string()
                    } else if !app.bridge.selection.selected_edges.is_empty() {
                        "Edge".to_string()
                    } else {
                        "Diagram".to_string()
                    };
                    if draw_platinum_titlebar(ui, app.theme_mode, "Inspector", Some(&badge)) {
                        app.show_inspector = false;
                    }

                    Frame::new().inner_margin(Margin::same(8)).show(ui, |ui| {
                        let inner_w = ui.available_width();
                        ui.set_max_width(inner_w);
                        let gap = ui.spacing().item_spacing.x;
                        let tab_w = ((inner_w - gap * 3.0 - 2.0) / 4.0).floor().max(42.0);
                        ui.horizontal(|ui| {
                            for (tab, label) in [
                                (StudioInspectorTab::Style, "Style"),
                                (StudioInspectorTab::Text, "Text"),
                                (StudioInspectorTab::Arrange, "Arrange"),
                                (StudioInspectorTab::Layers, "Layers"),
                            ] {
                                if inspector_tab_btn(ui, app.inspector_tab == tab, tab, label, tab_w).clicked() {
                                    app.inspector_tab = tab;
                                }
                            }
                        });
                        ui.add_space(6.0);

                        ScrollArea::vertical()
                            .auto_shrink([false, false])
                            .show(ui, |ui| match app.inspector_tab {
                                StudioInspectorTab::Style => render_style_tab(app, ui),
                                StudioInspectorTab::Text => render_text_tab(app, ui),
                                StudioInspectorTab::Arrange => render_arrange_tab(app, ui),
                                StudioInspectorTab::Layers => render_layers_tab(app, ui),
                            });
                    });
                });
            });
        });
}

fn inspector_tab_btn(
    ui: &mut egui::Ui,
    selected: bool,
    tab: StudioInspectorTab,
    label: &str,
    width: f32,
) -> egui::Response {
    let show_text = width >= 46.0;
    let h = if show_text { 36.0 } else { 28.0 };
    let (rect, resp) = ui.allocate_exact_size(Vec2::new(width, h), Sense::click());
    if resp.hovered() {
        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
    }
    let painter = ui.painter().with_clip_rect(rect);
    let bg = if selected {
        Color32::from_rgb(29, 78, 216)
    } else if resp.hovered() {
        Color32::from_rgb(235, 239, 248)
    } else {
        Color32::from_rgb(242, 243, 247)
    };
    let fg = if selected {
        Color32::WHITE
    } else {
        Color32::from_rgb(30, 41, 59)
    };
    painter.rect_filled(rect, 5.0, bg);
    if !selected {
        painter.rect_stroke(
            rect,
            5.0,
            Stroke::new(1.0_f32, Color32::from_rgb(196, 202, 214)),
            egui::StrokeKind::Inside,
        );
    }
    let ic_center = if show_text {
        egui::Pos2::new(rect.center().x, rect.min.y + 12.0)
    } else {
        rect.center()
    };
    let r = egui::Rect::from_center_size(ic_center, Vec2::splat(11.0));
    let p = |fx: f32, fy: f32| egui::Pos2::new(r.min.x + r.width() * fx, r.min.y + r.height() * fy);
    let st = Stroke::new(1.3_f32, fg);
    match tab {
        StudioInspectorTab::Style => {
            painter.circle_stroke(r.center(), 4.8, st);
            painter.circle_filled(p(0.32, 0.35), 1.2, fg);
            painter.circle_filled(p(0.68, 0.35), 1.2, fg);
            painter.circle_filled(p(0.50, 0.70), 1.2, fg);
        }
        StudioInspectorTab::Text => {
            painter.line_segment([p(0.12, 0.16), p(0.88, 0.16)], st);
            painter.line_segment([p(0.50, 0.16), p(0.50, 0.88)], st);
            painter.line_segment([p(0.32, 0.88), p(0.68, 0.88)], st);
        }
        StudioInspectorTab::Arrange => {
            painter.rect_stroke(egui::Rect::from_min_max(p(0.08, 0.10), p(0.46, 0.46)), 1.0, st, egui::StrokeKind::Inside);
            painter.rect_stroke(egui::Rect::from_min_max(p(0.54, 0.54), p(0.92, 0.90)), 1.0, st, egui::StrokeKind::Inside);
            painter.line_segment([p(0.56, 0.28), p(0.92, 0.28)], st);
            painter.line_segment([p(0.08, 0.72), p(0.44, 0.72)], st);
        }
        StudioInspectorTab::Layers => {
            let d = |dy: f32| {
                vec![p(0.50, dy), p(0.92, dy + 0.20), p(0.50, dy + 0.40), p(0.08, dy + 0.20), p(0.50, dy)]
            };
            painter.add(egui::Shape::line(d(0.06), st));
            painter.line_segment([p(0.12, 0.56), p(0.50, 0.74)], st);
            painter.line_segment([p(0.50, 0.74), p(0.88, 0.56)], st);
            painter.line_segment([p(0.12, 0.76), p(0.50, 0.94)], st);
            painter.line_segment([p(0.50, 0.94), p(0.88, 0.76)], st);
        }
    }
    if show_text {
        painter.text(
            egui::Pos2::new(rect.center().x, rect.max.y - 8.5),
            Align2::CENTER_CENTER,
            label,
            FontId::proportional(9.5),
            fg,
        );
    }
    resp.on_hover_text(label)
}

fn render_node_style_presets(ui: &mut egui::Ui, node: &mut rustflow_core::Node) -> bool {
    let presets: [(&str, [u8; 3], [u8; 3], [u8; 3]); 8] = [
        ("Clean White", [255, 255, 255], [100, 116, 139], [15, 23, 42]),
        ("Ocean Blue", [239, 246, 255], [37, 99, 235], [30, 58, 138]),
        ("Emerald", [236, 253, 245], [5, 150, 105], [6, 78, 59]),
        ("Amber", [255, 251, 235], [217, 119, 6], [120, 53, 15]),
        ("Rose", [254, 242, 242], [220, 38, 38], [127, 29, 29]),
        ("Violet", [245, 243, 255], [124, 58, 237], [76, 29, 149]),
        ("Cyan", [236, 254, 255], [8, 145, 178], [22, 78, 99]),
        ("Dark Slate", [30, 41, 59], [71, 85, 105], [248, 250, 252]),
    ];
    let mut changed = false;
    let gap = ui.spacing().item_spacing.x;
    let w = ((ui.available_width() - gap * 3.0) / 4.0).floor().max(40.0);
    let cur_fill = to_color32(node.style.fill);
    let cur_stroke = to_color32(node.style.stroke);
    for row in presets.chunks(4) {
        ui.horizontal(|ui| {
            for &(name, f, s, t) in row {
                let fc = Color32::from_rgb(f[0], f[1], f[2]);
                let sc = Color32::from_rgb(s[0], s[1], s[2]);
                let tc = Color32::from_rgb(t[0], t[1], t[2]);
                let active = cur_fill == fc && cur_stroke == sc;
                let (rect, resp) = ui.allocate_exact_size(Vec2::new(w, 24.0), Sense::click());
                if resp.hovered() {
                    ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
                }
                ui.painter().rect_filled(rect, 4.0, fc);
                ui.painter().rect_stroke(
                    rect,
                    4.0,
                    Stroke::new(if active { 2.2_f32 } else { 1.4_f32 }, sc),
                    egui::StrokeKind::Inside,
                );
                // Mini visual "Aa" line inside preset swatch
                ui.painter().line_segment(
                    [egui::Pos2::new(rect.min.x + 8.0, rect.center().y - 2.0), egui::Pos2::new(rect.max.x - 8.0, rect.center().y - 2.0)],
                    Stroke::new(1.6_f32, tc),
                );
                ui.painter().line_segment(
                    [egui::Pos2::new(rect.min.x + 11.0, rect.center().y + 3.0), egui::Pos2::new(rect.max.x - 11.0, rect.center().y + 3.0)],
                    Stroke::new(1.1_f32, Color32::from_rgba_unmultiplied(tc.r(), tc.g(), tc.b(), 150)),
                );
                if resp.on_hover_text(name).clicked() {
                    node.style.fill = from_color32(fc);
                    node.style.stroke = from_color32(sc);
                    node.text_style.color = from_color32(tc);
                    changed = true;
                }
            }
        });
    }
    changed
}

fn visual_port_density_tile(
    ui: &mut egui::Ui,
    selected: bool,
    density: PortDensity,
    tip: &str,
    width: f32,
) -> egui::Response {
    let (rect, resp) = ui.allocate_exact_size(Vec2::new(width, 28.0), Sense::click());
    if resp.hovered() {
        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
    }
    let bg = if selected {
        Color32::from_rgb(29, 78, 216)
    } else if resp.hovered() {
        Color32::from_rgb(238, 242, 255)
    } else {
        Color32::WHITE
    };
    let fg = if selected { Color32::WHITE } else { Color32::from_rgb(30, 41, 59) };
    let dot_col = if selected { Color32::from_rgb(167, 243, 208) } else { Color32::from_rgb(16, 185, 129) };
    ui.painter().rect_filled(rect, 4.0, bg);
    ui.painter().rect_stroke(
        rect,
        4.0,
        Stroke::new(1.0_f32, if selected { bg } else { Color32::from_rgb(180, 188, 204) }),
        egui::StrokeKind::Inside,
    );
    match density {
        PortDensity::Auto => {
            ui.painter().text(rect.center(), Align2::CENTER_CENTER, "Auto", FontId::proportional(10.5), fg);
        }
        PortDensity::Fixed(n) => {
            let box_r = egui::Rect::from_center_size(rect.center(), Vec2::new(16.0, 11.0));
            ui.painter().rect_stroke(box_r, 1.5, Stroke::new(1.1_f32, fg), egui::StrokeKind::Inside);
            let show = (n as usize).min(5);
            for i in 0..show {
                let frac = (i as f32 + 1.0) / (show as f32 + 1.0);
                let x = box_r.min.x + box_r.width() * frac;
                ui.painter().circle_filled(egui::Pos2::new(x, box_r.min.y - 2.2), 1.4, dot_col);
                ui.painter().circle_filled(egui::Pos2::new(x, box_r.max.y + 2.2), 1.4, dot_col);
            }
        }
    }
    resp.on_hover_text(tip)
}

fn visual_route_tile(
    ui: &mut egui::Ui,
    selected: bool,
    kind: EdgeKind,
    tip: &str,
    width: f32,
) -> egui::Response {
    let (rect, resp) = ui.allocate_exact_size(Vec2::new(width, 28.0), Sense::click());
    if resp.hovered() {
        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
    }
    let bg = if selected {
        Color32::from_rgb(29, 78, 216)
    } else if resp.hovered() {
        Color32::from_rgb(238, 242, 255)
    } else {
        Color32::WHITE
    };
    let fg = if selected { Color32::WHITE } else { Color32::from_rgb(30, 41, 59) };
    ui.painter().rect_filled(rect, 4.0, bg);
    ui.painter().rect_stroke(
        rect,
        4.0,
        Stroke::new(1.0_f32, if selected { bg } else { Color32::from_rgb(180, 188, 204) }),
        egui::StrokeKind::Inside,
    );
    let r = rect.shrink2(Vec2::new(10.0, 6.0));
    let p = |fx: f32, fy: f32| egui::Pos2::new(r.min.x + r.width() * fx, r.min.y + r.height() * fy);
    let st = Stroke::new(1.7_f32, fg);
    let pts = match kind {
        EdgeKind::Bezier => vec![p(0.0, 0.85), p(0.28, 0.85), p(0.50, 0.50), p(0.72, 0.15), p(1.0, 0.15)],
        EdgeKind::SmoothStep => vec![p(0.0, 0.85), p(0.42, 0.85), p(0.50, 0.72), p(0.50, 0.28), p(0.58, 0.15), p(1.0, 0.15)],
        EdgeKind::Orthogonal => vec![p(0.0, 0.85), p(0.50, 0.85), p(0.50, 0.15), p(1.0, 0.15)],
        EdgeKind::Straight => vec![p(0.0, 0.85), p(1.0, 0.15)],
    };
    ui.painter().add(egui::Shape::line(pts, st));
    ui.painter().circle_filled(p(0.0, 0.85), 2.1, fg);
    ui.painter().circle_filled(p(1.0, 0.15), 2.1, fg);
    resp.on_hover_text(tip)
}

fn visual_arrow_tile(
    ui: &mut egui::Ui,
    selected: bool,
    arrow: EdgeArrowStyle,
    tip: &str,
    width: f32,
) -> egui::Response {
    let (rect, resp) = ui.allocate_exact_size(Vec2::new(width, 26.0), Sense::click());
    if resp.hovered() {
        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
    }
    let bg = if selected {
        Color32::from_rgb(29, 78, 216)
    } else if resp.hovered() {
        Color32::from_rgb(238, 242, 255)
    } else {
        Color32::WHITE
    };
    let fg = if selected { Color32::WHITE } else { Color32::from_rgb(30, 41, 59) };
    ui.painter().rect_filled(rect, 4.0, bg);
    ui.painter().rect_stroke(
        rect,
        4.0,
        Stroke::new(1.0_f32, if selected { bg } else { Color32::from_rgb(180, 188, 204) }),
        egui::StrokeKind::Inside,
    );
    let cy = rect.center().y;
    let x0 = rect.min.x + 7.0;
    let x1 = rect.max.x - 7.0;
    let st = Stroke::new(1.6_f32, fg);
    ui.painter().line_segment([egui::Pos2::new(x0, cy), egui::Pos2::new(x1, cy)], st);
    match arrow {
        EdgeArrowStyle::OneWay => {
            let tri = vec![egui::Pos2::new(x1, cy), egui::Pos2::new(x1 - 5.5, cy - 3.5), egui::Pos2::new(x1 - 5.5, cy + 3.5)];
            ui.painter().add(egui::Shape::convex_polygon(tri, fg, Stroke::NONE));
        }
        EdgeArrowStyle::TwoWay => {
            let t1 = vec![egui::Pos2::new(x1, cy), egui::Pos2::new(x1 - 5.0, cy - 3.2), egui::Pos2::new(x1 - 5.0, cy + 3.2)];
            let t0 = vec![egui::Pos2::new(x0, cy), egui::Pos2::new(x0 + 5.0, cy - 3.2), egui::Pos2::new(x0 + 5.0, cy + 3.2)];
            ui.painter().add(egui::Shape::convex_polygon(t1, fg, Stroke::NONE));
            ui.painter().add(egui::Shape::convex_polygon(t0, fg, Stroke::NONE));
        }
        EdgeArrowStyle::None => {}
        EdgeArrowStyle::Open => {
            ui.painter().line_segment([egui::Pos2::new(x1 - 5.0, cy - 3.5), egui::Pos2::new(x1, cy)], st);
            ui.painter().line_segment([egui::Pos2::new(x1 - 5.0, cy + 3.5), egui::Pos2::new(x1, cy)], st);
        }
        EdgeArrowStyle::Diamond => {
            let dm = vec![
                egui::Pos2::new(x1, cy),
                egui::Pos2::new(x1 - 4.0, cy - 3.4),
                egui::Pos2::new(x1 - 8.0, cy),
                egui::Pos2::new(x1 - 4.0, cy + 3.4),
            ];
            ui.painter().add(egui::Shape::convex_polygon(dm, fg, Stroke::NONE));
        }
    }
    resp.on_hover_text(tip)
}

#[derive(Clone, Copy)]
enum FlowTileIcon {
    Source,
    Capacity,
    Clear,
    Redirect,
    Batch,
    FanOut,
    RoundRobin,
    Burst,
}

fn visual_flow_tile(
    ui: &mut egui::Ui,
    selected: bool,
    icon: FlowTileIcon,
    label: &str,
    tip: &str,
    accent: Color32,
    width: f32,
) -> egui::Response {
    let (rect, resp) = ui.allocate_exact_size(Vec2::new(width, 28.0), Sense::click());
    if resp.hovered() {
        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
    }
    let painter = ui.painter();
    let bg = if selected {
        accent
    } else if resp.hovered() {
        Color32::from_rgb(235, 239, 248)
    } else {
        Color32::from_rgb(246, 247, 250)
    };
    let border = if selected {
        accent
    } else if resp.hovered() {
        Color32::from_rgb(130, 142, 168)
    } else {
        Color32::from_rgb(186, 192, 206)
    };
    painter.rect_filled(rect, 4.0, bg);
    painter.rect_stroke(
        rect,
        4.0,
        Stroke::new(if selected { 1.4_f32 } else { 1.0_f32 }, border),
        egui::StrokeKind::Inside,
    );
    let fg = if selected { Color32::WHITE } else { accent };
    let text_col = if selected { Color32::WHITE } else { Color32::from_rgb(24, 28, 38) };
    let r = egui::Rect::from_center_size(egui::Pos2::new(rect.min.x + 14.0, rect.center().y), Vec2::splat(13.0));
    let p = |fx: f32, fy: f32| egui::Pos2::new(r.min.x + r.width() * fx, r.min.y + r.height() * fy);
    let st = Stroke::new(1.5_f32, fg);

    match icon {
        FlowTileIcon::Source => {
            painter.circle_filled(p(0.24, 0.50), 2.8, fg);
            painter.line_segment([p(0.42, 0.50), p(0.92, 0.50)], st);
            painter.line_segment([p(0.70, 0.25), p(0.92, 0.50)], st);
            painter.line_segment([p(0.70, 0.75), p(0.92, 0.50)], st);
        }
        FlowTileIcon::Capacity => {
            // Gauge / meter arc + needle
            painter.rect_stroke(egui::Rect::from_min_max(p(0.08, 0.18), p(0.92, 0.84)), 2.5, st, egui::StrokeKind::Inside);
            painter.rect_filled(egui::Rect::from_min_max(p(0.18, 0.42), p(0.58, 0.72)), 1.0, fg);
        }
        FlowTileIcon::Clear => {
            painter.line_segment([p(0.22, 0.22), p(0.78, 0.78)], st);
            painter.line_segment([p(0.78, 0.22), p(0.22, 0.78)], st);
        }
        FlowTileIcon::Redirect => {
            painter.line_segment([p(0.08, 0.50), p(0.48, 0.50)], st);
            painter.line_segment([p(0.48, 0.50), p(0.86, 0.20)], st);
            painter.line_segment([p(0.48, 0.50), p(0.86, 0.80)], st);
            painter.circle_filled(p(0.88, 0.20), 1.8, fg);
            painter.circle_filled(p(0.88, 0.80), 1.8, fg);
        }
        FlowTileIcon::Batch => {
            // Converging 3 -> 1
            painter.line_segment([p(0.08, 0.18), p(0.50, 0.50)], st);
            painter.line_segment([p(0.08, 0.50), p(0.50, 0.50)], st);
            painter.line_segment([p(0.08, 0.82), p(0.50, 0.50)], st);
            painter.line_segment([p(0.50, 0.50), p(0.94, 0.50)], Stroke::new(2.2_f32, fg));
        }
        FlowTileIcon::FanOut => {
            // Diverging 1 -> 3
            painter.line_segment([p(0.06, 0.50), p(0.46, 0.50)], st);
            painter.line_segment([p(0.46, 0.50), p(0.92, 0.18)], st);
            painter.line_segment([p(0.46, 0.50), p(0.92, 0.50)], st);
            painter.line_segment([p(0.46, 0.50), p(0.92, 0.82)], st);
        }
        FlowTileIcon::RoundRobin => {
            // Cycling ring arrows
            painter.circle_stroke(r.center(), 4.6, st);
            painter.circle_filled(p(0.86, 0.36), 1.9, fg);
            painter.circle_filled(p(0.14, 0.64), 1.9, fg);
        }
        FlowTileIcon::Burst => {
            // 1 -> 3 fast dots
            painter.line_segment([p(0.08, 0.50), p(0.32, 0.50)], st);
            painter.circle_filled(p(0.50, 0.50), 1.8, fg);
            painter.circle_filled(p(0.70, 0.50), 2.1, fg);
            painter.circle_filled(p(0.90, 0.50), 2.4, fg);
        }
    }

    painter.text(
        egui::Pos2::new(rect.min.x + 26.0, rect.center().y),
        Align2::LEFT_CENTER,
        label,
        FontId::proportional(10.5),
        text_col,
    );
    resp.on_hover_text(tip)
}

fn draw_visual_meter_bar(
    ui: &mut egui::Ui,
    fraction: f32,
    label: &str,
    fill_col: Color32,
) {
    let w = ui.available_width().max(120.0);
    let (rect, _) = ui.allocate_exact_size(Vec2::new(w, 18.0), Sense::hover());
    ui.painter().rect_filled(rect, 4.0, Color32::from_rgb(218, 222, 232));
    let fill_w = (rect.width() * fraction.clamp(0.0, 1.0)).max(if fraction > 0.01 { 6.0 } else { 0.0 });
    if fill_w > 0.0 {
        let fill_rect = egui::Rect::from_min_size(rect.min, Vec2::new(fill_w, rect.height()));
        ui.painter().rect_filled(fill_rect, 4.0, fill_col);
    }
    ui.painter().rect_stroke(
        rect,
        4.0,
        Stroke::new(0.8_f32, Color32::from_rgb(160, 168, 184)),
        egui::StrokeKind::Inside,
    );
    let txt_col = if fraction > 0.45 {
        Color32::WHITE
    } else {
        Color32::from_rgb(20, 24, 36)
    };
    ui.painter().text(
        rect.center(),
        Align2::CENTER_CENTER,
        label,
        FontId::proportional(10.0),
        txt_col,
    );
}

fn render_edge_line_style_row(ui: &mut egui::Ui, current: &mut BorderStyle) -> bool {
    let mut changed = false;
    let gap = ui.spacing().item_spacing.x;
    let btn_w = ((ui.available_width() - gap * 4.0) / 5.0).floor().max(32.0);
    let styles = [
        ("Solid", BorderStyle::Solid),
        ("Dashed", BorderStyle::Dashed),
        ("Dotted", BorderStyle::Dotted),
        ("Dash-Dot", BorderStyle::DashDot),
        ("Double", BorderStyle::Double),
    ];
    ui.horizontal(|ui| {
        for (tip, bs) in styles {
            let selected = *current == bs;
            let (rect, resp) = ui.allocate_exact_size(Vec2::new(btn_w, 26.0), Sense::click());
            if resp.hovered() {
                ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
            }
            let bg = if selected {
                Color32::from_rgb(29, 78, 216)
            } else if resp.hovered() {
                Color32::from_rgb(238, 242, 255)
            } else {
                Color32::WHITE
            };
            let fg = if selected { Color32::WHITE } else { Color32::from_rgb(30, 41, 59) };
            ui.painter().rect_filled(rect, 4.0, bg);
            ui.painter().rect_stroke(
                rect,
                4.0,
                Stroke::new(1.0_f32, if selected { bg } else { Color32::from_rgb(180, 188, 204) }),
                egui::StrokeKind::Inside,
            );
            let y = rect.center().y;
            let x0 = rect.min.x + 6.0;
            let x1 = rect.max.x - 6.0;
            match bs {
                BorderStyle::Solid | BorderStyle::None => {
                    ui.painter().line_segment([egui::Pos2::new(x0, y), egui::Pos2::new(x1, y)], Stroke::new(1.9_f32, fg));
                }
                BorderStyle::Dashed => {
                    let mut x = x0;
                    while x < x1 - 3.0 {
                        ui.painter().line_segment([egui::Pos2::new(x, y), egui::Pos2::new((x + 6.0).min(x1), y)], Stroke::new(1.9_f32, fg));
                        x += 10.0;
                    }
                }
                BorderStyle::Dotted => {
                    let mut x = x0 + 1.5;
                    while x <= x1 {
                        ui.painter().circle_filled(egui::Pos2::new(x, y), 1.4, fg);
                        x += 5.0;
                    }
                }
                BorderStyle::DashDot => {
                    let mut x = x0;
                    while x < x1 - 2.0 {
                        ui.painter().line_segment([egui::Pos2::new(x, y), egui::Pos2::new((x + 6.0).min(x1), y)], Stroke::new(1.8_f32, fg));
                        if x + 10.0 < x1 {
                            ui.painter().circle_filled(egui::Pos2::new(x + 10.0, y), 1.3, fg);
                        }
                        x += 14.0;
                    }
                }
                BorderStyle::Double => {
                    ui.painter().line_segment([egui::Pos2::new(x0, y - 2.0), egui::Pos2::new(x1, y - 2.0)], Stroke::new(1.3_f32, fg));
                    ui.painter().line_segment([egui::Pos2::new(x0, y + 2.0), egui::Pos2::new(x1, y + 2.0)], Stroke::new(1.3_f32, fg));
                }
            }
            if resp.on_hover_text(tip).clicked() {
                *current = bs;
                changed = true;
            }
        }
    });
    changed
}

fn render_color_swatches(ui: &mut egui::Ui) -> Option<Color32> {
    let mut picked = None;
    let gap = ui.spacing().item_spacing.x;
    let sw = ((ui.available_width() - gap * 7.0) / 8.0).floor().clamp(16.0, 26.0);
    for row in COLOR_SWATCHES.chunks(8) {
        ui.horizontal(|ui| {
            for &[r, g, b] in row {
                let col = Color32::from_rgb(r, g, b);
                let (rect, resp) = ui.allocate_exact_size(Vec2::splat(sw), Sense::click());
                ui.painter().rect_filled(rect, 3.0, col);
                let border = if resp.hovered() {
                    Color32::from_rgb(0, 0, 140)
                } else {
                    Color32::from_rgb(90, 94, 108)
                };
                ui.painter().rect_stroke(
                    rect,
                    3.0,
                    Stroke::new(if resp.hovered() { 1.8_f32 } else { 1.0_f32 }, border),
                    egui::StrokeKind::Inside,
                );
                if resp.clicked() {
                    picked = Some(col);
                }
            }
        });
    }
    picked
}

fn render_border_style_grid(ui: &mut egui::Ui, current: &mut BorderStyle) -> bool {
    let mut changed = false;
    let gap = ui.spacing().item_spacing.x;
    let btn_w = ((ui.available_width() - gap * 2.0) / 3.0).floor().max(52.0);
    let styles = [
        ("Solid", BorderStyle::Solid),
        ("Dashed", BorderStyle::Dashed),
        ("Dotted", BorderStyle::Dotted),
        ("DashDot", BorderStyle::DashDot),
        ("Double", BorderStyle::Double),
        ("None", BorderStyle::None),
    ];
    for chunk in styles.chunks(3) {
        ui.horizontal(|ui| {
            for &(tip, bs) in chunk {
                let selected = *current == bs;
                let (rect, resp) = ui.allocate_exact_size(Vec2::new(btn_w, 26.0), Sense::click());
                let bg = if selected {
                    Color32::from_rgb(0, 0, 128)
                } else if resp.hovered() {
                    Color32::from_rgb(246, 248, 255)
                } else {
                    Color32::WHITE
                };
                let fg = if selected { Color32::WHITE } else { Color32::from_rgb(24, 28, 40) };
                ui.painter().rect_filled(rect, 2.0, bg);
                ui.painter().rect_stroke(
                    rect,
                    2.0,
                    Stroke::new(1.0_f32, Color32::from_rgb(80, 84, 98)),
                    egui::StrokeKind::Inside,
                );
                let y = rect.center().y;
                let x0 = rect.min.x + 8.0;
                let x1 = rect.max.x - 8.0;
                match bs {
                    BorderStyle::Solid => {
                        ui.painter().line_segment([egui::Pos2::new(x0, y), egui::Pos2::new(x1, y)], Stroke::new(2.0_f32, fg));
                    }
                    BorderStyle::Dashed => {
                        let mut x = x0;
                        while x < x1 - 4.0 {
                            ui.painter().line_segment([egui::Pos2::new(x, y), egui::Pos2::new((x + 8.0).min(x1), y)], Stroke::new(2.0_f32, fg));
                            x += 13.0;
                        }
                    }
                    BorderStyle::Dotted => {
                        let mut x = x0 + 2.0;
                        while x < x1 {
                            ui.painter().circle_filled(egui::Pos2::new(x, y), 1.6, fg);
                            x += 6.0;
                        }
                    }
                    BorderStyle::DashDot => {
                        let mut x = x0;
                        while x < x1 - 3.0 {
                            ui.painter().line_segment([egui::Pos2::new(x, y), egui::Pos2::new((x + 8.0).min(x1), y)], Stroke::new(2.0_f32, fg));
                            if x + 12.0 < x1 {
                                ui.painter().circle_filled(egui::Pos2::new(x + 12.0, y), 1.5, fg);
                            }
                            x += 17.0;
                        }
                    }
                    BorderStyle::Double => {
                        ui.painter().line_segment([egui::Pos2::new(x0, y - 2.0), egui::Pos2::new(x1, y - 2.0)], Stroke::new(1.4_f32, fg));
                        ui.painter().line_segment([egui::Pos2::new(x0, y + 2.0), egui::Pos2::new(x1, y + 2.0)], Stroke::new(1.4_f32, fg));
                    }
                    BorderStyle::None => {
                        ui.painter().text(rect.center(), Align2::CENTER_CENTER, "None", FontId::proportional(10.5), fg);
                    }
                }
                if resp.on_hover_text(tip).clicked() {
                    *current = bs;
                    changed = true;
                }
            }
        });
    }
    changed
}

fn render_style_tab(app: &mut BohatDrawApp, ui: &mut egui::Ui) {
    if let Some(&nid) = app.bridge.selection.selected_nodes.first() {
        let mut changed = false;
        let mut trigger_img_upload = false;
        let mut clear_img = false;
        let mut toggle_draw_pad = false;
        let mut toggle_pad_fullscreen = false;
        let mut changed_3d: Option<(f32, f32)> = None;
        let is_drawing_this_pad = app.drawing_pad_node == Some(nid);
        let mut pen_style = app.sketch_pen_style;
        let mut pen_color = app.sketch_pen_color;
        let mut pen_width = app.sketch_pen_width;
        let mut eraser_mode = app.sketch_eraser_mode;
        let mut pressure_enabled = app.sketch_pressure_enabled;
        // Scenario Boundary controls in Inspector when a Scenario Boundary Section or any node inside one is selected
        let target_scope_sec = if app.bridge.scene.is_scenario_boundary(nid) {
            Some(nid)
        } else {
            app.bridge.scene.owner_scenario_scope_for_node(nid)
        };
        if let Some(scope_sec_id) = target_scope_sec {
            let sec_title = app
                .bridge
                .scene
                .get_node(scope_sec_id)
                .map(|n| n.title.clone())
                .unwrap_or_else(|| "Scenario Zone".to_string());
            let active_id = app
                .bridge
                .scene
                .scenario_scope(scope_sec_id)
                .and_then(|s| s.active_scenario_id.clone());
            let scenarios: Vec<(String, String)> = app
                .bridge
                .scene
                .scenario_scope(scope_sec_id)
                .map(|sc| sc.scenarios.iter().map(|s| (s.id.clone(), s.name.clone())).collect())
                .unwrap_or_default();
            let mut switch_to: Option<Option<String>> = None;
            let mut create_new: Option<bool> = None;
            let mut delete_id: Option<String> = None;
            let mut rename_target: Option<(String, String)> = None;
            let mut disable_boundary = false;
            let card_title = format!("Scenario — {sec_title}");
            inspector_card(ui, &card_title, |ui| {
                ui.horizontal_wrapped(|ui| {
                    ui.spacing_mut().item_spacing = Vec2::new(4.0, 4.0);
                    if ui.selectable_label(active_id.is_none(), "Base").clicked() && active_id.is_some() {
                        switch_to = Some(None);
                    }
                    for (sid, sname) in &scenarios {
                        let is_sel = active_id.as_deref() == Some(sid.as_str());
                        if ui.selectable_label(is_sel, sname).clicked() && !is_sel {
                            switch_to = Some(Some(sid.clone()));
                        }
                    }
                    if ui.small_button("+ New").clicked() {
                        create_new = Some(false);
                    }
                });
                if let Some(ref aid) = active_id {
                    if let Some((_, cur_name)) = scenarios.iter().find(|(id, _)| id == aid) {
                        ui.add_space(4.0);
                        ui.horizontal(|ui| {
                            let mut buf = cur_name.clone();
                            if ui.add(egui::TextEdit::singleline(&mut buf).desired_width(110.0)).changed() {
                                rename_target = Some((aid.clone(), buf));
                            }
                            if ui.small_button("Dup").on_hover_text("Duplicate active scenario").clicked() {
                                create_new = Some(true);
                            }
                            if ui.small_button("Del").on_hover_text("Delete active scenario").clicked() {
                                delete_id = Some(aid.clone());
                            }
                        });
                    }
                }
                if scope_sec_id == nid {
                    ui.add_space(4.0);
                    if ui.small_button("Disable Scenario Boundary").clicked() {
                        disable_boundary = true;
                    }
                }
            });
            if let Some((sid, new_name)) = rename_target {
                if let Some(scope) = app.bridge.scene.scenario_scope_mut(scope_sec_id) {
                    if let Some(sc) = scope.scenarios.iter_mut().find(|s| s.id == sid) {
                        sc.name = new_name;
                        app.mark_dirty();
                    }
                }
            }
            if let Some(target) = switch_to {
                app.bridge.scene.switch_scope_scenario(scope_sec_id, target.as_deref());
                app.mark_dirty();
            }
            if let Some(dup) = create_new {
                let n = app
                    .bridge
                    .scene
                    .scenario_scope(scope_sec_id)
                    .map(|s| s.scenarios.len())
                    .unwrap_or(0)
                    + 1;
                let name = if dup {
                    let bn = active_id
                        .as_deref()
                        .and_then(|aid| {
                            app.bridge
                                .scene
                                .scenario_scope(scope_sec_id)
                                .and_then(|sc| sc.scenarios.iter().find(|s| s.id == aid))
                        })
                        .map(|s| s.name.clone())
                        .unwrap_or_else(|| format!("Scenario {n}"));
                    format!("{bn} Copy")
                } else {
                    format!("Scenario {n}")
                };
                app.bridge.scene.create_scope_scenario(scope_sec_id, name, dup);
                app.mark_dirty();
            }
            if let Some(did) = delete_id {
                app.bridge.scene.delete_scope_scenario(scope_sec_id, &did);
                app.mark_dirty();
            }
            if disable_boundary {
                app.bridge.scene.disable_scenario_boundary(scope_sec_id);
                app.mark_dirty();
            }
        }
        if app.bridge.scene.is_node_overridden_in_scenario(nid) {
            let mut do_reset = false;
            egui::Frame::new()
                .fill(Color32::from_rgba_unmultiplied(124, 58, 237, 22))
                .stroke(Stroke::new(1.0_f32, Color32::from_rgb(124, 58, 237)))
                .corner_radius(6.0)
                .inner_margin(egui::Margin::symmetric(8, 5))
                .show(ui, |ui| {
                    ui.horizontal(|ui| {
                        ui.label(
                            RichText::new("Scenario Override")
                                .size(11.0)
                                .strong()
                                .color(Color32::from_rgb(124, 58, 237)),
                        );
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            if ui
                                .small_button("Reset to Base")
                                .on_hover_text("Restore this node's style, label, and simulation settings from Base")
                                .clicked()
                            {
                                do_reset = true;
                            }
                        });
                    });
                });
            ui.add_space(4.0);
            if do_reset {
                app.bridge.scene.reset_node_to_base(nid);
                app.mark_dirty();
            }
        }
        if let Some(node) = app.bridge.scene.get_node_mut(nid) {
            if matches!(node.shape, ShapeKind::SketchPad) {
                inspector_card(ui, "Sketch Pad", |ui| {
                    ui.horizontal(|ui| {
                        let btn_lbl = if is_drawing_this_pad {
                            "Exit Draw Mode (Esc)"
                        } else {
                            "Draw Inside Pad"
                        };
                        let btn = egui::Button::new(
                            egui::RichText::new(btn_lbl)
                                .size(11.5)
                                .strong()
                                .color(if is_drawing_this_pad {
                                    Color32::WHITE
                                } else {
                                    Color32::from_rgb(30, 64, 175)
                                }),
                        )
                        .fill(if is_drawing_this_pad {
                            Color32::from_rgb(37, 99, 235)
                        } else {
                            Color32::from_rgb(239, 246, 255)
                        });
                        if ui.add_sized([116.0, 26.0], btn).clicked() {
                            toggle_draw_pad = true;
                        }
                        if ui
                            .add_sized([54.0, 26.0], egui::Button::new("Full"))
                            .on_hover_text("Open Sketch Pad in Fullscreen")
                            .clicked()
                        {
                            toggle_pad_fullscreen = true;
                        }
                        if ui
                            .selectable_label(eraser_mode, "Eraser")
                            .on_hover_text("Drag over strokes to erase")
                            .clicked()
                        {
                            eraser_mode = !eraser_mode;
                            if eraser_mode && !is_drawing_this_pad {
                                toggle_draw_pad = true;
                            }
                        }
                    });
                    ui.add_space(4.0);
                    ui.label(egui::RichText::new("Pen Style").size(10.5).color(Color32::from_rgb(100, 116, 139)));
                    ui.horizontal_wrapped(|ui| {
                        ui.spacing_mut().item_spacing = egui::vec2(4.0, 4.0);
                        for &style in rustflow_core::PenStyle::ALL {
                            let active = !eraser_mode && pen_style == style;
                            if ui.selectable_label(active, style.label()).clicked() {
                                pen_style = style;
                                eraser_mode = false;
                            }
                        }
                    });
                    ui.add_space(4.0);
                    ui.horizontal(|ui| {
                        ui.label("Ink");
                        let mut c = to_color32(pen_color);
                        if ui.color_edit_button_srgba(&mut c).changed() {
                            pen_color = from_color32(c);
                            eraser_mode = false;
                        }
                        ui.add_space(6.0);
                        ui.label("Size");
                        ui.add(egui::Slider::new(&mut pen_width, 1.0..=24.0).show_value(true));
                    });
                    ui.horizontal(|ui| {
                        ui.checkbox(&mut pressure_enabled, "Pressure sensitivity")
                            .on_hover_text("Uses real stylus pressure (S Pen / Apple Pencil / Wacom) or speed-based pressure with mouse/touch");
                    });
                    ui.add_space(4.0);
                    ui.horizontal(|ui| {
                        ui.label(
                            egui::RichText::new(format!("{} strokes", node.sketch_strokes.len()))
                                .size(10.5)
                                .color(Color32::from_rgb(100, 116, 139)),
                        );
                        if !node.sketch_strokes.is_empty()
                            && ui.small_button("Undo Stroke").clicked()
                        {
                            node.sketch_strokes.pop();
                            changed = true;
                        }
                        if !node.sketch_strokes.is_empty()
                            && ui.small_button("Clear").clicked()
                        {
                            node.sketch_strokes.clear();
                            changed = true;
                        }
                    });
                });
            }
            if matches!(node.shape, ShapeKind::ImageNode) {
                inspector_card(ui, "Image", |ui| {
                    ui.horizontal(|ui| {
                        if ui.add_sized([120.0, 26.0], egui::Button::new("Upload Image...")).clicked() {
                            trigger_img_upload = true;
                        }
                        if node.image_data.is_some()
                            && ui.add_sized([68.0, 26.0], egui::Button::new("Clear")).clicked()
                        {
                            node.image_data = None;
                            clear_img = true;
                            changed = true;
                        }
                    });
                });
            }

            inspector_card(ui, "Style Presets & Colors", |ui| {
                if render_node_style_presets(ui, node) {
                    changed = true;
                }
                ui.add_space(5.0);
                if let Some(sw) = render_color_swatches(ui) {
                    if ui.input(|i| i.modifiers.shift) {
                        node.style.stroke = from_color32(sw);
                    } else {
                        node.style.fill = from_color32(sw);
                    }
                    changed = true;
                }
                ui.add_space(4.0);
                ui.horizontal(|ui| {
                    ui.label("Fill");
                    let mut c = to_color32(node.style.fill);
                    if ui.color_edit_button_srgba(&mut c).changed() {
                        node.style.fill = from_color32(c);
                        changed = true;
                    }
                    ui.add_space(10.0);
                    ui.label("Stroke");
                    let mut s = to_color32(node.style.stroke);
                    if ui.color_edit_button_srgba(&mut s).changed() {
                        node.style.stroke = from_color32(s);
                        changed = true;
                    }
                });
            });

            inspector_card(ui, "Border & Shape", |ui| {
                if render_border_style_grid(ui, &mut node.style.border_style) {
                    changed = true;
                }
                ui.add_space(4.0);
                if ui.add(egui::Slider::new(&mut node.style.stroke_width, 0.5..=8.0).text("Width")).changed() {
                    changed = true;
                }
                if ui.add(egui::Slider::new(&mut node.style.corner_radius, 0.0..=28.0).text("Radius")).changed() {
                    changed = true;
                }
                if ui.add(egui::Slider::new(&mut node.style.opacity, 0.1..=1.0).text("Opacity")).changed() {
                    changed = true;
                }
                if ui.checkbox(&mut node.style.border_anim, "Animated Border").changed() {
                    changed = true;
                }
            });

            if !node.is_section && !matches!(node.shape, ShapeKind::Section | ShapeKind::TextBox) {
                inspector_card(ui, "Instances / Replicas", |ui| {
                    ui.horizontal(|ui| {
                        if ui.small_button("-").clicked() && node.instance_count > 1 {
                            node.instance_count -= 1;
                            changed = true;
                        }
                        let mut cnt = node.instance_count.clamp(1, 99);
                        if ui
                            .add(egui::DragValue::new(&mut cnt).range(1..=99).prefix("x"))
                            .changed()
                        {
                            node.instance_count = cnt;
                            changed = true;
                        }
                        if ui.small_button("+").clicked() && node.instance_count < 99 {
                            node.instance_count += 1;
                            changed = true;
                        }
                        ui.separator();
                        for preset in [1u16, 2, 3, 5] {
                            let lbl = format!("x{preset}");
                            if ui
                                .selectable_label(node.instance_count == preset, lbl)
                                .clicked()
                            {
                                node.instance_count = preset;
                                changed = true;
                            }
                        }
                    });
                });
            }

            inspector_card(ui, "Connect Points / Side", |ui| {
                let gap = ui.spacing().item_spacing.x;
                let bw = ((ui.available_width() - gap * 4.0) / 5.0).floor().max(32.0);
                ui.horizontal(|ui| {
                    for (tip, val) in [
                        ("Auto ports", PortDensity::Auto),
                        ("1 port per side", PortDensity::Fixed(1)),
                        ("3 ports per side", PortDensity::Fixed(3)),
                        ("5 ports per side", PortDensity::Fixed(5)),
                        ("7 ports per side", PortDensity::Fixed(7)),
                    ] {
                        if visual_port_density_tile(ui, node.port_density == val, val, tip, bw).clicked() {
                            node.port_density = val;
                            node.rebuild_ports();
                            changed = true;
                        }
                    }
                });
            });

            inspector_card(ui, "3D Transform", |ui| {
                let mut t3d_changed = false;
                if ui
                    .add(
                        egui::Slider::new(&mut node.style.elevation_z, 0.0..=240.0)
                            .text("Elevation Z"),
                    )
                    .changed()
                {
                    t3d_changed = true;
                }
                let gap = ui.spacing().item_spacing.x;
                let bw = ((ui.available_width() - gap * 2.0) / 3.0).floor().max(56.0);
                ui.horizontal(|ui| {
                    for (lbl, z_val) in [
                        ("Ground (0)", 0.0_f32),
                        ("Tier 1 (60)", 60.0_f32),
                        ("Tier 2 (120)", 120.0_f32),
                    ] {
                        let active = (node.style.elevation_z - z_val).abs() < 0.5;
                        if seg_btn(ui, active, lbl, bw).clicked() {
                            node.style.elevation_z = z_val;
                            t3d_changed = true;
                        }
                    }
                });
                ui.add_space(4.0);
                if ui
                    .add(
                        egui::Slider::new(&mut node.style.height_3d, 0.0..=120.0)
                            .text("3D Height"),
                    )
                    .on_hover_text("0 = Automatic height based on shape")
                    .changed()
                {
                    t3d_changed = true;
                }
                if t3d_changed {
                    changed = true;
                    changed_3d = Some((node.style.elevation_z, node.style.height_3d));
                }
            });
        }
        if let Some((ez, h3d)) = changed_3d {
            let sel: Vec<_> = app.bridge.selection.selected_nodes.clone();
            for other_id in sel {
                if other_id != nid {
                    if let Some(n) = app.bridge.scene.get_node_mut(other_id) {
                        n.style.elevation_z = ez;
                        n.style.height_3d = h3d;
                    }
                }
            }
        }
        app.sketch_pen_style = pen_style;
        app.sketch_pen_color = pen_color;
        app.sketch_pen_width = pen_width;
        app.sketch_eraser_mode = eraser_mode;
        app.sketch_pressure_enabled = pressure_enabled;
        if toggle_pad_fullscreen {
            app.drawing_pad_node = Some(nid);
            app.sketch_pad_fullscreen = !app.sketch_pad_fullscreen;
            app.active_sketch_stroke = None;
            app.active_sketch_pressures = None;
            app.sketch_eraser_snapshot_pushed = false;
            app.editing_node = None;
        }
        if toggle_draw_pad {
            if app.drawing_pad_node == Some(nid) {
                app.sketch_pad_fullscreen = false;
                app.drawing_pad_node = None;
                app.active_sketch_stroke = None;
                app.active_sketch_pressures = None;
                app.sketch_eraser_snapshot_pushed = false;
            } else {
                app.drawing_pad_node = Some(nid);
                app.active_sketch_stroke = None;
                app.active_sketch_pressures = None;
                app.sketch_eraser_snapshot_pushed = false;
                app.editing_node = None;
            }
        }
        if clear_img {
            app.image_textures.remove(&nid);
        }
        if trigger_img_upload {
            let ctx = ui.ctx().clone();
            app.trigger_image_upload(Some(nid), &ctx);
        }
        if changed {
            app.broadcast_scene_snapshot();
        }
        ui.add_space(4.0);
        let mut flow_changed = false;
        let mut reset_flow_counter = false;
        let buffered_now = app.linked_flow.counters.get(&nid).copied().unwrap_or(0);
        let load_now = app.capacity_sim.nodes.get(&nid).copied();
        if let Some(node) = app.bridge.scene.get_node_mut(nid) {
            inspector_card(ui, "Linked Flow & Capacity", |ui| {
                let u_lbl = node.flow_rule.flow_unit.label();
                let gap = ui.spacing().item_spacing.x;
                let has_any = node.flow_rule.emit_tps > 0.0 || node.flow_rule.capacity_tps > 0.0;
                let cols = if has_any { 3.0 } else { 2.0 };
                let bw = ((ui.available_width() - gap * (cols - 1.0)) / cols).floor().max(54.0);
                ui.horizontal(|ui| {
                    if visual_flow_tile(
                        ui,
                        node.flow_rule.emit_tps > 0.0,
                        FlowTileIcon::Source,
                        "Source",
                        &format!("Emit 100 {u_lbl} traffic from this symbol"),
                        Color32::from_rgb(29, 78, 216),
                        bw,
                    )
                    .clicked()
                    {
                        node.flow_rule.emit_tps = if node.flow_rule.emit_tps > 0.0 { 0.0 } else { 100.0 };
                        flow_changed = true;
                    }
                    if visual_flow_tile(
                        ui,
                        node.flow_rule.capacity_tps > 0.0,
                        FlowTileIcon::Capacity,
                        "Cap 50",
                        &format!("Set symbol max capacity to 50 {u_lbl}"),
                        Color32::from_rgb(5, 150, 105),
                        bw,
                    )
                    .clicked()
                    {
                        if node.flow_rule.capacity_tps > 0.0 {
                            node.flow_rule.capacity_tps = 0.0;
                        } else {
                            node.flow_rule.capacity_tps = 50.0;
                            node.flow_rule.redirect_overflow = true;
                        }
                        flow_changed = true;
                    }
                    if has_any
                        && visual_flow_tile(
                            ui,
                            false,
                            FlowTileIcon::Clear,
                            "Off",
                            "Clear emit & capacity values",
                            Color32::from_rgb(100, 116, 139),
                            bw,
                        )
                        .clicked()
                    {
                        node.flow_rule.emit_tps = 0.0;
                        node.flow_rule.capacity_tps = 0.0;
                        flow_changed = true;
                    }
                });
                ui.add_space(4.0);
                ui.horizontal(|ui| {
                    ui.label("Unit");
                    egui::ComboBox::from_id_salt(("node_flow_unit", nid))
                        .width(82.0)
                        .selected_text(u_lbl)
                        .show_ui(ui, |ui| {
                            for u in rustflow_core::FlowUnit::ALL {
                                flow_changed |= ui
                                    .selectable_value(&mut node.flow_rule.flow_unit, u, u.label())
                                    .changed();
                            }
                        });
                    ui.add_space(4.0);
                    ui.label("Emit");
                    flow_changed |= ui
                        .add(
                            egui::DragValue::new(&mut node.flow_rule.emit_tps)
                                .range(0.0..=100_000_000.0)
                                .speed(2.0),
                        )
                        .on_hover_text("Traffic generated by this symbol")
                        .changed();
                });
                ui.horizontal(|ui| {
                    ui.label("Cap");
                    flow_changed |= ui
                        .add(
                            egui::DragValue::new(&mut node.flow_rule.capacity_tps)
                                .range(0.0..=100_000_000.0)
                                .speed(2.0),
                        )
                        .on_hover_text("Max capacity per instance (0 = unlimited). Scales with Instances.")
                        .changed();
                    if node.flow_rule.capacity_tps > 0.0 {
                        let rw = (ui.available_width()).max(90.0);
                        if visual_flow_tile(
                            ui,
                            node.flow_rule.redirect_overflow,
                            FlowTileIcon::Redirect,
                            "Redirect",
                            "Redirect excess overflow traffic to connected sibling/downstream nodes",
                            Color32::from_rgb(217, 119, 6),
                            rw,
                        )
                        .clicked()
                        {
                            node.flow_rule.redirect_overflow = !node.flow_rule.redirect_overflow;
                            flow_changed = true;
                        }
                    }
                });
                if node.flow_rule.capacity_tps > 0.0 && node.instance_count > 1 {
                    ui.label(
                        RichText::new(format!(
                            "Total capacity: {:.0} {u_lbl} (x{} instances)",
                            node.flow_rule.capacity_tps * node.instance_count as f32,
                            node.instance_count
                        ))
                        .small()
                        .color(Color32::from_rgb(15, 118, 110)),
                    );
                }
                ui.add_space(3.0);
                ui.horizontal(|ui| {
                    ui.label("Latency");
                    flow_changed |= ui
                        .add(
                            egui::DragValue::new(&mut node.flow_rule.latency_ms)
                                .range(0.0..=60_000.0)
                                .speed(1.0)
                                .suffix(" ms"),
                        )
                        .on_hover_text("Symbol processing / response time in milliseconds (degrades automatically when overloaded)")
                        .changed();
                    for (lbl, v) in [("10", 10.0_f32), ("50", 50.0_f32), ("200", 200.0_f32)] {
                        let active = (node.flow_rule.latency_ms - v).abs() < 0.5;
                        if ui.selectable_label(active, lbl).clicked() {
                            node.flow_rule.latency_ms = if active { 0.0 } else { v };
                            flow_changed = true;
                        }
                    }
                });
                if let Some(st) = load_now {
                    let su = st.unit.label();
                    if st.incoming_tps > 0.1 || st.effective_capacity > 0.1 {
                        ui.add_space(3.0);
                        let (frac, lbl, col) = if st.overloaded {
                            let handled = st.incoming_tps.min(st.effective_capacity);
                            (
                                1.0,
                                format!(
                                    "{:.0}/{:.0} {su} (Full - Slow)",
                                    handled, st.effective_capacity
                                ),
                                Color32::from_rgb(220, 38, 38),
                            )
                        } else if st.redirected_tps > 0.1 {
                            (
                                1.0,
                                format!(
                                    "{:.0}/{:.0} {su} (+{:.0} redirect)",
                                    (st.incoming_tps - st.redirected_tps).max(0.0),
                                    st.effective_capacity,
                                    st.redirected_tps
                                ),
                                Color32::from_rgb(217, 119, 6),
                            )
                        } else if st.effective_capacity > 0.1 {
                            let pct = (st.incoming_tps / st.effective_capacity).clamp(0.0, 1.0);
                            let free = (st.effective_capacity - st.incoming_tps).max(0.0);
                            (
                                pct,
                                format!(
                                    "{:.0}/{:.0} {su} ({:.0} free)",
                                    st.incoming_tps,
                                    st.effective_capacity,
                                    free
                                ),
                                if st.warning {
                                    Color32::from_rgb(217, 119, 6)
                                } else {
                                    Color32::from_rgb(16, 185, 129)
                                },
                            )
                        } else {
                            (
                                0.5,
                                format!("{:.0} {su}", st.incoming_tps),
                                Color32::from_rgb(37, 99, 235),
                            )
                        };
                        draw_visual_meter_bar(ui, frac, &lbl, col);
                    }
                    if st.effective_latency_ms > 0.1 || st.e2e_latency_ms > 0.1 {
                        ui.add_space(3.0);
                        let lat_col = if st.e2e_latency_ms >= 300.0 {
                            Color32::from_rgb(220, 38, 38)
                        } else if st.e2e_latency_ms >= 100.0 {
                            Color32::from_rgb(217, 119, 6)
                        } else {
                            Color32::from_rgb(16, 185, 129)
                        };
                        let self_txt = if st.base_latency_ms > 0.1 && (st.effective_latency_ms - st.base_latency_ms).abs() > 0.5 {
                            format!("Self {:.0}->{:.0}ms", st.base_latency_ms, st.effective_latency_ms)
                        } else {
                            format!("Self {:.0}ms", st.effective_latency_ms)
                        };
                        let lat_lbl = if st.e2e_latency_ms > st.effective_latency_ms + 0.5 {
                            format!("{self_txt}  |  E2E {:.0}ms", st.e2e_latency_ms)
                        } else {
                            format!("{self_txt}  (E2E {:.0}ms)", st.e2e_latency_ms)
                        };
                        let frac = (st.e2e_latency_ms / 400.0).clamp(0.08, 1.0);
                        draw_visual_meter_bar(ui, frac, &lat_lbl, lat_col);
                    }
                }
                ui.add_space(6.0);
                ui.separator();
                ui.add_space(2.0);
                if ui
                    .checkbox(&mut node.flow_rule.enabled, "Enable Linked Flow (IN -> OUT)")
                    .on_hover_text("Opt-in: incoming animated edges feed this node and trigger outgoing edges based on IN/OUT ratio & hit effects")
                    .changed()
                {
                    flow_changed = true;
                }
                if node.flow_rule.enabled {
                    ui.add_space(3.0);
                    let gap = ui.spacing().item_spacing.x;
                    let bw2 = ((ui.available_width() - gap) / 2.0).floor().max(64.0);
                    let flow_accent = Color32::from_rgb(29, 78, 216);
                    let is_batch = node.flow_rule.in_count == 10 && node.flow_rule.out_count == 1;
                    let is_fanout = node.flow_rule.in_count == 1
                        && node.flow_rule.out_count == 1
                        && node.flow_rule.dispatch == rustflow_core::FlowDispatchMode::Broadcast;
                    let is_lb = node.flow_rule.in_count == 1
                        && node.flow_rule.out_count == 1
                        && node.flow_rule.dispatch == rustflow_core::FlowDispatchMode::RoundRobin;
                    let is_burst = node.flow_rule.in_count == 1 && node.flow_rule.out_count == 3;
                    ui.horizontal(|ui| {
                        if visual_flow_tile(ui, is_batch, FlowTileIcon::Batch, "10->1 Batch", "Collect 10 incoming packets, emit 1 fast outgoing packet", flow_accent, bw2).clicked() {
                            node.flow_rule.in_count = 10;
                            node.flow_rule.out_count = 1;
                            node.flow_rule.dispatch = rustflow_core::FlowDispatchMode::Broadcast;
                            node.flow_rule.sync_speed = false;
                            node.flow_rule.out_speed_multiplier = 2.0;
                            flow_changed = true;
                        }
                        if visual_flow_tile(ui, is_fanout, FlowTileIcon::FanOut, "1->Many", "Fan out every incoming packet to all outgoing edges", flow_accent, bw2).clicked() {
                            node.flow_rule.in_count = 1;
                            node.flow_rule.out_count = 1;
                            node.flow_rule.dispatch = rustflow_core::FlowDispatchMode::Broadcast;
                            node.flow_rule.sync_speed = true;
                            node.flow_rule.out_speed_multiplier = 1.0;
                            flow_changed = true;
                        }
                    });
                    ui.horizontal(|ui| {
                        if visual_flow_tile(ui, is_lb, FlowTileIcon::RoundRobin, "Balance", "Round-robin across outgoing edges", Color32::from_rgb(15, 118, 110), bw2).clicked() {
                            node.flow_rule.in_count = 1;
                            node.flow_rule.out_count = 1;
                            node.flow_rule.dispatch = rustflow_core::FlowDispatchMode::RoundRobin;
                            node.flow_rule.sync_speed = true;
                            node.flow_rule.out_speed_multiplier = 1.0;
                            flow_changed = true;
                        }
                        if visual_flow_tile(ui, is_burst, FlowTileIcon::Burst, "1->3 Burst", "Emit 3 fast packets for each incoming packet", Color32::from_rgb(124, 58, 237), bw2).clicked() {
                            node.flow_rule.in_count = 1;
                            node.flow_rule.out_count = 3;
                            node.flow_rule.dispatch = rustflow_core::FlowDispatchMode::Broadcast;
                            node.flow_rule.sync_speed = false;
                            node.flow_rule.out_speed_multiplier = 1.5;
                            flow_changed = true;
                        }
                    });
                    ui.add_space(4.0);
                    ui.horizontal(|ui| {
                        ui.label("IN");
                        flow_changed |= ui
                            .add(
                                egui::DragValue::new(&mut node.flow_rule.in_count)
                                    .range(1..=100)
                                    .speed(0.2),
                            )
                            .changed();
                        ui.label("-> OUT");
                        flow_changed |= ui
                            .add(
                                egui::DragValue::new(&mut node.flow_rule.out_count)
                                    .range(1..=20)
                                    .speed(0.2),
                            )
                            .changed();
                    });
                    ui.horizontal(|ui| {
                        if visual_flow_tile(
                            ui,
                            node.flow_rule.dispatch == rustflow_core::FlowDispatchMode::Broadcast,
                            FlowTileIcon::FanOut,
                            "Broadcast",
                            "Send to all outgoing edges simultaneously",
                            flow_accent,
                            bw2,
                        )
                        .clicked()
                        {
                            node.flow_rule.dispatch = rustflow_core::FlowDispatchMode::Broadcast;
                            flow_changed = true;
                        }
                        if visual_flow_tile(
                            ui,
                            node.flow_rule.dispatch == rustflow_core::FlowDispatchMode::RoundRobin,
                            FlowTileIcon::RoundRobin,
                            "Round-Robin",
                            "Cycle outgoing edges one-by-one",
                            Color32::from_rgb(15, 118, 110),
                            bw2,
                        )
                        .clicked()
                        {
                            node.flow_rule.dispatch = rustflow_core::FlowDispatchMode::RoundRobin;
                            flow_changed = true;
                        }
                    });
                    flow_changed |= ui
                        .checkbox(&mut node.flow_rule.sync_speed, "Sync Speed with Incoming")
                        .on_hover_text("Match outgoing packet speed to the incoming edge speed")
                        .changed();
                    ui.horizontal(|ui| {
                        ui.label("Out Speed x");
                        flow_changed |= ui
                            .add(
                                egui::Slider::new(&mut node.flow_rule.out_speed_multiplier, 0.2..=4.0)
                                    .step_by(0.1),
                            )
                            .changed();
                    });
                    ui.horizontal(|ui| {
                        let need = node.flow_rule.in_count.max(1);
                        let frac = (buffered_now as f32 / need as f32).clamp(0.0, 1.0);
                        ui.allocate_ui(Vec2::new((ui.available_width() - 50.0).max(90.0), 18.0), |ui| {
                            draw_visual_meter_bar(
                                ui,
                                frac,
                                &format!("Buffer {buffered_now}/{need}"),
                                Color32::from_rgb(16, 185, 129),
                            );
                        });
                        if ui.small_button("Reset").clicked() {
                            reset_flow_counter = true;
                        }
                    });
                }
            });
        }
        if reset_flow_counter {
            app.linked_flow.counters.remove(&nid);
            app.linked_flow.rr_cursor.remove(&nid);
        }
        if flow_changed {
            app.broadcast_scene_snapshot();
        }
        ui.add_space(4.0);
        ui.separator();
        ui.label(RichText::new("CUSTOM SYMBOL & IMAGE").size(9.5).strong().color(Color32::from_rgb(95, 104, 122)));
        let sel_count = app.bridge.selection.selected_nodes.len();
        let sym_btn_lbl = if sel_count > 1 {
            format!("Create Symbol from {sel_count} Shapes")
        } else {
            "Edit / Save as Custom Symbol".to_string()
        };
        if ui
            .add(
                egui::Button::new(RichText::new(sym_btn_lbl).size(11.0).color(Color32::WHITE))
                    .fill(Color32::from_rgb(0, 0, 128)),
            )
            .on_hover_text("Edit layers, image, and 2D/2.5D/3D depth in Symbol Studio and persist to Google Drive")
            .clicked()
        {
            app.open_symbol_studio_from_selection(ui.ctx());
        }
        if ui
            .small_button("Upload / Replace Image on Node")
            .on_hover_text("Attach or replace a PNG/JPG/WebP image on this node")
            .clicked()
        {
            app.trigger_image_upload(Some(nid), ui.ctx());
        }
    } else if let Some(&eid) = app.bridge.selection.selected_edges.first() {
        let mut changed = false;
        if app.bridge.scene.is_edge_overridden_in_scenario(eid) {
            let mut do_reset = false;
            egui::Frame::new()
                .fill(Color32::from_rgba_unmultiplied(124, 58, 237, 22))
                .stroke(Stroke::new(1.0_f32, Color32::from_rgb(124, 58, 237)))
                .corner_radius(6.0)
                .inner_margin(egui::Margin::symmetric(8, 5))
                .show(ui, |ui| {
                    ui.horizontal(|ui| {
                        ui.label(
                            RichText::new("Scenario Override")
                                .size(11.0)
                                .strong()
                                .color(Color32::from_rgb(124, 58, 237)),
                        );
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            if ui
                                .small_button("Reset to Base")
                                .on_hover_text("Restore this edge's style, label, animation, and latency from Base")
                                .clicked()
                            {
                                do_reset = true;
                            }
                        });
                    });
                });
            ui.add_space(4.0);
            if do_reset {
                app.bridge.scene.reset_edge_to_base(eid);
                app.mark_dirty();
            }
        }
        if let Some(edge) = app.bridge.scene.get_edge_mut(eid) {
            inspector_card(ui, "Line & Color", |ui| {
                if let Some(sw) = render_color_swatches(ui) {
                    edge.stroke = from_color32(sw);
                    changed = true;
                }
                ui.add_space(4.0);
                ui.horizontal(|ui| {
                    ui.label("Color");
                    let mut c = to_color32(edge.stroke);
                    if ui.color_edit_button_srgba(&mut c).changed() {
                        edge.stroke = from_color32(c);
                        changed = true;
                    }
                });
                if ui.add(egui::Slider::new(&mut edge.stroke_width, 1.0..=6.0).text("Width")).changed() {
                    changed = true;
                }
                ui.add_space(4.0);
                if render_edge_line_style_row(ui, &mut edge.line_style) {
                    changed = true;
                }
            });

            inspector_card(ui, "Routing", |ui| {
                let gap = ui.spacing().item_spacing.x;
                let bw = ((ui.available_width() - gap * 3.0) / 4.0).floor().max(40.0);
                ui.horizontal(|ui| {
                    for (kind, tip) in [
                        (EdgeKind::Bezier, "Bezier curve"),
                        (EdgeKind::SmoothStep, "Smooth rounded elbow"),
                        (EdgeKind::Orthogonal, "90-degree orthogonal"),
                        (EdgeKind::Straight, "Straight line"),
                    ] {
                        if visual_route_tile(ui, edge.kind == kind, kind, tip, bw).clicked() {
                            edge.kind = kind;
                            changed = true;
                        }
                    }
                });
                ui.add_space(4.0);
                if !edge.waypoints.is_empty() {
                    ui.horizontal(|ui| {
                        ui.label(
                            RichText::new(format!("Manual ({} pt)", edge.waypoints.len()))
                                .small()
                                .strong()
                                .color(Color32::from_rgb(0, 0, 140)),
                        );
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            if ui.small_button("Reset Auto").clicked() {
                                edge.waypoints.clear();
                                changed = true;
                            }
                        });
                    });
                }
            });

            inspector_card(ui, "Arrowhead", |ui| {
                let gap = ui.spacing().item_spacing.x;
                let bw = ((ui.available_width() - gap * 4.0) / 5.0).floor().max(32.0);
                ui.horizontal(|ui| {
                    for (tip, arr) in [
                        ("One-way arrow", EdgeArrowStyle::OneWay),
                        ("Two-way arrow", EdgeArrowStyle::TwoWay),
                        ("No arrowhead", EdgeArrowStyle::None),
                        ("Open chevron", EdgeArrowStyle::Open),
                        ("Diamond head", EdgeArrowStyle::Diamond),
                    ] {
                        if visual_arrow_tile(ui, edge.arrow == arr, arr, tip, bw).clicked() {
                            edge.arrow = arr;
                            changed = true;
                        }
                    }
                });
            });

            inspector_card(ui, "Network Latency", |ui| {
                ui.horizontal(|ui| {
                    ui.label("Wire");
                    changed |= ui
                        .add(
                            egui::DragValue::new(&mut edge.latency_ms)
                                .range(0.0..=60_000.0)
                                .speed(1.0)
                                .suffix(" ms"),
                        )
                        .on_hover_text("Network / hop latency added by this link to End-to-End response time")
                        .changed();
                    for (lbl, v) in [("5ms", 5.0_f32), ("25ms", 25.0_f32), ("100ms", 100.0_f32)] {
                        let active = (edge.latency_ms - v).abs() < 0.5;
                        if ui.selectable_label(active, lbl).clicked() {
                            edge.latency_ms = if active { 0.0 } else { v };
                            changed = true;
                        }
                    }
                });
            });

            let admin_cfg = &app.admin_config;
            inspector_card(ui, "Flow Animation", |ui| {
                let gap = ui.spacing().item_spacing.x;
                let full_w = ui.available_width().floor().max(120.0);
                let bw2 = ((full_w - gap) / 2.0).floor().max(64.0);
                let flow_accent = Color32::from_rgb(29, 78, 216);
                let err_accent = Color32::from_rgb(220, 38, 38);
                let warn_accent = Color32::from_rgb(217, 119, 6);
                let muted_accent = Color32::from_rgb(71, 85, 105);

                let is_none = matches!(edge.animation, EdgeAnimation::None);
                let is_ants = matches!(edge.animation, EdgeAnimation::MarchingAnts { .. });
                let is_pulse = matches!(edge.animation, EdgeAnimation::PulseParticles { .. });
                let is_packets = matches!(edge.animation, EdgeAnimation::DataPackets { .. });
                let is_beam = matches!(edge.animation, EdgeAnimation::NeonBeam { .. });
                let is_error = matches!(edge.animation, EdgeAnimation::ErrorPacket { .. });
                let is_issue = matches!(edge.animation, EdgeAnimation::WarningIssue { .. });

                if anim_tile(
                    ui,
                    is_none,
                    "Static (No Flow)",
                    "Plain static connector with no flow animation",
                    AnimPreviewKind::Static,
                    muted_accent,
                    full_w,
                )
                .clicked()
                {
                    edge.animation = EdgeAnimation::None;
                    changed = true;
                }

                let data_flow_tiles: Vec<(&str, bool, &str, &str, AnimPreviewKind)> = [
                    (
                        "marching_ants",
                        is_ants,
                        "Ants",
                        "Classic marching dashed line flow",
                        AnimPreviewKind::Ants,
                    ),
                    (
                        "pulse_particles",
                        is_pulse,
                        "Pulse",
                        "Glowing particles flowing along the line",
                        AnimPreviewKind::Pulse,
                    ),
                    (
                        "data_packets",
                        is_packets,
                        "Packets",
                        "Segmented data packets with bright tips",
                        AnimPreviewKind::Packets,
                    ),
                    (
                        "neon_beam",
                        is_beam,
                        "Neon Beam",
                        "High-speed glowing laser beam streak",
                        AnimPreviewKind::NeonBeam,
                    ),
                ]
                .into_iter()
                .filter(|&(key, ..)| !is_edge_anim_disabled(admin_cfg, key))
                .collect();

                if !data_flow_tiles.is_empty() {
                    ui.add_space(4.0);
                    ui.label(
                        RichText::new("DATA FLOW")
                            .size(9.5)
                            .strong()
                            .color(Color32::from_rgb(95, 104, 122)),
                    );
                    for chunk in data_flow_tiles.chunks(2) {
                        ui.horizontal(|ui| {
                            for &(key, active, lbl, tip, prev) in chunk {
                                if anim_tile(ui, active, lbl, tip, prev, flow_accent, bw2).clicked() {
                                    edge.animation = match key {
                                        "marching_ants" => EdgeAnimation::MarchingAnts {
                                            speed: 45.0,
                                            dash_length: 8.0,
                                            gap_length: 5.0,
                                            reverse: false,
                                        },
                                        "pulse_particles" => EdgeAnimation::PulseParticles {
                                            speed: 65.0,
                                            particle_count: 3,
                                            radius: 4.0,
                                            color: edge.stroke,
                                        },
                                        "data_packets" => EdgeAnimation::DataPackets {
                                            speed: 58.0,
                                            packet_count: 3,
                                            color: edge.stroke,
                                        },
                                        _ => EdgeAnimation::NeonBeam {
                                            speed: 78.0,
                                            beam_length: 0.22,
                                            color: edge.stroke,
                                        },
                                    };
                                    changed = true;
                                }
                            }
                        });
                    }
                }

                let alert_tiles: Vec<(&str, bool, &str, &str, AnimPreviewKind, Color32)> = [
                    (
                        "error",
                        is_error,
                        "Error",
                        "Static broken red line + auto-enables Error badge on target",
                        AnimPreviewKind::Error,
                        err_accent,
                    ),
                    (
                        "issue",
                        is_issue,
                        "Issue",
                        "Stuttered amber warning flow + auto-enables Issue badge on target",
                        AnimPreviewKind::Issue,
                        warn_accent,
                    ),
                ]
                .into_iter()
                .filter(|&(key, ..)| !is_edge_anim_disabled(admin_cfg, key))
                .collect();

                if !alert_tiles.is_empty() {
                    ui.add_space(4.0);
                    ui.label(
                        RichText::new("STATUS / ALERT")
                            .size(9.5)
                            .strong()
                            .color(Color32::from_rgb(95, 104, 122)),
                    );
                    ui.horizontal(|ui| {
                        for &(key, active, lbl, tip, prev, acc) in &alert_tiles {
                            if anim_tile(ui, active, lbl, tip, prev, acc, bw2).clicked() {
                                if key == "error" {
                                    edge.animation = EdgeAnimation::ErrorPacket {
                                        speed: 55.0,
                                        packet_count: 3,
                                    };
                                    if !is_hit_anim_disabled(admin_cfg, "error_shake") {
                                        edge.hit_effect = rustflow_core::NodeHitEffect::ErrorShake;
                                    }
                                } else {
                                    edge.animation = EdgeAnimation::WarningIssue {
                                        speed: 42.0,
                                        packet_count: 2,
                                    };
                                    if !is_hit_anim_disabled(admin_cfg, "warning_alert") {
                                        edge.hit_effect = rustflow_core::NodeHitEffect::WarningAlert;
                                    }
                                }
                                changed = true;
                            }
                        }
                    });
                }

                let custom_presets: Vec<&AdminCustomAnimation> = admin_cfg
                    .custom_edge_animations
                    .iter()
                    .filter(|a| a.enabled)
                    .collect();
                if !custom_presets.is_empty() {
                    ui.add_space(4.0);
                    ui.label(
                        RichText::new("CUSTOM PRESETS")
                            .size(9.5)
                            .strong()
                            .color(Color32::from_rgb(95, 104, 122)),
                    );
                    for chunk in custom_presets.chunks(2) {
                        ui.horizontal(|ui| {
                            for preset in chunk {
                                let acc =
                                    parse_hex_color32(&preset.color_hex).unwrap_or(flow_accent);
                                let prev = custom_anim_preview_kind(&preset.kind);
                                let active =
                                    edge_matches_custom_preset(&edge.animation, preset, edge.stroke);
                                let tip = format!(
                                    "{} ({}, {:.1}x speed, {} items)",
                                    preset.name, preset.kind, preset.speed, preset.count
                                );
                                if anim_tile(ui, active, &preset.name, &tip, prev, acc, bw2)
                                    .clicked()
                                {
                                    edge.animation =
                                        custom_animation_to_edge_animation(preset, edge.stroke);
                                    if preset.kind == "error"
                                        && !is_hit_anim_disabled(admin_cfg, "error_shake")
                                    {
                                        edge.hit_effect = rustflow_core::NodeHitEffect::ErrorShake;
                                    } else if preset.kind == "issue"
                                        && !is_hit_anim_disabled(admin_cfg, "warning_alert")
                                    {
                                        edge.hit_effect =
                                            rustflow_core::NodeHitEffect::WarningAlert;
                                    }
                                    changed = true;
                                }
                            }
                        });
                    }
                }

                // Inline live tuning controls for the active animation
                match &mut edge.animation {
                    EdgeAnimation::None => {}
                    EdgeAnimation::MarchingAnts { speed, reverse, .. } => {
                        ui.add_space(4.0);
                        ui.separator();
                        if ui.add(egui::Slider::new(speed, 15.0..=120.0).text("Speed")).changed() {
                            changed = true;
                        }
                        if ui.checkbox(reverse, "Reverse Direction").changed() {
                            changed = true;
                        }
                    }
                    EdgeAnimation::PulseParticles { speed, particle_count, color, .. } => {
                        ui.add_space(4.0);
                        ui.separator();
                        if ui.add(egui::Slider::new(speed, 20.0..=140.0).text("Speed")).changed() {
                            changed = true;
                        }
                        if ui.add(egui::Slider::new(particle_count, 1..=8).text("Count")).changed() {
                            changed = true;
                        }
                        ui.horizontal(|ui| {
                            ui.label("Color");
                            let mut c = to_color32(*color);
                            if ui.color_edit_button_srgba(&mut c).changed() {
                                *color = from_color32(c);
                                changed = true;
                            }
                        });
                    }
                    EdgeAnimation::DataPackets { speed, packet_count, color } => {
                        ui.add_space(4.0);
                        ui.separator();
                        if ui.add(egui::Slider::new(speed, 20.0..=140.0).text("Speed")).changed() {
                            changed = true;
                        }
                        if ui.add(egui::Slider::new(packet_count, 1..=8).text("Packets")).changed() {
                            changed = true;
                        }
                        ui.horizontal(|ui| {
                            ui.label("Color");
                            let mut c = to_color32(*color);
                            if ui.color_edit_button_srgba(&mut c).changed() {
                                *color = from_color32(c);
                                changed = true;
                            }
                        });
                    }
                    EdgeAnimation::NeonBeam { speed, beam_length, color } => {
                        ui.add_space(4.0);
                        ui.separator();
                        if ui.add(egui::Slider::new(speed, 25.0..=160.0).text("Speed")).changed() {
                            changed = true;
                        }
                        if ui.add(egui::Slider::new(beam_length, 0.10..=0.45).text("Length")).changed() {
                            changed = true;
                        }
                        ui.horizontal(|ui| {
                            ui.label("Color");
                            let mut c = to_color32(*color);
                            if ui.color_edit_button_srgba(&mut c).changed() {
                                *color = from_color32(c);
                                changed = true;
                            }
                        });
                    }
                    EdgeAnimation::ErrorPacket { .. } => {
                        ui.add_space(3.0);
                        ui.label(
                            RichText::new("Broken static red link — target shows persistent Error badge")
                                .size(10.0)
                                .color(Color32::from_rgb(185, 28, 28)),
                        );
                    }
                    EdgeAnimation::WarningIssue { speed, packet_count } => {
                        ui.add_space(4.0);
                        ui.separator();
                        if ui.add(egui::Slider::new(speed, 15.0..=100.0).text("Speed")).changed() {
                            changed = true;
                        }
                        if ui.add(egui::Slider::new(packet_count, 1..=6).text("Count")).changed() {
                            changed = true;
                        }
                    }
                }
            });

            inspector_card(ui, "Symbol Hit Effect", |ui| {
                use rustflow_core::NodeHitEffect;
                let gap = ui.spacing().item_spacing.x;
                let full_w = ui.available_width().floor().max(120.0);
                let bw2 = ((full_w - gap) / 2.0).floor().max(64.0);
                let hit_accent = Color32::from_rgb(29, 78, 216);
                let err_accent = Color32::from_rgb(220, 38, 38);
                let warn_accent = Color32::from_rgb(217, 119, 6);
                let muted_accent = Color32::from_rgb(71, 85, 105);

                if matches!(edge.animation, EdgeAnimation::None) {
                    ui.label(
                        RichText::new("Select a Flow Animation above to trigger hit effects.")
                            .size(10.0)
                            .weak(),
                    );
                    ui.add_space(3.0);
                }

                if anim_tile(
                    ui,
                    edge.hit_effect == NodeHitEffect::None,
                    "None (Off)",
                    "No effect when flow reaches the target symbol",
                    AnimPreviewKind::Static,
                    muted_accent,
                    full_w,
                )
                .clicked()
                {
                    edge.hit_effect = NodeHitEffect::None;
                    changed = true;
                }

                ui.add_space(3.0);
                let effects: Vec<(&str, &str, &str, NodeHitEffect, AnimPreviewKind, Color32)> = [
                    ("glow", "Glow", "Soft outer glow flash on impact", NodeHitEffect::PulseGlow, AnimPreviewKind::HitGlow, hit_accent),
                    ("ripple", "Ripple", "Expanding concentric rings on impact", NodeHitEffect::RippleRing, AnimPreviewKind::HitRipple, hit_accent),
                    ("bounce", "Bounce", "Border pop/bounce pulse on impact", NodeHitEffect::Bounce, AnimPreviewKind::HitBounce, hit_accent),
                    ("spark", "Spark", "Spark burst at the connection port", NodeHitEffect::SparkBurst, AnimPreviewKind::HitSpark, hit_accent),
                    ("error_shake", "Error", "Persistent red X badge on top-right corner", NodeHitEffect::ErrorShake, AnimPreviewKind::HitError, err_accent),
                    ("warning_alert", "Issue", "Persistent amber ! badge on top-right corner", NodeHitEffect::WarningAlert, AnimPreviewKind::HitIssue, warn_accent),
                ]
                .into_iter()
                .filter(|&(key, ..)| !is_hit_anim_disabled(admin_cfg, key))
                .collect();
                for chunk in effects.chunks(2) {
                    ui.horizontal(|ui| {
                        for &(_key, lbl, tip, eff, prev, col) in chunk {
                            if anim_tile(ui, edge.hit_effect == eff, lbl, tip, prev, col, bw2).clicked() {
                                edge.hit_effect = eff;
                                changed = true;
                            }
                        }
                    });
                }
            });
        }
        if changed {
            app.broadcast_scene_snapshot();
        }
    } else {
        inspector_card(ui, "Canvas Background", |ui| {
            let gap = ui.spacing().item_spacing.x;
            let bw = ((ui.available_width() - gap * 2.0) / 3.0).floor().max(52.0);
            let bgs = [
                ("Dots", CanvasBgStyle::Dots),
                ("Grid", CanvasBgStyle::Grid),
                ("Cross", CanvasBgStyle::Crosshair),
                ("Iso", CanvasBgStyle::Isometric),
                ("Solid", CanvasBgStyle::None),
            ];
            for chunk in bgs.chunks(3) {
                ui.horizontal(|ui| {
                    for &(lbl, st) in chunk {
                        if seg_btn(ui, app.bg_style == st, lbl, bw).clicked() {
                            app.bg_style = st;
                            app.show_grid = !matches!(st, CanvasBgStyle::None);
                        }
                    }
                });
            }
        });
        inspector_card(ui, "Workspace", |ui| {
            ui.checkbox(&mut app.snap_to_grid, "Snap to Grid on Drop");
            ui.checkbox(&mut app.show_minimap, "Show Minimap");
        });
    }
}

fn render_text_tab(app: &mut BohatDrawApp, ui: &mut egui::Ui) {
    let scn_salt = app
        .bridge
        .selection
        .selected_nodes
        .first()
        .and_then(|&nid| app.bridge.scene.owner_scenario_scope_for_node(nid))
        .and_then(|sec| app.bridge.scene.scenario_scope(sec))
        .and_then(|sc| sc.active_scenario_id.clone())
        .unwrap_or_default();
    if let Some(&nid) = app.bridge.selection.selected_nodes.first() {
        let mut changed = false;
        if let Some(node) = app.bridge.scene.get_node_mut(nid) {
            ui.label("Title");
            if ui.text_edit_singleline(&mut node.title).changed() {
                changed = true;
            }
            if crate::canvas::node_supports_body(&node.shape) {
                ui.label("Body");
                if ui.text_edit_multiline(&mut node.body).changed() {
                    changed = true;
                }
            }
            if matches!(node.shape, ShapeKind::Timeline | ShapeKind::GanttChart) {
                let is_gantt = matches!(node.shape, ShapeKind::GanttChart);
                ui.separator();
                ui.horizontal(|ui| {
                    ui.label(RichText::new(if is_gantt { "Gantt Tasks" } else { "Timeline Milestones" }).strong());
                    if ui.small_button("+ Add").clicked() {
                        let idx = node.timeline_items.len() + 1;
                        node.timeline_items.push(rustflow_core::TimelineItem {
                            date: format!("P{idx}"),
                            title: format!("Milestone {idx}"),
                            detail: String::new(),
                            progress: 0.0,
                            start: ((idx - 1) as f32 * 0.18).min(0.75),
                            span: 0.25,
                            color: None,
                        });
                        changed = true;
                    }
                });
                let mut remove_idx = None;
                for (idx, item) in node.timeline_items.iter_mut().enumerate() {
                    ui.push_id((&scn_salt, idx), |ui| {
                    ui.horizontal(|ui| {
                        if !is_gantt {
                            if ui.add(egui::TextEdit::singleline(&mut item.date).desired_width(42.0).hint_text("Date")).changed() {
                                changed = true;
                            }
                        }
                        if ui.add(egui::TextEdit::singleline(&mut item.title).desired_width(if is_gantt { 96.0 } else { 88.0 }).hint_text("Title")).changed() {
                            changed = true;
                        }
                        let mut pct = (item.progress * 100.0).round();
                        if ui.add(egui::DragValue::new(&mut pct).range(0.0..=100.0).suffix("%").speed(2.0)).changed() {
                            item.progress = (pct / 100.0).clamp(0.0, 1.0);
                            changed = true;
                        }
                        if ui.small_button("x").on_hover_text("Remove").clicked() {
                            remove_idx = Some(idx);
                        }
                    });
                    if is_gantt {
                        ui.horizontal(|ui| {
                            ui.label(RichText::new("Start").size(10.0).weak());
                            let mut st_pct = (item.start * 100.0).round();
                            if ui.add(egui::DragValue::new(&mut st_pct).range(0.0..=95.0).suffix("%").speed(2.0)).changed() {
                                item.start = (st_pct / 100.0).clamp(0.0, 0.95);
                                changed = true;
                            }
                            ui.label(RichText::new("Len").size(10.0).weak());
                            let mut sp_pct = (item.span * 100.0).round();
                            if ui.add(egui::DragValue::new(&mut sp_pct).range(5.0..=100.0).suffix("%").speed(2.0)).changed() {
                                item.span = (sp_pct / 100.0).clamp(0.05, 1.0);
                                changed = true;
                            }
                        });
                    }
                    });
                }
                if let Some(i) = remove_idx {
                    if i < node.timeline_items.len() {
                        node.timeline_items.remove(i);
                        changed = true;
                    }
                }
            }
            if matches!(node.shape, ShapeKind::ChartGraph) {
                ui.separator();
                ui.label(RichText::new("Graph / Chart").strong());
                ui.horizontal_wrapped(|ui| {
                    for (ck, lbl) in [
                        (rustflow_core::ChartKind::Bar, "Bar"),
                        (rustflow_core::ChartKind::Line, "Line"),
                        (rustflow_core::ChartKind::Area, "Area"),
                        (rustflow_core::ChartKind::Pie, "Pie"),
                        (rustflow_core::ChartKind::Donut, "Donut"),
                    ] {
                        if ui.selectable_label(node.chart_kind == ck, lbl).clicked() {
                            node.chart_kind = ck;
                            changed = true;
                        }
                    }
                });
                ui.horizontal(|ui| {
                    ui.label(RichText::new("Data Series").size(11.0).strong());
                    if ui.small_button("+ Point").clicked() {
                        let idx = node.chart_points.len() + 1;
                        node.chart_points.push(rustflow_core::ChartDataPoint {
                            label: format!("P{idx}"),
                            value: 50.0,
                            color: None,
                        });
                        changed = true;
                    }
                });
                let mut remove_idx = None;
                for (idx, pt) in node.chart_points.iter_mut().enumerate() {
                    ui.horizontal(|ui| {
                        if ui.add(egui::TextEdit::singleline(&mut pt.label).desired_width(84.0).hint_text("Label")).changed() {
                            changed = true;
                        }
                        if ui.add(egui::DragValue::new(&mut pt.value).speed(1.0)).changed() {
                            changed = true;
                        }
                        if ui.small_button("x").on_hover_text("Remove").clicked() {
                            remove_idx = Some(idx);
                        }
                    });
                }
                if let Some(i) = remove_idx {
                    if i < node.chart_points.len() {
                        node.chart_points.remove(i);
                        changed = true;
                    }
                }
            }
            if matches!(node.shape, ShapeKind::ErTable) {
                ui.separator();
                ui.label(RichText::new("Table Fields & Indexes").strong());
                ui.horizontal_wrapped(|ui| {
                    ui.spacing_mut().item_spacing = Vec2::new(4.0, 4.0);
                    for (btn, line) in [
                        ("+ PK", "PK | id | uuid | NOT NULL"),
                        ("+ FK", "FK | parent_id | uuid | -> ref.id"),
                        ("+ UQ", "UQ | code | varchar(64) | NOT NULL"),
                        ("+ IDX", "IDX | created_at | timestamptz | DESC"),
                        ("+ GIN", "GIN | metadata | jsonb |"),
                        ("+ Col", "- | name | text |"),
                    ] {
                        if ui.small_button(btn).clicked() {
                            if !node.body.is_empty() && !node.body.ends_with('\n') {
                                node.body.push('\n');
                            }
                            node.body.push_str(line);
                            let row_count = node.body.lines().filter(|l| !l.trim().is_empty()).count();
                            let needed_h = 34.0 + row_count as f32 * 21.0 + 8.0;
                            if node.bounds.height < needed_h {
                                node.bounds.height = needed_h;
                            }
                            changed = true;
                        }
                    }
                });
                ui.label(
                    RichText::new("Format: BADGE | field | type | constraint  (PK, FK, UQ, IDX, GIN, -)")
                        .size(10.0)
                        .color(Color32::from_rgb(100, 116, 139)),
                );
                let resp = ui.add(
                    egui::TextEdit::multiline(&mut node.body)
                        .desired_rows(6)
                        .desired_width(f32::INFINITY)
                        .font(egui::TextStyle::Monospace),
                );
                if resp.changed() {
                    let row_count = node.body.lines().filter(|l| !l.trim().is_empty()).count();
                    let needed_h = 34.0 + row_count as f32 * 21.0 + 8.0;
                    if node.bounds.height < needed_h {
                        node.bounds.height = needed_h;
                    }
                    changed = true;
                }
            }
            if matches!(node.shape, ShapeKind::FolderTree) {
                ui.separator();
                ui.horizontal(|ui| {
                    ui.label(RichText::new("Folder Tree Items").strong());
                    if ui.small_button("+ Folder").clicked() {
                        node.tree_items.push(rustflow_core::FolderTreeItem {
                            label: "new_folder".to_string(),
                            depth: 0,
                            is_folder: true,
                            expanded: true,
                        });
                        changed = true;
                    }
                    if ui.small_button("+ File").clicked() {
                        node.tree_items.push(rustflow_core::FolderTreeItem {
                            label: "file.rs".to_string(),
                            depth: 1,
                            is_folder: false,
                            expanded: false,
                        });
                        changed = true;
                    }
                });
                let mut remove_idx = None;
                let mut swap_pair = None;
                let len = node.tree_items.len();
                for (idx, item) in node.tree_items.iter_mut().enumerate() {
                    ui.horizontal(|ui| {
                        if ui
                            .small_button(if item.is_folder { "D" } else { "F" })
                            .on_hover_text("Toggle Folder / File")
                            .clicked()
                        {
                            item.is_folder = !item.is_folder;
                            item.expanded = item.is_folder;
                            changed = true;
                        }
                        if ui.small_button("<").on_hover_text("Outdent").clicked() {
                            item.depth = item.depth.saturating_sub(1);
                            changed = true;
                        }
                        if ui.small_button(">").on_hover_text("Indent").clicked() {
                            item.depth = (item.depth + 1).min(4);
                            changed = true;
                        }
                        if ui
                            .add(egui::TextEdit::singleline(&mut item.label).desired_width(96.0))
                            .changed()
                        {
                            changed = true;
                        }
                        if idx > 0 && ui.small_button("^").on_hover_text("Move Up").clicked() {
                            swap_pair = Some((idx, idx - 1));
                        }
                        if idx + 1 < len && ui.small_button("v").on_hover_text("Move Down").clicked() {
                            swap_pair = Some((idx, idx + 1));
                        }
                        if ui.small_button("x").on_hover_text("Remove").clicked() {
                            remove_idx = Some(idx);
                        }
                    });
                }
                if let Some((a, b)) = swap_pair {
                    node.tree_items.swap(a, b);
                    changed = true;
                }
                if let Some(rm) = remove_idx {
                    node.tree_items.remove(rm);
                    changed = true;
                }
            }
            if ui
                .add(egui::Slider::new(&mut node.text_style.font_size, 9.0..=32.0).text("Font px"))
                .changed()
            {
                changed = true;
            }
            ui.add_space(4.0);
            ui.label(RichText::new("TEXT POSITION").size(9.5).strong().color(Color32::from_rgb(95, 104, 122)));
            {
                use rustflow_core::NodeTextPosition;
                let presets: [(&str, NodeTextPosition); 8] = [
                    ("Auto", NodeTextPosition::Auto),
                    ("Center", NodeTextPosition::Center),
                    ("Top", NodeTextPosition::Top),
                    ("Bottom", NodeTextPosition::Bottom),
                    ("Above", NodeTextPosition::Above),
                    ("Below", NodeTextPosition::Below),
                    ("Left", NodeTextPosition::Left),
                    ("Right", NodeTextPosition::Right),
                ];
                ui.horizontal_wrapped(|ui| {
                    ui.spacing_mut().item_spacing = Vec2::new(4.0, 4.0);
                    for (lbl, pos_kind) in presets {
                        let active = node.text_style.position == pos_kind;
                        if ui.selectable_label(active, RichText::new(lbl).size(10.5)).clicked() {
                            node.text_style.position = pos_kind;
                            changed = true;
                        }
                    }
                });
                if ui
                    .add(egui::Slider::new(&mut node.text_style.offset_x, -120.0..=120.0).text("Offset X"))
                    .changed()
                {
                    changed = true;
                }
                if ui
                    .add(egui::Slider::new(&mut node.text_style.offset_y, -120.0..=120.0).text("Offset Y"))
                    .changed()
                {
                    changed = true;
                }
                if node.text_style.position != NodeTextPosition::Auto
                    || node.text_style.offset_x.abs() > 0.1
                    || node.text_style.offset_y.abs() > 0.1
                {
                    if ui.small_button("Reset Text Position").clicked() {
                        node.text_style.position = NodeTextPosition::Auto;
                        node.text_style.offset_x = 0.0;
                        node.text_style.offset_y = 0.0;
                        changed = true;
                    }
                }
            }
            if ui
                .add(egui::Slider::new(&mut node.style.depth_25d, 0.0..=28.0).text("2.5D Depth"))
                .on_hover_text("Extrude any shape or icon symbol into 2.5D depth (0 = flat)")
                .changed()
            {
                changed = true;
            }
            ui.add_space(4.0);
            ui.label(RichText::new("STATUS BADGE (BLINK)").size(9.5).strong().color(Color32::from_rgb(95, 104, 122)));
            {
                use rustflow_core::NodeStatusEffect;
                let gap = ui.spacing().item_spacing.x;
                let full_w = ui.available_width().floor().max(120.0);
                let bw2 = ((full_w - gap) / 2.0).floor().max(64.0);
                if anim_tile(
                    ui,
                    node.style.status_effect == NodeStatusEffect::None,
                    "None (Normal)",
                    "No status badge on this symbol",
                    AnimPreviewKind::Static,
                    Color32::from_rgb(71, 85, 105),
                    full_w,
                )
                .clicked()
                {
                    node.style.status_effect = NodeStatusEffect::None;
                    changed = true;
                }
                ui.horizontal(|ui| {
                    if anim_tile(
                        ui,
                        node.style.status_effect == NodeStatusEffect::ErrorBlink,
                        "Error",
                        "Persistent pulsing red X badge on top-right corner",
                        AnimPreviewKind::HitError,
                        Color32::from_rgb(220, 38, 38),
                        bw2,
                    )
                    .clicked()
                    {
                        node.style.status_effect = NodeStatusEffect::ErrorBlink;
                        changed = true;
                    }
                    if anim_tile(
                        ui,
                        node.style.status_effect == NodeStatusEffect::WarningBlink,
                        "Warning",
                        "Persistent pulsing amber ! badge on top-right corner",
                        AnimPreviewKind::HitIssue,
                        Color32::from_rgb(217, 119, 6),
                        bw2,
                    )
                    .clicked()
                    {
                        node.style.status_effect = NodeStatusEffect::WarningBlink;
                        changed = true;
                    }
                });
            }
            ui.horizontal(|ui| {
                ui.label("Text Color");
                let mut c = to_color32(node.text_style.color);
                if ui.color_edit_button_srgba(&mut c).changed() {
                    node.text_style.color = from_color32(c);
                    changed = true;
                }
            });
        }
        if changed {
            app.broadcast_scene_snapshot();
        }
    } else if let Some(&eid) = app.bridge.selection.selected_edges.first() {
        let mut changed = false;
        if app.bridge.scene.is_edge_overridden_in_scenario(eid) {
            let mut do_reset = false;
            egui::Frame::new()
                .fill(Color32::from_rgba_unmultiplied(124, 58, 237, 22))
                .stroke(Stroke::new(1.0_f32, Color32::from_rgb(124, 58, 237)))
                .corner_radius(6.0)
                .inner_margin(egui::Margin::symmetric(8, 5))
                .show(ui, |ui| {
                    ui.horizontal(|ui| {
                        ui.label(
                            RichText::new("Scenario Override")
                                .size(11.0)
                                .strong()
                                .color(Color32::from_rgb(124, 58, 237)),
                        );
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            if ui
                                .small_button("Reset to Base")
                                .on_hover_text("Restore this edge's style, label, animation, and latency from Base")
                                .clicked()
                            {
                                do_reset = true;
                            }
                        });
                    });
                });
            ui.add_space(4.0);
            if do_reset {
                app.bridge.scene.reset_edge_to_base(eid);
                app.mark_dirty();
            }
        }
        if let Some(edge) = app.bridge.scene.get_edge_mut(eid) {
            ui.label(RichText::new("Edge Label").strong());
            if ui.text_edit_singleline(&mut edge.label).changed() {
                changed = true;
            }
            egui::ComboBox::from_label("Placement")
                .selected_text(match edge.label_style.placement {
                    rustflow_core::EdgeLabelPlacement::Center => "Center on Line",
                    rustflow_core::EdgeLabelPlacement::Above => "Top (Above Line)",
                    rustflow_core::EdgeLabelPlacement::Below => "Bottom (Below Line)",
                    rustflow_core::EdgeLabelPlacement::AlongPath => "Along Path",
                })
                .show_ui(ui, |ui| {
                    for (lbl, pl) in [
                        ("Center on Line", rustflow_core::EdgeLabelPlacement::Center),
                        ("Top (Above Line)", rustflow_core::EdgeLabelPlacement::Above),
                        ("Bottom (Below Line)", rustflow_core::EdgeLabelPlacement::Below),
                        ("Along Path", rustflow_core::EdgeLabelPlacement::AlongPath),
                    ] {
                        if ui.selectable_value(&mut edge.label_style.placement, pl, lbl).changed() {
                            changed = true;
                        }
                    }
                });
            if ui
                .add(egui::Slider::new(&mut edge.label_style.font_size, 8.0..=28.0).text("Font px"))
                .changed()
            {
                changed = true;
            }
            if ui
                .add(egui::Slider::new(&mut edge.label_style.position, 0.1..=0.9).text("Position"))
                .changed()
            {
                changed = true;
            }
            if ui
                .add(egui::Slider::new(&mut edge.label_style.offset_y, -36.0..=36.0).text("Offset Y"))
                .changed()
            {
                changed = true;
            }
            if ui
                .checkbox(&mut edge.label_style.show_bg, "Show Pill Background")
                .changed()
            {
                changed = true;
            }
            ui.horizontal(|ui| {
                ui.label("Text");
                let mut tc = to_color32(edge.label_style.text_color);
                if ui.color_edit_button_srgba(&mut tc).changed() {
                    edge.label_style.text_color = from_color32(tc);
                    changed = true;
                }
                if edge.label_style.show_bg {
                    ui.label("Pill");
                    let mut bc = to_color32(edge.label_style.bg_color);
                    if ui.color_edit_button_srgba(&mut bc).changed() {
                        edge.label_style.bg_color = from_color32(bc);
                        changed = true;
                    }
                }
            });
        }
        if changed {
            app.broadcast_scene_snapshot();
        }
    } else {
        ui.label("Select a node or edge to edit text.");
    }
}

fn render_arrange_tab(app: &mut BohatDrawApp, ui: &mut egui::Ui) {
    let ids = app.bridge.selection.selected_nodes.clone();
    if ids.is_empty() {
        ui.label("Select one or more nodes to arrange.");
        return;
    }

    if let Some(&first_id) = ids.first() {
        if let Some(n) = app.bridge.scene.get_node(first_id).cloned() {
            let mut x = n.bounds.x;
            let mut y = n.bounds.y;
            let mut w = n.bounds.width;
            let mut h = n.bounds.height;
            let mut changed = false;
            ui.label(RichText::new("Geometry").strong());
            ui.horizontal(|ui| {
                ui.label("X");
                changed |= ui.add(egui::DragValue::new(&mut x).speed(1.0)).changed();
                ui.label("Y");
                changed |= ui.add(egui::DragValue::new(&mut y).speed(1.0)).changed();
            });
            ui.horizontal(|ui| {
                ui.label("W");
                changed |= ui.add(egui::DragValue::new(&mut w).range(24.0..=2000.0)).changed();
                ui.label("H");
                changed |= ui.add(egui::DragValue::new(&mut h).range(24.0..=2000.0)).changed();
            });
            if changed {
                app.bridge
                    .scene
                    .resize_node(first_id, Rect::new(x, y, w, h), false);
                app.broadcast_scene_snapshot();
            }
        }
    }

    ui.separator();
    ui.label(RichText::new("Group").strong());
    ui.horizontal(|ui| {
        let can_group = ids.len() >= 2;
        if ui
            .add_enabled(can_group, egui::Button::new("Group (Ctrl+G)"))
            .on_hover_text("Group selected symbols so they select & move together (Alt+Click to pick one)")
            .clicked()
        {
            app.group_selected_nodes();
        }
        let can_ungroup = app.selected_has_group();
        if ui
            .add_enabled(can_ungroup, egui::Button::new("Ungroup"))
            .on_hover_text("Ungroup selected symbols (Ctrl+Shift+G)")
            .clicked()
        {
            app.ungroup_selected_nodes();
        }
    });

    ui.separator();
    ui.label(RichText::new("Align & Distribute").strong());
    ui.horizontal_wrapped(|ui| {
        for (icon, tip, mode) in [
            (ToolIcon::AlignLeft, "Align Left", AlignMode::Left),
            (ToolIcon::AlignCenterH, "Align Horizontal Center", AlignMode::CenterH),
            (ToolIcon::AlignRight, "Align Right", AlignMode::Right),
            (ToolIcon::AlignTop, "Align Top", AlignMode::Top),
            (ToolIcon::AlignCenterV, "Align Vertical Middle", AlignMode::CenterV),
            (ToolIcon::AlignBottom, "Align Bottom", AlignMode::Bottom),
        ] {
            if icon_button(ui, icon, None, tip, true, false).clicked() {
                app.push_undo();
                align_nodes(&mut app.bridge.scene, &ids, mode);
                app.broadcast_scene_snapshot();
            }
        }
        if icon_button(ui, ToolIcon::DistH, None, "Distribute Horizontally", true, false).clicked() {
            app.push_undo();
            distribute_nodes(&mut app.bridge.scene, &ids, DistributeAxis::Horizontal);
            app.broadcast_scene_snapshot();
        }
        if icon_button(ui, ToolIcon::DistV, None, "Distribute Vertically", true, false).clicked() {
            app.push_undo();
            distribute_nodes(&mut app.bridge.scene, &ids, DistributeAxis::Vertical);
            app.broadcast_scene_snapshot();
        }
    });

    ui.separator();
    ui.label(RichText::new("Overlap & Pile").strong());
    ui.horizontal_wrapped(|ui| {
        if ui.button("Stack").clicked() {
            app.push_undo();
            layout_overlap_stack(&mut app.bridge.scene, &ids);
            app.broadcast_scene_snapshot();
        }
        if ui.button("Cascade").clicked() {
            app.push_undo();
            layout_cascade_pile(&mut app.bridge.scene, &ids, 22.0, 22.0);
            app.broadcast_scene_snapshot();
        }
        if ui.button("Heap").clicked() {
            app.push_undo();
            layout_heap_pile(&mut app.bridge.scene, &ids);
            app.broadcast_scene_snapshot();
        }
        if ui.button("Separate").clicked() {
            app.push_undo();
            layout_separate_overlaps(&mut app.bridge.scene, &ids, 18.0);
            app.broadcast_scene_snapshot();
        }
    });

    ui.separator();
    ui.label(RichText::new("Sections & Hierarchy").strong());
    ui.horizontal_wrapped(|ui| {
        if ui.button("Group Section").clicked() {
            app.push_undo();
            app.bridge.scene.group_into_section(&ids, "Section");
            app.broadcast_scene_snapshot();
        }
        if ui.button("Fit Section").clicked() {
            app.push_undo();
            for &id in &ids {
                app.bridge.scene.fit_section_to_children(id);
            }
            app.broadcast_scene_snapshot();
        }
        if ui.button("Detach").clicked() {
            app.push_undo();
            app.bridge.scene.detach_from_parent(&ids);
            app.broadcast_scene_snapshot();
        }
    });
}

fn render_layers_tab(app: &mut BohatDrawApp, ui: &mut egui::Ui) {
    let ids = app.bridge.selection.selected_nodes.clone();
    ui.horizontal_wrapped(|ui| {
        let has_sel = !ids.is_empty();
        if icon_button(ui, ToolIcon::BringFront, None, "Bring to Front", has_sel, false).clicked() {
            app.push_undo();
            app.bridge.scene.bring_to_front(&ids);
            app.broadcast_scene_snapshot();
        }
        if icon_button(ui, ToolIcon::BringForward, None, "Bring Forward", has_sel, false).clicked() {
            app.push_undo();
            app.bridge.scene.bring_forward(&ids);
            app.broadcast_scene_snapshot();
        }
        if icon_button(ui, ToolIcon::SendBackward, None, "Send Backward", has_sel, false).clicked() {
            app.push_undo();
            app.bridge.scene.send_backward(&ids);
            app.broadcast_scene_snapshot();
        }
        if icon_button(ui, ToolIcon::SendBack, None, "Send to Back", has_sel, false).clicked() {
            app.push_undo();
            app.bridge.scene.send_to_back(&ids);
            app.broadcast_scene_snapshot();
        }
        if ui
            .add_enabled(has_sel, egui::Button::new("Group"))
            .on_hover_text("Group selected into Section")
            .clicked()
        {
            app.push_undo();
            app.bridge.scene.group_into_section(&ids, "Section");
            app.broadcast_scene_snapshot();
        }
        if ui
            .add_enabled(has_sel, egui::Button::new("Detach"))
            .on_hover_text("Unparent selected from Section/Parent")
            .clicked()
        {
            app.push_undo();
            app.bridge.scene.detach_from_parent(&ids);
            app.broadcast_scene_snapshot();
        }
    });
    ui.label(
        RichText::new("Drag row to reorder; drop on Section (or Shift+drop) to nest")
            .size(9.5)
            .weak(),
    );
    ui.separator();

    let rows = app.bridge.scene.hierarchical_layers_for_panel();
    let mut toggle_vis = None;
    let mut toggle_lock = None;
    let mut select_action: Option<(u64, bool)> = None;
    let mut drop_action: Option<(u64, u64, bool, bool)> = None;
    let pointer_pos = ui.input(|i| i.pointer.hover_pos().or(i.pointer.interact_pos()));
    let primary_down = ui.input(|i| i.pointer.primary_down());
    let shift_held = ui.input(|i| i.modifiers.shift);

    for row in rows {
        let Some(node) = app.bridge.scene.get_node(row.node_id) else {
            continue;
        };
        let node_id = node.id;
        let node_vis = node.visible;
        let node_lock = node.locked;
        let node_is_section = node.is_section;
        let node_title = node.title.clone();
        let is_sel = app.bridge.selection.selected_nodes.contains(&node_id);

        ui.horizontal(|ui| {
            ui.add_space(row.depth as f32 * 14.0);
            if draw_eye_toggle(ui, node_vis)
                .on_hover_text(if node_vis { "Hide layer" } else { "Show layer" })
                .clicked()
            {
                toggle_vis = Some(node_id);
            }
            if draw_lock_toggle(ui, node_lock)
                .on_hover_text(if node_lock { "Unlock layer" } else { "Lock layer" })
                .clicked()
            {
                toggle_lock = Some(node_id);
            }
            let prefix = if node_is_section { "[S] " } else if row.depth > 0 { "|- " } else { "" };
            let label = format!("{prefix}{node_title}");
            let row_w = ui.available_width().max(80.0);
            let (rect, resp) = ui.allocate_exact_size(Vec2::new(row_w, 20.0), Sense::click_and_drag());
            let bg = if app.dragging_layer_id == Some(node_id) {
                Color32::from_rgb(198, 212, 248)
            } else if is_sel {
                Color32::from_rgb(0, 0, 128)
            } else if resp.hovered() {
                Color32::from_rgb(232, 236, 248)
            } else {
                Color32::TRANSPARENT
            };
            let fg = if is_sel && app.dragging_layer_id != Some(node_id) {
                Color32::WHITE
            } else {
                Color32::from_rgb(18, 20, 28)
            };
            ui.painter().rect_filled(rect, 2.0, bg);
            ui.painter().text(
                egui::Pos2::new(rect.min.x + 5.0, rect.center().y),
                Align2::LEFT_CENTER,
                label,
                FontId::proportional(11.0),
                fg,
            );

            if resp.clicked() {
                select_action = Some((node_id, shift_held || ui.input(|i| i.modifiers.command || i.modifiers.ctrl)));
            }
            if resp.drag_started() {
                app.dragging_layer_id = Some(node_id);
            }

            if let (Some(drag_id), Some(p)) = (app.dragging_layer_id, pointer_pos) {
                if drag_id != node_id && rect.contains(p) {
                    let rel_y = (p.y - rect.min.y) / rect.height().max(1.0);
                    let nest = (node_is_section && rel_y > 0.25 && rel_y < 0.75) || shift_held;
                    if nest {
                        ui.painter().rect_stroke(
                            rect,
                            2.0,
                            Stroke::new(2.0_f32, Color32::from_rgb(16, 185, 129)),
                            egui::StrokeKind::Inside,
                        );
                    } else {
                        let y_line = if rel_y < 0.5 { rect.min.y } else { rect.max.y };
                        ui.painter().line_segment(
                            [egui::Pos2::new(rect.min.x, y_line), egui::Pos2::new(rect.max.x, y_line)],
                            Stroke::new(2.0_f32, Color32::from_rgb(0, 0, 180)),
                        );
                    }
                    if !primary_down {
                        drop_action = Some((drag_id, node_id, nest, rel_y < 0.5));
                    }
                }
            }
        });
    }

    if let Some((drag_id, target_id, nest, place_above)) = drop_action {
        let is_descendant = app.bridge.scene.descendant_ids(drag_id).contains(&target_id);
        if !is_descendant && drag_id != target_id {
            app.push_undo();
            if nest {
                if let Some(n) = app.bridge.scene.get_node_mut(drag_id) {
                    n.parent_id = Some(target_id);
                }
            } else if let Some(target_node) = app.bridge.scene.get_node(target_id).cloned() {
                if let Some(n) = app.bridge.scene.get_node_mut(drag_id) {
                    n.parent_id = target_node.parent_id;
                    n.z_index = if place_above {
                        target_node.z_index + 1
                    } else {
                        target_node.z_index - 1
                    };
                }
            }
            app.bridge.scene.normalize_layer_order();
            app.broadcast_scene_snapshot();
        }
        app.dragging_layer_id = None;
    } else if !primary_down && app.dragging_layer_id.is_some() {
        app.dragging_layer_id = None;
    }

    if let Some(id) = toggle_vis {
        if let Some(n) = app.bridge.scene.get_node_mut(id) {
            n.visible = !n.visible;
        }
        app.broadcast_scene_snapshot();
    }
    if let Some(id) = toggle_lock {
        if let Some(n) = app.bridge.scene.get_node_mut(id) {
            n.locked = !n.locked;
        }
        app.broadcast_scene_snapshot();
    }
    if let Some((id, additive)) = select_action {
        app.bridge.selection.select_node(id, additive);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_disabled_animations_and_custom_preset_conversion() {
        let mut cfg = AdminAppConfig::default();
        cfg.disabled_edge_animations = vec!["neon_beam".to_string()];
        cfg.disabled_hit_animations = vec!["SPARK".to_string()];

        assert!(is_edge_anim_disabled(&cfg, "neon_beam"));
        assert!(!is_edge_anim_disabled(&cfg, "pulse_particles"));
        assert!(is_hit_anim_disabled(&cfg, "spark"));
        assert!(!is_hit_anim_disabled(&cfg, "glow"));

        let preset = AdminCustomAnimation {
            id: "fast_packets".to_string(),
            name: "Fast Packets".to_string(),
            kind: "data_packets".to_string(),
            speed: 2.0,
            color_hex: "#10B981".to_string(),
            count: 5,
            enabled: true,
        };
        let fallback = ColorRgba::new(0.0, 0.0, 0.0, 1.0);
        let anim = custom_animation_to_edge_animation(&preset, fallback);
        match anim {
            EdgeAnimation::DataPackets {
                speed,
                packet_count,
                color,
            } => {
                assert!((speed - 116.0).abs() < 0.5);
                assert_eq!(packet_count, 5);
                assert!((color.g - (0xB9 as f32 / 255.0)).abs() < 0.01);
            }
            other => panic!("unexpected animation: {other:?}"),
        }
        assert!(edge_matches_custom_preset(&anim, &preset, fallback));
    }
}

