use eframe::egui::{self, Align2, Color32, CornerRadius, FontId, Margin, Pos2, Rect as EguiRect, RichText, Stroke, Vec2};
use rustflow_core::{DocBlock, DocCalloutKind, DocContent, DocStatus, PageId, PageKind, SceneGraph, ShapeKind, ThemeMode};
use rustflow_renderer::tessellate_edge_path;

use crate::app::BohatDrawApp;
use crate::theme::to_color32;

/// Renders a Confluence-style Document workspace when the active tab is `PageKind::Document`.
pub fn render_confluence_doc_view(app: &mut BohatDrawApp, ui: &mut egui::Ui) {
    let is_dark = matches!(app.theme_mode, ThemeMode::Dark);
    let avail_w = ui.available_width();
    let is_compact = avail_w <= 760.0;

    let page_bg = if is_dark {
        Color32::from_rgb(20, 24, 33)
    } else {
        Color32::from_rgb(244, 245, 247) // Atlassian N20
    };
    let sheet_bg = if is_dark {
        Color32::from_rgb(27, 32, 43)
    } else {
        Color32::WHITE
    };
    let sidebar_bg = if is_dark {
        Color32::from_rgb(24, 28, 38)
    } else {
        Color32::from_rgb(250, 251, 252)
    };
    let border = if is_dark {
        Color32::from_rgb(51, 60, 78)
    } else {
        Color32::from_rgb(223, 225, 230) // Atlassian N40
    };
    let text_primary = if is_dark {
        Color32::from_rgb(241, 245, 249)
    } else {
        Color32::from_rgb(23, 43, 77) // Atlassian N800
    };
    let text_muted = if is_dark {
        Color32::from_rgb(148, 163, 184)
    } else {
        Color32::from_rgb(94, 108, 132) // Atlassian N300
    };
    let brand_blue = Color32::from_rgb(0, 82, 204); // Atlassian B400

    let active_pid = app.bridge.document.active_page_id();
    let doc_title_space = app.bridge.document.title.clone();
    let pages_meta: Vec<(PageId, String, PageKind, usize, usize)> = app
        .bridge
        .document
        .pages()
        .iter()
        .map(|p| {
            (
                p.id,
                p.name.clone(),
                p.kind,
                p.scene.nodes().len(),
                p.scene.edges().len(),
            )
        })
        .collect();
    let diagram_pages: Vec<(PageId, String, usize, usize)> = pages_meta
        .iter()
        .filter(|(_, _, k, _, _)| *k == PageKind::Diagram)
        .map(|(id, name, _, nc, ec)| (*id, name.clone(), *nc, *ec))
        .collect();

    let mut doc = app.bridge.document.active_page().doc.clone();
    let mut doc_changed = false;
    let mut switch_to_page: Option<PageId> = None;
    let mut switch_to_scenarios: Option<(
        Option<String>,
        std::collections::BTreeMap<rustflow_core::NodeId, String>,
    )> = None;
    let mut add_new_doc = false;
    let mut add_new_diagram = false;
    let mut export_md = false;
    let mut publish_to_blog = false;
    let mut open_my_blog = false;

    let preview_id = egui::Id::new("confluence_doc_preview_mode");
    let mut is_preview = ui.data(|d| d.get_temp::<bool>(preview_id).unwrap_or(false));

    // Top Confluence Breadcrumb & Action Toolbar
    egui::Frame::new()
        .fill(sheet_bg)
        .stroke(Stroke::new(1.0_f32, border))
        .inner_margin(Margin::symmetric(if is_compact { 10 } else { 18 }, 8))
        .show(ui, |ui| {
            ui.horizontal_wrapped(|ui| {
                ui.spacing_mut().item_spacing = Vec2::new(8.0, 6.0);

                // Breadcrumb
                let active_name = pages_meta
                    .iter()
                    .find(|(id, _, _, _, _)| *id == active_pid)
                    .map(|(_, n, _, _, _)| n.as_str())
                    .unwrap_or("Document");
                ui.label(
                    RichText::new(format!("{doc_title_space}  /"))
                        .size(12.0)
                        .color(text_muted),
                );
                ui.label(
                    RichText::new(active_name)
                        .size(12.0)
                        .strong()
                        .color(text_primary),
                );

                // Status Lozenge (Confluence-style colored pill, click to cycle)
                let (st_bg, st_fg) = status_colors(doc.status);
                if ui
                    .add(
                        egui::Button::new(
                            RichText::new(doc.status.label())
                                .size(10.0)
                                .strong()
                                .color(st_fg),
                        )
                        .fill(st_bg)
                        .corner_radius(4.0),
                    )
                    .on_hover_text("Click to change document status")
                    .clicked()
                {
                    doc.status = doc.status.next();
                    doc_changed = true;
                }

                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    ui.spacing_mut().item_spacing.x = 6.0;

                    // 1-Click Publish Doc Page to Personal Blog (/km/@username)
                    if ui
                        .add(
                            egui::Button::new(
                                RichText::new("Publish Blog")
                                    .size(11.0)
                                    .strong()
                                    .color(Color32::WHITE),
                            )
                            .fill(Color32::from_rgb(22, 163, 74))
                            .corner_radius(6.0),
                        )
                        .on_hover_text("Publish this Doc Page to your personal blog (/km/@username) & copy share link")
                        .clicked()
                    {
                        publish_to_blog = true;
                    }

                    if app.inventory.user.is_some() {
                        if ui
                            .add(
                                egui::Button::new(
                                    RichText::new("My Blog")
                                        .size(11.0)
                                        .color(brand_blue),
                                )
                                .corner_radius(6.0),
                            )
                            .on_hover_text("Open your personal blog page (/km/@username)")
                            .clicked()
                        {
                            open_my_blog = true;
                        }
                    }

                    // Edit / Publish View vector icon button
                    if doc_icon_btn(
                        ui,
                        if is_preview { DocToolIcon::Edit } else { DocToolIcon::Eye },
                        if is_preview { "Edit Page" } else { "Publish View" },
                        true,
                        brand_blue,
                        Color32::WHITE,
                    ) {
                        is_preview = !is_preview;
                        ui.data_mut(|d| d.insert_temp::<bool>(preview_id, is_preview));
                    }

                    // Copy Markdown vector icon button
                    if doc_icon_btn(
                        ui,
                        DocToolIcon::Copy,
                        "Copy Document as Markdown",
                        false,
                        Color32::TRANSPARENT,
                        text_muted,
                    ) {
                        export_md = true;
                    }

                    // 1-Click Insert Diagram Reference dropdown
                    if !is_preview {
                        ui.menu_button(
                            RichText::new("+ Diagram")
                                .size(11.5)
                                .strong()
                                .color(Color32::from_rgb(15, 118, 110)),
                            |ui| {
                                if diagram_pages.is_empty() {
                                    ui.label("No diagram tabs yet.");
                                    if ui.button("+ Create Diagram Tab").clicked() {
                                        add_new_diagram = true;
                                        ui.close_menu();
                                    }
                                } else {
                                    for (did, dname, nc, ec) in &diagram_pages {
                                        if ui
                                            .button(format!("{dname}  ({nc} nodes, {ec} edges)"))
                                            .clicked()
                                        {
                                            doc.blocks.push(DocBlock::DiagramRef {
                                                page_id: *did,
                                                caption: format!("Live reference: {dname}"),
                                                height: 280.0,
                                                focus_node_id: None,
                                                pov_zoom: 1.0,
                                                pov_pan: [0.0, 0.0],
                                                scenario_id: None,
                                                scenario_selections: std::collections::BTreeMap::new(),
                                            });
                                            doc_changed = true;
                                            ui.close_menu();
                                        }
                                        // Also offer 1-click scenario embeds if this diagram defines scenarios
                                        if let Some(dpage) = app.bridge.document.pages().iter().find(|p| p.id == *did) {
                                            let multi_sc = dpage.scene.scenario_scopes.len() > 1;
                                            for scope in &dpage.scene.scenario_scopes {
                                                let zname = dpage
                                                    .scene
                                                    .get_node(scope.scope_node)
                                                    .map(|n| n.title.trim())
                                                    .filter(|t| !t.is_empty())
                                                    .unwrap_or("Zone");
                                                for sc in &scope.scenarios {
                                                    let slbl = if multi_sc {
                                                        format!("  |_ {zname}: {}", sc.name)
                                                    } else {
                                                        format!("  |_ Scenario: {}", sc.name)
                                                    };
                                                    if ui.button(slbl).clicked() {
                                                        let mut sels = std::collections::BTreeMap::new();
                                                        sels.insert(scope.scope_node, sc.id.clone());
                                                        doc.blocks.push(DocBlock::DiagramRef {
                                                            page_id: *did,
                                                            caption: format!("{dname} — {}", sc.name),
                                                            height: 280.0,
                                                            focus_node_id: if multi_sc {
                                                                Some(scope.scope_node)
                                                            } else {
                                                                None
                                                            },
                                                            pov_zoom: 1.0,
                                                            pov_pan: [0.0, 0.0],
                                                            scenario_id: Some(sc.id.clone()),
                                                            scenario_selections: sels,
                                                        });
                                                        doc_changed = true;
                                                        ui.close_menu();
                                                    }
                                                }
                                            }
                                        }
                                    }
                                }
                            },
                        );
                    }
                });
            });
        });

    // Main Split: Left Confluence Space Tree + Centered Paper Document
    egui::Frame::new()
        .fill(page_bg)
        .inner_margin(Margin::same(0))
        .show(ui, |ui| {
            let total_h = ui.available_height().max(260.0);
            ui.horizontal_top(|ui| {
                ui.spacing_mut().item_spacing.x = 0.0;

                // Left Confluence Space Tree Sidebar (desktop / tablet)
                if !is_compact {
                    let side_w = 228.0_f32;
                    egui::Frame::new()
                        .fill(sidebar_bg)
                        .stroke(Stroke::new(1.0_f32, border))
                        .inner_margin(Margin::same(12))
                        .show(ui, |ui| {
                            ui.vertical(|ui| {
                            ui.set_width(side_w);
                            ui.set_max_width(side_w);
                            ui.set_min_height(total_h);
                            egui::ScrollArea::vertical()
                                .id_salt("confluence_sidebar_scroll")
                                .max_height(total_h - 24.0)
                                .show(ui, |ui| {
                                    ui.vertical(|ui| {
                                    ui.set_width(side_w - 4.0);
                                    ui.label(
                                        RichText::new("SPACE PAGES")
                                            .size(10.0)
                                            .strong()
                                            .color(text_muted),
                                    );
                                    ui.add_space(6.0);
                                    for (pid, pname, pkind, _, _) in &pages_meta {
                                        let selected = *pid == active_pid;
                                        let badge = match pkind {
                                            PageKind::Document => "DOC",
                                            PageKind::Diagram => "DIA",
                                        };
                                        let badge_col = match pkind {
                                            PageKind::Document => Color32::from_rgb(0, 82, 204),
                                            PageKind::Diagram => Color32::from_rgb(15, 118, 110),
                                        };
                                        let row_bg = if selected {
                                            if is_dark {
                                                Color32::from_rgb(38, 52, 78)
                                            } else {
                                                Color32::from_rgb(233, 242, 255)
                                            }
                                        } else {
                                            Color32::TRANSPARENT
                                        };
                                        let (rect, resp) = ui.allocate_exact_size(
                                            Vec2::new(side_w - 4.0, 28.0),
                                            egui::Sense::click(),
                                        );
                                        if selected || resp.hovered() {
                                            ui.painter().rect_filled(
                                                rect,
                                                6.0,
                                                if selected {
                                                    row_bg
                                                } else if is_dark {
                                                    Color32::from_rgb(35, 41, 55)
                                                } else {
                                                    Color32::from_rgb(235, 236, 240)
                                                },
                                            );
                                        }
                                        let pill = EguiRect::from_center_size(
                                            Pos2::new(rect.min.x + 20.0, rect.center().y),
                                            Vec2::new(28.0, 16.0),
                                        );
                                        ui.painter().rect_filled(pill, 3.0, badge_col);
                                        ui.painter().text(
                                            pill.center(),
                                            Align2::CENTER_CENTER,
                                            badge,
                                            FontId::proportional(8.5),
                                            Color32::WHITE,
                                        );
                                        ui.painter().text(
                                            Pos2::new(rect.min.x + 40.0, rect.center().y),
                                            Align2::LEFT_CENTER,
                                            pname,
                                            FontId::proportional(12.0),
                                            if selected { brand_blue } else { text_primary },
                                        );
                                        if resp.clicked() && !selected {
                                            switch_to_page = Some(*pid);
                                        }
                                    }

                                    ui.add_space(8.0);
                                    ui.horizontal(|ui| {
                                        ui.spacing_mut().item_spacing.x = 6.0;
                                        if crate::theme::page_add_icon_button(ui, true, "New Document Page") {
                                            add_new_doc = true;
                                        }
                                        if crate::theme::page_add_icon_button(ui, false, "New Diagram Page") {
                                            add_new_diagram = true;
                                        }
                                    });

                                    // Auto Table of Contents from Headings
                                    let headings: Vec<(u8, String)> = doc
                                        .blocks
                                        .iter()
                                        .filter_map(|b| match b {
                                            DocBlock::Heading { level, text }
                                                if !text.trim().is_empty() =>
                                            {
                                                Some((*level, text.trim().to_string()))
                                            }
                                            _ => None,
                                        })
                                        .collect();
                                    if !headings.is_empty() {
                                        ui.add_space(16.0);
                                        ui.separator();
                                        ui.add_space(6.0);
                                        ui.label(
                                            RichText::new("ON THIS PAGE")
                                                .size(10.0)
                                                .strong()
                                                .color(text_muted),
                                        );
                                        ui.add_space(4.0);
                                        for (lvl, htxt) in headings {
                                            let indent = if lvl <= 1 { 0.0 } else { (lvl - 1) as f32 * 10.0 };
                                            ui.horizontal(|ui| {
                                                ui.add_space(indent);
                                                ui.label(
                                                    RichText::new(htxt)
                                                        .size(11.5)
                                                        .color(text_muted),
                                                );
                                            });
                                        }
                                    }
                                    });
                                });
                            });
                        });
                }

                // Right / Main Centered Confluence Page Canvas (explicit vertical layout so children never lay out sideways!)
                let main_w = ui.available_width().max(260.0);
                let main_h = ui.available_height().max(320.0);
                let sheet_w = (main_w - if is_compact { 16.0 } else { 40.0 }).clamp(240.0, 1360.0);
                let side_pad = ((main_w - sheet_w) * 0.5).max(8.0);

                ui.vertical(|ui| {
                    ui.set_width(main_w);
                    egui::ScrollArea::vertical()
                        .id_salt("confluence_doc_main_scroll")
                        .auto_shrink([false, false])
                        .show(ui, |ui| {
                            ui.add_space(if is_compact { 10.0 } else { 14.0 });
                            ui.horizontal(|ui| {
                                ui.add_space(side_pad);
                                egui::Frame::new()
                                    .fill(sheet_bg)
                                    .stroke(Stroke::new(1.0_f32, border))
                                    .corner_radius(CornerRadius::same(8))
                                    .shadow(egui::epaint::Shadow {
                                        offset: [0, 2],
                                        blur: 10,
                                        spread: 0,
                                        color: Color32::from_black_alpha(if is_dark { 60 } else { 14 }),
                                    })
                                    .inner_margin(Margin::symmetric(
                                        if is_compact { 14 } else { 40 },
                                        if is_compact { 16 } else { 28 },
                                    ))
                                    .show(ui, |ui| {
                                        ui.vertical(|ui| {
                                            let inner_w = sheet_w - if is_compact { 28.0 } else { 80.0 };
                                            let inner_min_h = (main_h - if is_compact { 56.0 } else { 92.0 }).max(300.0);
                                            ui.set_width(inner_w.max(200.0));
                                            ui.set_min_height(inner_min_h);

                                    // Confluence Page Title & Metadata Header
                                    if is_preview {
                                        ui.label(
                                            RichText::new(&doc.title)
                                                .size(if is_compact { 22.0 } else { 28.0 })
                                                .strong()
                                                .color(text_primary),
                                        );
                                        if !doc.subtitle.trim().is_empty() {
                                            ui.add_space(4.0);
                                            ui.label(
                                                RichText::new(&doc.subtitle)
                                                    .size(14.0)
                                                    .color(text_muted),
                                            );
                                        }
                                    } else {
                                        let te = egui::TextEdit::singleline(&mut doc.title)
                                            .font(FontId::proportional(if is_compact { 21.0 } else { 26.0 }))
                                            .frame(false)
                                            .hint_text("Untitled Document")
                                            .desired_width(f32::INFINITY);
                                        if ui.add(te).changed() {
                                            doc_changed = true;
                                        }
                                        let sub_te = egui::TextEdit::singleline(&mut doc.subtitle)
                                            .font(FontId::proportional(13.5))
                                            .frame(false)
                                            .hint_text("Add a subtitle or summary...")
                                            .desired_width(f32::INFINITY);
                                        if ui.add(sub_te).changed() {
                                            doc_changed = true;
                                        }
                                    }

                                    // Author & linked diagrams metadata line
                                    ui.add_space(6.0);
                                    let linked_count = doc
                                        .blocks
                                        .iter()
                                        .filter(|b| matches!(b, DocBlock::DiagramRef { .. }))
                                        .count();
                                    ui.horizontal_wrapped(|ui| {
                                        ui.label(
                                            RichText::new(format!(
                                                "Author: {}  |  {} blocks  |  {} linked diagram{}",
                                                if doc.author.trim().is_empty() {
                                                    "Architect"
                                                } else {
                                                    doc.author.trim()
                                                },
                                                doc.blocks.len(),
                                                linked_count,
                                                if linked_count == 1 { "" } else { "s" }
                                            ))
                                            .size(11.0)
                                            .color(text_muted),
                                        );
                                    });
                                    ui.add_space(10.0);
                                    ui.separator();
                                    ui.add_space(12.0);

                                    // Ensure there is always at least one block to write into
                                    if doc.blocks.is_empty() && !is_preview {
                                        doc.blocks.push(DocBlock::Paragraph {
                                            text: String::new(),
                                        });
                                    }

                                    let focus_id = egui::Id::new("doc_focused_block_idx");
                                    let plus_id = egui::Id::new("doc_plus_menu_idx");
                                    let req_focus_id = egui::Id::new("doc_request_focus_idx");
                                    let pending_conv_id = egui::Id::new("doc_pending_convert");
                                    let tbl_cell_id = egui::Id::new("doc_active_table_cell");
                                    let mut focused_idx = ui.data(|d| d.get_temp::<Option<usize>>(focus_id).flatten());
                                    let mut plus_menu_idx = ui.data(|d| d.get_temp::<Option<usize>>(plus_id).flatten());
                                    let req_focus_idx = ui.data(|d| d.get_temp::<Option<usize>>(req_focus_id).flatten());
                                    let mut pending_convert = ui.data(|d| d.get_temp::<Option<(usize, DocBlock)>>(pending_conv_id).flatten());
                                    let mut active_tbl_cell = ui.data(|d| d.get_temp::<Option<(usize, bool, usize, usize)>>(tbl_cell_id).flatten());
                                    if req_focus_idx.is_some() {
                                        ui.data_mut(|d| d.insert_temp::<Option<usize>>(req_focus_id, None));
                                    }

                                    // Render Document Blocks (Medium-style inline editing)
                                    let mut move_up: Option<usize> = None;
                                    let mut move_down: Option<usize> = None;
                                    let mut delete_idx: Option<usize> = None;
                                    let mut convert_block: Option<(usize, DocBlock)> = None;
                                    let mut insert_after: Option<(usize, DocBlock)> = None;
                                    let block_count = doc.blocks.len();

                                    for idx in 0..block_count {
                                        let is_focused = !is_preview && focused_idx == Some(idx);

                                        // Medium-style dark floating format bubble on the active block
                                        if is_focused {
                                            let cur_is_p = matches!(doc.blocks[idx], DocBlock::Paragraph { .. });
                                            let cur_is_h1 = matches!(doc.blocks[idx], DocBlock::Heading { level: 1, .. });
                                            let cur_is_h2 = matches!(doc.blocks[idx], DocBlock::Heading { level: 2, .. });
                                            let cur_is_call = matches!(doc.blocks[idx], DocBlock::Callout { .. });
                                            let cur_is_list = matches!(doc.blocks[idx], DocBlock::Checklist { .. });
                                            let cur_is_code = matches!(doc.blocks[idx], DocBlock::Code { .. });
                                            let cur_text = match &doc.blocks[idx] {
                                                DocBlock::Heading { text, .. }
                                                | DocBlock::Paragraph { text }
                                                | DocBlock::Callout { text, .. } => text.clone(),
                                                DocBlock::Code { code, .. } => code.clone(),
                                                DocBlock::Checklist { items } => items
                                                    .first()
                                                    .map(|(_, s)| s.clone())
                                                    .unwrap_or_default(),
                                                _ => String::new(),
                                            };

                                            egui::Frame::new()
                                                .fill(Color32::from_rgb(24, 24, 27))
                                                .corner_radius(CornerRadius::same(8))
                                                .shadow(egui::epaint::Shadow {
                                                    offset: [0, 2],
                                                    blur: 8,
                                                    spread: 0,
                                                    color: Color32::from_black_alpha(45),
                                                })
                                                .inner_margin(Margin::symmetric(6, 3))
                                                .show(ui, |ui| {
                                                    ui.horizontal_wrapped(|ui| {
                                                        ui.spacing_mut().item_spacing = Vec2::new(3.0, 2.0);
                                                        let fmt_icon = |ui: &mut egui::Ui, ic: DocToolIcon, tip: &str, active: bool| -> bool {
                                                            doc_icon_btn(
                                                                ui,
                                                                ic,
                                                                tip,
                                                                active,
                                                                if active { Color32::from_rgb(39, 39, 42) } else { Color32::TRANSPARENT },
                                                                if active { Color32::from_rgb(96, 165, 250) } else { Color32::from_rgb(241, 245, 249) },
                                                            )
                                                        };
                                                        if fmt_icon(ui, DocToolIcon::Text, "Paragraph", cur_is_p) && !cur_is_p {
                                                            convert_block = Some((idx, DocBlock::Paragraph { text: cur_text.clone() }));
                                                        }
                                                        if fmt_icon(ui, DocToolIcon::H1, "Heading 1", cur_is_h1) && !cur_is_h1 {
                                                            convert_block = Some((idx, DocBlock::Heading { level: 1, text: cur_text.clone() }));
                                                        }
                                                        if fmt_icon(ui, DocToolIcon::H2, "Heading 2", cur_is_h2) && !cur_is_h2 {
                                                            convert_block = Some((idx, DocBlock::Heading { level: 2, text: cur_text.clone() }));
                                                        }
                                                        if fmt_icon(ui, DocToolIcon::Callout, "Callout / Quote", cur_is_call) && !cur_is_call {
                                                            convert_block = Some((
                                                                idx,
                                                                DocBlock::Callout {
                                                                    tone: DocCalloutKind::Info,
                                                                    title: "Note".to_string(),
                                                                    text: cur_text.clone(),
                                                                },
                                                            ));
                                                        }
                                                        if fmt_icon(ui, DocToolIcon::Checklist, "Checklist", cur_is_list) && !cur_is_list {
                                                            convert_block = Some((
                                                                idx,
                                                                DocBlock::Checklist {
                                                                    items: vec![(false, cur_text.clone())],
                                                                },
                                                            ));
                                                        }
                                                        if fmt_icon(ui, DocToolIcon::Code, "Code Block", cur_is_code) && !cur_is_code {
                                                            convert_block = Some((
                                                                idx,
                                                                DocBlock::Code {
                                                                    language: "yaml".to_string(),
                                                                    code: cur_text.clone(),
                                                                },
                                                            ));
                                                        }
                                                        let cur_is_tbl = matches!(doc.blocks[idx], DocBlock::Table { .. });
                                                        if fmt_icon(ui, DocToolIcon::Table, "Table", cur_is_tbl) && !cur_is_tbl {
                                                            convert_block = Some((idx, starter_table()));
                                                        }
                                                        ui.separator();
                                                        if fmt_icon(ui, DocToolIcon::Plus, "Insert Block Below", false) {
                                                            insert_after = Some((idx, DocBlock::Paragraph { text: String::new() }));
                                                        }
                                                        if idx > 0 && fmt_icon(ui, DocToolIcon::ArrowUp, "Move Up", false) {
                                                            move_up = Some(idx);
                                                        }
                                                        if idx + 1 < block_count && fmt_icon(ui, DocToolIcon::ArrowDown, "Move Down", false) {
                                                            move_down = Some(idx);
                                                        }
                                                        if block_count > 1
                                                            && doc_icon_btn(
                                                                ui,
                                                                DocToolIcon::Trash,
                                                                "Delete Block",
                                                                false,
                                                                Color32::TRANSPARENT,
                                                                Color32::from_rgb(248, 113, 113),
                                                            )
                                                        {
                                                            delete_idx = Some(idx);
                                                        }
                                                    });
                                                });
                                            ui.add_space(2.0);
                                        }

                                        // Inline confirmation banner if changing this block's type would overwrite edited content
                                        if let Some((p_idx, ref p_blk)) = pending_convert.clone() {
                                            if p_idx == idx && !is_preview {
                                                let mut confirmed = false;
                                                let mut cancelled = false;
                                                egui::Frame::new()
                                                    .fill(Color32::from_rgb(254, 243, 199))
                                                    .stroke(Stroke::new(1.0_f32, Color32::from_rgb(245, 158, 11)))
                                                    .corner_radius(6.0)
                                                    .inner_margin(Margin::symmetric(10, 7))
                                                    .show(ui, |ui| {
                                                        ui.vertical(|ui| {
                                                            ui.spacing_mut().item_spacing.y = 6.0;
                                                            ui.label(
                                                                RichText::new("Change block type? Current content may be lost.")
                                                                    .size(11.5)
                                                                    .strong()
                                                                    .color(Color32::from_rgb(120, 53, 15)),
                                                            );
                                                            ui.horizontal(|ui| {
                                                                ui.spacing_mut().item_spacing.x = 8.0;
                                                                if ui
                                                                    .add(
                                                                        egui::Button::new(
                                                                            RichText::new("Change")
                                                                                .size(11.0)
                                                                                .strong()
                                                                                .color(Color32::WHITE),
                                                                        )
                                                                        .fill(Color32::from_rgb(217, 119, 6))
                                                                        .corner_radius(4.0),
                                                                    )
                                                                    .clicked()
                                                                {
                                                                    confirmed = true;
                                                                }
                                                                if ui.small_button("Cancel").clicked() {
                                                                    cancelled = true;
                                                                }
                                                            });
                                                        });
                                                    });
                                                ui.add_space(4.0);
                                                if confirmed {
                                                    doc.blocks[idx] = p_blk.clone();
                                                    pending_convert = None;
                                                    doc_changed = true;
                                                } else if cancelled {
                                                    pending_convert = None;
                                                }
                                            }
                                        }

                                        match &mut doc.blocks[idx] {
                                            DocBlock::Heading { level, text } => {
                                                let sz = match *level {
                                                    1 => 22.0,
                                                    2 => 18.0,
                                                    _ => 15.5,
                                                };
                                                if is_preview {
                                                    ui.label(
                                                        RichText::new(text.as_str())
                                                            .size(sz)
                                                            .strong()
                                                            .color(text_primary),
                                                    );
                                                } else {
                                                    let te = egui::TextEdit::singleline(text)
                                                        .id_salt(("doc_blk_h", active_pid, idx))
                                                        .font(FontId::proportional(sz))
                                                        .frame(false)
                                                        .desired_width(f32::INFINITY)
                                                        .hint_text("Heading...");
                                                    let resp = ui.add(te);
                                                    if req_focus_idx == Some(idx) {
                                                        resp.request_focus();
                                                    }
                                                    if resp.gained_focus() || resp.has_focus() {
                                                        focused_idx = Some(idx);
                                                    }
                                                    if resp.changed() {
                                                        doc_changed = true;
                                                    }
                                                    if resp.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter)) {
                                                        insert_after = Some((idx, DocBlock::Paragraph { text: String::new() }));
                                                    }
                                                }
                                                if *level == 1 {
                                                    ui.separator();
                                                }
                                            }
                                            DocBlock::Paragraph { text } => {
                                                if is_preview {
                                                    if !text.trim().is_empty() {
                                                        ui.label(
                                                            RichText::new(text.as_str())
                                                                .size(14.5)
                                                                .color(text_primary),
                                                        );
                                                    }
                                                } else {
                                                    let is_empty_line = text.is_empty();
                                                    let show_plus = is_empty_line || is_focused || plus_menu_idx == Some(idx);
                                                    ui.horizontal_top(|ui| {
                                                        ui.spacing_mut().item_spacing.x = 6.0;
                                                        if show_plus {
                                                            let plus_open = plus_menu_idx == Some(idx);
                                                            let (pr, presp) = ui.allocate_exact_size(
                                                                Vec2::splat(22.0),
                                                                egui::Sense::click(),
                                                            );
                                                            let pcol = if plus_open {
                                                                brand_blue
                                                            } else {
                                                                text_muted
                                                            };
                                                            ui.painter().circle_stroke(
                                                                pr.center(),
                                                                10.0,
                                                                Stroke::new(1.2_f32, pcol),
                                                            );
                                                            ui.painter().text(
                                                                pr.center(),
                                                                Align2::CENTER_CENTER,
                                                                if plus_open { "x" } else { "+" },
                                                                FontId::proportional(13.0),
                                                                pcol,
                                                            );
                                                            if presp.on_hover_text("Insert block here (or type /)").clicked() {
                                                                plus_menu_idx = if plus_open { None } else { Some(idx) };
                                                            }
                                                        }
                                                        let te = egui::TextEdit::multiline(text)
                                                            .id_salt(("doc_blk_p", active_pid, idx))
                                                            .font(FontId::proportional(14.5))
                                                            .frame(false)
                                                            .desired_rows(1)
                                                            .desired_width(ui.available_width().max(120.0))
                                                            .hint_text(if is_compact {
                                                                "Write something, or type / ..."
                                                            } else {
                                                                "Write something... (type # for heading, > for callout, / for blocks)"
                                                            });
                                                        let resp = ui.add(te);
                                                        if req_focus_idx == Some(idx) {
                                                            resp.request_focus();
                                                        }
                                                        if resp.gained_focus() || resp.has_focus() {
                                                            focused_idx = Some(idx);
                                                        }
                                                        if resp.changed() {
                                                            doc_changed = true;
                                                            // Markdown & slash auto-transforms as you type
                                                            if text == "/" {
                                                                plus_menu_idx = Some(idx);
                                                            } else if let Some(rest) = text.strip_prefix("### ") {
                                                                convert_block = Some((idx, DocBlock::Heading { level: 3, text: rest.to_string() }));
                                                            } else if let Some(rest) = text.strip_prefix("## ") {
                                                                convert_block = Some((idx, DocBlock::Heading { level: 2, text: rest.to_string() }));
                                                            } else if let Some(rest) = text.strip_prefix("# ") {
                                                                convert_block = Some((idx, DocBlock::Heading { level: 1, text: rest.to_string() }));
                                                            } else if let Some(rest) = text.strip_prefix("> ") {
                                                                convert_block = Some((
                                                                    idx,
                                                                    DocBlock::Callout {
                                                                        tone: DocCalloutKind::Info,
                                                                        title: "Note".to_string(),
                                                                        text: rest.to_string(),
                                                                    },
                                                                ));
                                                            } else if let Some(rest) = text.strip_prefix("[] ").or_else(|| text.strip_prefix("- [ ] ")) {
                                                                convert_block = Some((
                                                                    idx,
                                                                    DocBlock::Checklist {
                                                                        items: vec![(false, rest.to_string())],
                                                                    },
                                                                ));
                                                            } else if text.starts_with("```") {
                                                                let lang = text.trim_start_matches('`').trim().to_string();
                                                                convert_block = Some((
                                                                    idx,
                                                                    DocBlock::Code {
                                                                        language: if lang.is_empty() { "yaml".to_string() } else { lang },
                                                                        code: String::new(),
                                                                    },
                                                                ));
                                                            } else if text.trim() == "|table" {
                                                                convert_block = Some((idx, starter_table()));
                                                            } else if text.trim() == "---" {
                                                                convert_block = Some((idx, DocBlock::Divider));
                                                                insert_after = Some((idx, DocBlock::Paragraph { text: String::new() }));
                                                            } else if text.ends_with("\n\n") {
                                                                // Double-Enter splits cleanly into a fresh block below
                                                                let trimmed = text.trim_end_matches('\n').to_string();
                                                                *text = trimmed;
                                                                insert_after = Some((idx, DocBlock::Paragraph { text: String::new() }));
                                                            }
                                                        }
                                                    });

                                                    // Medium-style inline (+) / slash-command insert strip right under this line
                                                    if plus_menu_idx == Some(idx) {
                                                        ui.add_space(4.0);
                                                        egui::Frame::new()
                                                            .fill(if is_dark {
                                                                Color32::from_rgb(32, 38, 52)
                                                            } else {
                                                                Color32::from_rgb(248, 250, 252)
                                                            })
                                                            .stroke(Stroke::new(1.0_f32, border))
                                                            .corner_radius(8.0)
                                                            .inner_margin(Margin::symmetric(8, 5))
                                                            .show(ui, |ui| {
                                                                ui.horizontal_wrapped(|ui| {
                                                                    ui.spacing_mut().item_spacing = Vec2::new(5.0, 4.0);
                                                                    let mut picked: Option<(DocBlock, bool)> = None;
                                                                    if doc_icon_btn(ui, DocToolIcon::H1, "Heading 1", false, Color32::TRANSPARENT, text_primary) {
                                                                        picked = Some((DocBlock::Heading { level: 1, text: String::new() }, false));
                                                                    }
                                                                    if doc_icon_btn(ui, DocToolIcon::H2, "Heading 2", false, Color32::TRANSPARENT, text_primary) {
                                                                        picked = Some((DocBlock::Heading { level: 2, text: String::new() }, false));
                                                                    }
                                                                    if doc_icon_btn(ui, DocToolIcon::Callout, "Callout / Quote", false, Color32::TRANSPARENT, text_primary) {
                                                                        picked = Some((DocBlock::Callout {
                                                                            tone: DocCalloutKind::Info,
                                                                            title: "Note".to_string(),
                                                                            text: String::new(),
                                                                        }, false));
                                                                    }
                                                                    if doc_icon_btn(ui, DocToolIcon::Checklist, "Checklist", false, Color32::TRANSPARENT, text_primary) {
                                                                        picked = Some((DocBlock::Checklist {
                                                                            items: vec![(false, String::new())],
                                                                        }, false));
                                                                    }
                                                                    if doc_icon_btn(ui, DocToolIcon::Code, "Code Block", false, Color32::TRANSPARENT, text_primary) {
                                                                        picked = Some((DocBlock::Code {
                                                                            language: "yaml".to_string(),
                                                                            code: String::new(),
                                                                        }, false));
                                                                    }
                                                                    if doc_icon_btn(ui, DocToolIcon::Table, "Table", false, Color32::TRANSPARENT, text_primary) {
                                                                        picked = Some((starter_table(), false));
                                                                    }
                                                                    if doc_icon_btn(ui, DocToolIcon::Divider, "Divider", false, Color32::TRANSPARENT, text_primary) {
                                                                        picked = Some((DocBlock::Divider, true));
                                                                    }
                                                                    if let Some((first_did, first_name, _, _)) = diagram_pages.first() {
                                                                        if doc_icon_btn(
                                                                            ui,
                                                                            DocToolIcon::Diagram,
                                                                            "Embed Live Diagram",
                                                                            true,
                                                                            Color32::from_rgb(15, 118, 110),
                                                                            Color32::WHITE,
                                                                        ) {
                                                                            picked = Some((DocBlock::DiagramRef {
                                                                                page_id: *first_did,
                                                                                caption: format!("Live reference: {first_name}"),
                                                                                height: 280.0,
                                                                                focus_node_id: None,
                                                                                pov_zoom: 1.0,
                                                                                pov_pan: [0.0, 0.0],
                                                                                scenario_id: None,
                                                                                scenario_selections: std::collections::BTreeMap::new(),
                                                                            }, true));
                                                                        }
                                                                    }
                                                                    if let Some((blk, add_para_below)) = picked {
                                                                        if text.trim().is_empty() || text == "/" {
                                                                            convert_block = Some((idx, blk));
                                                                            if add_para_below {
                                                                                insert_after = Some((idx, DocBlock::Paragraph { text: String::new() }));
                                                                            }
                                                                        } else {
                                                                            insert_after = Some((idx, blk));
                                                                        }
                                                                        plus_menu_idx = None;
                                                                    }
                                                                });
                                                            });
                                                    }
                                                }
                                            }
                                            DocBlock::Callout { tone, title, text } => {
                                                let (cbg, accent, cfg) = callout_colors(*tone, is_dark);
                                                egui::Frame::new()
                                                    .fill(cbg)
                                                    .stroke(Stroke::new(1.0_f32, accent.linear_multiply(0.45)))
                                                    .corner_radius(6.0)
                                                    .inner_margin(Margin::symmetric(12, 10))
                                                    .show(ui, |ui| {
                                                        ui.horizontal(|ui| {
                                                            ui.spacing_mut().item_spacing.x = 8.0;
                                                            let (icon_rect, icon_resp) = ui.allocate_exact_size(
                                                                Vec2::splat(22.0),
                                                                if is_preview { egui::Sense::hover() } else { egui::Sense::click() },
                                                            );
                                                            paint_callout_tone_icon(ui.painter(), icon_rect, *tone, accent);
                                                            if !is_preview
                                                                && icon_resp
                                                                    .on_hover_text(format!("{} — click to switch callout type", tone.label()))
                                                                    .clicked()
                                                            {
                                                                *tone = tone.next();
                                                                focused_idx = Some(idx);
                                                                doc_changed = true;
                                                            }
                                                            if is_preview {
                                                                ui.label(
                                                                    RichText::new(title.as_str())
                                                                        .size(13.0)
                                                                        .strong()
                                                                        .color(cfg),
                                                                );
                                                            } else {
                                                                let tresp = ui.add(
                                                                    egui::TextEdit::singleline(title)
                                                                        .id_salt(("doc_callout_title", active_pid, idx))
                                                                        .frame(false)
                                                                        .desired_width(f32::INFINITY)
                                                                        .hint_text("Callout title"),
                                                                );
                                                                if tresp.gained_focus() || tresp.has_focus() {
                                                                    focused_idx = Some(idx);
                                                                }
                                                                if tresp.changed() {
                                                                    doc_changed = true;
                                                                }
                                                            }
                                                        });
                                                        ui.add_space(4.0);
                                                        if is_preview {
                                                            ui.label(
                                                                RichText::new(text.as_str())
                                                                    .size(13.0)
                                                                    .color(cfg),
                                                            );
                                                        } else {
                                                            let bresp = ui.add(
                                                                egui::TextEdit::multiline(text)
                                                                    .id_salt(("doc_callout_body", active_pid, idx))
                                                                    .frame(false)
                                                                    .desired_rows(2)
                                                                    .desired_width(f32::INFINITY)
                                                                    .hint_text("Callout details..."),
                                                            );
                                                            if bresp.gained_focus() || bresp.has_focus() {
                                                                focused_idx = Some(idx);
                                                            }
                                                            if bresp.changed() {
                                                                doc_changed = true;
                                                            }
                                                        }
                                                    });
                                            }
                                            DocBlock::Checklist { items } => {
                                                let mut del_item: Option<usize> = None;
                                                for (ii, (checked, txt)) in items.iter_mut().enumerate() {
                                                    ui.horizontal(|ui| {
                                                        if ui.checkbox(checked, "").changed() {
                                                            doc_changed = true;
                                                        }
                                                        if is_preview {
                                                            let rt = if *checked {
                                                                RichText::new(txt.as_str())
                                                                    .size(13.0)
                                                                    .strikethrough()
                                                                    .color(text_muted)
                                                            } else {
                                                                RichText::new(txt.as_str())
                                                                    .size(13.0)
                                                                    .color(text_primary)
                                                            };
                                                            ui.label(rt);
                                                        } else {
                                                            if ui
                                                                .add(
                                                                    egui::TextEdit::singleline(txt)
                                                                        .frame(false)
                                                                        .desired_width(
                                                                            (ui.available_width() - 28.0).max(120.0),
                                                                        )
                                                                        .hint_text("Task item..."),
                                                                )
                                                                .changed()
                                                            {
                                                                doc_changed = true;
                                                            }
                                                            if ui.small_button("-").clicked() {
                                                                del_item = Some(ii);
                                                            }
                                                        }
                                                    });
                                                }
                                                if let Some(di) = del_item {
                                                    items.remove(di);
                                                    doc_changed = true;
                                                }
                                                if !is_preview && ui.small_button("+ Add task").clicked() {
                                                    items.push((false, "New checklist item".to_string()));
                                                    doc_changed = true;
                                                }
                                            }
                                            DocBlock::Code { language, code } => {
                                                let code_bg = Color32::from_rgb(15, 23, 42);
                                                let code_hdr = Color32::from_rgb(30, 41, 59);
                                                let code_bd = Color32::from_rgb(51, 65, 85);
                                                egui::Frame::new()
                                                    .fill(code_bg)
                                                    .stroke(Stroke::new(1.0_f32, code_bd))
                                                    .corner_radius(8.0)
                                                    .inner_margin(Margin::same(0))
                                                    .show(ui, |ui| {
                                                        // Dark terminal header strip with language picker + Copy icon
                                                        egui::Frame::new()
                                                            .fill(code_hdr)
                                                            .corner_radius(CornerRadius { nw: 8, ne: 8, sw: 0, se: 0 })
                                                            .inner_margin(Margin::symmetric(10, 5))
                                                            .show(ui, |ui| {
                                                                ui.horizontal(|ui| {
                                                                    // Subtle macOS-style dots
                                                                    for col in [
                                                                        Color32::from_rgb(248, 113, 113),
                                                                        Color32::from_rgb(251, 191, 36),
                                                                        Color32::from_rgb(52, 211, 153),
                                                                    ] {
                                                                        let (dr, _) = ui.allocate_exact_size(Vec2::splat(9.0), egui::Sense::hover());
                                                                        ui.painter().circle_filled(dr.center(), 3.8, col);
                                                                    }
                                                                    ui.add_space(4.0);
                                                                    if is_preview {
                                                                        ui.label(
                                                                            RichText::new(language.to_uppercase())
                                                                                .monospace()
                                                                                .size(10.5)
                                                                                .strong()
                                                                                .color(Color32::from_rgb(148, 163, 184)),
                                                                        );
                                                                    } else {
                                                                        egui::ComboBox::from_id_salt(("doc_code_lang", active_pid, idx))
                                                                            .selected_text(
                                                                                RichText::new(language.as_str())
                                                                                    .monospace()
                                                                                    .size(11.0)
                                                                                    .color(Color32::from_rgb(226, 232, 240)),
                                                                            )
                                                                            .width(86.0)
                                                                            .show_ui(ui, |ui| {
                                                                                for lang in ["yaml", "json", "rust", "sql", "typescript", "python", "bash", "hcl"] {
                                                                                    if ui.selectable_value(language, lang.to_string(), lang).changed() {
                                                                                        doc_changed = true;
                                                                                    }
                                                                                }
                                                                            });
                                                                    }
                                                                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                                                                        if doc_icon_btn(
                                                                            ui,
                                                                            DocToolIcon::Copy,
                                                                            "Copy code",
                                                                            false,
                                                                            Color32::TRANSPARENT,
                                                                            Color32::from_rgb(148, 163, 184),
                                                                        ) {
                                                                            ui.ctx().copy_text(code.clone());
                                                                        }
                                                                    });
                                                                });
                                                            });

                                                        // Syntax-highlighted code body
                                                        egui::Frame::new()
                                                            .fill(code_bg)
                                                            .inner_margin(Margin::symmetric(12, 10))
                                                            .show(ui, |ui| {
                                                                let lang_clone = language.clone();
                                                                if is_preview {
                                                                    let job = highlight_code_layout_job(code, &lang_clone, ui.available_width().max(180.0));
                                                                    ui.label(job);
                                                                } else {
                                                                    let mut layouter = |ui: &egui::Ui, buf: &str, wrap_width: f32| {
                                                                        let job = highlight_code_layout_job(buf, &lang_clone, wrap_width);
                                                                        ui.fonts(|f| f.layout_job(job))
                                                                    };
                                                                    let resp = ui.add(
                                                                        egui::TextEdit::multiline(code)
                                                                            .id_salt(("doc_blk_code", active_pid, idx))
                                                                            .frame(false)
                                                                            .desired_rows(4)
                                                                            .desired_width(f32::INFINITY)
                                                                            .layouter(&mut layouter),
                                                                    );
                                                                    if resp.gained_focus() || resp.has_focus() {
                                                                        focused_idx = Some(idx);
                                                                    }
                                                                    if resp.changed() {
                                                                        doc_changed = true;
                                                                    }
                                                                }
                                                            });
                                                    });
                                            }
                                            DocBlock::Table { headers, rows, cell_styles } => {
                                                if headers.is_empty() {
                                                    *headers = vec![String::new(); 3];
                                                }
                                                let col_count = headers.len().max(1);
                                                let hdr_bg = if is_dark {
                                                    Color32::from_rgb(36, 43, 58)
                                                } else {
                                                    Color32::from_rgb(241, 245, 249)
                                                };
                                                let cell_bg = if is_dark {
                                                    Color32::from_rgb(24, 29, 40)
                                                } else {
                                                    Color32::WHITE
                                                };
                                                // Active cell key for this table (defaults to header col 0 when editing)
                                                let active_key: Option<String> = match active_tbl_cell {
                                                    Some((b_idx, true, _, ci)) if b_idx == idx && ci < col_count => {
                                                        Some(format!("h:{ci}"))
                                                    }
                                                    Some((b_idx, false, ri, ci)) if b_idx == idx && ri < rows.len() && ci < col_count => {
                                                        Some(format!("r:{ri}:{ci}"))
                                                    }
                                                    _ => None,
                                                };
                                                let cur_style = active_key
                                                    .as_ref()
                                                    .and_then(|k| cell_styles.get(k))
                                                    .cloned()
                                                    .unwrap_or_default();

                                                egui::Frame::new()
                                                    .fill(cell_bg)
                                                    .stroke(Stroke::new(1.0_f32, border))
                                                    .corner_radius(6.0)
                                                    .inner_margin(Margin::same(6))
                                                    .show(ui, |ui| {
                                                        if !is_preview {
                                                            ui.horizontal_wrapped(|ui| {
                                                                ui.spacing_mut().item_spacing = Vec2::new(4.0, 4.0);
                                                                if doc_icon_btn(ui, DocToolIcon::AddRow, "Add Row", false, Color32::TRANSPARENT, text_muted) {
                                                                    rows.push(vec![String::new(); col_count]);
                                                                    doc_changed = true;
                                                                }
                                                                if headers.len() < 8
                                                                    && doc_icon_btn(ui, DocToolIcon::AddCol, "Add Column", false, Color32::TRANSPARENT, text_muted)
                                                                {
                                                                    headers.push(String::new());
                                                                    for r in rows.iter_mut() {
                                                                        r.push(String::new());
                                                                    }
                                                                    doc_changed = true;
                                                                }
                                                                if rows.len() > 1
                                                                    && doc_icon_btn(ui, DocToolIcon::DelRow, "Remove Last Row", false, Color32::TRANSPARENT, Color32::from_rgb(220, 38, 38))
                                                                {
                                                                    let dead_r = rows.len() - 1;
                                                                    rows.pop();
                                                                    cell_styles.retain(|k, _| !k.starts_with(&format!("r:{dead_r}:")));
                                                                    doc_changed = true;
                                                                }
                                                                if headers.len() > 1
                                                                    && doc_icon_btn(ui, DocToolIcon::DelCol, "Remove Last Column", false, Color32::TRANSPARENT, Color32::from_rgb(220, 38, 38))
                                                                {
                                                                    let dead_c = headers.len() - 1;
                                                                    headers.pop();
                                                                    for r in rows.iter_mut() {
                                                                        r.pop();
                                                                    }
                                                                    cell_styles.retain(|k, _| !k.ends_with(&format!(":{dead_c}")));
                                                                    doc_changed = true;
                                                                }

                                                                ui.separator();

                                                                // Cell text style toggles (B / I / U)
                                                                let target_key = active_key.clone().unwrap_or_else(|| "h:0".to_string());
                                                                let bold_btn = egui::Button::new(
                                                                    RichText::new("B")
                                                                        .font(FontId::new(12.0, egui::FontFamily::Name("bold".into())))
                                                                        .color(if cur_style.bold { Color32::WHITE } else { text_primary }),
                                                                )
                                                                .fill(if cur_style.bold { brand_blue } else { Color32::TRANSPARENT })
                                                                .corner_radius(4.0)
                                                                .min_size(Vec2::splat(22.0));
                                                                if ui.add(bold_btn).on_hover_text("Bold cell text").clicked() {
                                                                    let entry = cell_styles.entry(target_key.clone()).or_default();
                                                                    entry.bold = !entry.bold;
                                                                    doc_changed = true;
                                                                }
                                                                let italic_btn = egui::Button::new(
                                                                    RichText::new("I")
                                                                        .size(12.0)
                                                                        .italics()
                                                                        .color(if cur_style.italic { Color32::WHITE } else { text_primary }),
                                                                )
                                                                .fill(if cur_style.italic { brand_blue } else { Color32::TRANSPARENT })
                                                                .corner_radius(4.0)
                                                                .min_size(Vec2::splat(22.0));
                                                                if ui.add(italic_btn).on_hover_text("Italic cell text").clicked() {
                                                                    let entry = cell_styles.entry(target_key.clone()).or_default();
                                                                    entry.italic = !entry.italic;
                                                                    doc_changed = true;
                                                                }
                                                                let under_btn = egui::Button::new(
                                                                    RichText::new("U")
                                                                        .size(12.0)
                                                                        .underline()
                                                                        .color(if cur_style.underline { Color32::WHITE } else { text_primary }),
                                                                )
                                                                .fill(if cur_style.underline { brand_blue } else { Color32::TRANSPARENT })
                                                                .corner_radius(4.0)
                                                                .min_size(Vec2::splat(22.0));
                                                                if ui.add(under_btn).on_hover_text("Underline cell text").clicked() {
                                                                    let entry = cell_styles.entry(target_key.clone()).or_default();
                                                                    entry.underline = !entry.underline;
                                                                    doc_changed = true;
                                                                }

                                                                ui.separator();

                                                                // Compact Cell Background Color popup button (fits on 1 row on mobile!)
                                                                let bg_preview = cur_style
                                                                    .bg
                                                                    .map(|[r, g, b]| Color32::from_rgb(r, g, b))
                                                                    .unwrap_or(cell_bg);
                                                                let bg_btn_id = ui.make_persistent_id(("doc_tbl_bg_pop", active_pid, idx));
                                                                let (bgr, bg_resp) = ui.allocate_exact_size(Vec2::splat(22.0), egui::Sense::click());
                                                                ui.painter().rect_filled(bgr.shrink(3.0), 4.0, bg_preview);
                                                                ui.painter().rect_stroke(
                                                                    bgr.shrink(3.0),
                                                                    4.0,
                                                                    Stroke::new(1.2_f32, if bg_resp.hovered() { brand_blue } else { border }),
                                                                    egui::StrokeKind::Inside,
                                                                );
                                                                if cur_style.bg.is_none() {
                                                                    ui.painter().line_segment(
                                                                        [Pos2::new(bgr.min.x + 5.0, bgr.max.y - 5.0), Pos2::new(bgr.max.x - 5.0, bgr.min.y + 5.0)],
                                                                        Stroke::new(1.1_f32, Color32::from_rgb(220, 38, 38)),
                                                                    );
                                                                }
                                                                let bg_resp = bg_resp.on_hover_text("Cell background color");
                                                                if bg_resp.clicked() {
                                                                    ui.memory_mut(|m| m.toggle_popup(bg_btn_id));
                                                                }
                                                                egui::popup_below_widget(
                                                                    ui,
                                                                    bg_btn_id,
                                                                    &bg_resp,
                                                                    egui::PopupCloseBehavior::CloseOnClickOutside,
                                                                    |ui| {
                                                                        ui.horizontal(|ui| {
                                                                            ui.spacing_mut().item_spacing.x = 5.0;
                                                                            let bg_swatches: [(Option<[u8; 3]>, &str); 7] = [
                                                                                (None, "Default"),
                                                                                (Some([219, 234, 254]), "Blue"),
                                                                                (Some([220, 252, 231]), "Green"),
                                                                                (Some([254, 243, 199]), "Yellow"),
                                                                                (Some([254, 226, 226]), "Red"),
                                                                                (Some([237, 233, 254]), "Purple"),
                                                                                (Some([226, 232, 240]), "Gray"),
                                                                            ];
                                                                            for (sw, tip) in bg_swatches {
                                                                                let selected = cur_style.bg == sw;
                                                                                let (sr, sresp) = ui.allocate_exact_size(Vec2::splat(20.0), egui::Sense::click());
                                                                                let fill = sw
                                                                                    .map(|[r, g, b]| Color32::from_rgb(r, g, b))
                                                                                    .unwrap_or(cell_bg);
                                                                                ui.painter().circle_filled(sr.center(), 8.0, fill);
                                                                                ui.painter().circle_stroke(
                                                                                    sr.center(),
                                                                                    8.0,
                                                                                    Stroke::new(if selected { 2.0_f32 } else { 1.0_f32 }, if selected { brand_blue } else { border }),
                                                                                );
                                                                                if sw.is_none() {
                                                                                    ui.painter().line_segment(
                                                                                        [Pos2::new(sr.min.x + 5.0, sr.max.y - 5.0), Pos2::new(sr.max.x - 5.0, sr.min.y + 5.0)],
                                                                                        Stroke::new(1.2_f32, Color32::from_rgb(220, 38, 38)),
                                                                                    );
                                                                                }
                                                                                if sresp.on_hover_text(tip).clicked() {
                                                                                    let entry = cell_styles.entry(target_key.clone()).or_default();
                                                                                    entry.bg = sw;
                                                                                    doc_changed = true;
                                                                                    ui.memory_mut(|m| m.close_popup());
                                                                                }
                                                                            }
                                                                        });
                                                                    },
                                                                );

                                                                // Cell text color menu
                                                                let txt_col_preview = cur_style
                                                                    .text_color
                                                                    .map(|[r, g, b]| Color32::from_rgb(r, g, b))
                                                                    .unwrap_or(text_primary);
                                                                ui.menu_button(
                                                                    RichText::new("A")
                                                                        .font(FontId::new(12.0, egui::FontFamily::Name("bold".into())))
                                                                        .underline()
                                                                        .color(txt_col_preview),
                                                                    |ui| {
                                                                        let txt_swatches: [(Option<[u8; 3]>, &str); 7] = [
                                                                            (None, "Default"),
                                                                            (Some([15, 23, 42]), "Dark Slate"),
                                                                            (Some([29, 78, 216]), "Blue"),
                                                                            (Some([21, 128, 61]), "Green"),
                                                                            (Some([180, 83, 9]), "Amber"),
                                                                            (Some([185, 28, 28]), "Red"),
                                                                            (Some([109, 40, 217]), "Purple"),
                                                                        ];
                                                                        for (tc, name) in txt_swatches {
                                                                            let c = tc
                                                                                .map(|[r, g, b]| Color32::from_rgb(r, g, b))
                                                                                .unwrap_or(text_primary);
                                                                            if ui.button(RichText::new(name).color(c).strong()).clicked() {
                                                                                let entry = cell_styles.entry(target_key.clone()).or_default();
                                                                                entry.text_color = tc;
                                                                                doc_changed = true;
                                                                                ui.close_menu();
                                                                            }
                                                                        }
                                                                    },
                                                                );
                                                            });
                                                            ui.add_space(4.0);
                                                        }
                                                        let avail = ui.available_width().max(200.0);
                                                        let col_w = ((avail - 10.0 - col_count as f32 * 14.0) / col_count as f32).clamp(72.0, 240.0);
                                                        egui::ScrollArea::horizontal()
                                                            .id_salt(("doc_tbl_scroll", active_pid, idx))
                                                            .show(ui, |ui| {
                                                                egui::Grid::new(("doc_tbl_grid", active_pid, idx))
                                                                    .striped(false)
                                                                    .spacing(Vec2::new(1.0, 1.0))
                                                                    .show(ui, |ui| {
                                                                        for (ci, h) in headers.iter_mut().enumerate() {
                                                                            let ckey = format!("h:{ci}");
                                                                            let cstyle = cell_styles.get(&ckey).cloned().unwrap_or_default();
                                                                            let is_active_cell = !is_preview && active_tbl_cell == Some((idx, true, 0, ci));
                                                                            let fill = cstyle
                                                                                .bg
                                                                                .map(|[r, g, b]| Color32::from_rgb(r, g, b))
                                                                                .unwrap_or(hdr_bg);
                                                                            let fg = cstyle
                                                                                .text_color
                                                                                .map(|[r, g, b]| Color32::from_rgb(r, g, b))
                                                                                .unwrap_or_else(|| if cstyle.bg.is_some() { Color32::from_rgb(23, 43, 77) } else { text_primary });
                                                                            let stroke = if is_active_cell {
                                                                                Stroke::new(1.4_f32, brand_blue)
                                                                            } else {
                                                                                Stroke::new(0.6_f32, border)
                                                                            };
                                                                            egui::Frame::new()
                                                                                .fill(fill)
                                                                                .stroke(stroke)
                                                                                .inner_margin(Margin::symmetric(6, 5))
                                                                                .show(ui, |ui| {
                                                                                    ui.set_min_width(col_w);
                                                                                    if is_preview {
                                                                                        let mut rt = RichText::new(h.as_str()).color(fg);
                                                                                        rt = if cstyle.bold {
                                                                                            rt.font(FontId::new(12.2, egui::FontFamily::Name("bold".into())))
                                                                                        } else {
                                                                                            rt.size(12.0)
                                                                                        };
                                                                                        if cstyle.italic { rt = rt.italics(); }
                                                                                        if cstyle.underline { rt = rt.underline(); }
                                                                                        ui.label(rt);
                                                                                    } else {
                                                                                        let st_copy = cstyle.clone();
                                                                                        let mut layouter = |ui: &egui::Ui, buf: &str, wrap_width: f32| {
                                                                                            let job = table_cell_layout_job(buf, fg, st_copy.bold, st_copy.italic, st_copy.underline, wrap_width);
                                                                                            ui.fonts(|f| f.layout_job(job))
                                                                                        };
                                                                                        let resp = ui.add(
                                                                                            egui::TextEdit::singleline(h)
                                                                                                .id_salt(("doc_th", active_pid, idx, ci))
                                                                                                .frame(false)
                                                                                                .desired_width(col_w - 4.0)
                                                                                                .hint_text("Header")
                                                                                                .layouter(&mut layouter),
                                                                                        );
                                                                                        if resp.gained_focus() || resp.has_focus() || resp.clicked() {
                                                                                            focused_idx = Some(idx);
                                                                                            active_tbl_cell = Some((idx, true, 0, ci));
                                                                                        }
                                                                                        if resp.changed() {
                                                                                            doc_changed = true;
                                                                                        }
                                                                                    }
                                                                                });
                                                                        }
                                                                        ui.end_row();
                                                                        for (ri, row) in rows.iter_mut().enumerate() {
                                                                            if row.len() < col_count {
                                                                                row.resize(col_count, String::new());
                                                                            }
                                                                            for (ci, cell) in row.iter_mut().take(col_count).enumerate() {
                                                                                let ckey = format!("r:{ri}:{ci}");
                                                                                let cstyle = cell_styles.get(&ckey).cloned().unwrap_or_default();
                                                                                let is_active_cell = !is_preview && active_tbl_cell == Some((idx, false, ri, ci));
                                                                                let fill = cstyle
                                                                                    .bg
                                                                                    .map(|[r, g, b]| Color32::from_rgb(r, g, b))
                                                                                    .unwrap_or(cell_bg);
                                                                                let fg = cstyle
                                                                                    .text_color
                                                                                    .map(|[r, g, b]| Color32::from_rgb(r, g, b))
                                                                                    .unwrap_or_else(|| if cstyle.bg.is_some() { Color32::from_rgb(23, 43, 77) } else { text_primary });
                                                                                let stroke = if is_active_cell {
                                                                                    Stroke::new(1.4_f32, brand_blue)
                                                                                } else {
                                                                                    Stroke::new(0.6_f32, border)
                                                                                };
                                                                                egui::Frame::new()
                                                                                    .fill(fill)
                                                                                    .stroke(stroke)
                                                                                    .inner_margin(Margin::symmetric(6, 5))
                                                                                    .show(ui, |ui| {
                                                                                        ui.set_min_width(col_w);
                                                                                        if is_preview {
                                                                                            let mut rt = RichText::new(cell.as_str()).color(fg);
                                                                                            rt = if cstyle.bold {
                                                                                                rt.font(FontId::new(12.2, egui::FontFamily::Name("bold".into())))
                                                                                            } else {
                                                                                                rt.size(12.0)
                                                                                            };
                                                                                            if cstyle.italic { rt = rt.italics(); }
                                                                                            if cstyle.underline { rt = rt.underline(); }
                                                                                            ui.label(rt);
                                                                                        } else {
                                                                                            let st_copy = cstyle.clone();
                                                                                            let mut layouter = |ui: &egui::Ui, buf: &str, wrap_width: f32| {
                                                                                                let job = table_cell_layout_job(buf, fg, st_copy.bold, st_copy.italic, st_copy.underline, wrap_width);
                                                                                                ui.fonts(|f| f.layout_job(job))
                                                                                            };
                                                                                            let resp = ui.add(
                                                                                                egui::TextEdit::singleline(cell)
                                                                                                    .id_salt(("doc_td", active_pid, idx, ri, ci))
                                                                                                    .frame(false)
                                                                                                    .desired_width(col_w - 4.0)
                                                                                                    .hint_text("")
                                                                                                    .layouter(&mut layouter),
                                                                                            );
                                                                                            if resp.gained_focus() || resp.has_focus() || resp.clicked() {
                                                                                                focused_idx = Some(idx);
                                                                                                active_tbl_cell = Some((idx, false, ri, ci));
                                                                                            }
                                                                                            if resp.changed() {
                                                                                                doc_changed = true;
                                                                                            }
                                                                                        }
                                                                                    });
                                                                            }
                                                                            ui.end_row();
                                                                        }
                                                                    });
                                                            });
                                                    });
                                            }
                                            DocBlock::Divider => {
                                                ui.add_space(4.0);
                                                ui.separator();
                                                ui.add_space(4.0);
                                            }
                                            DocBlock::DiagramRef {
                                                page_id,
                                                caption,
                                                height,
                                                focus_node_id,
                                                pov_zoom,
                                                pov_pan,
                                                scenario_id,
                                                scenario_selections,
                                            } => {
                                                let target_page = app
                                                    .bridge
                                                    .document
                                                    .pages()
                                                    .iter()
                                                    .find(|p| p.id == *page_id);
                                                let target_exists = target_page.is_some();
                                                let target_name = target_page
                                                    .map(|p| p.name.clone())
                                                    .unwrap_or_else(|| "Missing Diagram Tab".to_string());
                                                // Collect all Scenario Zones that have at least 1 scenario
                                                let target_scopes: Vec<(
                                                    rustflow_core::NodeId,
                                                    String,
                                                    Vec<(String, String)>,
                                                )> = target_page
                                                    .map(|p| {
                                                        p.scene
                                                            .scenario_scopes
                                                            .iter()
                                                            .filter(|sc| !sc.scenarios.is_empty())
                                                            .map(|scope| {
                                                                let sec_name = p
                                                                    .scene
                                                                    .get_node(scope.scope_node)
                                                                    .map(|n| n.title.trim())
                                                                    .filter(|t| !t.is_empty())
                                                                    .unwrap_or("Zone")
                                                                    .to_string();
                                                                let items = scope
                                                                    .scenarios
                                                                    .iter()
                                                                    .map(|s| (s.id.clone(), s.name.clone()))
                                                                    .collect();
                                                                (scope.scope_node, sec_name, items)
                                                            })
                                                            .collect()
                                                    })
                                                    .unwrap_or_default();
                                                let target_scene = target_page.map(|p| {
                                                    p.scene.materialized_for_scenarios(
                                                        scenario_id.as_deref(),
                                                        scenario_selections,
                                                    )
                                                });

                                                egui::Frame::new()
                                                    .fill(if is_dark {
                                                        Color32::from_rgb(22, 27, 38)
                                                    } else {
                                                        Color32::from_rgb(250, 251, 253)
                                                    })
                                                    .stroke(Stroke::new(1.2_f32, Color32::from_rgb(147, 197, 253)))
                                                    .corner_radius(8.0)
                                                    .inner_margin(Margin::same(10))
                                                    .show(ui, |ui| {
                                                        // Macro Header Bar
                                                        ui.horizontal_wrapped(|ui| {
                                                            ui.spacing_mut().item_spacing = Vec2::new(6.0, 4.0);
                                                            egui::Frame::new()
                                                                .fill(Color32::from_rgb(15, 118, 110))
                                                                .corner_radius(4.0)
                                                                .inner_margin(Margin::symmetric(6, 2))
                                                                .show(ui, |ui| {
                                                                    ui.label(
                                                                        RichText::new("LIVE DIAGRAM")
                                                                            .size(9.5)
                                                                            .strong()
                                                                            .color(Color32::WHITE),
                                                                    );
                                                                });
                                                            if !is_preview && !diagram_pages.is_empty() {
                                                                egui::ComboBox::from_id_salt(("doc_diag_ref", active_pid, idx))
                                                                .selected_text(&target_name)
                                                                .show_ui(ui, |ui| {
                                                                    for (did, dname, _, _) in &diagram_pages {
                                                                        if ui
                                                                            .selectable_value(
                                                                                page_id,
                                                                                *did,
                                                                                dname,
                                                                            )
                                                                            .changed()
                                                                        {
                                                                            *focus_node_id = None;
                                                                            *pov_zoom = 1.0;
                                                                            *pov_pan = [0.0, 0.0];
                                                                            *scenario_id = None;
                                                                            scenario_selections.clear();
                                                                            doc_changed = true;
                                                                        }
                                                                    }
                                                                });
                                                            } else {
                                                                ui.label(
                                                                    RichText::new(&target_name)
                                                                        .size(12.5)
                                                                        .strong()
                                                                        .color(text_primary),
                                                                );
                                                            }
                                                            // Single-zone scenario selector inline in header (or badges in preview)
                                                            if target_scopes.len() == 1 {
                                                                let (sec_id, _, items) = &target_scopes[0];
                                                                let active_sid: Option<String> = scenario_selections
                                                                    .get(sec_id)
                                                                    .cloned()
                                                                    .or_else(|| {
                                                                        scenario_id.as_deref().filter(|sid| {
                                                                            items.iter().any(|(id, _)| id == sid)
                                                                        }).map(|s| s.to_string())
                                                                    });
                                                                let cur_sc_name = active_sid
                                                                    .as_deref()
                                                                    .and_then(|sid| {
                                                                        items
                                                                            .iter()
                                                                            .find(|(id, _)| id == sid)
                                                                            .map(|(_, n)| n.as_str())
                                                                    })
                                                                    .unwrap_or("Base");
                                                                if !is_preview {
                                                                    egui::ComboBox::from_id_salt(("doc_diag_scn", active_pid, idx, *sec_id))
                                                                    .selected_text(format!("Scenario: {cur_sc_name}"))
                                                                    .show_ui(ui, |ui| {
                                                                        if ui
                                                                            .selectable_label(active_sid.is_none(), "Base")
                                                                            .clicked()
                                                                        {
                                                                            *scenario_id = None;
                                                                            scenario_selections.remove(sec_id);
                                                                            doc_changed = true;
                                                                        }
                                                                        for (sid, sname) in items {
                                                                            let sel = active_sid.as_deref() == Some(sid.as_str());
                                                                            if ui.selectable_label(sel, sname).clicked() {
                                                                                *scenario_id = Some(sid.clone());
                                                                                scenario_selections.insert(*sec_id, sid.clone());
                                                                                doc_changed = true;
                                                                            }
                                                                        }
                                                                    });
                                                                } else if active_sid.is_some() {
                                                                    egui::Frame::new()
                                                                        .fill(Color32::from_rgb(124, 58, 237))
                                                                        .corner_radius(4.0)
                                                                        .inner_margin(Margin::symmetric(6, 2))
                                                                        .show(ui, |ui| {
                                                                            ui.label(
                                                                                RichText::new(cur_sc_name)
                                                                                    .size(9.5)
                                                                                    .strong()
                                                                                    .color(Color32::WHITE),
                                                                            );
                                                                        });
                                                                }
                                                            } else if target_scopes.len() > 1 && is_preview {
                                                                // Preview badges for multi-zone / nested scenarios
                                                                for (sec_id, sec_name, items) in &target_scopes {
                                                                    let active_sid = scenario_selections
                                                                        .get(sec_id)
                                                                        .map(|s| s.as_str())
                                                                        .or_else(|| {
                                                                            scenario_id.as_deref().filter(|sid| {
                                                                                items.iter().any(|(id, _)| id == sid)
                                                                            })
                                                                        });
                                                                    if let Some(sname) = active_sid.and_then(|sid| {
                                                                        items
                                                                            .iter()
                                                                            .find(|(id, _)| id == sid)
                                                                            .map(|(_, n)| n.as_str())
                                                                    }) {
                                                                        egui::Frame::new()
                                                                            .fill(Color32::from_rgb(124, 58, 237))
                                                                            .corner_radius(4.0)
                                                                            .inner_margin(Margin::symmetric(6, 2))
                                                                            .show(ui, |ui| {
                                                                                ui.label(
                                                                                    RichText::new(format!("{sec_name}: {sname}"))
                                                                                        .size(9.5)
                                                                                        .strong()
                                                                                        .color(Color32::WHITE),
                                                                                );
                                                                            });
                                                                    }
                                                                }
                                                            }
                                                            if let Some(ref sc) = target_scene {
                                                                let vis_nodes = sc.nodes().iter().filter(|n| n.visible).count();
                                                                let vis_edges = sc.edges().iter().filter(|e| e.visible).count();
                                                                ui.label(
                                                                    RichText::new(format!(
                                                                        "{vis_nodes} nodes · {vis_edges} edges",
                                                                    ))
                                                                    .size(10.5)
                                                                    .color(text_muted),
                                                                );
                                                            }
                                                            ui.with_layout(
                                                                egui::Layout::right_to_left(egui::Align::Center),
                                                                |ui| {
                                                                    if target_exists
                                                                        && ui
                                                                            .add(
                                                                                egui::Button::new(
                                                                                    RichText::new("Open Diagram ->")
                                                                                        .size(11.0)
                                                                                        .strong()
                                                                                        .color(Color32::WHITE),
                                                                                )
                                                                                .fill(brand_blue)
                                                                                .corner_radius(5.0),
                                                                            )
                                                                            .clicked()
                                                                    {
                                                                        switch_to_page = Some(*page_id);
                                                                        switch_to_scenarios = Some((
                                                                            scenario_id.clone(),
                                                                            scenario_selections.clone(),
                                                                        ));
                                                                    }
                                                                    if !is_preview {
                                                                        let h_lbl = if *height < 220.0 {
                                                                            "S"
                                                                        } else if *height < 340.0 {
                                                                            "M"
                                                                        } else {
                                                                            "L"
                                                                        };
                                                                        if ui
                                                                            .small_button(format!("Height: {h_lbl}"))
                                                                            .on_hover_text("Cycle embed height")
                                                                            .clicked()
                                                                        {
                                                                            *height = if *height < 220.0 {
                                                                                280.0
                                                                            } else if *height < 340.0 {
                                                                                400.0
                                                                            } else {
                                                                                190.0
                                                                            };
                                                                            doc_changed = true;
                                                                        }
                                                                    }
                                                                },
                                                            );
                                                        });

                                                        // Multi-zone / nested scenario selector row (Edit mode)
                                                        if !is_preview && target_scopes.len() > 1 {
                                                            ui.add_space(4.0);
                                                            ui.horizontal_wrapped(|ui| {
                                                                ui.spacing_mut().item_spacing = Vec2::new(6.0, 4.0);
                                                                ui.label(
                                                                    RichText::new("Scenarios:")
                                                                        .size(11.0)
                                                                        .strong()
                                                                        .color(Color32::from_rgb(124, 58, 237)),
                                                                );
                                                                for (sec_id, sec_name, items) in &target_scopes {
                                                                    let active_sid: Option<String> = scenario_selections
                                                                        .get(sec_id)
                                                                        .cloned()
                                                                        .or_else(|| {
                                                                            scenario_id.as_deref().filter(|sid| {
                                                                                items.iter().any(|(id, _)| id == sid)
                                                                            }).map(|s| s.to_string())
                                                                        });
                                                                    let cur_sc_name = active_sid
                                                                        .as_deref()
                                                                        .and_then(|sid| {
                                                                            items
                                                                                .iter()
                                                                                .find(|(id, _)| id == sid)
                                                                                .map(|(_, n)| n.as_str())
                                                                        })
                                                                        .unwrap_or("Base");
                                                                    egui::ComboBox::from_id_salt(("doc_diag_scn", active_pid, idx, *sec_id))
                                                                        .selected_text(format!("{sec_name}: {cur_sc_name}"))
                                                                        .width(145.0)
                                                                        .show_ui(ui, |ui| {
                                                                            if ui
                                                                                .selectable_label(active_sid.is_none(), "Base")
                                                                                .clicked()
                                                                            {
                                                                                scenario_selections.remove(sec_id);
                                                                                if scenario_id.as_deref().is_some_and(|sid| {
                                                                                    items.iter().any(|(id, _)| id == sid)
                                                                                }) {
                                                                                    *scenario_id = None;
                                                                                }
                                                                                doc_changed = true;
                                                                            }
                                                                            for (sid, sname) in items {
                                                                                let sel = active_sid.as_deref() == Some(sid.as_str());
                                                                                if ui.selectable_label(sel, sname).clicked() {
                                                                                    scenario_selections.insert(*sec_id, sid.clone());
                                                                                    doc_changed = true;
                                                                                }
                                                                            }
                                                                        });
                                                                }
                                                            });
                                                        }

                                                        // POV Camera Focus & Zoom Toolbar (Edit mode)
                                                        if !is_preview {
                                                            if let Some(ref sc) = target_scene {
                                                                ui.add_space(4.0);
                                                                ui.horizontal_wrapped(|ui| {
                                                                    ui.spacing_mut().item_spacing = Vec2::new(5.0, 4.0);
                                                                    ui.label(
                                                                        RichText::new("POV:")
                                                                            .size(11.0)
                                                                            .strong()
                                                                            .color(text_muted),
                                                                    );
                                                                    let focus_lbl = focus_node_id
                                                                        .and_then(|fid| sc.get_node(fid))
                                                                        .map(|n| {
                                                                            let t = if n.title.trim().is_empty() {
                                                                                format!("Node #{}", n.id)
                                                                            } else {
                                                                                n.title.trim().to_string()
                                                                            };
                                                                            if n.is_section || matches!(n.shape, ShapeKind::Section) {
                                                                                format!("[Section] {t}")
                                                                            } else {
                                                                                t
                                                                            }
                                                                        })
                                                                        .unwrap_or_else(|| "Full Diagram".to_string());
                                                                    egui::ComboBox::from_id_salt(("doc_diag_pov", active_pid, idx))
                                                                        .selected_text(focus_lbl)
                                                                        .width(150.0)
                                                                        .show_ui(ui, |ui| {
                                                                            if ui.selectable_value(focus_node_id, None, "Full Diagram").changed() {
                                                                                *pov_zoom = 1.0;
                                                                                *pov_pan = [0.0, 0.0];
                                                                                doc_changed = true;
                                                                            }
                                                                            // Sections first, then foreground symbols
                                                                            for n in sc.nodes().iter().filter(|n| n.visible && (n.is_section || matches!(n.shape, ShapeKind::Section))) {
                                                                                let lbl = format!("[Section] {}", if n.title.trim().is_empty() { format!("#{}", n.id) } else { n.title.trim().to_string() });
                                                                                if ui.selectable_value(focus_node_id, Some(n.id), lbl).changed() {
                                                                                    *pov_zoom = 1.0;
                                                                                    *pov_pan = [0.0, 0.0];
                                                                                    doc_changed = true;
                                                                                }
                                                                            }
                                                                            for n in sc.nodes().iter().filter(|n| n.visible && !(n.is_section || matches!(n.shape, ShapeKind::Section))) {
                                                                                let lbl = if n.title.trim().is_empty() { format!("Node #{}", n.id) } else { n.title.trim().to_string() };
                                                                                if ui.selectable_value(focus_node_id, Some(n.id), lbl).changed() {
                                                                                    *pov_zoom = 1.0;
                                                                                    *pov_pan = [0.0, 0.0];
                                                                                    doc_changed = true;
                                                                                }
                                                                            }
                                                                        });

                                                                    if ui.small_button("-").on_hover_text("Zoom out POV").clicked() {
                                                                        *pov_zoom = (*pov_zoom / 1.25).clamp(0.4, 4.0);
                                                                        doc_changed = true;
                                                                    }
                                                                    ui.label(
                                                                        RichText::new(format!("{:.0}%", (*pov_zoom).clamp(0.4, 4.0) * 100.0))
                                                                            .size(11.0)
                                                                            .color(text_primary),
                                                                    );
                                                                    if ui.small_button("+").on_hover_text("Zoom in POV").clicked() {
                                                                        *pov_zoom = (*pov_zoom * 1.25).clamp(0.4, 4.0);
                                                                        doc_changed = true;
                                                                    }
                                                                    let is_custom_pov = focus_node_id.is_some()
                                                                        || (*pov_zoom - 1.0).abs() > 0.02
                                                                        || pov_pan[0].abs() > 0.5
                                                                        || pov_pan[1].abs() > 0.5;
                                                                    if is_custom_pov
                                                                        && ui.small_button("Reset").on_hover_text("Reset POV to Full Diagram").clicked()
                                                                    {
                                                                        *focus_node_id = None;
                                                                        *pov_zoom = 1.0;
                                                                        *pov_pan = [0.0, 0.0];
                                                                        doc_changed = true;
                                                                    }
                                                                    ui.label(
                                                                        RichText::new("Drag preview to pan")
                                                                            .size(10.0)
                                                                            .color(text_muted),
                                                                    );
                                                                });
                                                            }
                                                        }
                                                        ui.add_space(6.0);

                                                        // Live Vector Diagram Preview Canvas (interactive pan in edit mode, double-click to open)
                                                        let preview_h = height.clamp(160.0, 480.0);
                                                        let preview_w = ui.available_width().max(180.0);
                                                        let (prect, presp) = ui.allocate_exact_size(
                                                            Vec2::new(preview_w, preview_h),
                                                            if is_preview { egui::Sense::click() } else { egui::Sense::click_and_drag() },
                                                        );
                                                        if let Some(ref sc) = target_scene {
                                                            let (eff_scale, has_anim) = crate::canvas::render_embedded_scene_2d(
                                                                app,
                                                                ui.painter(),
                                                                prect,
                                                                sc,
                                                                is_dark,
                                                                *focus_node_id,
                                                                *pov_zoom,
                                                                *pov_pan,
                                                            );
                                                            if has_anim {
                                                                ui.ctx().request_repaint();
                                                            }
                                                            if !is_preview && presp.dragged() {
                                                                let delta = presp.drag_delta();
                                                                if delta.length_sq() > 0.0 && eff_scale > 0.01 {
                                                                    pov_pan[0] += delta.x / eff_scale;
                                                                    pov_pan[1] += delta.y / eff_scale;
                                                                    focused_idx = Some(idx);
                                                                    doc_changed = true;
                                                                }
                                                            }
                                                            if presp.clicked() {
                                                                focused_idx = Some(idx);
                                                            }
                                                            if presp.double_clicked() {
                                                                switch_to_page = Some(*page_id);
                                                                switch_to_scenarios = Some((
                                                                    scenario_id.clone(),
                                                                    scenario_selections.clone(),
                                                                ));
                                                            }
                                                        } else {
                                                            ui.painter().rect_filled(
                                                                prect,
                                                                6.0,
                                                                Color32::from_rgb(241, 245, 249),
                                                            );
                                                            ui.painter().text(
                                                                prect.center(),
                                                                Align2::CENTER_CENTER,
                                                                "Referenced diagram tab was deleted — choose another tab above.",
                                                                FontId::proportional(12.0),
                                                                text_muted,
                                                            );
                                                        }

                                                        ui.add_space(4.0);
                                                        if is_preview {
                                                            if !caption.trim().is_empty() {
                                                                ui.label(
                                                                    RichText::new(caption.as_str())
                                                                        .italics()
                                                                        .size(11.5)
                                                                        .color(text_muted),
                                                                );
                                                            }
                                                        } else if ui
                                                            .add(
                                                                egui::TextEdit::singleline(caption)
                                                                    .frame(false)
                                                                    .desired_width(f32::INFINITY)
                                                                    .hint_text("Add diagram caption..."),
                                                            )
                                                            .changed()
                                                        {
                                                            doc_changed = true;
                                                        }
                                                    });
                                            }
                                        }
                                        ui.add_space(10.0);
                                    }

                                    if let Some((i, new_blk)) = convert_block {
                                        if i < doc.blocks.len() {
                                            if conversion_may_lose_data(&doc.blocks[i], &new_blk) {
                                                pending_convert = Some((i, new_blk));
                                                focused_idx = Some(i);
                                            } else {
                                                doc.blocks[i] = new_blk;
                                                pending_convert = None;
                                                focused_idx = Some(i);
                                                ui.data_mut(|d| d.insert_temp::<Option<usize>>(req_focus_id, Some(i)));
                                                doc_changed = true;
                                            }
                                        }
                                    }
                                    if let Some((i, new_blk)) = insert_after {
                                        let pos = (i + 1).min(doc.blocks.len());
                                        doc.blocks.insert(pos, new_blk);
                                        focused_idx = Some(pos);
                                        ui.data_mut(|d| d.insert_temp::<Option<usize>>(req_focus_id, Some(pos)));
                                        doc_changed = true;
                                    }
                                    if let Some(i) = move_up {
                                        doc.blocks.swap(i, i - 1);
                                        focused_idx = Some(i - 1);
                                        pending_convert = None;
                                        doc_changed = true;
                                    }
                                    if let Some(i) = move_down {
                                        doc.blocks.swap(i, i + 1);
                                        focused_idx = Some(i + 1);
                                        pending_convert = None;
                                        doc_changed = true;
                                    }
                                    if let Some(i) = delete_idx {
                                        doc.blocks.remove(i);
                                        focused_idx = i.checked_sub(1);
                                        pending_convert = None;
                                        doc_changed = true;
                                    }

                                    // Clickable empty-space prompt below the last block so users can always add another block
                                    if !is_preview {
                                        let last_is_empty_para = matches!(
                                            doc.blocks.last(),
                                            Some(DocBlock::Paragraph { text }) if text.is_empty()
                                        );
                                        if !last_is_empty_para {
                                            let (add_rect, add_resp) = ui.allocate_exact_size(
                                                Vec2::new(ui.available_width().max(180.0), 30.0),
                                                egui::Sense::click(),
                                            );
                                            if add_resp.hovered() {
                                                ui.painter().rect_filled(
                                                    add_rect,
                                                    6.0,
                                                    Color32::from_rgba_unmultiplied(148, 163, 184, 24),
                                                );
                                            }
                                            let cc = Pos2::new(add_rect.min.x + 12.0, add_rect.center().y);
                                            ui.painter().circle_stroke(cc, 9.5, Stroke::new(1.1_f32, text_muted));
                                            ui.painter().text(
                                                cc,
                                                Align2::CENTER_CENTER,
                                                "+",
                                                FontId::proportional(12.5),
                                                text_muted,
                                            );
                                            ui.painter().text(
                                                Pos2::new(add_rect.min.x + 28.0, add_rect.center().y),
                                                Align2::LEFT_CENTER,
                                                "Click here to continue writing or add a block...",
                                                FontId::proportional(12.5),
                                                text_muted,
                                            );
                                            if add_resp.clicked() {
                                                let new_pos = doc.blocks.len();
                                                doc.blocks.push(DocBlock::Paragraph { text: String::new() });
                                                focused_idx = Some(new_pos);
                                                plus_menu_idx = None;
                                                ui.data_mut(|d| d.insert_temp::<Option<usize>>(req_focus_id, Some(new_pos)));
                                                doc_changed = true;
                                            }
                                        }
                                    }

                                    ui.data_mut(|d| d.insert_temp::<Option<usize>>(focus_id, focused_idx));
                                    ui.data_mut(|d| d.insert_temp::<Option<usize>>(plus_id, plus_menu_idx));
                                    ui.data_mut(|d| d.insert_temp::<Option<(usize, DocBlock)>>(pending_conv_id, pending_convert));
                                    ui.data_mut(|d| d.insert_temp::<Option<(usize, bool, usize, usize)>>(tbl_cell_id, active_tbl_cell));

                                    // Bottom Visual Icon Insert Bar (Edit mode)
                                    if !is_preview {
                                        ui.add_space(10.0);
                                        ui.separator();
                                        ui.add_space(6.0);
                                        ui.horizontal_wrapped(|ui| {
                                            ui.spacing_mut().item_spacing = Vec2::new(6.0, 6.0);
                                            if doc_icon_btn(ui, DocToolIcon::H1, "Add Heading 1", false, Color32::TRANSPARENT, text_muted) {
                                                doc.blocks.push(DocBlock::Heading { level: 1, text: String::new() });
                                                doc_changed = true;
                                            }
                                            if doc_icon_btn(ui, DocToolIcon::H2, "Add Heading 2", false, Color32::TRANSPARENT, text_muted) {
                                                doc.blocks.push(DocBlock::Heading { level: 2, text: String::new() });
                                                doc_changed = true;
                                            }
                                            if doc_icon_btn(ui, DocToolIcon::Text, "Add Paragraph", false, Color32::TRANSPARENT, text_muted) {
                                                doc.blocks.push(DocBlock::Paragraph { text: String::new() });
                                                doc_changed = true;
                                            }
                                            if doc_icon_btn(ui, DocToolIcon::Callout, "Add Callout", false, Color32::TRANSPARENT, text_muted) {
                                                doc.blocks.push(DocBlock::Callout {
                                                    tone: DocCalloutKind::Info,
                                                    title: "Note".to_string(),
                                                    text: String::new(),
                                                });
                                                doc_changed = true;
                                            }
                                            if doc_icon_btn(ui, DocToolIcon::Checklist, "Add Checklist", false, Color32::TRANSPARENT, text_muted) {
                                                doc.blocks.push(DocBlock::Checklist { items: vec![(false, String::new())] });
                                                doc_changed = true;
                                            }
                                            if doc_icon_btn(ui, DocToolIcon::Code, "Add Code Block", false, Color32::TRANSPARENT, text_muted) {
                                                doc.blocks.push(DocBlock::Code {
                                                    language: "yaml".to_string(),
                                                    code: "service: api-gateway\nreplicas: 3".to_string(),
                                                });
                                                doc_changed = true;
                                            }
                                            if doc_icon_btn(ui, DocToolIcon::Table, "Add Table", false, Color32::TRANSPARENT, text_muted) {
                                                doc.blocks.push(starter_table());
                                                doc_changed = true;
                                            }
                                            if doc_icon_btn(ui, DocToolIcon::Divider, "Add Divider", false, Color32::TRANSPARENT, text_muted) {
                                                doc.blocks.push(DocBlock::Divider);
                                                doc_changed = true;
                                            }
                                            if let Some((first_did, first_name, _, _)) = diagram_pages.first() {
                                                if doc_icon_btn(
                                                    ui,
                                                    DocToolIcon::Diagram,
                                                    "Embed Live Diagram",
                                                    true,
                                                    Color32::from_rgb(15, 118, 110),
                                                    Color32::WHITE,
                                                ) {
                                                    doc.blocks.push(DocBlock::DiagramRef {
                                                        page_id: *first_did,
                                                        caption: format!("Live reference: {first_name}"),
                                                        height: 280.0,
                                                        focus_node_id: None,
                                                        pov_zoom: 1.0,
                                                        pov_pan: [0.0, 0.0],
                                                        scenario_id: None,
                                                        scenario_selections: std::collections::BTreeMap::new(),
                                                    });
                                                    doc_changed = true;
                                                }
                                            }
                                        });
                                    }
                                        });
                                });
                            });
                            ui.add_space(32.0);
                        });
                });
            });
        });

    if doc_changed {
        let trimmed_title = doc.title.trim().to_string();
        if !trimmed_title.is_empty() {
            app.bridge.document.rename_page(active_pid, trimmed_title);
        }
        app.bridge.document.active_page_mut().doc = doc.clone();
        app.mark_dirty();
        app.broadcast_scene_snapshot();
    }
    if export_md {
        let md = doc_to_markdown(&doc, &diagram_pages);
        ui.ctx().copy_text(md);
        app.set_status("Copied document as Markdown");
    }
    if publish_to_blog {
        let mut md = doc_to_markdown(&doc, &diagram_pages);
        if let Some(fid) = app.inventory.active_file_id.as_deref() {
            if !fid.is_empty() && !md.contains("{{diagram:") {
                md.push_str(&format!("\n\n{{{{diagram:drive={fid}}}}}\n"));
            }
        }
        let title = if doc.title.trim().is_empty() {
            doc_title_space.clone()
        } else {
            doc.title.trim().to_string()
        };
        let subtitle = doc.subtitle.trim().to_string();
        if app.inventory.user.is_none() {
            app.set_status("Sign in with Google first to publish to your personal blog (/km)");
            crate::platform::open_url_in_new_tab("/api/auth/google/login?next=/km");
        } else {
            crate::platform::publish_doc_to_personal_blog(
                title,
                subtitle,
                md,
                app.inventory.active_file_id.clone(),
                ui.ctx().clone(),
            );
            app.set_status("Publishing Doc Page to your personal blog — link will open & copy automatically!");
        }
    }
    if open_my_blog {
        if let Some(u) = app.inventory.user.as_ref() {
            let raw = u
                .email
                .split('@')
                .next()
                .filter(|s| !s.trim().is_empty())
                .unwrap_or(&u.name);
            let mut handle = String::new();
            let mut prev_dash = false;
            for ch in raw.chars() {
                if ch.is_ascii_alphanumeric() {
                    handle.push(ch.to_ascii_lowercase());
                    prev_dash = false;
                } else if (ch == '.' || ch == '-' || ch == '_' || ch.is_whitespace())
                    && !prev_dash
                    && !handle.is_empty()
                {
                    handle.push('-');
                    prev_dash = true;
                }
                if handle.len() >= 32 {
                    break;
                }
            }
            let clean = handle.trim_matches('-');
            let url = if clean.is_empty() {
                "/km".to_string()
            } else {
                format!("/km/@{clean}")
            };
            crate::platform::open_url_in_new_tab(&url);
        }
    }
    if add_new_doc {
        let idx = app.bridge.document.pages().len() + 1;
        app.bridge.add_doc_page(format!("Doc {idx}"));
        app.mark_dirty();
        app.broadcast_scene_snapshot();
    } else if add_new_diagram {
        let idx = app.bridge.document.pages().len() + 1;
        app.bridge.add_page(format!("Diagram {idx}"));
        app.mark_dirty();
        app.broadcast_scene_snapshot();
    } else if let Some(pid) = switch_to_page {
        app.bridge.switch_page(pid);
        if let Some((legacy_sid, sels)) = switch_to_scenarios {
            let scene = &mut app.bridge.document.active_page_mut().scene;
            let mut scope_ids: Vec<(rustflow_core::NodeId, f32)> = scene
                .scenario_scopes
                .iter()
                .map(|s| {
                    let area = scene
                        .get_node(s.scope_node)
                        .map(|n| n.bounds.width * n.bounds.height)
                        .unwrap_or(0.0);
                    (s.scope_node, area)
                })
                .collect();
            scope_ids.sort_by(|a, b| b.1.partial_cmp(&a.1).unwrap_or(std::cmp::Ordering::Equal));
            if !sels.is_empty() {
                for (sec_id, _) in scope_ids {
                    let target = sels.get(&sec_id).map(|s| s.as_str());
                    scene.switch_scope_scenario(sec_id, target);
                }
            } else if let Some(ref sid) = legacy_sid {
                for (sec_id, _) in scope_ids {
                    let has_sid = scene
                        .scenario_scope(sec_id)
                        .is_some_and(|s| s.scenarios.iter().any(|sc| sc.id == *sid));
                    scene.switch_scope_scenario(sec_id, if has_sid { Some(sid.as_str()) } else { None });
                }
            } else {
                for (sec_id, _) in scope_ids {
                    scene.switch_scope_scenario(sec_id, None);
                }
            }
        }
    }
}

fn status_colors(status: DocStatus) -> (Color32, Color32) {
    match status {
        DocStatus::Draft => (Color32::from_rgb(255, 240, 179), Color32::from_rgb(151, 79, 12)),
        DocStatus::InReview => (Color32::from_rgb(222, 235, 255), Color32::from_rgb(7, 71, 166)),
        DocStatus::Approved => (Color32::from_rgb(227, 252, 239), Color32::from_rgb(0, 102, 68)),
        DocStatus::Deprecated => (Color32::from_rgb(255, 235, 230), Color32::from_rgb(191, 38, 0)),
    }
}

fn callout_colors(tone: DocCalloutKind, dark: bool) -> (Color32, Color32, Color32) {
    if dark {
        match tone {
            DocCalloutKind::Info => (Color32::from_rgb(23, 37, 64), Color32::from_rgb(59, 130, 246), Color32::from_rgb(219, 234, 254)),
            DocCalloutKind::Note => (Color32::from_rgb(38, 28, 66), Color32::from_rgb(139, 92, 246), Color32::from_rgb(237, 233, 254)),
            DocCalloutKind::Warning => (Color32::from_rgb(58, 42, 16), Color32::from_rgb(245, 158, 11), Color32::from_rgb(254, 243, 199)),
            DocCalloutKind::Success => (Color32::from_rgb(16, 48, 38), Color32::from_rgb(16, 185, 129), Color32::from_rgb(209, 250, 229)),
        }
    } else {
        match tone {
            DocCalloutKind::Info => (Color32::from_rgb(222, 235, 255), Color32::from_rgb(0, 82, 204), Color32::from_rgb(23, 43, 77)),
            DocCalloutKind::Note => (Color32::from_rgb(234, 230, 255), Color32::from_rgb(101, 84, 192), Color32::from_rgb(23, 43, 77)),
            DocCalloutKind::Warning => (Color32::from_rgb(255, 250, 230), Color32::from_rgb(255, 153, 31), Color32::from_rgb(23, 43, 77)),
            DocCalloutKind::Success => (Color32::from_rgb(227, 252, 239), Color32::from_rgb(0, 135, 90), Color32::from_rgb(23, 43, 77)),
        }
    }
}

fn doc_to_markdown(doc: &DocContent, diagram_pages: &[(PageId, String, usize, usize)]) -> String {
    let mut out = format!("# {}\n\n", doc.title.trim());
    if !doc.subtitle.trim().is_empty() {
        out.push_str(&format!("> {}\n\n", doc.subtitle.trim()));
    }
    out.push_str(&format!("**Status:** {}\n\n", doc.status.label()));
    for b in &doc.blocks {
        match b {
            DocBlock::Heading { level, text } => {
                let hashes = "#".repeat((*level).clamp(1, 3) as usize);
                out.push_str(&format!("{hashes} {}\n\n", text.trim()));
            }
            DocBlock::Paragraph { text } => {
                out.push_str(&format!("{}\n\n", text.trim()));
            }
            DocBlock::Callout { tone, title, text } => {
                out.push_str(&format!("> **[{}] {}**\n> {}\n\n", tone.label(), title.trim(), text.trim()));
            }
            DocBlock::Checklist { items } => {
                for (done, txt) in items {
                    out.push_str(&format!("- [{}] {}\n", if *done { "x" } else { " " }, txt.trim()));
                }
                out.push('\n');
            }
            DocBlock::Code { language, code } => {
                out.push_str(&format!("```{}\n{}\n```\n\n", language.trim(), code));
            }
            DocBlock::Table { headers, rows, .. } => {
                if !headers.is_empty() {
                    out.push_str("| ");
                    out.push_str(&headers.join(" | "));
                    out.push_str(" |\n| ");
                    out.push_str(&headers.iter().map(|_| "---").collect::<Vec<_>>().join(" | "));
                    out.push_str(" |\n");
                    for r in rows {
                        out.push_str("| ");
                        out.push_str(&r.join(" | "));
                        out.push_str(" |\n");
                    }
                    out.push('\n');
                }
            }
            DocBlock::Divider => {
                out.push_str("---\n\n");
            }
            DocBlock::DiagramRef { page_id, caption, .. } => {
                let name = diagram_pages
                    .iter()
                    .find(|(id, _, _, _)| id == page_id)
                    .map(|(_, n, _, _)| n.as_str())
                    .unwrap_or("Diagram");
                out.push_str(&format!("**[Embedded Live Diagram: {name}]**"));
                if !caption.trim().is_empty() {
                    out.push_str(&format!(" — *{}*", caption.trim()));
                }
                out.push_str("\n\n");
            }
        }
    }
    out
}

/// Live vector preview renderer for an embedded Diagram tab inside a Doc page.
/// Supports optional POV focus on a Section/Node, zoom multiplier, and world-space pan offset.
/// Returns the effective world-to-screen scale factor.
#[allow(dead_code)]
fn render_embedded_scene_preview(
    painter: &egui::Painter,
    rect: EguiRect,
    scene: &SceneGraph,
    is_dark: bool,
    focus_node_id: Option<rustflow_core::NodeId>,
    pov_zoom: f32,
    pov_pan: [f32; 2],
) -> f32 {
    let bg = if is_dark {
        Color32::from_rgb(18, 22, 31)
    } else {
        Color32::WHITE
    };
    let border = if is_dark {
        Color32::from_rgb(51, 60, 78)
    } else {
        Color32::from_rgb(226, 232, 240)
    };
    painter.rect_filled(rect, 6.0, bg);
    painter.rect_stroke(rect, 6.0, Stroke::new(1.0_f32, border), egui::StrokeKind::Inside);

    let nodes: Vec<_> = scene.nodes().iter().filter(|n| n.visible).collect();
    if nodes.is_empty() {
        painter.text(
            rect.center(),
            Align2::CENTER_CENTER,
            "Empty diagram tab — double-click to open and draw",
            FontId::proportional(12.0),
            Color32::from_rgb(148, 163, 184),
        );
        return 1.0;
    }

    let (min_x, min_y, max_x, max_y) = if let Some(fnode) = focus_node_id.and_then(|fid| scene.get_node(fid)) {
        // Focus POV around the chosen Section or Node (with comfortable breathing room)
        let extra = if fnode.is_section || matches!(fnode.shape, ShapeKind::Section) {
            24.0_f32
        } else {
            64.0_f32
        };
        (
            fnode.bounds.x - extra,
            fnode.bounds.y - extra,
            fnode.bounds.right() + extra,
            fnode.bounds.bottom() + extra,
        )
    } else {
        let mut x0 = f32::INFINITY;
        let mut y0 = f32::INFINITY;
        let mut x1 = f32::NEG_INFINITY;
        let mut y1 = f32::NEG_INFINITY;
        for n in &nodes {
            x0 = x0.min(n.bounds.x);
            y0 = y0.min(n.bounds.y);
            x1 = x1.max(n.bounds.right());
            y1 = y1.max(n.bounds.bottom());
        }
        (x0, y0, x1, y1)
    };
    let world_w = (max_x - min_x).max(40.0);
    let world_h = (max_y - min_y).max(40.0);
    let pad = 18.0_f32;
    let base_scale = ((rect.width() - pad * 2.0) / world_w)
        .min((rect.height() - pad * 2.0) / world_h)
        .clamp(0.05, 2.0);
    let scale = (base_scale * pov_zoom.clamp(0.4, 4.0)).clamp(0.05, 5.0);
    let ox = rect.center().x - (min_x + world_w * 0.5 - pov_pan[0]) * scale;
    let oy = rect.center().y - (min_y + world_h * 0.5 - pov_pan[1]) * scale;
    let to_s = |x: f32, y: f32| Pos2::new(ox + x * scale, oy + y * scale);

    let clipped = painter.with_clip_rect(rect.shrink(2.0));

    // 1. Sections first
    for n in &nodes {
        if !(n.is_section || matches!(n.shape, ShapeKind::Section)) {
            continue;
        }
        let r = EguiRect::from_min_max(
            to_s(n.bounds.x, n.bounds.y),
            to_s(n.bounds.right(), n.bounds.bottom()),
        );
        let fill = to_color32(n.style.fill);
        let st = to_color32(n.style.stroke);
        clipped.rect_filled(r, (n.style.corner_radius * scale).clamp(2.0, 10.0), fill);
        clipped.rect_stroke(
            r,
            (n.style.corner_radius * scale).clamp(2.0, 10.0),
            Stroke::new(1.0_f32, st),
            egui::StrokeKind::Inside,
        );
        let fs = (11.0 * scale).clamp(7.5, 13.0);
        clipped.text(
            Pos2::new(r.min.x + 6.0, r.min.y + fs * 0.9),
            Align2::LEFT_CENTER,
            &n.title,
            FontId::proportional(fs),
            st,
        );
    }

    // 2. Edges (skip hidden edges or edges attached to hidden nodes)
    for e in scene.edges() {
        if !e.visible {
            continue;
        }
        if scene.get_node(e.source_node).is_some_and(|n| !n.visible)
            || scene.get_node(e.target_node).is_some_and(|n| !n.visible)
        {
            continue;
        }
        let pts = tessellate_edge_path(scene, e);
        if pts.len() < 2 {
            continue;
        }
        let spts: Vec<Pos2> = pts.iter().map(|p| to_s(p.x, p.y)).collect();
        let col = to_color32(e.stroke);
        let sw = (e.stroke_width * scale).clamp(1.0, 3.0);
        clipped.add(egui::Shape::line(spts.clone(), Stroke::new(sw, col)));
        if let (Some(&p1), Some(&p2)) = (spts.get(spts.len() - 2), spts.last()) {
            let d = (p2 - p1).normalized();
            let perp = Vec2::new(-d.y, d.x);
            let sz = (7.0 * scale).clamp(3.5, 8.0);
            let tri = vec![p2, p2 - d * sz + perp * (sz * 0.5), p2 - d * sz - perp * (sz * 0.5)];
            clipped.add(egui::Shape::convex_polygon(tri, col, Stroke::NONE));
        }
        if !e.label.trim().is_empty() {
            let mid = spts[spts.len() / 2];
            let fs = (9.5 * scale).clamp(7.0, 11.5);
            clipped.text(
                mid + Vec2::new(0.0, -fs * 0.7),
                Align2::CENTER_CENTER,
                e.label.trim(),
                FontId::proportional(fs),
                col,
            );
        }
    }

    // 3. Foreground Nodes + SketchPad strokes
    for n in &nodes {
        if n.is_section || matches!(n.shape, ShapeKind::Section) {
            continue;
        }
        let r = EguiRect::from_min_max(
            to_s(n.bounds.x, n.bounds.y),
            to_s(n.bounds.right(), n.bounds.bottom()),
        );
        let cr = (n.style.corner_radius * scale).clamp(2.0, 10.0);
        let fill = to_color32(n.style.fill);
        let st = to_color32(n.style.stroke);
        clipped.rect_filled(r, cr, fill);
        clipped.rect_stroke(
            r,
            cr,
            Stroke::new((n.style.stroke_width * scale).clamp(0.8, 2.5), st),
            egui::StrokeKind::Inside,
        );

        if matches!(n.shape, ShapeKind::SketchPad) {
            let body = n.sketch_pad_body_rect();
            let fit = n.sketch_fit_rect(body);
            let fit_s = EguiRect::from_min_max(
                to_s(fit.x, fit.y),
                to_s(fit.right(), fit.bottom()),
            );
            for sk in &n.sketch_strokes {
                if sk.points.len() >= 2 {
                    let spts: Vec<Pos2> = sk
                        .points
                        .iter()
                        .map(|&[nx, ny]| {
                            Pos2::new(fit_s.min.x + nx * fit_s.width(), fit_s.min.y + ny * fit_s.height())
                        })
                        .collect();
                    clipped.add(egui::Shape::line(
                        spts,
                        Stroke::new((sk.width * scale).clamp(0.8, 4.0), to_color32(sk.color)),
                    ));
                }
            }
        } else {
            let fs = (n.text_style.font_size * scale).clamp(7.0, 13.5);
            if fs >= 7.0 {
                clipped.text(
                    r.center(),
                    Align2::CENTER_CENTER,
                    &n.title,
                    FontId::proportional(fs),
                    to_color32(n.text_style.color),
                );
            }
        }

        if n.instance_count > 1 {
            let badge = EguiRect::from_center_size(
                Pos2::new(r.max.x - 8.0, r.min.y + 4.0),
                Vec2::new(18.0, 12.0),
            );
            clipped.rect_filled(badge, 5.0, Color32::from_rgb(15, 118, 110));
            clipped.text(
                badge.center(),
                Align2::CENTER_CENTER,
                format!("x{}", n.instance_count),
                FontId::proportional(8.0),
                Color32::WHITE,
            );
        }
    }
    scale
}

fn starter_table() -> DocBlock {
    DocBlock::Table {
        headers: vec![String::new(); 3],
        rows: vec![vec![String::new(); 3], vec![String::new(); 3]],
        cell_styles: std::collections::BTreeMap::new(),
    }
}

fn table_cell_layout_job(
    text: &str,
    color: Color32,
    bold: bool,
    italic: bool,
    underline: bool,
    wrap_width: f32,
) -> egui::text::LayoutJob {
    use egui::text::{LayoutJob, TextFormat};
    let mut job = LayoutJob::default();
    job.wrap.max_width = wrap_width.max(40.0);
    let mut fmt = TextFormat {
        font_id: if bold {
            FontId::new(12.2, egui::FontFamily::Name("bold".into()))
        } else {
            FontId::proportional(12.0)
        },
        color,
        italics: italic,
        ..Default::default()
    };
    if underline {
        fmt.underline = Stroke::new(1.2_f32, color);
    }
    job.append(text, 0.0, fmt);
    job
}

fn conversion_may_lose_data(old: &DocBlock, new: &DocBlock) -> bool {
    match old {
        DocBlock::Paragraph { text } | DocBlock::Heading { text, .. } => {
            if text.trim().is_empty() || text.trim() == "/" {
                return false;
            }
            // Lossless text-to-text conversions (Paragraph <-> Heading) never lose data
            !matches!(
                new,
                DocBlock::Paragraph { .. } | DocBlock::Heading { .. } | DocBlock::Callout { .. }
            )
        }
        DocBlock::Callout { title, text, .. } => {
            !text.trim().is_empty() || (!title.trim().is_empty() && title.trim() != "Note")
        }
        DocBlock::Checklist { items } => {
            items.len() > 1 || items.iter().any(|(_, t)| !t.trim().is_empty())
        }
        DocBlock::Code { code, .. } => !code.trim().is_empty(),
        DocBlock::Table { headers, rows, .. } => {
            headers.iter().any(|h| !h.trim().is_empty())
                || rows.iter().any(|r| r.iter().any(|c| !c.trim().is_empty()))
        }
        DocBlock::DiagramRef { .. } => true,
        DocBlock::Divider => false,
    }
}

#[derive(Clone, Copy)]
enum DocToolIcon {
    Text,
    H1,
    H2,
    Callout,
    Checklist,
    Code,
    Table,
    Divider,
    Diagram,
    Plus,
    AddRow,
    AddCol,
    DelRow,
    DelCol,
    ArrowUp,
    ArrowDown,
    Trash,
    Copy,
    Eye,
    Edit,
}

fn doc_icon_btn(
    ui: &mut egui::Ui,
    icon: DocToolIcon,
    tooltip: &str,
    filled: bool,
    bg: Color32,
    fg: Color32,
) -> bool {
    let (rect, resp) = ui.allocate_exact_size(Vec2::splat(26.0), egui::Sense::click());
    if filled {
        ui.painter().rect_filled(rect, 5.0, bg);
    } else if resp.hovered() {
        ui.painter()
            .rect_filled(rect, 5.0, Color32::from_rgba_unmultiplied(148, 163, 184, 48));
    }
    let r = rect.shrink(5.0);
    let w = r.width();
    let h = r.height();
    let p = |fx: f32, fy: f32| Pos2::new(r.min.x + w * fx, r.min.y + h * fy);
    let s = Stroke::new(1.4_f32, fg);
    let painter = ui.painter();
    match icon {
        DocToolIcon::Text => {
            painter.line_segment([p(0.16, 0.20), p(0.84, 0.20)], s);
            painter.line_segment([p(0.50, 0.20), p(0.50, 0.84)], s);
            painter.line_segment([p(0.34, 0.84), p(0.66, 0.84)], s);
        }
        DocToolIcon::H1 => {
            painter.line_segment([p(0.10, 0.20), p(0.10, 0.82)], s);
            painter.line_segment([p(0.50, 0.20), p(0.50, 0.82)], s);
            painter.line_segment([p(0.10, 0.50), p(0.50, 0.50)], s);
            painter.line_segment([p(0.76, 0.36), p(0.76, 0.82)], s);
            painter.line_segment([p(0.66, 0.44), p(0.76, 0.36)], s);
        }
        DocToolIcon::H2 => {
            painter.line_segment([p(0.08, 0.20), p(0.08, 0.82)], s);
            painter.line_segment([p(0.46, 0.20), p(0.46, 0.82)], s);
            painter.line_segment([p(0.08, 0.50), p(0.46, 0.50)], s);
            let pts = vec![p(0.62, 0.44), p(0.76, 0.36), p(0.88, 0.46), p(0.62, 0.82), p(0.90, 0.82)];
            painter.add(egui::Shape::line(pts, s));
        }
        DocToolIcon::Callout => {
            painter.rect_stroke(
                EguiRect::from_min_max(p(0.12, 0.16), p(0.88, 0.84)),
                2.5,
                s,
                egui::StrokeKind::Inside,
            );
            painter.line_segment([p(0.28, 0.16), p(0.28, 0.84)], Stroke::new(2.2_f32, fg));
            painter.line_segment([p(0.42, 0.40), p(0.76, 0.40)], s);
            painter.line_segment([p(0.42, 0.62), p(0.68, 0.62)], s);
        }
        DocToolIcon::Checklist => {
            painter.rect_stroke(EguiRect::from_min_max(p(0.10, 0.16), p(0.36, 0.42)), 1.5, s, egui::StrokeKind::Inside);
            painter.line_segment([p(0.48, 0.29), p(0.90, 0.29)], s);
            painter.rect_stroke(EguiRect::from_min_max(p(0.10, 0.58), p(0.36, 0.84)), 1.5, s, egui::StrokeKind::Inside);
            painter.line_segment([p(0.48, 0.71), p(0.90, 0.71)], s);
        }
        DocToolIcon::Code => {
            painter.line_segment([p(0.34, 0.26), p(0.12, 0.50)], s);
            painter.line_segment([p(0.12, 0.50), p(0.34, 0.74)], s);
            painter.line_segment([p(0.66, 0.26), p(0.88, 0.50)], s);
            painter.line_segment([p(0.88, 0.50), p(0.66, 0.74)], s);
            painter.line_segment([p(0.56, 0.20), p(0.44, 0.80)], s);
        }
        DocToolIcon::Table => {
            painter.rect_stroke(EguiRect::from_min_max(p(0.10, 0.16), p(0.90, 0.84)), 2.0, s, egui::StrokeKind::Inside);
            painter.line_segment([p(0.10, 0.40), p(0.90, 0.40)], s);
            painter.line_segment([p(0.10, 0.62), p(0.90, 0.62)], s);
            painter.line_segment([p(0.44, 0.16), p(0.44, 0.84)], s);
        }
        DocToolIcon::Divider => {
            painter.line_segment([p(0.10, 0.50), p(0.90, 0.50)], Stroke::new(1.8_f32, fg));
        }
        DocToolIcon::Diagram => {
            painter.rect_stroke(EguiRect::from_min_max(p(0.08, 0.14), p(0.42, 0.46)), 1.5, s, egui::StrokeKind::Inside);
            painter.rect_stroke(EguiRect::from_min_max(p(0.58, 0.54), p(0.92, 0.86)), 1.5, s, egui::StrokeKind::Inside);
            painter.line_segment([p(0.42, 0.30), p(0.75, 0.30)], s);
            painter.line_segment([p(0.75, 0.30), p(0.75, 0.54)], s);
        }
        DocToolIcon::ArrowUp => {
            painter.line_segment([p(0.50, 0.18), p(0.50, 0.82)], s);
            painter.line_segment([p(0.24, 0.44), p(0.50, 0.18)], s);
            painter.line_segment([p(0.76, 0.44), p(0.50, 0.18)], s);
        }
        DocToolIcon::ArrowDown => {
            painter.line_segment([p(0.50, 0.18), p(0.50, 0.82)], s);
            painter.line_segment([p(0.24, 0.56), p(0.50, 0.82)], s);
            painter.line_segment([p(0.76, 0.56), p(0.50, 0.82)], s);
        }
        DocToolIcon::Trash => {
            painter.line_segment([p(0.16, 0.26), p(0.84, 0.26)], s);
            painter.line_segment([p(0.38, 0.14), p(0.62, 0.14)], s);
            painter.rect_stroke(EguiRect::from_min_max(p(0.24, 0.26), p(0.76, 0.86)), 1.5, s, egui::StrokeKind::Inside);
        }
        DocToolIcon::Copy => {
            painter.rect_stroke(EguiRect::from_min_max(p(0.14, 0.14), p(0.64, 0.66)), 1.5, s, egui::StrokeKind::Inside);
            painter.rect_stroke(EguiRect::from_min_max(p(0.36, 0.34), p(0.86, 0.86)), 1.5, s, egui::StrokeKind::Inside);
        }
        DocToolIcon::Eye => {
            let top = vec![p(0.08, 0.50), p(0.30, 0.26), p(0.50, 0.22), p(0.70, 0.26), p(0.92, 0.50)];
            let bot = vec![p(0.08, 0.50), p(0.30, 0.74), p(0.50, 0.78), p(0.70, 0.74), p(0.92, 0.50)];
            painter.add(egui::Shape::line(top, s));
            painter.add(egui::Shape::line(bot, s));
            painter.circle_filled(r.center(), 2.2, fg);
        }
        DocToolIcon::Edit => {
            let pts = vec![p(0.16, 0.84), p(0.22, 0.62), p(0.70, 0.14), p(0.86, 0.30), p(0.38, 0.78), p(0.16, 0.84)];
            painter.add(egui::Shape::line(pts, s));
        }
        DocToolIcon::Plus => {
            painter.line_segment([p(0.50, 0.18), p(0.50, 0.82)], s);
            painter.line_segment([p(0.18, 0.50), p(0.82, 0.50)], s);
        }
        DocToolIcon::AddRow => {
            let cell_stroke = Stroke::new(1.2_f32, fg);
            painter.rect_stroke(EguiRect::from_min_max(p(0.06, 0.10), p(0.94, 0.48)), 0.8, cell_stroke, egui::StrokeKind::Inside);
            painter.line_segment([p(0.36, 0.10), p(0.36, 0.48)], cell_stroke);
            painter.line_segment([p(0.64, 0.10), p(0.64, 0.48)], cell_stroke);
            painter.line_segment([p(0.50, 0.60), p(0.50, 0.94)], Stroke::new(1.6_f32, fg));
            painter.line_segment([p(0.33, 0.77), p(0.67, 0.77)], Stroke::new(1.6_f32, fg));
        }
        DocToolIcon::AddCol => {
            let cell_stroke = Stroke::new(1.2_f32, fg);
            painter.rect_stroke(EguiRect::from_min_max(p(0.08, 0.06), p(0.46, 0.94)), 0.8, cell_stroke, egui::StrokeKind::Inside);
            painter.line_segment([p(0.08, 0.36), p(0.46, 0.36)], cell_stroke);
            painter.line_segment([p(0.08, 0.64), p(0.46, 0.64)], cell_stroke);
            painter.line_segment([p(0.76, 0.33), p(0.76, 0.67)], Stroke::new(1.6_f32, fg));
            painter.line_segment([p(0.59, 0.50), p(0.93, 0.50)], Stroke::new(1.6_f32, fg));
        }
        DocToolIcon::DelRow => {
            let cell_stroke = Stroke::new(1.2_f32, fg);
            painter.rect_stroke(EguiRect::from_min_max(p(0.06, 0.10), p(0.94, 0.48)), 0.8, cell_stroke, egui::StrokeKind::Inside);
            painter.line_segment([p(0.36, 0.10), p(0.36, 0.48)], cell_stroke);
            painter.line_segment([p(0.64, 0.10), p(0.64, 0.48)], cell_stroke);
            painter.line_segment([p(0.32, 0.77), p(0.68, 0.77)], Stroke::new(1.8_f32, fg));
        }
        DocToolIcon::DelCol => {
            let cell_stroke = Stroke::new(1.2_f32, fg);
            painter.rect_stroke(EguiRect::from_min_max(p(0.08, 0.06), p(0.46, 0.94)), 0.8, cell_stroke, egui::StrokeKind::Inside);
            painter.line_segment([p(0.08, 0.36), p(0.46, 0.36)], cell_stroke);
            painter.line_segment([p(0.08, 0.64), p(0.46, 0.64)], cell_stroke);
            painter.line_segment([p(0.58, 0.50), p(0.92, 0.50)], Stroke::new(1.8_f32, fg));
        }
    }
    resp.on_hover_text(tooltip).clicked()
}

/// Paints a crisp vector tone icon for Confluence-style Callout / Note blocks.
fn paint_callout_tone_icon(
    painter: &egui::Painter,
    rect: EguiRect,
    tone: DocCalloutKind,
    accent: Color32,
) {
    let c = rect.center();
    let rad = (rect.width().min(rect.height()) * 0.48).max(8.0);
    let fg = Color32::WHITE;
    match tone {
        DocCalloutKind::Info => {
            painter.circle_filled(c, rad, accent);
            painter.circle_filled(Pos2::new(c.x, c.y - rad * 0.36), 1.35, fg);
            painter.line_segment(
                [Pos2::new(c.x, c.y - rad * 0.05), Pos2::new(c.x, c.y + rad * 0.44)],
                Stroke::new(1.8_f32, fg),
            );
        }
        DocCalloutKind::Note => {
            painter.rect_filled(rect.shrink(1.0), 5.0, accent);
            let r = rect.shrink(5.5);
            let w = r.width();
            let h = r.height();
            let p = |fx: f32, fy: f32| Pos2::new(r.min.x + w * fx, r.min.y + h * fy);
            let s = Stroke::new(1.4_f32, fg);
            painter.line_segment([p(0.10, 0.22), p(0.90, 0.22)], s);
            painter.line_segment([p(0.10, 0.52), p(0.90, 0.52)], s);
            painter.line_segment([p(0.10, 0.82), p(0.62, 0.82)], s);
        }
        DocCalloutKind::Warning => {
            let tri = vec![
                Pos2::new(c.x, c.y - rad * 0.95),
                Pos2::new(c.x + rad * 0.98, c.y + rad * 0.82),
                Pos2::new(c.x - rad * 0.98, c.y + rad * 0.82),
            ];
            painter.add(egui::Shape::convex_polygon(tri, accent, Stroke::NONE));
            painter.line_segment(
                [Pos2::new(c.x, c.y - rad * 0.32), Pos2::new(c.x, c.y + rad * 0.18)],
                Stroke::new(1.8_f32, fg),
            );
            painter.circle_filled(Pos2::new(c.x, c.y + rad * 0.48), 1.25, fg);
        }
        DocCalloutKind::Success => {
            painter.circle_filled(c, rad, accent);
            let pts = vec![
                Pos2::new(c.x - rad * 0.42, c.y + rad * 0.02),
                Pos2::new(c.x - rad * 0.10, c.y + rad * 0.36),
                Pos2::new(c.x + rad * 0.44, c.y - rad * 0.30),
            ];
            painter.add(egui::Shape::line(pts, Stroke::new(1.9_f32, fg)));
        }
    }
}

/// Token-based syntax highlighter returning an `egui::text::LayoutJob` for code blocks.
fn highlight_code_layout_job(code: &str, language: &str, wrap_width: f32) -> egui::text::LayoutJob {
    use egui::text::{LayoutJob, TextFormat};
    let mut job = LayoutJob::default();
    job.wrap.max_width = wrap_width.max(120.0);

    let font = FontId::monospace(12.5);
    let fmt = |color: Color32| TextFormat {
        font_id: font.clone(),
        color,
        ..Default::default()
    };

    let c_plain = Color32::from_rgb(226, 232, 240);
    let c_kw = Color32::from_rgb(192, 132, 252);
    let c_str = Color32::from_rgb(52, 211, 153);
    let c_num = Color32::from_rgb(251, 191, 36);
    let c_key = Color32::from_rgb(56, 189, 248);
    let c_type = Color32::from_rgb(34, 211, 238);
    let c_cmt = Color32::from_rgb(100, 116, 139);
    let c_punct = Color32::from_rgb(148, 163, 184);

    let lang = language.trim().to_ascii_lowercase();
    let is_yaml = lang == "yaml" || lang == "yml";
    let is_sql = lang == "sql";

    for (line_idx, line) in code.split('\n').enumerate() {
        if line_idx > 0 {
            job.append("\n", 0.0, fmt(c_plain));
        }
        let trimmed = line.trim_start();
        if trimmed.starts_with("//")
            || trimmed.starts_with('#')
            || (is_sql && trimmed.starts_with("--"))
        {
            job.append(line, 0.0, fmt(c_cmt));
            continue;
        }

        // YAML `key: value` fast-path
        if is_yaml {
            if let Some(colon) = line.find(':') {
                let left = &line[..colon];
                if !left.trim().is_empty() && !left.contains('"') && !left.contains('\'') {
                    job.append(left, 0.0, fmt(c_key));
                    job.append(":", 0.0, fmt(c_punct));
                    highlight_code_tokens(&line[colon + 1..], &mut job, &fmt, c_plain, c_kw, c_str, c_num, c_type, c_cmt, c_punct);
                    continue;
                }
            }
        }
        highlight_code_tokens(line, &mut job, &fmt, c_plain, c_kw, c_str, c_num, c_type, c_cmt, c_punct);
    }
    job
}

#[allow(clippy::too_many_arguments)]
fn highlight_code_tokens<F>(
    line: &str,
    job: &mut egui::text::LayoutJob,
    fmt: &F,
    c_plain: Color32,
    c_kw: Color32,
    c_str: Color32,
    c_num: Color32,
    c_type: Color32,
    c_cmt: Color32,
    c_punct: Color32,
) where
    F: Fn(Color32) -> egui::text::TextFormat,
{
    let bytes = line.as_bytes();
    let mut i = 0usize;
    while i < bytes.len() {
        let ch = line[i..].chars().next().unwrap();
        // Inline comment
        if line[i..].starts_with("//") || line[i..].starts_with('#') {
            job.append(&line[i..], 0.0, fmt(c_cmt));
            break;
        }
        // Quoted string
        if ch == '"' || ch == '\'' {
            let quote = ch;
            let start = i;
            i += ch.len_utf8();
            while i < bytes.len() {
                let c2 = line[i..].chars().next().unwrap();
                i += c2.len_utf8();
                if c2 == '\\' && i < bytes.len() {
                    let esc = line[i..].chars().next().unwrap();
                    i += esc.len_utf8();
                } else if c2 == quote {
                    break;
                }
            }
            job.append(&line[start..i], 0.0, fmt(c_str));
            continue;
        }
        // Number
        if ch.is_ascii_digit() {
            let start = i;
            while i < bytes.len() {
                let b = bytes[i];
                if b.is_ascii_alphanumeric() || b == b'.' || b == b'_' {
                    i += 1;
                } else {
                    break;
                }
            }
            job.append(&line[start..i], 0.0, fmt(c_num));
            continue;
        }
        // Identifier / keyword / type
        if ch.is_ascii_alphabetic() || ch == '_' {
            let start = i;
            while i < bytes.len() && (bytes[i].is_ascii_alphanumeric() || bytes[i] == b'_' || bytes[i] == b'-') {
                i += 1;
            }
            let word = &line[start..i];
            let upper = word.to_ascii_uppercase();
            let is_kw = matches!(
                word,
                "fn" | "pub" | "struct" | "enum" | "impl" | "let" | "mut" | "const" | "async"
                    | "await" | "return" | "if" | "else" | "for" | "while" | "match" | "use"
                    | "mod" | "true" | "false" | "null" | "None" | "Some" | "Ok" | "Err"
                    | "function" | "export" | "import" | "from" | "class" | "def" | "resource"
                    | "module" | "variable" | "output" | "provider" | "service" | "kind"
            ) || matches!(
                upper.as_str(),
                "SELECT" | "FROM" | "WHERE" | "JOIN" | "LEFT" | "INNER" | "ON" | "GROUP"
                    | "ORDER" | "BY" | "INSERT" | "INTO" | "VALUES" | "UPDATE" | "SET"
                    | "CREATE" | "TABLE" | "INDEX" | "PRIMARY" | "KEY" | "NOT" | "NULL" | "AND" | "OR"
            );
            let col = if is_kw {
                c_kw
            } else if word.chars().next().is_some_and(|c| c.is_ascii_uppercase()) {
                c_type
            } else {
                c_plain
            };
            job.append(word, 0.0, fmt(col));
            continue;
        }
        // Punctuation vs whitespace
        let start = i;
        i += ch.len_utf8();
        let col = if ch.is_ascii_punctuation() { c_punct } else { c_plain };
        job.append(&line[start..i], 0.0, fmt(col));
    }
}
