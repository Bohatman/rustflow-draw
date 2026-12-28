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
        StencilCategory::TeamAgileAi => "TeamAgileAi",
        StencilCategory::ChartsTimelines => "ChartsTimelines",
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
        StencilCategory::TeamAgileAi => 1 << 13,
        StencilCategory::ChartsTimelines => 1 << 14,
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
                    let all_cats_raw: [(StencilCategory, &str, &str, Option<Color32>); 14] = [
                        (StencilCategory::Isometric25D, "2.5D Isometric Models", "2.5D", Some(Color32::from_rgb(99, 102, 241))),
                        (StencilCategory::TeamAgileAi, "Team, Agile & AI Agents", "AI/Team", Some(Color32::from_rgb(124, 58, 237))),
                        (StencilCategory::ChartsTimelines, "Charts & Timelines", "Charts", Some(Color32::from_rgb(5, 150, 105))),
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

                        // Sub-group Filter Chips when AWS/Azure or TeamAgileAi is selected
                        let has_cloud_sub = app
                            .palette_selected_cats
                            .iter()
                            .any(|c| matches!(c, StencilCategory::Aws | StencilCategory::Azure));
                        let has_team_ai_sub = app
                            .palette_selected_cats
                            .iter()
                            .any(|c| matches!(c, StencilCategory::TeamAgileAi));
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
                        } else if has_team_ai_sub {
                            ui.add_space(4.0);
                            let subgroups = [
                                (None, "All"),
                                (Some("Human"), "Human"),
                                (Some("Agile"), "Agile"),
                                (Some("AI Agents"), "AI Agents"),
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

                        let sections: [(StencilCategory, &'static str, Option<Color32>); 14] = [
                            (StencilCategory::Isometric25D, "2.5D Isometric Models", Some(Color32::from_rgb(99, 102, 241))),
                            (StencilCategory::TeamAgileAi, "Team, Agile & AI Agents", Some(Color32::from_rgb(124, 58, 237))),
                            (StencilCategory::ChartsTimelines, "Charts & Timelines", Some(Color32::from_rgb(5, 150, 105))),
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
                                                                let display_lbl = item
                                                                    .label
                                                                    .strip_prefix("2.5D ")
                                                                    .unwrap_or(&item.label);
                                                                let max_c = if cols == 3 { 11 } else { 15 };
                                                                let short_lbl: String = if display_lbl.chars().count() > max_c {
                                                                    format!(
                                                                        "{}..",
                                                                        display_lbl.chars().take(max_c - 2).collect::<String>()
                                                                    )
                                                                } else {
                                                                    display_lbl.to_string()
                                                                };
                                                                ui.painter().text(
                                                                    egui::Pos2::new(rect.center().x, rect.max.y - 10.0),
                                                                    Align2::CENTER_CENTER,
                                                                    short_lbl,
                                                                    FontId::proportional(9.5),
                                                                    ui.visuals().text_color(),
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
                                                                let display_lbl = item
                                                                    .label
                                                                    .strip_prefix("2.5D ")
                                                                    .unwrap_or(&item.label);
                                                                let max_c = if cols == 3 { 11 } else { 15 };
                                                                let short_lbl: String = if display_lbl.chars().count() > max_c {
                                                                    format!(
                                                                        "{}..",
                                                                        display_lbl.chars().take(max_c - 2).collect::<String>()
                                                                    )
                                                                } else {
                                                                    display_lbl.to_string()
                                                                };
                                                                ui.painter().text(
                                                                    egui::Pos2::new(rect.center().x, rect.max.y - 10.0),
                                                                    Align2::CENTER_CENTER,
                                                                    short_lbl,
                                                                    FontId::proportional(9.5),
                                                                    ui.visuals().text_color(),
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

fn draw_template_labeled_preview(
    painter: &egui::Painter,
    rect: egui::Rect,
    template_id: &str,
    variant_id: &str,
    accent: Color32,
    is_dark: bool,
    cfg: crate::templates::TemplateConfig,
) {
    let canvas_bg = if is_dark {
        Color32::from_rgb(20, 24, 32)
    } else {
        Color32::from_rgb(248, 250, 252)
    };
    let box_bg = if is_dark {
        Color32::from_rgb(38, 45, 58)
    } else {
        Color32::WHITE
    };
    let txt_col = if is_dark {
        Color32::from_rgb(241, 245, 249)
    } else {
        Color32::from_rgb(15, 23, 42)
    };
    let line_col = if is_dark {
        Color32::from_rgb(148, 163, 184)
    } else {
        Color32::from_rgb(100, 116, 139)
    };
    let blue = Color32::from_rgb(59, 130, 246);
    let emerald = Color32::from_rgb(16, 185, 129);
    let amber = Color32::from_rgb(245, 158, 11);
    let purple = Color32::from_rgb(139, 92, 246);

    painter.rect_filled(rect, egui::CornerRadius::same(5), canvas_bg);
    painter.rect_stroke(
        rect,
        egui::CornerRadius::same(5),
        Stroke::new(
            1.0_f32,
            if is_dark {
                Color32::from_rgb(51, 65, 85)
            } else {
                Color32::from_rgb(203, 213, 225)
            },
        ),
        egui::StrokeKind::Inside,
    );

    let p = |nx: f32, ny: f32| -> egui::Pos2 {
        egui::Pos2::new(rect.min.x + rect.width() * nx, rect.min.y + rect.height() * ny)
    };
    let font = FontId::proportional(if rect.width() < 185.0 { 7.8 } else { 8.6 });
    let labeled_box = |cx: f32, cy: f32, nw: f32, nh: f32, label: &str, stroke: Color32, count: u16| {
        let w = (rect.width() * nw).max(28.0);
        let h = (rect.height() * nh).max(16.0);
        let r = egui::Rect::from_center_size(p(cx, cy), Vec2::new(w, h));
        if count > 1 {
            let r2 = r.translate(Vec2::new(2.5, -2.5));
            painter.rect_filled(r2, egui::CornerRadius::same(3), box_bg);
            painter.rect_stroke(
                r2,
                egui::CornerRadius::same(3),
                Stroke::new(0.8_f32, Color32::from_rgba_unmultiplied(stroke.r(), stroke.g(), stroke.b(), 150)),
                egui::StrokeKind::Inside,
            );
        }
        painter.rect_filled(r, egui::CornerRadius::same(3), box_bg);
        painter.rect_stroke(r, egui::CornerRadius::same(3), Stroke::new(1.2_f32, stroke), egui::StrokeKind::Inside);
        let text = if count > 1 {
            format!("{label} x{count}")
        } else {
            label.to_string()
        };
        painter.text(r.center(), Align2::CENTER_CENTER, text, font.clone(), txt_col);
        r
    };
    let arrow = |a: egui::Pos2, b: egui::Pos2| {
        painter.line_segment([a, b], Stroke::new(1.1_f32, line_col));
        let dir = (b - a).normalized();
        let perp = Vec2::new(-dir.y, dir.x);
        let tip = b;
        let p1 = tip - dir * 4.0 + perp * 2.2;
        let p2 = tip - dir * 4.0 - perp * 2.2;
        painter.line_segment([tip, p1], Stroke::new(1.1_f32, line_col));
        painter.line_segment([tip, p2], Stroke::new(1.1_f32, line_col));
    };

    let pri = cfg.primary_instances;
    let ctl = cfg.control_instances;
    let wrk = cfg.worker_instances;
    let is_zk = variant_id.contains("zk") || variant_id.contains("zookeeper");

    match template_id {
        "cicd-gitops" => {
            let b1 = labeled_box(0.15, 0.50, 0.20, 0.34, "Git", blue, 1);
            let b2 = labeled_box(0.42, 0.50, 0.24, 0.36, "CI", accent, pri);
            let b3 = labeled_box(0.76, 0.50, 0.28, 0.36, "K8s", emerald, wrk);
            arrow(b1.right_center(), b2.left_center());
            arrow(b2.right_center(), b3.left_center());
        }
        "k8s-production" => {
            let gw = labeled_box(0.16, 0.50, 0.24, 0.34, if variant_id == "ingress-nginx" { "Ingress" } else { "GW API" }, accent, 1);
            let pods = labeled_box(0.52, 0.50, 0.28, 0.36, "Pods", blue, pri);
            let db = labeled_box(0.84, 0.50, 0.22, 0.36, "DB", emerald, ctl);
            arrow(gw.right_center(), pods.left_center());
            arrow(pods.right_center(), db.left_center());
        }
        "observability-otel" => {
            let apps = labeled_box(0.14, 0.50, 0.20, 0.34, "Apps", blue, 1);
            let col = labeled_box(0.44, 0.50, 0.26, 0.36, if variant_id == "elk-stack" { "Logstash" } else { "OTel" }, amber, pri);
            let dst = labeled_box(0.80, 0.50, 0.28, 0.36, if variant_id == "elk-stack" { "ES+Kib" } else { "Grafana" }, emerald, wrk);
            arrow(apps.right_center(), col.left_center());
            arrow(col.right_center(), dst.left_center());
        }
        "redis-caching" => {
            let app = labeled_box(0.15, 0.50, 0.22, 0.34, "App", blue, wrk);
            let red_box = labeled_box(0.50, 0.28, 0.30, 0.32, "Redis", Color32::from_rgb(220, 38, 38), pri);
            let db = labeled_box(0.50, 0.74, 0.30, 0.32, "Postgres", emerald, ctl);
            let snap = labeled_box(0.85, 0.50, 0.20, 0.34, "S3", emerald, 1);
            arrow(app.right_center(), red_box.left_center());
            arrow(app.right_center(), db.left_center());
            arrow(red_box.right_center(), snap.left_center());
        }
        "oauth-oidc-auth" => {
            let cli = labeled_box(0.15, 0.50, 0.20, 0.34, "Client", blue, 1);
            let idp = labeled_box(0.48, 0.28, 0.28, 0.32, "OIDC", amber, pri);
            let gw = labeled_box(0.48, 0.74, 0.28, 0.32, if variant_id == "bff-pattern" { "BFF" } else { "API GW" }, accent, ctl);
            let api = labeled_box(0.84, 0.50, 0.22, 0.34, "API", emerald, wrk);
            arrow(cli.right_center(), idp.left_center());
            arrow(cli.right_center(), gw.left_center());
            arrow(gw.right_center(), api.left_center());
        }
        "pattern-cqrs" => {
            let w = labeled_box(0.16, 0.28, 0.24, 0.32, "Cmd", accent, pri);
            let r = labeled_box(0.16, 0.74, 0.24, 0.32, "Query", emerald, wrk);
            let es = labeled_box(0.54, 0.28, 0.30, 0.32, if variant_id == "cqrs-simple" { "WriteDB" } else { "Events" }, purple, ctl);
            let rdb = labeled_box(0.54, 0.74, 0.30, 0.32, "ReadDB", emerald, 1);
            let prj = labeled_box(0.86, 0.50, 0.20, 0.36, "Sync", purple, 1);
            arrow(w.right_center(), es.left_center());
            arrow(es.right_center(), prj.left_center());
            arrow(prj.left_center(), rdb.right_center());
            arrow(r.right_center(), rdb.left_center());
        }
        "pattern-saga" => {
            let ord = labeled_box(0.15, 0.50, 0.22, 0.34, "Order", blue, 1);
            let mid = labeled_box(0.48, 0.50, 0.28, 0.36, if variant_id == "choreography" { "Kafka" } else { "Saga" }, purple, ctl);
            let s1 = labeled_box(0.83, 0.28, 0.24, 0.32, "Pay", emerald, pri);
            let s2 = labeled_box(0.83, 0.74, 0.24, 0.32, "Inv", amber, wrk);
            arrow(ord.right_center(), mid.left_center());
            arrow(mid.right_center(), s1.left_center());
            arrow(mid.right_center(), s2.left_center());
        }
        "pattern-outbox-cdc" => {
            let svc = labeled_box(0.14, 0.50, 0.20, 0.34, "Svc", blue, pri);
            let db = labeled_box(0.42, 0.50, 0.24, 0.34, "Outbox", emerald, ctl);
            let cdc = labeled_box(0.68, 0.50, 0.20, 0.34, if variant_id == "polling-relay" { "Relay" } else { "CDC" }, amber, 1);
            let mq = labeled_box(0.90, 0.50, 0.16, 0.34, "MQ", purple, 1);
            arrow(svc.right_center(), db.left_center());
            arrow(db.right_center(), cdc.left_center());
            arrow(cdc.right_center(), mq.left_center());
        }
        "pattern-strangler" => {
            let cli = labeled_box(0.15, 0.50, 0.20, 0.34, "Client", blue, 1);
            let fac = labeled_box(0.46, 0.50, 0.26, 0.36, "Facade", amber, 1);
            let m = labeled_box(0.82, 0.28, 0.26, 0.32, "Modern", emerald, pri);
            let l = labeled_box(0.82, 0.74, 0.26, 0.32, "Legacy", Color32::from_rgb(100, 116, 139), wrk);
            arrow(cli.right_center(), fac.left_center());
            arrow(fac.right_center(), m.left_center());
            arrow(fac.right_center(), l.left_center());
        }
        "pattern-circuit-breaker" => {
            let rl = labeled_box(0.15, 0.50, 0.22, 0.34, "RateLim", Color32::from_rgb(220, 38, 38), 1);
            let cb = labeled_box(0.47, 0.50, 0.26, 0.36, "CB", amber, pri);
            let ok = labeled_box(0.82, 0.28, 0.26, 0.32, "Service", emerald, ctl);
            let dlq = labeled_box(0.82, 0.74, 0.26, 0.32, "DLQ", Color32::from_rgb(220, 38, 38), wrk);
            arrow(rl.right_center(), cb.left_center());
            arrow(cb.right_center(), ok.left_center());
            arrow(cb.right_center(), dlq.left_center());
        }
        "lakehouse-medallion" => {
            let b1 = labeled_box(0.15, 0.50, 0.22, 0.34, "Bronze", amber, pri);
            let b2 = labeled_box(0.49, 0.50, 0.24, 0.34, "Silver", blue, ctl);
            let b3 = labeled_box(0.84, 0.50, 0.24, 0.34, "Gold/BI", emerald, wrk);
            arrow(b1.right_center(), b2.left_center());
            arrow(b2.right_center(), b3.left_center());
        }
        "modern-data-stack" => {
            let b1 = labeled_box(0.15, 0.50, 0.22, 0.34, if variant_id == "airflow-etl" { "Airflow" } else { "ELT" }, blue, pri);
            let b2 = labeled_box(0.50, 0.50, 0.28, 0.36, "WH+dbt", accent, ctl);
            let b3 = labeled_box(0.85, 0.50, 0.22, 0.34, "BI/ML", emerald, wrk);
            arrow(b1.right_center(), b2.left_center());
            arrow(b2.right_center(), b3.left_center());
        }
        "multi-region-dr" => {
            let dns = labeled_box(0.15, 0.50, 0.20, 0.34, "DNS", blue, 1);
            let r1 = labeled_box(0.48, 0.28, 0.26, 0.32, "Reg A", emerald, pri);
            let r2 = labeled_box(0.48, 0.74, 0.26, 0.32, "Reg B", amber, wrk);
            let db = labeled_box(0.84, 0.50, 0.24, 0.36, "DB", emerald, ctl);
            arrow(dns.right_center(), r1.left_center());
            arrow(dns.right_center(), r2.left_center());
            arrow(r1.right_center(), db.left_center());
            arrow(r2.right_center(), db.left_center());
        }
        "aws-serverless" => {
            let gw = labeled_box(0.15, 0.50, 0.22, 0.34, "APIGW", amber, 1);
            let fn_b = labeled_box(0.49, 0.50, 0.26, 0.36, "Lambda", amber, pri);
            let db = labeled_box(0.84, 0.50, 0.24, 0.34, "DDB", emerald, ctl);
            arrow(gw.right_center(), fn_b.left_center());
            arrow(fn_b.right_center(), db.left_center());
        }
        "service-mesh" => {
            let ig = labeled_box(0.15, 0.50, 0.20, 0.34, "Ingress", blue, 1);
            let s1 = labeled_box(0.48, 0.50, 0.26, 0.36, "EnvoyA", accent, pri);
            let s2 = labeled_box(0.83, 0.50, 0.26, 0.36, "EnvoyB", emerald, pri);
            arrow(ig.right_center(), s1.left_center());
            arrow(s1.right_center(), s2.left_center());
        }
        "graphql-federation" => {
            let rt = labeled_box(0.18, 0.50, 0.26, 0.36, "Router", purple, pri);
            let s1 = labeled_box(0.68, 0.26, 0.34, 0.30, "Users SG", blue, ctl);
            let s2 = labeled_box(0.68, 0.74, 0.34, 0.30, "Orders SG", emerald, ctl);
            arrow(rt.right_center(), s1.left_center());
            arrow(rt.right_center(), s2.left_center());
        }
        "rabbitmq-amqp" => {
            let ex = labeled_box(0.18, 0.50, 0.26, 0.36, "Exch", amber, pri);
            let q1 = labeled_box(0.54, 0.28, 0.24, 0.30, "Queue", emerald, ctl);
            let q2 = labeled_box(0.54, 0.74, 0.24, 0.30, if variant_id == "fanout-pubsub" { "Queue2" } else { "DLQ" }, Color32::from_rgb(220, 38, 38), 1);
            let w = labeled_box(0.86, 0.50, 0.20, 0.34, "Work", blue, wrk);
            arrow(ex.right_center(), q1.left_center());
            arrow(ex.right_center(), q2.left_center());
            arrow(q1.right_center(), w.left_center());
        }
        "webhook-delivery" => {
            let a = labeled_box(0.15, 0.50, 0.20, 0.34, "API", blue, pri);
            let w = labeled_box(0.48, 0.50, 0.26, 0.34, "Worker", accent, wrk);
            let t = labeled_box(0.84, 0.28, 0.24, 0.30, "200 OK", emerald, 1);
            let d = labeled_box(0.84, 0.74, 0.24, 0.30, "DLQ", Color32::from_rgb(220, 38, 38), 1);
            arrow(a.right_center(), w.left_center());
            arrow(w.right_center(), t.left_center());
            arrow(w.right_center(), d.left_center());
        }
        "db-sharding" => {
            let r = labeled_box(0.18, 0.50, 0.26, 0.36, if variant_id == "read-replicas" { "Primary" } else { "Router" }, accent, 1);
            let s1 = labeled_box(0.72, 0.26, 0.36, 0.30, "Shard 1", emerald, ctl);
            let s2 = labeled_box(0.72, 0.74, 0.36, 0.30, "Shard 2", emerald, ctl);
            arrow(r.right_center(), s1.left_center());
            arrow(r.right_center(), s2.left_center());
        }
        "deployment-strategy" => {
            let lb = labeled_box(0.17, 0.50, 0.24, 0.36, "LB", blue, 1);
            let b1 = labeled_box(0.68, 0.26, 0.36, 0.30, if variant_id == "canary-rollout" { "90% Stb" } else { "Blue" }, blue, pri);
            let b2 = labeled_box(0.68, 0.74, 0.36, 0.30, if variant_id == "canary-rollout" { "10% Can" } else { "Green" }, emerald, wrk);
            arrow(lb.right_center(), b1.left_center());
            arrow(lb.right_center(), b2.left_center());
        }
        "net-vpc-subnets" => {
            let p1 = labeled_box(0.15, 0.50, 0.22, 0.34, if variant_id == "hub-spoke-tgw" { "DMZ" } else { "Public" }, amber, 1);
            let p2 = labeled_box(0.50, 0.50, 0.26, 0.36, if variant_id == "hub-spoke-tgw" { "TGW" } else { "Private" }, blue, pri);
            let p3 = labeled_box(0.85, 0.50, 0.22, 0.34, if variant_id == "hub-spoke-tgw" { "Spokes" } else { "Isol DB" }, emerald, wrk);
            arrow(p1.right_center(), p2.left_center());
            arrow(p2.right_center(), p3.left_center());
        }
        "net-hybrid-vpn" => {
            let dc = labeled_box(0.15, 0.50, 0.22, 0.34, if variant_id == "zero-trust-ztna" { "User" } else { "OnPrem" }, blue, 1);
            let tn = labeled_box(0.50, 0.50, 0.28, 0.36, if variant_id == "zero-trust-ztna" { "ZTNA" } else { "DX+VPN" }, accent, pri);
            let cl = labeled_box(0.85, 0.50, 0.22, 0.34, "VPC", emerald, wrk);
            arrow(dc.right_center(), tn.left_center());
            arrow(tn.right_center(), cl.left_center());
        }
        "net-dmz-waf" => {
            let w = labeled_box(0.14, 0.50, 0.20, 0.34, "WAF", Color32::from_rgb(220, 38, 38), pri);
            let d = labeled_box(0.44, 0.50, 0.24, 0.34, "DMZ", amber, 1);
            let f = labeled_box(0.70, 0.50, 0.18, 0.34, "FW", Color32::from_rgb(220, 38, 38), ctl);
            let c = labeled_box(0.91, 0.50, 0.16, 0.34, "LAN", emerald, 1);
            arrow(w.right_center(), d.left_center());
            arrow(d.right_center(), f.left_center());
            arrow(f.right_center(), c.left_center());
        }
        "net-cdn-lb" => {
            let b1 = labeled_box(0.15, 0.50, 0.22, 0.34, "DNS/CDN", blue, pri);
            let b2 = labeled_box(0.50, 0.50, 0.24, 0.34, "L7 LB", accent, ctl);
            let b3 = labeled_box(0.85, 0.50, 0.22, 0.34, "Origin", emerald, wrk);
            arrow(b1.right_center(), b2.left_center());
            arrow(b2.right_center(), b3.left_center());
        }
        "sysdesign-high-scale" => {
            let c1 = labeled_box(0.16, 0.50, 0.24, 0.34, if variant_id == "social-feed" { "APIGW" } else { "WS GW" }, purple, pri);
            let c2 = labeled_box(0.51, 0.50, 0.26, 0.36, "Redis", Color32::from_rgb(220, 38, 38), ctl);
            let c3 = labeled_box(0.85, 0.50, 0.22, 0.34, "Store", emerald, wrk);
            arrow(c1.right_center(), c2.left_center());
            arrow(c2.right_center(), c3.left_center());
        }
        "ai-rag-pipeline" => {
            let u = labeled_box(0.14, 0.50, 0.20, 0.32, "User", blue, 1);
            let orch = labeled_box(0.44, 0.50, 0.26, 0.36, "Agent", accent, pri);
            let vec_db = labeled_box(0.80, 0.26, 0.28, 0.32, "Vector", emerald, ctl);
            let llm = labeled_box(0.80, 0.74, 0.28, 0.32, if variant_id == "azure-openai" { "OpenAI" } else { "Bedrock" }, purple, wrk);
            arrow(u.right_center(), orch.left_center());
            arrow(orch.right_center(), vec_db.left_center());
            arrow(orch.right_center(), llm.left_center());
        }
        "cloud-microservices" => {
            let gw = labeled_box(0.15, 0.50, 0.22, 0.34, "API GW", accent, 1);
            let svc = labeled_box(0.48, 0.30, 0.28, 0.32, "Svc", blue, pri);
            let bus = labeled_box(
                0.48,
                0.74,
                0.28,
                0.32,
                if variant_id == "sync-rest" { "Redis" } else { "Kafka" },
                if variant_id == "sync-rest" { Color32::from_rgb(220, 38, 38) } else { purple },
                if variant_id == "sync-rest" { 1 } else { pri },
            );
            let db = labeled_box(0.83, 0.50, 0.24, 0.36, "DB", emerald, ctl);
            arrow(gw.right_center(), svc.left_center());
            arrow(svc.center_bottom(), bus.center_top());
            arrow(svc.right_center(), db.left_center());
            arrow(bus.right_center(), db.left_center());
        }
        _ => {
            // Streaming / Kafka cluster topology
            let cluster_rect = egui::Rect::from_min_max(p(0.28, 0.08), p(0.72, 0.92));
            painter.rect_filled(
                cluster_rect,
                egui::CornerRadius::same(4),
                Color32::from_rgba_unmultiplied(accent.r(), accent.g(), accent.b(), if is_dark { 24 } else { 16 }),
            );
            painter.rect_stroke(
                cluster_rect,
                egui::CornerRadius::same(4),
                Stroke::new(0.9_f32, Color32::from_rgba_unmultiplied(accent.r(), accent.g(), accent.b(), 130)),
                egui::StrokeKind::Inside,
            );
            let prod = labeled_box(0.13, 0.52, 0.21, 0.34, "Prod", blue, 1);
            let (top_lbl, top_col, top_cnt) = if is_zk {
                ("ZK", amber, ctl)
            } else if variant_id == "serverless" {
                ("Lambda", amber, wrk)
            } else if variant_id == "cloud" {
                ("Flink", purple, 1)
            } else if template_id == "azure-eventhubs-kafka" {
                ("Capture", emerald, 1)
            } else {
                ("KRaft", emerald, ctl)
            };
            let core_lbl = match (template_id, variant_id) {
                ("confluent-kafka", "cloud") => "Kora",
                ("aws-msk", "serverless") => "MSK",
                ("azure-eventhubs-kafka", _) => "EventHub",
                _ => "Broker",
            };
            let top_ctl = labeled_box(0.50, 0.27, 0.36, 0.28, top_lbl, top_col, top_cnt);
            let broker = labeled_box(0.50, 0.70, 0.38, 0.32, core_lbl, accent, if variant_id == "serverless" { 1 } else { pri });
            let cons = labeled_box(0.87, 0.52, 0.22, 0.34, "Cons", emerald, wrk);
            arrow(prod.right_center(), broker.left_center());
            arrow(top_ctl.center_bottom(), broker.center_top());
            arrow(broker.right_center(), cons.left_center());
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
                .hint_text("Filter Kafka, VPC, VPN, K8s, CQRS, Saga...")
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
            (crate::templates::TemplateCategory::Network, "Network"),
            (crate::templates::TemplateCategory::Patterns, "Patterns"),
            (crate::templates::TemplateCategory::AiData, "AI/Data"),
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

            let card_inner_w = (content_w - 16.0).max(90.0);

            for tpl in &filtered {
                let is_sel = tpl.id == app.selected_template_id;
                let accent = Color32::from_rgb(
                    tpl.accent_rgb[0],
                    tpl.accent_rgb[1],
                    tpl.accent_rgb[2],
                );
                if is_sel && !tpl.variants.iter().any(|v| v.id == app.selected_variant_id) {
                    if let Some(v0) = tpl.variants.first() {
                        app.selected_variant_id = v0.id.to_string();
                    }
                }

                let mut variant_clicked = false;
                let card_resp = Frame::new()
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
                    .inner_margin(Margin::symmetric(7, 6))
                    .show(ui, |ui| {
                        ui.vertical(|ui| {
                            ui.set_width(card_inner_w);
                            ui.set_max_width(card_inner_w);

                            // Full-width clickable header row: icon + title + vendor + chevron
                            let hdr = ui.horizontal(|ui| {
                                ui.set_width(card_inner_w);
                                let (ir, _) = ui.allocate_exact_size(Vec2::splat(18.0), Sense::hover());
                                draw_symbol_icon(ui.painter(), ir, tpl.icon);
                                ui.vertical(|ui| {
                                    ui.add(
                                        egui::Label::new(
                                            RichText::new(tpl.short_name).strong().size(11.5),
                                        )
                                        .selectable(false)
                                        .truncate(),
                                    );
                                    ui.add(
                                        egui::Label::new(
                                            RichText::new(tpl.vendor).size(9.5).color(muted),
                                        )
                                        .selectable(false)
                                        .truncate(),
                                    );
                                });
                                ui.with_layout(
                                    egui::Layout::right_to_left(egui::Align::Center),
                                    |ui| {
                                        ui.add(
                                            egui::Label::new(
                                                RichText::new(if is_sel { "v" } else { ">" })
                                                    .size(10.5)
                                                    .strong()
                                                    .color(if is_sel { accent } else { muted }),
                                            )
                                            .selectable(false),
                                        );
                                    },
                                );
                            });
                            let hdr_click = ui
                                .interact(
                                    hdr.response.rect,
                                    ui.id().with(("tpl_hdr", tpl.id)),
                                    Sense::click(),
                                )
                                .on_hover_cursor(egui::CursorIcon::PointingHand);
                            if hdr_click.clicked() {
                                app.selected_template_id = tpl.id.to_string();
                                if !tpl.variants.iter().any(|v| v.id == app.selected_variant_id) {
                                    if let Some(v0) = tpl.variants.first() {
                                        app.selected_variant_id = v0.id.to_string();
                                    }
                                }
                            }

                            // Clickable version pills right on the card
                            ui.add_space(4.0);
                            ui.horizontal_wrapped(|ui| {
                                ui.spacing_mut().item_spacing = Vec2::new(4.0, 3.0);
                                for var in tpl.variants {
                                    let v_sel = is_sel && app.selected_variant_id == var.id;
                                    let btn = egui::Button::new(
                                        RichText::new(var.short_label)
                                            .size(9.8)
                                            .strong()
                                            .color(if v_sel {
                                                Color32::WHITE
                                            } else {
                                                ui.visuals().text_color()
                                            }),
                                    )
                                    .fill(if v_sel {
                                        accent
                                    } else {
                                        ui.visuals().faint_bg_color
                                    })
                                    .corner_radius(4.0);
                                    if ui.add(btn).on_hover_text(var.label).clicked() {
                                        app.selected_template_id = tpl.id.to_string();
                                        app.selected_variant_id = var.id.to_string();
                                        variant_clicked = true;
                                    }
                                }
                            });

                            // Expanded inline labeled diagram preview + instances + actions for selected card
                            if is_sel {
                                ui.add_space(5.0);
                                let (pr, p_resp) = ui.allocate_exact_size(
                                    Vec2::new(card_inner_w, 72.0),
                                    Sense::click(),
                                );
                                draw_template_labeled_preview(
                                    ui.painter(),
                                    pr,
                                    tpl.id,
                                    &app.selected_variant_id,
                                    accent,
                                    is_dark,
                                    app.template_config,
                                );
                                if p_resp
                                    .on_hover_text("Click to open full-size interactive diagram preview")
                                    .clicked()
                                {
                                    app.show_template_preview = true;
                                }

                                if let Some(v) = tpl.variants.iter().find(|v| v.id == app.selected_variant_id) {
                                    ui.add_space(3.0);
                                    ui.add(
                                        egui::Label::new(
                                            RichText::new(v.architecture_note).size(9.5).color(muted),
                                        )
                                        .wrap(),
                                    );
                                }

                                ui.add_space(4.0);
                                let (l_pri, l_ctl, l_wrk) =
                                    crate::templates::template_config_labels(tpl.id);
                                for (lbl, val) in [
                                    (l_pri, &mut app.template_config.primary_instances),
                                    (l_ctl, &mut app.template_config.control_instances),
                                    (l_wrk, &mut app.template_config.worker_instances),
                                ] {
                                    ui.horizontal(|ui| {
                                        ui.set_max_width(card_inner_w);
                                        ui.spacing_mut().item_spacing.x = 3.0;
                                        ui.add(egui::Label::new(RichText::new(lbl).size(10.0)).truncate());
                                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                                            ui.spacing_mut().item_spacing.x = 3.0;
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

                                ui.add_space(5.0);
                                ui.horizontal(|ui| {
                                    ui.set_max_width(card_inner_w);
                                    ui.spacing_mut().item_spacing.x = 4.0;
                                    ui.spacing_mut().button_padding = Vec2::new(3.0, 3.0);
                                    let third = ((card_inner_w - 8.0) / 3.0).floor().max(32.0);
                                    if ui
                                        .add_sized(
                                            [third, 24.0],
                                            egui::Button::new(RichText::new("Preview").size(9.5).strong()),
                                        )
                                        .on_hover_text("Open full-size labeled diagram preview")
                                        .clicked()
                                    {
                                        app.show_template_preview = true;
                                    }
                                    if ui
                                        .add_sized(
                                            [third, 24.0],
                                            egui::Button::new(
                                                RichText::new("+ Insert")
                                                    .size(9.5)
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
                                            [third, 24.0],
                                            egui::Button::new(RichText::new("Replace").size(9.5).strong()),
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
                            }
                        });
                    });
                if !is_sel && !variant_clicked {
                    let box_click = ui
                        .interact(
                            card_resp.response.rect,
                            ui.id().with(("tpl_card_box", tpl.id)),
                            Sense::click(),
                        )
                        .on_hover_cursor(egui::CursorIcon::PointingHand);
                    if box_click.clicked() {
                        app.selected_template_id = tpl.id.to_string();
                        if !tpl.variants.iter().any(|v| v.id == app.selected_variant_id) {
                            if let Some(v0) = tpl.variants.first() {
                                app.selected_variant_id = v0.id.to_string();
                            }
                        }
                    }
                }
                ui.add_space(5.0);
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

