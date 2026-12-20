#![allow(unused_imports)]
use crate::app::{
    decode_base64_image, parse_hex_color, parse_hex_color32, parse_shape_kind, BohatDrawApp,
    CanvasBgStyle, CustomStencil, DragStencilPayload, PaletteTab, PaletteViewMode,
    StudioInspectorTab,
};
use crate::canvas::draw_simple_layer_shape;
use crate::theme::{
    desktop_bg_color, draw_eye_toggle, draw_lock_toggle, draw_platinum_titlebar, draw_prism_badge,
    draw_stencil_preview, draw_symbol_icon, from_color32, icon_button, platinum_window_frame,
    symbol_icon_accent, to_color32, ToolIcon, COLOR_SWATCHES,
};
use egui::{Align2, Color32, FontId, Frame, Margin, RichText, ScrollArea, Sense, Stroke, Vec2};
use rustflow_collab_protocol::{AdminAppConfig, ClientMsg};
use rustflow_core::{
    BorderStyle, EdgeAnimation, EdgeArrowStyle, EdgeKind, PortDensity, Rect, ShapeKind,
    SymbolLayer, ThemeMode,
};
use rustflow_layout::{
    align_nodes, distribute_nodes, layout_cascade_pile, layout_heap_pile, layout_overlap_stack,
    layout_separate_overlaps, AlignMode, DistributeAxis, LayoutAlgorithm,
};
use rustflow_ui_bridge::StencilCategory;

pub fn category_key(cat: StencilCategory) -> &'static str {
    match cat {
        StencilCategory::Isometric25D => "Isometric25D",
        StencilCategory::Aws => "Aws",
        StencilCategory::Azure => "Azure",
        StencilCategory::Microsoft => "Microsoft",
        StencilCategory::Gcp => "Gcp",
        StencilCategory::InfraDevOps => "InfraDevOps",
        StencilCategory::Standard => "Standard",
        StencilCategory::Flowchart => "Flowchart",
        StencilCategory::Network => "Network",
        StencilCategory::Uml => "Uml",
        StencilCategory::Bpmn => "Bpmn",
        StencilCategory::Wireframes => "Wireframes",
        StencilCategory::CloudArchitecture => "CloudArchitecture",
    }
}

pub fn is_category_disabled(cfg: &AdminAppConfig, cat: StencilCategory) -> bool {
    let key = category_key(cat);
    cfg.disabled_categories
        .iter()
        .any(|d| d.eq_ignore_ascii_case(key))
}

pub fn is_symbol_disabled(cfg: &AdminAppConfig, id: &str) -> bool {
    cfg.disabled_symbols
        .iter()
        .any(|d| d.eq_ignore_ascii_case(id))
}

fn category_bit(cat: StencilCategory) -> u16 {
    match cat {
        StencilCategory::Isometric25D => 1 << 0,
        StencilCategory::Aws => 1 << 1,
        StencilCategory::Azure => 1 << 2,
        StencilCategory::Microsoft => 1 << 3,
        StencilCategory::Gcp => 1 << 4,
        StencilCategory::InfraDevOps => 1 << 5,
        StencilCategory::Standard => 1 << 6,
        StencilCategory::Flowchart => 1 << 7,
        StencilCategory::Network => 1 << 8,
        StencilCategory::Uml => 1 << 9,
        StencilCategory::Bpmn => 1 << 10,
        StencilCategory::Wireframes => 1 << 11,
        StencilCategory::CloudArchitecture => 1 << 12,
    }
}

fn item_matches_query(item: &rustflow_ui_bridge::StencilItem, query: &str) -> bool {
    if query.is_empty() {
        return true;
    }
    item.label.to_lowercase().contains(query)
        || item.id.to_lowercase().contains(query)
        || item.subgroup.to_lowercase().contains(query)
        || item.tags.iter().any(|t| t.to_lowercase().contains(query))
}


pub fn render_palette_panel(app: &mut BohatDrawApp, ctx: &egui::Context) {
    if !app.show_palette {
        return;
    }
    let screen_w = ctx.screen_rect().width();
    let is_phone = screen_w <= 640.0;
    let (def_w, min_w, max_w) = if is_phone {
        (
            (screen_w * 0.80).clamp(196.0, 256.0),
            188.0,
            (screen_w * 0.86).clamp(210.0, 280.0),
        )
    } else {
        (256.0, 220.0, 340.0)
    };
    egui::SidePanel::left("palette_panel")
        .default_width(def_w)
        .min_width(min_w)
        .max_width(max_w)
        .resizable(true)
        .show_separator_line(false)
        .frame(
            Frame::new()
                .fill(desktop_bg_color(app.theme_mode))
                .inner_margin(Margin {
                    left: 4,
                    right: 0,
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
                    let query = app.palette_search.trim().to_lowercase();
                    app.palette_selected_cats
                        .retain(|c| !is_category_disabled(&app.admin_config, *c));
                    let all_cats_raw: [(StencilCategory, &str, &str, Option<Color32>); 12] = [
                        (StencilCategory::Isometric25D, "2.5D Isometric Models", "2.5D", Some(Color32::from_rgb(99, 102, 241))),
                        (StencilCategory::Aws, "AWS Cloud", "AWS", Some(Color32::from_rgb(237, 113, 0))),
                        (StencilCategory::Azure, "Microsoft Azure", "Azure", Some(Color32::from_rgb(0, 120, 212))),
                        (StencilCategory::Microsoft, "Microsoft 365 & Products", "M365", Some(Color32::from_rgb(98, 100, 167))),
                        (StencilCategory::Gcp, "Google Cloud (GCP)", "GCP", Some(Color32::from_rgb(66, 133, 244))),
                        (StencilCategory::InfraDevOps, "Infra & DevOps", "Infra", Some(Color32::from_rgb(50, 108, 229))),
                        (StencilCategory::Standard, "Standard Icons", "Std", Some(Color32::from_rgb(15, 118, 110))),
                        (StencilCategory::Flowchart, "Flowchart & ISO", "Flow", None),
                        (StencilCategory::Network, "Network & Security", "Net", None),
                        (StencilCategory::Uml, "UML Diagrams", "UML", None),
                        (StencilCategory::Bpmn, "BPMN Workflows", "BPMN", None),
                        (StencilCategory::Wireframes, "Wireframes & Containers", "UI", None),
                    ];
                    let all_cats: Vec<(StencilCategory, &str, &str, Option<Color32>)> = all_cats_raw
                        .into_iter()
                        .filter(|&(cat, ..)| !is_category_disabled(&app.admin_config, cat))
                        .collect();
                    let mut cat_mask = 0u16;
                    for &cat in &app.palette_selected_cats {
                        cat_mask |= category_bit(cat);
                    }
                    let sub_key = app.palette_subgroup.clone().unwrap_or_default();
                    if app.palette_cache_key.0 != query
                        || app.palette_cache_key.1 != cat_mask
                        || app.palette_cache_key.2 != sub_key
                    {
                        app.palette_cache = app
                            .bridge
                            .palette
                            .search(&query)
                            .into_iter()
                            .filter(|item| {
                                !is_category_disabled(&app.admin_config, item.category)
                                    && !is_symbol_disabled(&app.admin_config, &item.id)
                                    && (app.palette_selected_cats.is_empty()
                                        || app.palette_selected_cats.contains(&item.category))
                                    && app
                                        .palette_subgroup
                                        .as_deref()
                                        .is_none_or(|sg| item.subgroup == sg)
                            })
                            .cloned()
                            .collect();
                        app.palette_cache_key = (query.clone(), cat_mask, sub_key);
                    }
                    let enabled_global_count = app
                        .admin_config
                        .global_symbols
                        .iter()
                        .filter(|s| s.enabled)
                        .count();
                    let (tb_title, count_badge) = match app.palette_tab {
                        PaletteTab::Symbols => (
                            "Symbols & Cloud",
                            format!(
                                "{} items",
                                app.palette_cache.len()
                                    + app.active_custom_stencil_count()
                                    + enabled_global_count
                            ),
                        ),
                        PaletteTab::Templates => (
                            "Templates",
                            format!("{} packs", crate::templates::TEMPLATES.len()),
                        ),
                    };
                    if draw_platinum_titlebar(ui, app.theme_mode, tb_title, Some(&count_badge)) {
                        app.show_palette = false;
                    }

                    Frame::new().inner_margin(Margin::same(8)).show(ui, |ui| {
                        let inner_w = ui.available_width();
                        ui.set_max_width(inner_w);

                        // Top tab switcher: Symbols | Templates
                        ui.horizontal(|ui| {
                            let tab_w = ((inner_w - 8.0) * 0.5).max(48.0);
                            let sym_active = app.palette_tab == PaletteTab::Symbols;
                            if ui
                                .add_sized(
                                    [tab_w, 24.0],
                                    egui::Button::new(
                                        RichText::new("Symbols")
                                            .size(11.5)
                                            .strong()
                                            .color(if sym_active {
                                                Color32::WHITE
                                            } else {
                                                ui.visuals().text_color()
                                            }),
                                    )
                                    .fill(if sym_active {
                                        Color32::from_rgb(0, 0, 128)
                                    } else {
                                        ui.visuals().faint_bg_color
                                    }),
                                )
                                .clicked()
                            {
                                app.palette_tab = PaletteTab::Symbols;
                            }
                            let tpl_active = app.palette_tab == PaletteTab::Templates;
                            if ui
                                .add_sized(
                                    [tab_w, 24.0],
                                    egui::Button::new(
                                        RichText::new("Templates")
                                            .size(11.5)
                                            .strong()
                                            .color(if tpl_active {
                                                Color32::WHITE
                                            } else {
                                                ui.visuals().text_color()
                                            }),
                                    )
                                    .fill(if tpl_active {
                                        Color32::from_rgb(15, 118, 110)
                                    } else {
                                        ui.visuals().faint_bg_color
                                    }),
                                )
                                .on_hover_text("Architecture & Flow Templates (Kafka, Confluent, Red Hat, MSK, Azure, AI RAG)")
                                .clicked()
                            {
                                app.palette_tab = PaletteTab::Templates;
                            }
                        });
                        ui.add_space(6.0);

                        if app.palette_tab == PaletteTab::Templates {
                            render_templates_tab(app, ui, inner_w, is_phone);
                            return;
                        }

                        ui.horizontal(|ui| {
                            let has_q = !app.palette_search.is_empty();
                            let clear_w = if has_q { 24.0 } else { 0.0 };
                            let search_w = (inner_w - 102.0 - clear_w).max(52.0);
                            ui.add(
                                egui::TextEdit::singleline(&mut app.palette_search)
                                    .hint_text("Search 130+ symbols...")
                                    .desired_width(search_w),
                            );
                            if has_q && ui.small_button("x").on_hover_text("Clear search").clicked() {
                                app.palette_search.clear();
                            }
                            if ui
                                .add_sized(
                                    [50.0, 22.0],
                                    egui::Button::new(RichText::new("+ New").color(Color32::WHITE).size(11.0))
                                        .fill(Color32::from_rgb(0, 0, 128)),
                                )
                                .on_hover_text("Open Symbol Studio")
                                .clicked()
                            {
                                app.show_symbol_studio = true;
                            }
                            let burger_id = ui.make_persistent_id("palette_view_burger_menu");
                            let (brect, bresp) =
                                ui.allocate_exact_size(Vec2::new(24.0, 22.0), Sense::click());
                            let b_open = ui.memory(|m| m.is_popup_open(burger_id));
                            let b_bg = if b_open {
                                Color32::from_rgb(0, 0, 128)
                            } else if bresp.hovered() {
                                Color32::from_rgb(232, 238, 252)
                            } else {
                                Color32::from_rgb(240, 241, 246)
                            };
                            let b_fg = if b_open {
                                Color32::WHITE
                            } else {
                                Color32::from_rgb(24, 28, 42)
                            };
                            ui.painter().rect_filled(brect, 3.0, b_bg);
                            ui.painter().rect_stroke(
                                brect,
                                3.0,
                                Stroke::new(1.0_f32, Color32::from_rgb(148, 152, 168)),
                                egui::StrokeKind::Inside,
                            );
                            let cx = brect.center().x;
                            let cy = brect.center().y;
                            for dy in [-4.0_f32, 0.0, 4.0] {
                                ui.painter().line_segment(
                                    [egui::Pos2::new(cx - 5.5, cy + dy), egui::Pos2::new(cx + 5.5, cy + dy)],
                                    Stroke::new(1.6_f32, b_fg),
                                );
                            }
                            let bresp = bresp.on_hover_text("Symbol View Mode");
                            if bresp.clicked() {
                                ui.memory_mut(|m| m.toggle_popup(burger_id));
                            }
                            egui::popup_below_widget(
                                ui,
                                burger_id,
                                &bresp,
                                egui::PopupCloseBehavior::CloseOnClick,
                                |ui| {
                                    ui.set_min_width(126.0);
                                    ui.label(RichText::new("View Mode").small().strong().weak());
                                    ui.separator();
                                    for (mode, lbl) in [
                                        (PaletteViewMode::IconOnly, "Icon"),
                                        (PaletteViewMode::IconAndName, "Icon + Name"),
                                        (PaletteViewMode::NameList, "Name"),
                                    ] {
                                        let sel = app.palette_view_mode == mode;
                                        if ui.selectable_label(sel, lbl).clicked() {
                                            app.palette_view_mode = mode;
                                        }
                                    }
                                },
                            );
                        });
                        ui.add_space(5.0);

                        // Filterable Multi-Select Category Box
                        let total_enabled_builtin = app
                            .bridge
                            .palette
                            .items()
                            .iter()
                            .filter(|it| {
                                !is_category_disabled(&app.admin_config, it.category)
                                    && !is_symbol_disabled(&app.admin_config, &it.id)
                            })
                            .count();
                        let summary = if app.palette_selected_cats.is_empty() {
                            format!("All Categories ({total_enabled_builtin})")
                        } else if app.palette_selected_cats.len() == 1 {
                            let c = app.palette_selected_cats[0];
                            let name = all_cats
                                .iter()
                                .find(|(k, ..)| *k == c)
                                .map(|(_, n, ..)| *n)
                                .unwrap_or("Selected");
                            let cnt = app
                                .bridge
                                .palette
                                .by_category(c)
                                .into_iter()
                                .filter(|it| !is_symbol_disabled(&app.admin_config, &it.id))
                                .count();
                            format!("{name} ({cnt})")
                        } else if app.palette_selected_cats.len() <= 3 {
                            let names: Vec<&str> = app
                                .palette_selected_cats
                                .iter()
                                .filter_map(|c| {
                                    all_cats.iter().find(|(k, ..)| k == c).map(|(_, _, s, _)| *s)
                                })
                                .collect();
                            format!("{} ({})", names.join(", "), app.palette_cache.len())
                        } else {
                            format!(
                                "{} categories ({})",
                                app.palette_selected_cats.len(),
                                app.palette_cache.len()
                            )
                        };

                        let (sel_rect, sel_resp) =
                            ui.allocate_exact_size(Vec2::new(inner_w, 24.0), Sense::click());
                        let sel_bg = if app.palette_cat_dropdown_open {
                            Color32::from_rgb(232, 238, 255)
                        } else if sel_resp.hovered() {
                            Color32::from_rgb(244, 246, 252)
                        } else {
                            Color32::WHITE
                        };
                        let sel_border = if app.palette_cat_dropdown_open || sel_resp.hovered() {
                            Color32::from_rgb(0, 0, 140)
                        } else {
                            Color32::from_rgb(132, 136, 152)
                        };
                        ui.painter().rect_filled(sel_rect, 3.0, sel_bg);
                        ui.painter().rect_stroke(
                            sel_rect,
                            3.0,
                            Stroke::new(1.0_f32, sel_border),
                            egui::StrokeKind::Inside,
                        );
                        ui.painter().text(
                            egui::Pos2::new(sel_rect.min.x + 8.0, sel_rect.center().y),
                            Align2::LEFT_CENTER,
                            summary,
                            FontId::proportional(11.0),
                            Color32::from_rgb(20, 24, 38),
                        );
                        let arrow_txt = if app.palette_cat_dropdown_open { "^" } else { "v" };
                        ui.painter().text(
                            egui::Pos2::new(sel_rect.max.x - 10.0, sel_rect.center().y),
                            Align2::CENTER_CENTER,
                            arrow_txt,
                            FontId::monospace(10.0),
                            Color32::from_rgb(60, 66, 86),
                        );
                        if sel_resp.clicked() {
                            app.palette_cat_dropdown_open = !app.palette_cat_dropdown_open;
                        }

                        if app.palette_cat_dropdown_open {
                            let popup_pos = egui::Pos2::new(sel_rect.min.x, sel_rect.max.y + 3.0);
                            let popup_w = inner_w.max(220.0);
                            let area_resp = egui::Area::new(egui::Id::new("palette_cat_multiselect_popup"))
                                .order(egui::Order::Foreground)
                                .fixed_pos(popup_pos)
                                .show(ctx, |ui| {
                                    egui::Frame::popup(ui.style())
                                        .inner_margin(Margin::same(6))
                                        .show(ui, |ui| {
                                            ui.set_width(popup_w - 12.0);
                                            ui.horizontal(|ui| {
                                                let has_f = !app.palette_cat_filter.is_empty();
                                                let fw = (popup_w - 28.0 - if has_f { 22.0 } else { 0.0 }).max(80.0);
                                                ui.add(
                                                    egui::TextEdit::singleline(&mut app.palette_cat_filter)
                                                        .hint_text("Filter categories...")
                                                        .desired_width(fw),
                                                );
                                                if has_f && ui.small_button("x").clicked() {
                                                    app.palette_cat_filter.clear();
                                                }
                                            });
                                            ui.add_space(4.0);
                                            ui.horizontal(|ui| {
                                                let is_all = app.palette_selected_cats.is_empty();
                                                if ui
                                                    .selectable_label(is_all, RichText::new("All").small().strong())
                                                    .clicked()
                                                {
                                                    app.palette_selected_cats.clear();
                                                    app.palette_subgroup = None;
                                                }
                                                if !is_all && ui.small_button("Clear").clicked() {
                                                    app.palette_selected_cats.clear();
                                                    app.palette_subgroup = None;
                                                }
                                                ui.with_layout(
                                                    egui::Layout::right_to_left(egui::Align::Center),
                                                    |ui| {
                                                        if ui.small_button("Done").clicked() {
                                                            app.palette_cat_dropdown_open = false;
                                                        }
                                                    },
                                                );
                                            });
                                            ui.separator();
                                            let cf = app.palette_cat_filter.trim().to_lowercase();
                                            ScrollArea::vertical().max_height(220.0).show(ui, |ui| {
                                                let mut any_match = false;
                                                for &(cat, full_name, short_name, dot_col) in &all_cats {
                                                    if !cf.is_empty()
                                                        && !full_name.to_lowercase().contains(&cf)
                                                        && !short_name.to_lowercase().contains(&cf)
                                                    {
                                                        continue;
                                                    }
                                                    any_match = true;
                                                    let mut checked = app.palette_selected_cats.contains(&cat);
                                                    let cnt = app
                                                        .bridge
                                                        .palette
                                                        .by_category(cat)
                                                        .into_iter()
                                                        .filter(|it| !is_symbol_disabled(&app.admin_config, &it.id))
                                                        .count();
                                                    ui.horizontal(|ui| {
                                                        if ui.checkbox(&mut checked, "").changed() {
                                                            if checked {
                                                                if !app.palette_selected_cats.contains(&cat) {
                                                                    app.palette_selected_cats.push(cat);
                                                                }
                                                            } else {
                                                                app.palette_selected_cats.retain(|c| *c != cat);
                                                            }
                                                            app.palette_subgroup = None;
                                                        }
                                                        if let Some(dc) = dot_col {
                                                            let (dr, _) = ui.allocate_exact_size(
                                                                Vec2::splat(8.0),
                                                                Sense::hover(),
                                                            );
                                                            ui.painter().circle_filled(dr.center(), 3.2, dc);
                                                        }
                                                        let lbl_resp = ui.selectable_label(
                                                            checked,
                                                            format!("{full_name} ({cnt})"),
                                                        );
                                                        if lbl_resp.clicked() {
                                                            if checked {
                                                                app.palette_selected_cats.retain(|c| *c != cat);
                                                            } else {
                                                                app.palette_selected_cats.push(cat);
                                                            }
                                                            app.palette_subgroup = None;
                                                        }
                                                    });
                                                }
                                                if !any_match {
                                                    ui.label(RichText::new("No matching category").small().weak());
                                                }
                                            });
                                        });
                                });
                            if ctx.input(|i| i.key_pressed(egui::Key::Escape)) {
                                app.palette_cat_dropdown_open = false;
                            } else if ctx.input(|i| i.pointer.any_pressed()) {
                                if let Some(p) = ctx.input(|i| i.pointer.interact_pos()) {
                                    if !area_resp.response.rect.contains(p) && !sel_rect.contains(p) {
                                        app.palette_cat_dropdown_open = false;
                                    }
                                }
                            }
                        }
                        ui.add_space(4.0);

                        // 1-Row Quick Provider Multi-Toggle Shortcuts
                        let quick_row_raw: [(Option<StencilCategory>, &str, Option<Color32>); 5] = [
                            (None, "All", None),
                            (Some(StencilCategory::Aws), "AWS", Some(Color32::from_rgb(237, 113, 0))),
                            (Some(StencilCategory::Azure), "Azure", Some(Color32::from_rgb(0, 120, 212))),
                            (Some(StencilCategory::Gcp), "GCP", Some(Color32::from_rgb(66, 133, 244))),
                            (Some(StencilCategory::Flowchart), "Flow", None),
                        ];
                        let quick_row: Vec<(Option<StencilCategory>, &str, Option<Color32>)> =
                            quick_row_raw
                                .into_iter()
                                .filter(|&(cat_opt, ..)| {
                                    cat_opt.is_none_or(|c| !is_category_disabled(&app.admin_config, c))
                                })
                                .collect();
                        let gap = 3.0_f32;
                        let qr_len = quick_row.len().max(1) as f32;
                        let pill_w = ((inner_w - gap * (qr_len - 1.0) - 2.0) / qr_len)
                            .floor()
                            .max(32.0);
                        ui.horizontal(|ui| {
                            ui.spacing_mut().item_spacing.x = gap;
                            for &(cat_opt, label, dot_col) in &quick_row {
                                let selected = match cat_opt {
                                    None => app.palette_selected_cats.is_empty(),
                                    Some(c) => app.palette_selected_cats.contains(&c),
                                };
                                let (rect, resp) = ui.allocate_exact_size(
                                    Vec2::new(pill_w, 22.0),
                                    Sense::click(),
                                );
                                let bg = if selected {
                                    Color32::from_rgb(0, 0, 128)
                                } else if resp.hovered() {
                                    Color32::from_rgb(232, 238, 252)
                                } else {
                                    Color32::from_rgb(240, 241, 246)
                                };
                                let border = if selected {
                                    Color32::from_rgb(0, 0, 110)
                                } else {
                                    Color32::from_rgb(164, 168, 182)
                                };
                                let fg = if selected {
                                    Color32::WHITE
                                } else {
                                    Color32::from_rgb(24, 28, 42)
                                };
                                ui.painter().rect_filled(rect, 3.0, bg);
                                ui.painter().rect_stroke(
                                    rect,
                                    3.0,
                                    Stroke::new(1.0_f32, border),
                                    egui::StrokeKind::Inside,
                                );
                                if let Some(dc) = dot_col {
                                    ui.painter().circle_filled(
                                        egui::Pos2::new(rect.min.x + 6.0, rect.center().y),
                                        2.5,
                                        if selected { Color32::WHITE } else { dc },
                                    );
                                    ui.painter().text(
                                        egui::Pos2::new(rect.center().x + 3.0, rect.center().y),
                                        Align2::CENTER_CENTER,
                                        label,
                                        FontId::proportional(10.5),
                                        fg,
                                    );
                                } else {
                                    ui.painter().text(
                                        rect.center(),
                                        Align2::CENTER_CENTER,
                                        label,
                                        FontId::proportional(10.5),
                                        fg,
                                    );
                                }
                                if resp.clicked() {
                                    match cat_opt {
                                        None => app.palette_selected_cats.clear(),
                                        Some(c) => {
                                            if let Some(pos) =
                                                app.palette_selected_cats.iter().position(|x| *x == c)
                                            {
                                                app.palette_selected_cats.remove(pos);
                                            } else {
                                                app.palette_selected_cats.push(c);
                                            }
                                        }
                                    }
                                    app.palette_subgroup = None;
                                }
                            }
                        });

                        // Sub-group Filter Chips when AWS or Azure is selected
                        let has_cloud_sub = app
                            .palette_selected_cats
                            .iter()
                            .any(|c| matches!(c, StencilCategory::Aws | StencilCategory::Azure));
                        if has_cloud_sub {
                            ui.add_space(4.0);
                            let subgroups = [
                                (None, "All"),
                                (Some("Compute"), "Compute"),
                                (Some("Storage"), "Storage"),
                                (Some("Database"), "DB"),
                                (Some("Network"), "Net"),
                                (Some("Messaging"), "Msg"),
                                (Some("Analytics"), "Data"),
                                (Some("Security"), "Sec"),
                                (Some("DevOps"), "Ops"),
                                (Some("AI & Data"), "AI"),
                            ];
                            ui.horizontal_wrapped(|ui| {
                                ui.spacing_mut().item_spacing = Vec2::new(3.0, 3.0);
                                for (sg_opt, short) in subgroups {
                                    let sel = app.palette_subgroup.as_deref() == sg_opt;
                                    if ui.selectable_label(sel, RichText::new(short).size(10.5)).clicked() {
                                        app.palette_subgroup = sg_opt.map(|s| s.to_string());
                                    }
                                }
                            });
                        }
                        ui.add_space(2.0);
                        ui.separator();
                        ui.add_space(2.0);

                        enum PalRow {
                            Header(String, usize, Option<Color32>),
                            Custom([usize; 4], u8),
                            Global([usize; 4], u8),
                            GroupItems([usize; 4], u8),
                            Items([usize; 4], u8),
                        }

                        let view_mode = app.palette_view_mode;
                        let avail_w = (ui.available_width() - 10.0).max(180.0);
                        let cols: usize = match view_mode {
                            PaletteViewMode::IconOnly => {
                                if avail_w >= 210.0 { 3 } else { 2 }
                            }
                            PaletteViewMode::IconAndName | PaletteViewMode::NameList => 1,
                        };
                        let tile_gap = 5.0_f32;
                        let tile_w = ((avail_w - tile_gap * (cols as f32 - 1.0)) / cols as f32)
                            .floor()
                            .max(46.0);
                        let tile_h = match view_mode {
                            PaletteViewMode::IconOnly => 62.0_f32,
                            PaletteViewMode::IconAndName => 30.0_f32,
                            PaletteViewMode::NameList => 24.0_f32,
                        };

                        let mut rows: Vec<PalRow> = Vec::with_capacity(64);
                        let active_custom_indices: Vec<usize> = app
                            .custom_stencils
                            .iter()
                            .enumerate()
                            .filter(|(_, c)| {
                                !c.deleted
                                    && (query.is_empty()
                                        || c.label.to_lowercase().contains(&query))
                            })
                            .map(|(i, _)| i)
                            .collect();
                        if !active_custom_indices.is_empty() && app.palette_selected_cats.is_empty()
                        {
                            rows.push(PalRow::Header(
                                "Custom Symbols".to_string(),
                                active_custom_indices.len(),
                                None,
                            ));
                            let mut i = 0;
                            while i < active_custom_indices.len() {
                                let mut arr = [0usize; 4];
                                let mut cnt = 0u8;
                                while (cnt as usize) < cols && i < active_custom_indices.len() {
                                    arr[cnt as usize] = active_custom_indices[i];
                                    cnt += 1;
                                    i += 1;
                                }
                                rows.push(PalRow::Custom(arr, cnt));
                            }
                        }

                        // Admin Global Symbols (grouped by `sym.group`, defaulting to "Global Symbols")
                        if app.palette_selected_cats.is_empty() {
                            let mut global_groups: Vec<(String, Vec<usize>)> = Vec::new();
                            for (gidx, sym) in app.admin_config.global_symbols.iter().enumerate() {
                                if !sym.enabled {
                                    continue;
                                }
                                if !query.is_empty()
                                    && !sym.label.to_lowercase().contains(&query)
                                    && !sym.group.to_lowercase().contains(&query)
                                    && !sym.id.to_lowercase().contains(&query)
                                {
                                    continue;
                                }
                                let gname = if sym.group.trim().is_empty() {
                                    "Global Symbols".to_string()
                                } else {
                                    sym.group.trim().to_string()
                                };
                                if let Some((_, list)) =
                                    global_groups.iter_mut().find(|(n, _)| n == &gname)
                                {
                                    list.push(gidx);
                                } else {
                                    global_groups.push((gname, vec![gidx]));
                                }
                            }
                            for (gname, indices) in global_groups {
                                rows.push(PalRow::Header(
                                    gname,
                                    indices.len(),
                                    Some(Color32::from_rgb(79, 70, 229)),
                                ));
                                let mut i = 0;
                                while i < indices.len() {
                                    let mut arr = [0usize; 4];
                                    let mut cnt = 0u8;
                                    while (cnt as usize) < cols && i < indices.len() {
                                        arr[cnt as usize] = indices[i];
                                        cnt += 1;
                                        i += 1;
                                    }
                                    rows.push(PalRow::Global(arr, cnt));
                                }
                            }

                            // Admin Curated Symbol Groups (built-in symbols grouped with custom color)
                            let all_palette_items = app.bridge.palette.items();
                            for grp in &app.admin_config.symbol_groups {
                                if !grp.enabled || grp.symbol_ids.is_empty() {
                                    continue;
                                }
                                let matched: Vec<usize> = grp
                                    .symbol_ids
                                    .iter()
                                    .filter_map(|sid| {
                                        all_palette_items.iter().position(|it| {
                                            it.id.eq_ignore_ascii_case(sid)
                                                && !is_category_disabled(
                                                    &app.admin_config,
                                                    it.category,
                                                )
                                                && !is_symbol_disabled(&app.admin_config, &it.id)
                                                && item_matches_query(it, &query)
                                        })
                                    })
                                    .collect();
                                if matched.is_empty() {
                                    continue;
                                }
                                let accent = parse_hex_color32(&grp.color_hex)
                                    .or(Some(Color32::from_rgb(79, 70, 229)));
                                rows.push(PalRow::Header(grp.name.clone(), matched.len(), accent));
                                let mut i = 0;
                                while i < matched.len() {
                                    let mut arr = [0usize; 4];
                                    let mut cnt = 0u8;
                                    while (cnt as usize) < cols && i < matched.len() {
                                        arr[cnt as usize] = matched[i];
                                        cnt += 1;
                                        i += 1;
                                    }
                                    rows.push(PalRow::GroupItems(arr, cnt));
                                }
                            }
                        }

                        let sections: [(StencilCategory, &'static str, Option<Color32>); 12] = [
                            (StencilCategory::Isometric25D, "2.5D Isometric Models", Some(Color32::from_rgb(99, 102, 241))),
                            (StencilCategory::Aws, "AWS Cloud", Some(Color32::from_rgb(237, 113, 0))),
                            (StencilCategory::Azure, "Microsoft Azure", Some(Color32::from_rgb(0, 120, 212))),
                            (StencilCategory::Microsoft, "Microsoft 365 & Products", Some(Color32::from_rgb(98, 100, 167))),
                            (StencilCategory::Gcp, "Google Cloud (GCP)", Some(Color32::from_rgb(66, 133, 244))),
                            (StencilCategory::InfraDevOps, "Infra & DevOps", Some(Color32::from_rgb(50, 108, 229))),
                            (StencilCategory::Standard, "Standard Icons", Some(Color32::from_rgb(15, 118, 110))),
                            (StencilCategory::Flowchart, "Flowchart & ISO", None),
                            (StencilCategory::Network, "Network & Security", None),
                            (StencilCategory::Uml, "UML Diagrams", None),
                            (StencilCategory::Bpmn, "BPMN Workflows", None),
                            (StencilCategory::Wireframes, "Wireframes & Containers", None),
                        ];

                        for (cat, name, accent_opt) in sections {
                            if is_category_disabled(&app.admin_config, cat) {
                                continue;
                            }
                            let mut count = 0usize;
                            for item in &app.palette_cache {
                                if item.category == cat {
                                    count += 1;
                                }
                            }
                            if count == 0 {
                                continue;
                            }
                            rows.push(PalRow::Header(name.to_string(), count, accent_opt));
                            let mut arr = [0usize; 4];
                            let mut cnt = 0u8;
                            for (idx, item) in app.palette_cache.iter().enumerate() {
                                if item.category != cat {
                                    continue;
                                }
                                arr[cnt as usize] = idx;
                                cnt += 1;
                                if (cnt as usize) == cols {
                                    rows.push(PalRow::Items(arr, cnt));
                                    arr = [0usize; 4];
                                    cnt = 0;
                                }
                            }
                            if cnt > 0 {
                                rows.push(PalRow::Items(arr, cnt));
                            }
                        }

                        if rows.is_empty() {
                            ui.add_space(16.0);
                            ui.vertical_centered(|ui| {
                                ui.label(RichText::new("No matching symbols").weak());
                                if ui.small_button("Reset filter").clicked() {
                                    app.palette_search.clear();
                                    app.palette_selected_cats.clear();
                                    app.palette_subgroup = None;
                                }
                            });
                        } else {
                            let mut spawn_custom_idx: Option<usize> = None;
                            let mut drag_custom_idx: Option<usize> = None;
                            let mut edit_custom_idx: Option<usize> = None;
                            let mut delete_custom_idx: Option<usize> = None;
                            let mut spawn_global_idx: Option<usize> = None;
                            let mut drag_global_idx: Option<usize> = None;
                            let mut spawn_group_item_idx: Option<usize> = None;
                            let mut drag_group_item_idx: Option<usize> = None;
                            let mut spawn_item_idx: Option<usize> = None;
                            let mut drag_item_idx: Option<usize> = None;
                            let is_touch_or_mobile =
                                screen_w <= 960.0 || ctx.input(|i| i.any_touches());
                            let tile_sense = if is_touch_or_mobile {
                                Sense::click()
                            } else {
                                Sense::click_and_drag()
                            };

                            let row_spacing = 4.0_f32;
                            let header_h = 22.0_f32;
                            let mut row_tops: Vec<f32> = Vec::with_capacity(rows.len() + 1);
                            let mut y_acc = 0.0_f32;
                            for r in &rows {
                                row_tops.push(y_acc);
                                let rh = match r {
                                    PalRow::Header(..) => header_h,
                                    PalRow::Custom(..)
                                    | PalRow::Global(..)
                                    | PalRow::GroupItems(..)
                                    | PalRow::Items(..) => tile_h,
                                };
                                y_acc += rh + row_spacing;
                            }
                            row_tops.push(y_acc);

                            ScrollArea::vertical()
                                .drag_to_scroll(true)
                                .auto_shrink([false, false])
                                .show_viewport(ui, |ui, viewport| {
                                    ui.spacing_mut().item_spacing.y = row_spacing;
                                    let vis_min = (viewport.min.y - 80.0).max(0.0);
                                    let vis_max = viewport.max.y + 80.0;
                                    let first = row_tops
                                        .partition_point(|&y| y < vis_min)
                                        .saturating_sub(1)
                                        .min(rows.len());
                                    let last = row_tops
                                        .partition_point(|&y| y <= vis_max)
                                        .min(rows.len());

                                    if first > 0 {
                                        ui.add_space((row_tops[first] - row_spacing).max(0.0));
                                    }
                                    for ridx in first..last {
                                        match &rows[ridx] {
                                            PalRow::Header(name, cnt, accent_opt) => {
                                                let cnt = *cnt;
                                                let accent_opt = *accent_opt;
                                                let (bar, _) = ui.allocate_exact_size(
                                                    Vec2::new(avail_w, header_h),
                                                    Sense::hover(),
                                                );
                                                ui.painter().rect_filled(
                                                    bar,
                                                    3.0,
                                                    Color32::from_rgb(224, 226, 234),
                                                );
                                                if let Some(ac) = accent_opt {
                                                    let dot = egui::Rect::from_min_size(
                                                        bar.min,
                                                        Vec2::new(4.0, bar.height()),
                                                    );
                                                    ui.painter().rect_filled(dot, 2.0, ac);
                                                }
                                                ui.painter().text(
                                                    egui::Pos2::new(bar.min.x + 10.0, bar.center().y),
                                                    Align2::LEFT_CENTER,
                                                    format!("{name} ({cnt})"),
                                                    FontId::proportional(11.0),
                                                    accent_opt.unwrap_or(Color32::from_rgb(24, 28, 42)),
                                                );
                                            }
                                            &PalRow::Custom(arr, cnt) => {
                                                ui.horizontal(|ui| {
                                                    ui.spacing_mut().item_spacing.x = tile_gap;
                                                    for k in 0..(cnt as usize) {
                                                        let cidx = arr[k];
                                                        let c = &app.custom_stencils[cidx];
                                                        let (rect, resp) = ui.allocate_exact_size(
                                                            Vec2::new(tile_w, tile_h),
                                                            tile_sense,
                                                        );
                                                        let hovered = resp.hovered();
                                                        ui.painter().rect_filled(
                                                            rect,
                                                            3.0,
                                                            if hovered {
                                                                Color32::from_rgb(234, 240, 255)
                                                            } else {
                                                                Color32::WHITE
                                                            },
                                                        );
                                                        ui.painter().rect_stroke(
                                                            rect,
                                                            3.0,
                                                            Stroke::new(
                                                                if hovered { 1.4_f32 } else { 1.0_f32 },
                                                                if hovered {
                                                                    Color32::from_rgb(0, 0, 140)
                                                                } else {
                                                                    Color32::from_rgb(184, 188, 200)
                                                                },
                                                            ),
                                                            egui::StrokeKind::Inside,
                                                        );
                                                        match view_mode {
                                                            PaletteViewMode::NameList => {
                                                                ui.painter().text(
                                                                    egui::Pos2::new(rect.min.x + 8.0, rect.center().y),
                                                                    Align2::LEFT_CENTER,
                                                                    &c.label,
                                                                    FontId::proportional(11.0),
                                                                    Color32::from_rgb(24, 28, 42),
                                                                );
                                                            }
                                                            PaletteViewMode::IconAndName => {
                                                                let icon_rect = egui::Rect::from_center_size(
                                                                    egui::Pos2::new(rect.min.x + 17.0, rect.center().y),
                                                                    Vec2::new(22.0, 18.0),
                                                                );
                                                                if let Some(tex) = app.custom_stencil_textures.get(&c.id) {
                                                                    ui.painter().image(
                                                                        tex.id(),
                                                                        icon_rect,
                                                                        egui::Rect::from_min_max(egui::Pos2::ZERO, egui::Pos2::new(1.0, 1.0)),
                                                                        Color32::WHITE,
                                                                    );
                                                                }
                                                                for layer in &c.layers {
                                                                    let lr = egui::Rect::from_min_size(
                                                                        egui::Pos2::new(
                                                                            icon_rect.min.x + layer.x * icon_rect.width(),
                                                                            icon_rect.min.y + layer.y * icon_rect.height(),
                                                                        ),
                                                                        Vec2::new(
                                                                            (layer.w * icon_rect.width()).max(2.0),
                                                                            (layer.h * icon_rect.height()).max(2.0),
                                                                        ),
                                                                    );
                                                                    draw_simple_layer_shape(
                                                                        ui.painter(),
                                                                        lr,
                                                                        &layer.shape,
                                                                        to_color32(layer.fill),
                                                                        Stroke::new(1.0_f32, to_color32(layer.stroke)),
                                                                    );
                                                                }
                                                                ui.painter().text(
                                                                    egui::Pos2::new(rect.min.x + 34.0, rect.center().y),
                                                                    Align2::LEFT_CENTER,
                                                                    &c.label,
                                                                    FontId::proportional(11.0),
                                                                    Color32::from_rgb(24, 28, 42),
                                                                );
                                                            }
                                                            PaletteViewMode::IconOnly => {
                                                                let icon_rect = egui::Rect::from_center_size(
                                                                    egui::Pos2::new(rect.center().x, rect.min.y + 22.0),
                                                                    Vec2::new(34.0, 26.0),
                                                                );
                                                                if let Some(tex) = app.custom_stencil_textures.get(&c.id) {
                                                                    ui.painter().image(
                                                                        tex.id(),
                                                                        icon_rect,
                                                                        egui::Rect::from_min_max(egui::Pos2::ZERO, egui::Pos2::new(1.0, 1.0)),
                                                                        Color32::WHITE,
                                                                    );
                                                                }
                                                                for layer in &c.layers {
                                                                    let lr = egui::Rect::from_min_size(
                                                                        egui::Pos2::new(
                                                                            icon_rect.min.x + layer.x * icon_rect.width(),
                                                                            icon_rect.min.y + layer.y * icon_rect.height(),
                                                                        ),
                                                                        Vec2::new(
                                                                            (layer.w * icon_rect.width()).max(3.0),
                                                                            (layer.h * icon_rect.height()).max(3.0),
                                                                        ),
                                                                    );
                                                                    draw_simple_layer_shape(
                                                                        ui.painter(),
                                                                        lr,
                                                                        &layer.shape,
                                                                        to_color32(layer.fill),
                                                                        Stroke::new(1.1_f32, to_color32(layer.stroke)),
                                                                    );
                                                                }
                                                                let short_lbl: String = c.label.chars().take(10).collect();
                                                                ui.painter().text(
                                                                    egui::Pos2::new(rect.center().x, rect.max.y - 10.0),
                                                                    Align2::CENTER_CENTER,
                                                                    short_lbl,
                                                                    FontId::proportional(9.5),
                                                                    Color32::from_rgb(24, 28, 42),
                                                                );
                                                            }
                                                        }
                                                        if resp.drag_started() {
                                                            drag_custom_idx = Some(cidx);
                                                        } else if resp.clicked() {
                                                            spawn_custom_idx = Some(cidx);
                                                        }
                                                        let lbl_tip = format!("{} (Right-click to Edit / Delete)", c.label);
                                                        resp.context_menu(|ui| {
                                                            if ui.button("Edit in Symbol Studio").clicked() {
                                                                edit_custom_idx = Some(cidx);
                                                                ui.close_menu();
                                                            }
                                                            if ui.button("Delete Symbol").clicked() {
                                                                delete_custom_idx = Some(cidx);
                                                                ui.close_menu();
                                                            }
                                                        });
                                                        if hovered {
                                                            ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
                                                            egui::show_tooltip_at_pointer(
                                                                ui.ctx(),
                                                                ui.layer_id(),
                                                                egui::Id::new(("custom_sym_tip", cidx)),
                                                                |ui| {
                                                                    ui.label(lbl_tip);
                                                                },
                                                            );
                                                        }
                                                    }
                                                });
                                            }
                                            &PalRow::Global(arr, cnt) => {
                                                ui.horizontal(|ui| {
                                                    ui.spacing_mut().item_spacing.x = tile_gap;
                                                    for k in 0..(cnt as usize) {
                                                        let gidx = arr[k];
                                                        let sym = &app.admin_config.global_symbols[gidx];
                                                        let (rect, resp) = ui.allocate_exact_size(
                                                            Vec2::new(tile_w, tile_h),
                                                            tile_sense,
                                                        );
                                                        let hovered = resp.hovered();
                                                        ui.painter().rect_filled(
                                                            rect,
                                                            3.0,
                                                            if hovered {
                                                                Color32::from_rgb(234, 240, 255)
                                                            } else {
                                                                Color32::WHITE
                                                            },
                                                        );
                                                        if view_mode == PaletteViewMode::IconOnly {
                                                            let strip_col = parse_hex_color32(&sym.stroke_hex)
                                                                .unwrap_or(Color32::from_rgb(79, 70, 229));
                                                            let strip = egui::Rect::from_min_size(
                                                                rect.min,
                                                                Vec2::new(rect.width(), 2.5),
                                                            );
                                                            ui.painter().rect_filled(strip, 1.0, strip_col);
                                                        }
                                                        ui.painter().rect_stroke(
                                                            rect,
                                                            3.0,
                                                            Stroke::new(
                                                                if hovered { 1.4_f32 } else { 1.0_f32 },
                                                                if hovered {
                                                                    Color32::from_rgb(0, 0, 140)
                                                                } else {
                                                                    Color32::from_rgb(184, 188, 200)
                                                                },
                                                            ),
                                                            egui::StrokeKind::Inside,
                                                        );
                                                        let shape_kind = parse_shape_kind(&sym.shape);
                                                        match view_mode {
                                                            PaletteViewMode::NameList => {
                                                                ui.painter().text(
                                                                    egui::Pos2::new(rect.min.x + 8.0, rect.center().y),
                                                                    Align2::LEFT_CENTER,
                                                                    &sym.label,
                                                                    FontId::proportional(11.0),
                                                                    Color32::from_rgb(24, 28, 42),
                                                                );
                                                            }
                                                            PaletteViewMode::IconAndName => {
                                                                let icon_rect = egui::Rect::from_center_size(
                                                                    egui::Pos2::new(rect.min.x + 17.0, rect.center().y),
                                                                    Vec2::new(22.0, 18.0),
                                                                );
                                                                if let Some(tex) = app.admin_global_textures.get(&sym.id) {
                                                                    ui.painter().image(
                                                                        tex.id(),
                                                                        icon_rect,
                                                                        egui::Rect::from_min_max(
                                                                            egui::Pos2::ZERO,
                                                                            egui::Pos2::new(1.0, 1.0),
                                                                        ),
                                                                        Color32::WHITE,
                                                                    );
                                                                } else {
                                                                    draw_stencil_preview(ui.painter(), icon_rect, &shape_kind);
                                                                }
                                                                ui.painter().text(
                                                                    egui::Pos2::new(rect.min.x + 34.0, rect.center().y),
                                                                    Align2::LEFT_CENTER,
                                                                    &sym.label,
                                                                    FontId::proportional(11.0),
                                                                    Color32::from_rgb(24, 28, 42),
                                                                );
                                                            }
                                                            PaletteViewMode::IconOnly => {
                                                                let icon_rect = egui::Rect::from_center_size(
                                                                    egui::Pos2::new(rect.center().x, rect.min.y + 23.0),
                                                                    Vec2::new(34.0, 26.0),
                                                                );
                                                                if let Some(tex) = app.admin_global_textures.get(&sym.id) {
                                                                    ui.painter().image(
                                                                        tex.id(),
                                                                        icon_rect,
                                                                        egui::Rect::from_min_max(
                                                                            egui::Pos2::ZERO,
                                                                            egui::Pos2::new(1.0, 1.0),
                                                                        ),
                                                                        Color32::WHITE,
                                                                    );
                                                                } else {
                                                                    draw_stencil_preview(ui.painter(), icon_rect, &shape_kind);
                                                                }
                                                                let max_c = if cols == 3 { 10 } else { 14 };
                                                                let short_lbl: String = if sym.label.chars().count() > max_c {
                                                                    format!(
                                                                        "{}..",
                                                                        sym.label.chars().take(max_c - 2).collect::<String>()
                                                                    )
                                                                } else {
                                                                    sym.label.clone()
                                                                };
                                                                ui.painter().text(
                                                                    egui::Pos2::new(rect.center().x, rect.max.y - 10.0),
                                                                    Align2::CENTER_CENTER,
                                                                    short_lbl,
                                                                    FontId::proportional(9.5),
                                                                    Color32::from_rgb(24, 28, 42),
                                                                );
                                                            }
                                                        }
                                                        if resp.drag_started() {
                                                            drag_global_idx = Some(gidx);
                                                        } else if resp.clicked() {
                                                            spawn_global_idx = Some(gidx);
                                                        }
                                                        if hovered {
                                                            ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
                                                            resp.on_hover_text(&sym.label);
                                                        }
                                                    }
                                                });
                                            }
                                            &PalRow::GroupItems(arr, cnt) => {
                                                let all_items = app.bridge.palette.items();
                                                ui.horizontal(|ui| {
                                                    ui.spacing_mut().item_spacing.x = tile_gap;
                                                    for k in 0..(cnt as usize) {
                                                        let item_idx = arr[k];
                                                        let item = &all_items[item_idx];
                                                        let (rect, resp) = ui.allocate_exact_size(
                                                            Vec2::new(tile_w, tile_h),
                                                            tile_sense,
                                                        );
                                                        let hovered = resp.hovered();
                                                        ui.painter().rect_filled(
                                                            rect,
                                                            3.0,
                                                            if hovered {
                                                                Color32::from_rgb(234, 240, 255)
                                                            } else {
                                                                Color32::WHITE
                                                            },
                                                        );
                                                        if view_mode == PaletteViewMode::IconOnly {
                                                            if let Some(icon) = item.icon {
                                                                let strip = egui::Rect::from_min_size(
                                                                    rect.min,
                                                                    Vec2::new(rect.width(), 2.5),
                                                                );
                                                                ui.painter().rect_filled(
                                                                    strip,
                                                                    1.0,
                                                                    symbol_icon_accent(icon),
                                                                );
                                                            }
                                                        }
                                                        ui.painter().rect_stroke(
                                                            rect,
                                                            3.0,
                                                            Stroke::new(
                                                                if hovered { 1.4_f32 } else { 1.0_f32 },
                                                                if hovered {
                                                                    Color32::from_rgb(0, 0, 140)
                                                                } else {
                                                                    Color32::from_rgb(184, 188, 200)
                                                                },
                                                            ),
                                                            egui::StrokeKind::Inside,
                                                        );
                                                        match view_mode {
                                                            PaletteViewMode::IconOnly => {
                                                                if let Some(icon) = item.icon {
                                                                    let icon_rect = egui::Rect::from_center_size(
                                                                        egui::Pos2::new(rect.center().x, rect.min.y + 24.0),
                                                                        Vec2::splat(28.0),
                                                                    );
                                                                    draw_symbol_icon(ui.painter(), icon_rect, icon);
                                                                } else {
                                                                    let icon_rect = egui::Rect::from_center_size(
                                                                        egui::Pos2::new(rect.center().x, rect.min.y + 23.0),
                                                                        Vec2::new(36.0, 28.0),
                                                                    );
                                                                    draw_stencil_preview(ui.painter(), icon_rect, &item.shape);
                                                                }
                                                                let max_c = if cols == 3 { 10 } else { 14 };
                                                                let short_lbl: String = if item.label.chars().count() > max_c {
                                                                    format!(
                                                                        "{}..",
                                                                        item.label.chars().take(max_c - 2).collect::<String>()
                                                                    )
                                                                } else {
                                                                    item.label.clone()
                                                                };
                                                                ui.painter().text(
                                                                    egui::Pos2::new(rect.center().x, rect.max.y - 10.0),
                                                                    Align2::CENTER_CENTER,
                                                                    short_lbl,
                                                                    FontId::proportional(9.5),
                                                                    Color32::from_rgb(24, 28, 42),
                                                                );
                                                            }
                                                            PaletteViewMode::IconAndName => {
                                                                if let Some(icon) = item.icon {
                                                                    let icon_rect = egui::Rect::from_center_size(
                                                                        egui::Pos2::new(rect.min.x + 16.0, rect.center().y),
                                                                        Vec2::splat(20.0),
                                                                    );
                                                                    draw_symbol_icon(ui.painter(), icon_rect, icon);
                                                                } else {
                                                                    let icon_rect = egui::Rect::from_center_size(
                                                                        egui::Pos2::new(rect.min.x + 17.0, rect.center().y),
                                                                        Vec2::new(24.0, 19.0),
                                                                    );
                                                                    draw_stencil_preview(ui.painter(), icon_rect, &item.shape);
                                                                }
                                                                ui.painter().text(
                                                                    egui::Pos2::new(rect.min.x + 33.0, rect.center().y),
                                                                    Align2::LEFT_CENTER,
                                                                    &item.label,
                                                                    FontId::proportional(11.0),
                                                                    Color32::from_rgb(20, 24, 38),
                                                                );
                                                            }
                                                            PaletteViewMode::NameList => {
                                                                ui.painter().text(
                                                                    egui::Pos2::new(rect.min.x + 8.0, rect.center().y),
                                                                    Align2::LEFT_CENTER,
                                                                    &item.label,
                                                                    FontId::proportional(11.0),
                                                                    Color32::from_rgb(20, 24, 38),
                                                                );
                                                            }
                                                        }
                                                        if resp.drag_started() {
                                                            drag_group_item_idx = Some(item_idx);
                                                        } else if resp.clicked() {
                                                            spawn_group_item_idx = Some(item_idx);
                                                        }
                                                        if hovered {
                                                            resp.on_hover_text(&item.label);
                                                        }
                                                    }
                                                });
                                            }
                                            &PalRow::Items(arr, cnt) => {
                                                ui.horizontal(|ui| {
                                                    ui.spacing_mut().item_spacing.x = tile_gap;
                                                    for k in 0..(cnt as usize) {
                                                        let item_idx = arr[k];
                                                        let item = &app.palette_cache[item_idx];
                                                        let (rect, resp) = ui.allocate_exact_size(
                                                            Vec2::new(tile_w, tile_h),
                                                            tile_sense,
                                                        );
                                                        let hovered = resp.hovered();
                                                        ui.painter().rect_filled(
                                                            rect,
                                                            3.0,
                                                            if hovered {
                                                                Color32::from_rgb(234, 240, 255)
                                                            } else {
                                                                Color32::WHITE
                                                            },
                                                        );
                                                        if view_mode == PaletteViewMode::IconOnly {
                                                            if let Some(icon) = item.icon {
                                                                let strip = egui::Rect::from_min_size(
                                                                    rect.min,
                                                                    Vec2::new(rect.width(), 2.5),
                                                                );
                                                                ui.painter().rect_filled(
                                                                    strip,
                                                                    1.0,
                                                                    symbol_icon_accent(icon),
                                                                );
                                                            }
                                                        }
                                                        ui.painter().rect_stroke(
                                                            rect,
                                                            3.0,
                                                            Stroke::new(
                                                                if hovered { 1.4_f32 } else { 1.0_f32 },
                                                                if hovered {
                                                                    Color32::from_rgb(0, 0, 140)
                                                                } else {
                                                                    Color32::from_rgb(184, 188, 200)
                                                                },
                                                            ),
                                                            egui::StrokeKind::Inside,
                                                        );
                                                        match view_mode {
                                                            PaletteViewMode::IconOnly => {
                                                                if let Some(icon) = item.icon {
                                                                    let icon_rect = egui::Rect::from_center_size(
                                                                        egui::Pos2::new(rect.center().x, rect.min.y + 24.0),
                                                                        Vec2::splat(28.0),
                                                                    );
                                                                    draw_symbol_icon(ui.painter(), icon_rect, icon);
                                                                } else {
                                                                    let icon_rect = egui::Rect::from_center_size(
                                                                        egui::Pos2::new(rect.center().x, rect.min.y + 23.0),
                                                                        Vec2::new(36.0, 28.0),
                                                                    );
                                                                    draw_stencil_preview(ui.painter(), icon_rect, &item.shape);
                                                                }
                                                                let max_c = if cols == 3 { 10 } else { 14 };
                                                                let short_lbl: String = if item.label.chars().count() > max_c {
                                                                    format!(
                                                                        "{}..",
                                                                        item.label.chars().take(max_c - 2).collect::<String>()
                                                                    )
                                                                } else {
                                                                    item.label.clone()
                                                                };
                                                                ui.painter().text(
                                                                    egui::Pos2::new(rect.center().x, rect.max.y - 10.0),
                                                                    Align2::CENTER_CENTER,
                                                                    short_lbl,
                                                                    FontId::proportional(9.5),
                                                                    Color32::from_rgb(24, 28, 42),
                                                                );
                                                            }
                                                            PaletteViewMode::IconAndName => {
                                                                if let Some(icon) = item.icon {
                                                                    let icon_rect = egui::Rect::from_center_size(
                                                                        egui::Pos2::new(rect.min.x + 16.0, rect.center().y),
                                                                        Vec2::splat(20.0),
                                                                    );
                                                                    draw_symbol_icon(ui.painter(), icon_rect, icon);
                                                                } else {
                                                                    let icon_rect = egui::Rect::from_center_size(
                                                                        egui::Pos2::new(rect.min.x + 17.0, rect.center().y),
                                                                        Vec2::new(24.0, 19.0),
                                                                    );
                                                                    draw_stencil_preview(ui.painter(), icon_rect, &item.shape);
                                                                }
                                                                ui.painter().text(
                                                                    egui::Pos2::new(rect.min.x + 33.0, rect.center().y),
                                                                    Align2::LEFT_CENTER,
                                                                    &item.label,
                                                                    FontId::proportional(11.0),
                                                                    Color32::from_rgb(20, 24, 38),
                                                                );
                                                                if !item.subgroup.is_empty() {
                                                                    ui.painter().text(
                                                                        egui::Pos2::new(rect.max.x - 7.0, rect.center().y),
                                                                        Align2::RIGHT_CENTER,
                                                                        &item.subgroup,
                                                                        FontId::proportional(9.0),
                                                                        Color32::from_rgb(108, 114, 134),
                                                                    );
                                                                }
                                                            }
                                                            PaletteViewMode::NameList => {
                                                                ui.painter().text(
                                                                    egui::Pos2::new(rect.min.x + 8.0, rect.center().y),
                                                                    Align2::LEFT_CENTER,
                                                                    &item.label,
                                                                    FontId::proportional(11.0),
                                                                    Color32::from_rgb(20, 24, 38),
                                                                );
                                                                if !item.subgroup.is_empty() {
                                                                    ui.painter().text(
                                                                        egui::Pos2::new(rect.max.x - 7.0, rect.center().y),
                                                                        Align2::RIGHT_CENTER,
                                                                        &item.subgroup,
                                                                        FontId::proportional(9.0),
                                                                        Color32::from_rgb(108, 114, 134),
                                                                    );
                                                                }
                                                            }
                                                        }
                                                        if resp.drag_started() {
                                                            drag_item_idx = Some(item_idx);
                                                        } else if resp.clicked() {
                                                            spawn_item_idx = Some(item_idx);
                                                        }
                                                        if hovered {
                                                            resp.on_hover_text(&item.label);
                                                        }
                                                    }
                                                });
                                            }
                                        }
                                    }
                                    if last < rows.len() {
                                        ui.add_space((y_acc - row_tops[last]).max(0.0));
                                    }
                                });

                            if let Some(cidx) = edit_custom_idx {
                                app.open_symbol_studio_edit(cidx, ctx);
                            } else if let Some(cidx) = delete_custom_idx {
                                app.delete_custom_stencil(cidx, ctx);
                            } else if let Some(cidx) = drag_custom_idx {
                                let c = &app.custom_stencils[cidx];
                                app.dragging_stencil = Some(DragStencilPayload {
                                    label: c.label.clone(),
                                    width: c.width,
                                    height: c.height,
                                    shape: c.shape.clone(),
                                    icon: None,
                                    layers: c.layers.clone(),
                                    image_data: c.image_bytes(),
                                    depth_25d: c.depth_25d,
                                    height_3d: c.height_3d,
                                    fill: None,
                                    stroke: None,
                                });
                            } else if let Some(cidx) = spawn_custom_idx {
                                let c = app.custom_stencils[cidx].clone();
                                let center = app.bridge.viewport.screen_to_world(
                                    rustflow_core::Point::new(
                                        app.bridge.viewport.screen_width * 0.5,
                                        app.bridge.viewport.screen_height * 0.5,
                                    ),
                                );
                                app.spawn_custom_stencil_at_world(&c, center);
                                if is_phone {
                                    app.show_palette = false;
                                }
                            } else if let Some(gidx) = drag_global_idx {
                                let sym = &app.admin_config.global_symbols[gidx];
                                app.dragging_stencil = Some(DragStencilPayload {
                                    label: sym.label.clone(),
                                    width: sym.width,
                                    height: sym.height,
                                    shape: parse_shape_kind(&sym.shape),
                                    icon: None,
                                    layers: Vec::new(),
                                    image_data: sym.image_b64.as_deref().and_then(decode_base64_image),
                                    depth_25d: sym.depth_25d,
                                    height_3d: sym.height_3d,
                                    fill: parse_hex_color(&sym.fill_hex),
                                    stroke: parse_hex_color(&sym.stroke_hex),
                                });
                            } else if let Some(gidx) = spawn_global_idx {
                                let sym = app.admin_config.global_symbols[gidx].clone();
                                let center = app.bridge.viewport.screen_to_world(
                                    rustflow_core::Point::new(
                                        app.bridge.viewport.screen_width * 0.5,
                                        app.bridge.viewport.screen_height * 0.5,
                                    ),
                                );
                                app.spawn_global_symbol_at_world(&sym, center);
                                if is_phone {
                                    app.show_palette = false;
                                }
                            } else if let Some(idx) = drag_group_item_idx {
                                let item = &app.bridge.palette.items()[idx];
                                app.dragging_stencil = Some(DragStencilPayload {
                                    label: item.label.clone(),
                                    width: item.default_width,
                                    height: item.default_height,
                                    shape: item.shape.clone(),
                                    icon: item.icon,
                                    layers: Vec::new(),
                                    image_data: None,
                                    depth_25d: 0.0,
                                    height_3d: 0.0,
                                    fill: None,
                                    stroke: None,
                                });
                            } else if let Some(idx) = spawn_group_item_idx {
                                let item = app.bridge.palette.items()[idx].clone();
                                app.spawn_stencil_at_center(
                                    &item.label,
                                    item.default_width,
                                    item.default_height,
                                    item.shape,
                                    item.icon,
                                );
                                if is_phone {
                                    app.show_palette = false;
                                }
                            }
                            if let Some(idx) = drag_item_idx {
                                let item = &app.palette_cache[idx];
                                app.dragging_stencil = Some(DragStencilPayload {
                                    label: item.label.clone(),
                                    width: item.default_width,
                                    height: item.default_height,
                                    shape: item.shape.clone(),
                                    icon: item.icon,
                                    layers: Vec::new(),
                                    image_data: None,
                                    depth_25d: 0.0,
                                    height_3d: 0.0,
                                    fill: None,
                                    stroke: None,
                                });
                            } else if let Some(idx) = spawn_item_idx {
                                let item = app.palette_cache[idx].clone();
                                app.spawn_stencil_at_center(
                                    &item.label,
                                    item.default_width,
                                    item.default_height,
                                    item.shape,
                                    item.icon,
                                );
                                if is_phone {
                                    app.show_palette = false;
                                }
                            }
                        }
                    });
                });
            });
        });
}

fn draw_template_mini_preview(
    painter: &egui::Painter,
    rect: egui::Rect,
    template_id: &str,
    variant_id: &str,
    accent: Color32,
    is_dark: bool,
    pri_instances: u16,
) {
    let canvas_bg = if is_dark {
        Color32::from_rgb(24, 28, 36)
    } else {
        Color32::from_rgb(248, 250, 252)
    };
    let box_bg = if is_dark {
        Color32::from_rgb(44, 51, 64)
    } else {
        Color32::WHITE
    };
    let line_col = if is_dark {
        Color32::from_rgb(100, 116, 139)
    } else {
        Color32::from_rgb(148, 163, 184)
    };
    let blue = Color32::from_rgb(59, 130, 246);
    let emerald = Color32::from_rgb(16, 185, 129);
    let amber = Color32::from_rgb(245, 158, 11);
    let purple = Color32::from_rgb(139, 92, 246);

    painter.rect_filled(rect, egui::CornerRadius::same(4), canvas_bg);
    painter.rect_stroke(
        rect,
        egui::CornerRadius::same(4),
        Stroke::new(
            0.8_f32,
            if is_dark {
                Color32::from_rgb(51, 65, 85)
            } else {
                Color32::from_rgb(226, 232, 240)
            },
        ),
        egui::StrokeKind::Inside,
    );

    let p = |nx: f32, ny: f32| -> egui::Pos2 {
        egui::Pos2::new(rect.min.x + rect.width() * nx, rect.min.y + rect.height() * ny)
    };
    let mini_box = |cx: f32, cy: f32, nw: f32, nh: f32, stroke: Color32, stacked: bool| {
        let w = rect.width() * nw;
        let h = rect.height() * nh;
        let r = egui::Rect::from_center_size(p(cx, cy), Vec2::new(w, h));
        if stacked {
            let r2 = r.translate(Vec2::new(2.5, -2.5));
            painter.rect_filled(r2, egui::CornerRadius::same(2), box_bg);
            painter.rect_stroke(
                r2,
                egui::CornerRadius::same(2),
                Stroke::new(0.8_f32, Color32::from_rgba_unmultiplied(stroke.r(), stroke.g(), stroke.b(), 150)),
                egui::StrokeKind::Inside,
            );
        }
        painter.rect_filled(r, egui::CornerRadius::same(2), box_bg);
        painter.rect_stroke(r, egui::CornerRadius::same(2), Stroke::new(1.1_f32, stroke), egui::StrokeKind::Inside);
        r
    };
    let conn = |a: egui::Pos2, b: egui::Pos2| {
        painter.line_segment([a, b], Stroke::new(1.0_f32, line_col));
    };

    let stacked = pri_instances > 1;
    let is_zk = variant_id.contains("zk") || variant_id.contains("zookeeper");

    match template_id {
        "cicd-gitops" => {
            let b1 = mini_box(0.16, 0.52, 0.16, 0.34, blue, false);
            let b2 = mini_box(0.39, 0.52, 0.17, 0.36, accent, stacked);
            let b3 = mini_box(0.62, 0.52, 0.16, 0.34, blue, false);
            let b4 = mini_box(0.84, 0.52, 0.17, 0.36, emerald, true);
            conn(b1.right_center(), b2.left_center());
            conn(b2.right_center(), b3.left_center());
            conn(b3.right_center(), b4.left_center());
        }
        "ai-rag-pipeline" => {
            let u = mini_box(0.15, 0.52, 0.16, 0.34, blue, false);
            let orch = mini_box(0.42, 0.52, 0.19, 0.38, accent, stacked);
            let vec_db = mini_box(0.74, 0.28, 0.19, 0.30, emerald, false);
            let llm = mini_box(0.74, 0.74, 0.19, 0.30, purple, false);
            conn(u.right_center(), orch.left_center());
            conn(orch.right_center(), vec_db.left_center());
            conn(orch.right_center(), llm.left_center());
        }
        "cloud-microservices" => {
            let gw = mini_box(0.15, 0.52, 0.16, 0.34, accent, false);
            let s1 = mini_box(0.44, 0.30, 0.18, 0.28, blue, stacked);
            let s2 = mini_box(0.44, 0.74, 0.18, 0.28, blue, false);
            let bus_or_db = mini_box(0.78, 0.52, 0.20, 0.38, if variant_id == "sync-rest" { emerald } else { purple }, true);
            conn(gw.right_center(), s1.left_center());
            conn(gw.right_center(), s2.left_center());
            conn(s1.right_center(), bus_or_db.left_center());
            conn(s2.right_center(), bus_or_db.left_center());
        }
        _ => {
            // Streaming / Kafka cluster topology
            let cluster_rect = egui::Rect::from_min_max(p(0.28, 0.12), p(0.72, 0.90));
            painter.rect_filled(
                cluster_rect,
                egui::CornerRadius::same(3),
                Color32::from_rgba_unmultiplied(accent.r(), accent.g(), accent.b(), if is_dark { 26 } else { 18 }),
            );
            painter.rect_stroke(
                cluster_rect,
                egui::CornerRadius::same(3),
                Stroke::new(0.8_f32, Color32::from_rgba_unmultiplied(accent.r(), accent.g(), accent.b(), 120)),
                egui::StrokeKind::Inside,
            );
            let prod = mini_box(0.13, 0.52, 0.15, 0.34, blue, false);
            let broker = mini_box(0.50, 0.64, 0.24, 0.34, accent, stacked);
            let top_ctl = mini_box(
                0.50,
                0.28,
                0.22,
                0.22,
                if is_zk { amber } else if variant_id == "serverless" || variant_id == "cloud" { purple } else { emerald },
                is_zk,
            );
            let cons = mini_box(0.87, 0.52, 0.15, 0.34, emerald, true);
            conn(prod.right_center(), broker.left_center());
            conn(top_ctl.center_bottom(), broker.center_top());
            conn(broker.right_center(), cons.left_center());
        }
    }
}

fn render_templates_tab(app: &mut BohatDrawApp, ui: &mut egui::Ui, inner_w: f32, is_phone: bool) {
    let is_dark = matches!(app.theme_mode, ThemeMode::Dark);
    let card_bg = if is_dark {
        Color32::from_rgb(38, 43, 54)
    } else {
        Color32::from_rgb(252, 253, 255)
    };
    let card_sel_bg = if is_dark {
        Color32::from_rgb(24, 52, 62)
    } else {
        Color32::from_rgb(236, 253, 245)
    };
    let muted = if is_dark {
        Color32::from_rgb(156, 163, 175)
    } else {
        Color32::from_rgb(100, 116, 139)
    };
    let teal = Color32::from_rgb(15, 118, 110);

    // Search bar
    ui.horizontal(|ui| {
        let has_q = !app.template_search.is_empty();
        let clear_w = if has_q { 24.0 } else { 0.0 };
        let search_w = (inner_w - clear_w - 4.0).max(80.0);
        ui.add(
            egui::TextEdit::singleline(&mut app.template_search)
                .hint_text("Filter Kafka, AWS, Red Hat, AI...")
                .desired_width(search_w),
        );
        if has_q && ui.small_button("x").on_hover_text("Clear search").clicked() {
            app.template_search.clear();
        }
    });
    ui.add_space(4.0);

    // Category pills with live counts
    ui.horizontal_wrapped(|ui| {
        ui.spacing_mut().item_spacing = Vec2::new(3.0, 3.0);
        for (cat, short_lbl) in [
            (crate::templates::TemplateCategory::All, "All"),
            (crate::templates::TemplateCategory::Streaming, "Kafka"),
            (crate::templates::TemplateCategory::Cloud, "Cloud"),
            (crate::templates::TemplateCategory::AiData, "AI"),
            (crate::templates::TemplateCategory::DevOps, "DevOps"),
        ] {
            let count = crate::templates::TEMPLATES
                .iter()
                .filter(|t| cat == crate::templates::TemplateCategory::All || t.category == cat)
                .count();
            let active = app.template_category == cat;
            let btn = egui::Button::new(
                RichText::new(format!("{short_lbl} {count}"))
                    .size(10.0)
                    .strong()
                    .color(if active { Color32::WHITE } else { ui.visuals().text_color() }),
            )
            .fill(if active { teal } else { ui.visuals().faint_bg_color })
            .corner_radius(10.0);
            if ui.add(btn).clicked() {
                app.template_category = cat;
            }
        }
    });
    ui.add_space(4.0);
    ui.separator();

    let q = app.template_search.trim().to_lowercase();
    let filtered: Vec<&crate::templates::DiagramTemplate> = crate::templates::TEMPLATES
        .iter()
        .filter(|t| {
            let cat_ok = app.template_category == crate::templates::TemplateCategory::All
                || t.category == app.template_category;
            if !cat_ok {
                return false;
            }
            if q.is_empty() {
                return true;
            }
            t.name.to_lowercase().contains(&q)
                || t.short_name.to_lowercase().contains(&q)
                || t.vendor.to_lowercase().contains(&q)
                || t.summary.to_lowercase().contains(&q)
                || t.variants.iter().any(|v| {
                    v.label.to_lowercase().contains(&q)
                        || v.short_label.to_lowercase().contains(&q)
                        || v.architecture_note.to_lowercase().contains(&q)
                })
        })
        .collect();

    if !filtered.is_empty() && !filtered.iter().any(|t| t.id == app.selected_template_id) {
        app.selected_template_id = filtered[0].id.to_string();
        if let Some(v0) = filtered[0].variants.first() {
            app.selected_variant_id = v0.id.to_string();
        }
    }

    let mut apply_request: Option<(String, String, bool)> = None;
    let content_w = (inner_w - 10.0).max(110.0);

    ScrollArea::vertical()
        .id_salt("palette_templates_grid_scroll")
        .auto_shrink([false, false])
        .show(ui, |ui| {
            ui.set_max_width(content_w);
            if filtered.is_empty() {
                ui.label(RichText::new("No templates match your filter.").size(11.0).color(muted));
                return;
            }
            let cols = if is_phone || content_w < 205.0 { 1usize } else { 2usize };
            let gap = 6.0_f32;
            let tile_outer_w = if cols == 1 {
                content_w
            } else {
                ((content_w - gap) * 0.5).max(72.0)
            };
            let tile_inner_w = (tile_outer_w - 14.0).max(56.0);

            for chunk in filtered.chunks(cols) {
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = gap;
                    for tpl in chunk {
                        let is_sel = tpl.id == app.selected_template_id;
                        let accent = Color32::from_rgb(
                            tpl.accent_rgb[0],
                            tpl.accent_rgb[1],
                            tpl.accent_rgb[2],
                        );
                        let resp = Frame::new()
                            .fill(if is_sel { card_sel_bg } else { card_bg })
                            .stroke(Stroke::new(
                                if is_sel { 1.8_f32 } else { 1.0_f32 },
                                if is_sel {
                                    accent
                                } else if is_dark {
                                    Color32::from_rgb(55, 65, 81)
                                } else {
                                    Color32::from_rgb(203, 213, 225)
                                },
                            ))
                            .corner_radius(6.0)
                            .inner_margin(Margin::symmetric(6, 5))
                            .show(ui, |ui| {
                                ui.vertical(|ui| {
                                    ui.set_width(tile_inner_w);
                                    ui.set_max_width(tile_inner_w);
                                    // Icon + version badge header
                                    ui.horizontal(|ui| {
                                        let (ir, _) = ui.allocate_exact_size(Vec2::splat(16.0), Sense::hover());
                                        draw_symbol_icon(ui.painter(), ir, tpl.icon);
                                        if cols == 1 {
                                            ui.add(
                                                egui::Label::new(
                                                    RichText::new(tpl.short_name).strong().size(11.5),
                                                )
                                                .truncate(),
                                            );
                                        }
                                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                                            if tpl.variants.len() > 1 {
                                                ui.label(
                                                    RichText::new(format!("{} ver", tpl.variants.len()))
                                                        .size(9.5)
                                                        .strong()
                                                        .color(accent),
                                                );
                                            }
                                        });
                                    });
                                    ui.add_space(3.0);
                                    // Mini topology preview
                                    let (pr, _) = ui.allocate_exact_size(
                                        Vec2::new(tile_inner_w, if cols == 1 { 40.0 } else { 32.0 }),
                                        Sense::hover(),
                                    );
                                    let pv_id = if is_sel {
                                        app.selected_variant_id.as_str()
                                    } else {
                                        tpl.variants.first().map(|v| v.id).unwrap_or("")
                                    };
                                    draw_template_mini_preview(
                                        ui.painter(),
                                        pr,
                                        tpl.id,
                                        pv_id,
                                        accent,
                                        is_dark,
                                        app.template_config.primary_instances,
                                    );
                                    ui.add_space(3.0);
                                    if cols > 1 {
                                        ui.add(
                                            egui::Label::new(
                                                RichText::new(tpl.short_name).strong().size(11.0),
                                            )
                                            .truncate(),
                                        );
                                    }
                                    ui.add(
                                        egui::Label::new(RichText::new(tpl.vendor).size(9.5).color(muted))
                                            .truncate(),
                                    );
                                });
                            })
                            .response
                            .interact(Sense::click())
                            .on_hover_text(format!("{}\n\nClick to configure, double-click to insert.", tpl.summary));

                        if resp.clicked() {
                            app.selected_template_id = tpl.id.to_string();
                            if !tpl.variants.iter().any(|v| v.id == app.selected_variant_id) {
                                if let Some(v0) = tpl.variants.first() {
                                    app.selected_variant_id = v0.id.to_string();
                                }
                            }
                        }
                        if resp.double_clicked() {
                            app.selected_template_id = tpl.id.to_string();
                            let vid = if tpl.variants.iter().any(|v| v.id == app.selected_variant_id) {
                                app.selected_variant_id.clone()
                            } else {
                                tpl.variants.first().map(|v| v.id.to_string()).unwrap_or_default()
                            };
                            app.selected_variant_id = vid.clone();
                            apply_request = Some((tpl.id.to_string(), vid, true));
                        }
                    }
                });
                ui.add_space(5.0);
            }

            // Configurator card for selected template (scrolls cleanly with the list on small screens)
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
                let drawer_inner_w = (content_w - 16.0).max(96.0);
                ui.add_space(2.0);
                ui.separator();
                ui.add_space(4.0);
                Frame::new()
                    .fill(if is_dark {
                        Color32::from_rgb(31, 36, 46)
                    } else {
                        Color32::from_rgb(241, 245, 249)
                    })
                    .stroke(Stroke::new(
                        1.0_f32,
                        Color32::from_rgba_unmultiplied(accent.r(), accent.g(), accent.b(), 140),
                    ))
                    .corner_radius(6.0)
                    .inner_margin(Margin::symmetric(7, 6))
                    .show(ui, |ui| {
                        ui.set_width(drawer_inner_w);
                        ui.set_max_width(drawer_inner_w);
                        ui.horizontal(|ui| {
                            let (ir, _) = ui.allocate_exact_size(Vec2::splat(15.0), Sense::hover());
                            draw_symbol_icon(ui.painter(), ir, tpl.icon);
                            ui.add(
                                egui::Label::new(RichText::new(tpl.short_name).strong().size(11.5))
                                    .truncate(),
                            );
                        });
                        ui.add_space(4.0);

                        // Live mini-architecture preview for the active version
                        let (pr, _) = ui.allocate_exact_size(
                            Vec2::new(drawer_inner_w, 44.0),
                            Sense::hover(),
                        );
                        draw_template_mini_preview(
                            ui.painter(),
                            pr,
                            tpl.id,
                            &app.selected_variant_id,
                            accent,
                            is_dark,
                            app.template_config.primary_instances,
                        );
                        ui.add_space(5.0);

                        // Segmented version pills
                        let mut active_note = "";
                        ui.horizontal_wrapped(|ui| {
                            ui.spacing_mut().item_spacing = Vec2::new(4.0, 4.0);
                            for var in tpl.variants {
                                let v_sel = app.selected_variant_id == var.id;
                                if v_sel {
                                    active_note = var.architecture_note;
                                }
                                let btn = egui::Button::new(
                                    RichText::new(var.short_label)
                                        .size(10.0)
                                        .strong()
                                        .color(if v_sel { Color32::WHITE } else { ui.visuals().text_color() }),
                                )
                                .fill(if v_sel { accent } else { card_bg })
                                .corner_radius(4.0);
                                if ui.add(btn).on_hover_text(var.label).clicked() {
                                    app.selected_variant_id = var.id.to_string();
                                    active_note = var.architecture_note;
                                }
                            }
                        });
                        if !active_note.is_empty() {
                            ui.add_space(2.0);
                            ui.add(
                                egui::Label::new(RichText::new(active_note).size(9.5).color(muted))
                                    .wrap(),
                            );
                        }

                        ui.add_space(5.0);
                        let (l_pri, l_ctl, l_wrk) = crate::templates::template_config_labels(tpl.id);
                        for (lbl, val) in [
                            (l_pri, &mut app.template_config.primary_instances),
                            (l_ctl, &mut app.template_config.control_instances),
                            (l_wrk, &mut app.template_config.worker_instances),
                        ] {
                            ui.horizontal(|ui| {
                                ui.add(egui::Label::new(RichText::new(lbl).size(10.0)).truncate());
                                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                                    if ui.small_button("+").clicked() && *val < 99 {
                                        *val += 1;
                                    }
                                    ui.add(egui::DragValue::new(val).range(1..=99).prefix("x"));
                                    if ui.small_button("-").clicked() && *val > 1 {
                                        *val -= 1;
                                    }
                                });
                            });
                        }

                        ui.add_space(6.0);
                        ui.horizontal(|ui| {
                            let btn_w = ((drawer_inner_w - 6.0) * 0.5).max(46.0);
                            if ui
                                .add_sized(
                                    [btn_w, 26.0],
                                    egui::Button::new(
                                        RichText::new("+ Insert")
                                            .size(10.5)
                                            .strong()
                                            .color(Color32::WHITE),
                                    )
                                    .fill(teal),
                                )
                                .on_hover_text("Insert template below existing diagram")
                                .clicked()
                            {
                                apply_request = Some((
                                    tpl.id.to_string(),
                                    app.selected_variant_id.clone(),
                                    true,
                                ));
                            }
                            if ui
                                .add_sized(
                                    [btn_w, 26.0],
                                    egui::Button::new(RichText::new("Replace").size(10.5).strong()),
                                )
                                .on_hover_text("Clear current canvas and load this template")
                                .clicked()
                            {
                                apply_request = Some((
                                    tpl.id.to_string(),
                                    app.selected_variant_id.clone(),
                                    false,
                                ));
                            }
                        });
                    });
            }
        });

    if let Some((tid, vid, append)) = apply_request {
        app.apply_diagram_template(&tid, &vid, append);
        if is_phone {
            app.show_palette = false;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_category_and_symbol_disable_matching() {
        let mut cfg = AdminAppConfig::default();
        cfg.disabled_categories = vec!["aws".to_string(), "Isometric25D".to_string()];
        cfg.disabled_symbols = vec!["aws_ec2".to_string()];

        assert_eq!(category_key(StencilCategory::Aws), "Aws");
        assert_eq!(category_key(StencilCategory::Isometric25D), "Isometric25D");
        assert!(is_category_disabled(&cfg, StencilCategory::Aws));
        assert!(is_category_disabled(&cfg, StencilCategory::Isometric25D));
        assert!(!is_category_disabled(&cfg, StencilCategory::Gcp));

        assert!(is_symbol_disabled(&cfg, "AWS_EC2"));
        assert!(!is_symbol_disabled(&cfg, "aws_s3"));
    }
}

