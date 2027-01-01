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
    BorderStyle, EdgeAnimation, EdgeArrowStyle, EdgeKind, NodeTextPosition, PortDensity, Rect,
    ShapeKind, SymbolLayer, ThemeMode,
};
use rustflow_layout::{
    align_nodes, distribute_nodes, layout_cascade_pile, layout_heap_pile, layout_overlap_stack,
    layout_separate_overlaps, AlignMode, DistributeAxis, LayoutAlgorithm,
};
use rustflow_ui_bridge::StencilCategory;


pub fn render_menu_and_toolbar(app: &mut BohatDrawApp, ctx: &egui::Context, narrow: bool) {
    let screen_w = ctx.screen_rect().width();
    let is_phone = screen_w <= 640.0;
    if is_phone {
        render_phone_topbar_and_dock(app, ctx);
        if app.recovered_draft.is_some() {
            render_draft_recovery_banner(app, ctx);
        }
        return;
    }
    egui::TopBottomPanel::top("platinum_menubar")
        .exact_height(30.0)
        .resizable(false)
        .frame(
            Frame::new()
                .fill(match app.theme_mode {
                    ThemeMode::Dark => Color32::from_rgb(17, 21, 30),
                    _ => Color32::WHITE,
                })
                .stroke(Stroke::new(
                    1.0_f32,
                    match app.theme_mode {
                        ThemeMode::Dark => Color32::from_rgb(42, 50, 68),
                        _ => Color32::from_rgb(226, 232, 240),
                    },
                ))
                .inner_margin(Margin::symmetric(if is_phone { 4 } else { 10 }, 4)),
        )
        .show(ctx, |ui| {
            ScrollArea::horizontal()
                .id_salt("menubar_hscroll")
                .scroll_bar_visibility(egui::scroll_area::ScrollBarVisibility::AlwaysHidden)
                .show(ui, |ui| {
                    ui.horizontal(|ui| {
                        draw_prism_badge(ui);
                        ui.strong(
                            RichText::new(if is_phone { "Bohat" } else { "Bohat Draw" }).color(
                                match app.theme_mode {
                                    ThemeMode::Dark => Color32::from_rgb(226, 232, 240),
                                    _ => Color32::from_rgb(15, 23, 42),
                                },
                            ),
                        );
                        ui.separator();

                        ui.menu_button("File", |ui| {
                            if ui.button("New Empty Space").clicked() {
                                app.new_blank_diagram();
                                ui.close_menu();
                            }
                            if ui.button("Architecture Templates...").clicked() {
                                app.show_palette = true;
                                app.palette_tab = crate::app::PaletteTab::Templates;
                                ui.close_menu();
                            }
                            if ui.button("Templates / Welcome...").clicked() {
                                app.show_welcome = true;
                                ui.close_menu();
                            }
                            ui.menu_button("New from Template", |ui| {
                                if ui.button("AWS 3-Tier Web App").clicked() {
                                    app.load_starter_template(
                                        "AWS 3-Tier Web App",
                                        "flowchart LR\n  U((Users)) -->|HTTPS| CF[CloudFront CDN]\n  CF --> ALB[Application LB]\n  subgraph VPC Public & App\n    ALB --> ECS1(ECS Service A)\n    ALB --> ECS2(ECS Service B)\n  end\n  subgraph Data Tier\n    ECS1 --> RDS[(RDS Postgres)]\n    ECS2 --> RDS\n    ECS1 -.->|Cache| RED[(ElastiCache Redis)]\n  end\n",
                                    );
                                    ui.close_menu();
                                }
                                if ui.button("Event-Driven Microservices").clicked() {
                                    app.load_starter_template(
                                        "Event-Driven Microservices",
                                        "flowchart LR\n  C((Client)) -->|REST| APIGW[API Gateway]\n  APIGW --> AUTH(Auth Lambda)\n  APIGW --> ORD(Order Service)\n  ORD -.->|OrderCreated| MQ[SQS / Kafka]\n  MQ -.-> BILL(Billing Worker)\n  MQ -.-> NOTIF(Notify Worker)\n  ORD --> DB[(DynamoDB)]\n",
                                    );
                                    ui.close_menu();
                                }
                                if ui.button("Kubernetes Cluster").clicked() {
                                    app.load_starter_template(
                                        "Kubernetes Cluster",
                                        "flowchart LR\n  IN((Internet)) --> ING[Ingress Controller]\n  subgraph K8s Cluster\n    ING --> FE[Web Pods]\n    FE --> API[API Pods]\n    API --> WORK[Worker Pods]\n  end\n  API --> PG[(Managed DB)]\n  WORK -.-> S3[(Object Storage)]\n",
                                    );
                                    ui.close_menu();
                                }
                                if ui.button("CI/CD Pipeline").clicked() {
                                    app.load_starter_template(
                                        "CI/CD Pipeline",
                                        "flowchart LR\n  DEV((Developer)) -->|git push| GH[GitHub Repo]\n  GH --> CI[Build & Test]\n  CI --> SEC{Security Scan}\n  SEC -->|Pass| REG[(Container Registry)]\n  REG --> STG[Staging]\n  STG -->|Approve| PROD[Production]\n",
                                    );
                                    ui.close_menu();
                                }
                            });
                            if ui.button("Import / Export Mermaid...").clicked() {
                                app.open_mermaid_modal();
                                ui.close_menu();
                            }
                            if ui.button("Open Local (.json / .drawio)...").clicked() {
                                app.open_file(ctx);
                                ui.close_menu();
                            }
                            if ui.button("Open from Google Drive...").clicked() {
                                if app.inventory.user.is_some() {
                                    app.inventory.show_modal = true;
                                    let fid = app.inventory.current_folder_id();
                                    app.inventory.fetch_folder(fid, ctx.clone());
                                } else {
                                    app.inventory.start_google_login(ctx.clone());
                                }
                                ui.close_menu();
                            }
                            ui.separator();
                            if ui.button("Save to Google Drive (Ctrl+S)").clicked() {
                                if app.inventory.user.is_some() {
                                    app.quick_save(ctx);
                                } else {
                                    app.inventory.start_google_login(ctx.clone());
                                }
                                ui.close_menu();
                            }
                            if ui.button("Save Native JSON").clicked() {
                                app.export_json_file();
                                ui.close_menu();
                            }
                            if ui.button("Export .drawio XML").clicked() {
                                app.export_drawio_file();
                                ui.close_menu();
                            }
                            ui.checkbox(&mut app.export_transparent, "Transparent Export BG");
                            if ui.button("Export Animated SVG").clicked() {
                                app.export_svg_file();
                                ui.close_menu();
                            }
                            if ui.button("Export 2x PNG").clicked() {
                                app.export_png_file();
                                ui.close_menu();
                            }
                            if ui.button("Export Animated GIF").clicked() {
                                app.export_gif_file();
                                ui.close_menu();
                            }
                            if crate::platform::can_install_pwa() {
                                ui.separator();
                                if ui.button("Install Bohat Draw App...").clicked() {
                                    crate::platform::trigger_pwa_install();
                                    ui.close_menu();
                                }
                            }
                        });

                        ui.menu_button("Edit", |ui| {
                            if ui.button("Undo (Ctrl+Z)").clicked() {
                                app.undo();
                                ui.close_menu();
                            }
                            if ui.button("Redo (Ctrl+Y)").clicked() {
                                app.redo();
                                ui.close_menu();
                            }
                            ui.separator();
                            if ui.button("Copy (Ctrl+C)").clicked() {
                                app.copy_selection(ui.ctx());
                                ui.close_menu();
                            }
                            if ui.button("Paste (Ctrl+V)").clicked() {
                                app.paste_clipboard_with_text(None);
                                ui.close_menu();
                            }
                            if ui.button("Duplicate (Ctrl+D)").clicked() {
                                app.duplicate_selection();
                                ui.close_menu();
                            }
                            if ui.button("Select All (Ctrl+A)").clicked() {
                                app.select_all();
                                ui.close_menu();
                            }
                            if ui.button("Delete (Del)").clicked() {
                                app.delete_selection();
                                ui.close_menu();
                            }
                        });

                        ui.menu_button("View", |ui| {
                            if ui.checkbox(&mut app.show_palette, "Stencils & Symbols").changed()
                                && narrow
                                && app.show_palette
                            {
                                app.show_inspector = false;
                            }
                            if ui.checkbox(&mut app.show_inspector, "Inspector").changed()
                                && narrow
                                && app.show_inspector
                            {
                                app.show_palette = false;
                            }
                            ui.checkbox(&mut app.hand_pan_mode, "Hand Pan Mode (Touch / 1-Finger Pan)");
                            ui.checkbox(&mut app.show_grid, "Show Background Pattern");
                            ui.menu_button("Background Style", |ui| {
                                for (lbl, st) in [
                                    ("Dot Grid", CanvasBgStyle::Dots),
                                    ("Line Grid", CanvasBgStyle::Grid),
                                    ("Crosshair", CanvasBgStyle::Crosshair),
                                    ("Isometric", CanvasBgStyle::Isometric),
                                    ("Solid / None", CanvasBgStyle::None),
                                ] {
                                    if ui.selectable_value(&mut app.bg_style, st, lbl).clicked() {
                                        app.show_grid = !matches!(st, CanvasBgStyle::None);
                                        ui.close_menu();
                                    }
                                }
                            });
                            ui.checkbox(&mut app.snap_to_grid, "Snap to Grid & Centers (Alt bypass)");
                            ui.checkbox(&mut app.show_minimap, "Minimap");
                            ui.separator();
                            if ui.button("Fit Diagram (Ctrl+1)").clicked() {
                                app.fit_view();
                                ui.close_menu();
                            }
                            if ui.button("Zoom In").clicked() {
                                app.zoom_step(1.15);
                                ui.close_menu();
                            }
                            if ui.button("Zoom Out").clicked() {
                                app.zoom_step(0.85);
                                ui.close_menu();
                            }
                        });

                        ui.menu_button("Arrange", |ui| {
                            let can_group = app.bridge.selection.selected_nodes.len() >= 2;
                            if ui
                                .add_enabled(can_group, egui::Button::new("Group (Ctrl+G)"))
                                .clicked()
                            {
                                app.group_selected_nodes();
                                ui.close_menu();
                            }
                            let can_ungroup = app.selected_has_group();
                            if ui
                                .add_enabled(can_ungroup, egui::Button::new("Ungroup (Ctrl+Shift+G)"))
                                .clicked()
                            {
                                app.ungroup_selected_nodes();
                                ui.close_menu();
                            }
                            ui.separator();
                            if ui.button("Auto-Layout: Hierarchical").clicked() {
                                app.push_undo();
                                app.bridge.trigger_auto_layout(LayoutAlgorithm::Hierarchical, 0.35);
                                app.broadcast_scene_snapshot();
                                ui.close_menu();
                            }
                            if ui.button("Auto-Layout: Grid").clicked() {
                                app.push_undo();
                                app.bridge.trigger_auto_layout(LayoutAlgorithm::Grid, 0.35);
                                app.broadcast_scene_snapshot();
                                ui.close_menu();
                            }
                            if ui.button("Auto-Layout: Force Directed").clicked() {
                                app.push_undo();
                                app.bridge.trigger_auto_layout(LayoutAlgorithm::ForceDirected, 0.35);
                                app.broadcast_scene_snapshot();
                                ui.close_menu();
                            }
                        });

                        ui.menu_button("Extras", |ui| {
                            if ui.button("Symbol Studio...").clicked() {
                                app.show_symbol_studio = true;
                                ui.close_menu();
                            }
                            if ui.button("Command Palette (Ctrl+K)").clicked() {
                                app.show_cmd_palette = true;
                                ui.close_menu();
                            }
                            if ui.button("Realtime Co-Op Room...").clicked() {
                                app.show_collab_modal = true;
                                ui.close_menu();
                            }
                            ui.separator();
                            ui.menu_button("Festival Greeting", |ui| {
                                ui.label(
                                    RichText::new(format!("Region: {}", app.festival.region.label()))
                                        .size(10.5)
                                        .color(Color32::from_rgb(100, 116, 139)),
                                );
                                ui.separator();
                                for &kind in crate::festival::FestivalKind::GLOBAL {
                                    if ui.button(kind.menu_label()).clicked() {
                                        app.festival.trigger(kind);
                                        ui.close_menu();
                                    }
                                }
                                ui.menu_button("Local / Country Festivals", |ui| {
                                    egui::ScrollArea::vertical()
                                        .max_height(320.0)
                                        .show(ui, |ui| {
                                            for &kind in crate::festival::FestivalKind::LOCAL {
                                                if ui.button(kind.menu_label()).clicked() {
                                                    app.festival.trigger(kind);
                                                    ui.close_menu();
                                                }
                                            }
                                        });
                                });
                                if app.festival.is_playing() {
                                    ui.separator();
                                    if ui.button("Dismiss Effect").clicked() {
                                        app.festival.dismissed = true;
                                        ui.close_menu();
                                    }
                                }
                            });
                        });

                        ui.menu_button("Help", |ui| {
                            if ui.button("Guided Tour...").clicked() {
                                app.guide_tour_step = 0;
                                app.show_guide_tour = true;
                                ui.close_menu();
                            }
                            if ui.button("Keyboard Shortcuts (?)").clicked() {
                                app.show_shortcuts = true;
                                ui.close_menu();
                            }
                            if ui.button("Command Palette (Ctrl+K)").clicked() {
                                app.show_cmd_palette = true;
                                ui.close_menu();
                            }
                            ui.separator();
                            if ui.button("Welcome & Templates").clicked() {
                                app.show_welcome = true;
                                ui.close_menu();
                            }
                            if ui.button("Load Sample Architecture").clicked() {
                                app.load_demo_scene();
                                ui.close_menu();
                            }
                            if ui.button("Load Flowchart Template").clicked() {
                                app.load_flowchart_template();
                                ui.close_menu();
                            }
                        });

                        if app.inventory.is_admin {
                            if ui
                                .add(
                                    egui::Button::new(
                                        RichText::new("Admin").size(11.0).strong().color(Color32::WHITE),
                                    )
                                    .fill(Color32::from_rgb(79, 70, 229)),
                                )
                                .on_hover_text("Open Admin Dashboard (verified server session)")
                                .clicked()
                            {
                                app.inventory.open_admin_dashboard();
                            }
                        }

                        ui.separator();
                        if let Some(user) = app.inventory.user.clone() {
                            if ui
                                .add(
                                    egui::Button::new(
                                        RichText::new("Drive").size(11.0).color(Color32::WHITE),
                                    )
                                    .fill(Color32::from_rgb(0, 0, 128)),
                                )
                                .on_hover_text("Open Google Drive Folder Inventory")
                                .clicked()
                            {
                                app.inventory.show_modal = true;
                                let fid = app.inventory.current_folder_id();
                                app.inventory.fetch_folder(fid, ctx.clone());
                            }
                            if ui
                                .small_button("Save")
                                .on_hover_text("Save to Google Drive (Ctrl+S — updates current file)")
                                .clicked()
                            {
                                app.quick_save(ctx);
                            }
                            let short_name: String = user.name.chars().take(14).collect();
                            ui.menu_button(short_name, |ui| {
                                ui.label(RichText::new(&user.email).small().weak());
                                ui.separator();
                                if ui.button("Open Drive Inventory...").clicked() {
                                    app.inventory.show_modal = true;
                                    let fid = app.inventory.current_folder_id();
                                    app.inventory.fetch_folder(fid, ctx.clone());
                                    ui.close_menu();
                                }
                                if ui.button("Save to Google Drive").clicked() {
                                    if let Some(fid) = app.inventory.active_file_id.clone() {
                                        let name = app.inventory.active_file_name.clone();
                                        let folder = app.inventory.active_folder_id.clone();
                                        app.save_current_to_drive(Some(fid), folder, name, ctx);
                                    } else {
                                        app.inventory.show_modal = true;
                                        let folder = app.inventory.current_folder_id();
                                        app.inventory.fetch_folder(folder, ctx.clone());
                                    }
                                    ui.close_menu();
                                }
                                ui.checkbox(
                                    &mut app.autosave_to_drive,
                                    "Auto-Save to Google Drive",
                                );
                                if app.inventory.is_admin {
                                    ui.separator();
                                    if ui.button("Admin Dashboard").clicked() {
                                        app.inventory.open_admin_dashboard();
                                        ui.close_menu();
                                    }
                                }
                                ui.separator();
                                if ui.button("Sign Out").clicked() {
                                    app.inventory.logout(ctx.clone());
                                    ui.close_menu();
                                }
                            });
                        } else {
                            let btn_lbl = if is_phone {
                                "Sign In"
                            } else {
                                "Sign in with Google"
                            };
                            if ui
                                .add(
                                    egui::Button::new(
                                        RichText::new(btn_lbl).size(11.0).color(Color32::WHITE),
                                    )
                                    .fill(Color32::from_rgb(37, 99, 235)),
                                )
                                .on_hover_text(
                                    "Sign in with Google to unlock Google Drive Folder Inventory (Guest Mode works without login)",
                                )
                                .clicked()
                            {
                                app.inventory.start_google_login(ctx.clone());
                            }
                        }

                        if !is_phone {
                            ui.separator();
                            let (status_txt, status_col) = if app.is_dirty {
                                ("Unsaved", Color32::from_rgb(217, 119, 6))
                            } else {
                                ("Saved", Color32::from_rgb(22, 163, 74))
                            };
                            let (dot_r, _) = ui.allocate_exact_size(Vec2::new(8.0, 14.0), egui::Sense::hover());
                            ui.painter().circle_filled(dot_r.center(), 3.2, status_col);
                            ui.label(RichText::new(status_txt).size(10.5).strong().color(status_col))
                                .on_hover_text(if app.is_dirty {
                                    "Unsaved changes — press Ctrl+S to save (local crash recovery is active)"
                                } else {
                                    "All changes saved"
                                });
                            ui.separator();
                            let theme_lbl = match app.theme_mode {
                                ThemeMode::Light => "Platinum 90s",
                                ThemeMode::Dark => "Classic Dark",
                                ThemeMode::HighContrast => "High Contrast",
                            };
                            if ui.small_button(theme_lbl).clicked() {
                                app.theme_mode = match app.theme_mode {
                                    ThemeMode::Light => ThemeMode::Dark,
                                    ThemeMode::Dark => ThemeMode::HighContrast,
                                    ThemeMode::HighContrast => ThemeMode::Light,
                                };
                                crate::theme::apply_theme(ctx, app.theme_mode);
                            }
                            if !narrow {
                                ui.separator();
                                ui.label(RichText::new("100% Rust").monospace().size(10.5));
                            }
                        }
                    });
                });
        });

    egui::TopBottomPanel::top("platinum_toolbar")
        .frame(
            Frame::new()
                .fill(match app.theme_mode {
                    ThemeMode::Dark => Color32::from_rgb(22, 27, 38),
                    _ => Color32::from_rgb(248, 250, 252),
                })
                .stroke(Stroke::new(
                    1.0_f32,
                    match app.theme_mode {
                        ThemeMode::Dark => Color32::from_rgb(42, 50, 68),
                        _ => Color32::from_rgb(226, 232, 240),
                    },
                ))
                .inner_margin(Margin::symmetric(if is_phone { 4 } else { 8 }, 4)),
        )
        .show(ctx, |ui| {
            ScrollArea::horizontal()
                .id_salt("toolbar_hscroll")
                .scroll_bar_visibility(egui::scroll_area::ScrollBarVisibility::AlwaysHidden)
                .show(ui, |ui| {
                    ui.horizontal(|ui| {
                        ui.spacing_mut().item_spacing.x = 4.0;
                        if ui
                            .selectable_label(app.show_palette, "Symbols")
                            .on_hover_text("Toggle Left Symbols Panel")
                            .clicked()
                        {
                            app.show_palette = !app.show_palette;
                            if narrow && app.show_palette {
                                app.show_inspector = false;
                            }
                        }
                        if ui
                            .selectable_label(app.show_inspector, "Inspector")
                            .on_hover_text("Toggle Right Inspector Panel")
                            .clicked()
                        {
                            app.show_inspector = !app.show_inspector;
                            if narrow && app.show_inspector {
                                app.show_palette = false;
                            }
                        }
                        let pan_lbl = if app.hand_pan_mode { "Pan" } else { "Select" };
                        if ui
                            .selectable_label(app.hand_pan_mode, pan_lbl)
                            .on_hover_text(
                                "Toggle Hand Pan vs Select mode (1-finger drag pans canvas when Pan is active; pinch-to-zoom works anytime)",
                            )
                            .clicked()
                        {
                            app.hand_pan_mode = !app.hand_pan_mode;
                        }
                        ui.separator();

                if icon_button(ui, ToolIcon::NewFile, None, "New Empty Space", true, false).clicked() {
                    app.new_blank_diagram();
                }
                if icon_button(ui, ToolIcon::OpenFile, None, "Open Local .json / .drawio", true, false).clicked() {
                    app.open_file(ctx);
                }
                ui.separator();

                if icon_button(ui, ToolIcon::Undo, None, "Undo (Ctrl+Z)", !app.undo_stack.is_empty(), false).clicked() {
                    app.undo();
                }
                if icon_button(ui, ToolIcon::Redo, None, "Redo (Ctrl+Y)", !app.redo_stack.is_empty(), false).clicked() {
                    app.redo();
                }
                ui.separator();

                if icon_button(ui, ToolIcon::Copy, None, "Copy (Ctrl+C)", true, false).clicked() {
                    app.copy_selection(ui.ctx());
                }
                if icon_button(ui, ToolIcon::Paste, None, "Paste (Ctrl+V)", true, false).clicked() {
                    app.paste_clipboard_with_text(None);
                }
                if icon_button(ui, ToolIcon::Duplicate, None, "Duplicate (Ctrl+D)", true, false).clicked() {
                    app.duplicate_selection();
                }
                if icon_button(ui, ToolIcon::Delete, None, "Delete Selected (Del)", true, false).clicked() {
                    app.delete_selection();
                }
                ui.separator();

                if icon_button(ui, ToolIcon::ZoomOut, None, "Zoom Out (Ctrl+-)", true, false).clicked() {
                    app.zoom_step(0.85);
                }
                ui.label(
                    RichText::new(format!("{:.0}%", app.bridge.viewport.zoom * 100.0))
                        .monospace()
                        .size(11.0),
                );
                if icon_button(ui, ToolIcon::ZoomIn, None, "Zoom In (Ctrl++)", true, false).clicked() {
                    app.zoom_step(1.15);
                }
                if icon_button(ui, ToolIcon::FitView, None, "Fit View (Ctrl+1)", true, false).clicked() {
                    app.fit_view();
                }
                egui::ComboBox::from_id_salt("tb_bg_style")
                    .width(74.0)
                    .selected_text(match app.bg_style {
                        CanvasBgStyle::Dots => "Dots",
                        CanvasBgStyle::Grid => "Grid",
                        CanvasBgStyle::Crosshair => "Cross",
                        CanvasBgStyle::Isometric => "Iso",
                        CanvasBgStyle::None => "Solid",
                    })
                    .show_ui(ui, |ui| {
                        for (lbl, st) in [
                            ("Dot Grid", CanvasBgStyle::Dots),
                            ("Line Grid", CanvasBgStyle::Grid),
                            ("Crosshair", CanvasBgStyle::Crosshair),
                            ("Isometric", CanvasBgStyle::Isometric),
                            ("Solid / None", CanvasBgStyle::None),
                        ] {
                            if ui.selectable_value(&mut app.bg_style, st, lbl).changed() {
                                app.show_grid = !matches!(st, CanvasBgStyle::None);
                            }
                        }
                    });
                let is_3d_on = app.camera_3d.enabled;
                let btn_3d = egui::Button::new(
                    RichText::new("3D")
                        .size(11.0)
                        .strong()
                        .color(if is_3d_on {
                            Color32::WHITE
                        } else {
                            ui.visuals().text_color()
                        }),
                )
                .fill(if is_3d_on {
                    Color32::from_rgb(37, 99, 235)
                } else {
                    ui.visuals().widgets.inactive.weak_bg_fill
                })
                .corner_radius(4.0);
                if ui
                    .add(btn_3d)
                    .on_hover_text("Toggle 3D View (Ctrl+3)")
                    .clicked()
                {
                    app.camera_3d.enabled = !app.camera_3d.enabled;
                }
                if app.camera_3d.is_active() {
                    let preset_lbl = if app.camera_3d.projection
                        == rustflow_core::ProjectionMode::Orthographic
                    {
                        "Iso"
                    } else if app.camera_3d.yaw.abs() < 0.1 {
                        "Front"
                    } else if (app.camera_3d.yaw - (-std::f32::consts::FRAC_PI_2)).abs() < 0.1 {
                        "Side"
                    } else {
                        "Persp"
                    };
                    egui::ComboBox::from_id_salt("tb_3d_preset")
                        .width(66.0)
                        .selected_text(preset_lbl)
                        .show_ui(ui, |ui| {
                            if ui.selectable_label(preset_lbl == "Persp", "Persp").clicked() {
                                app.camera_3d.reset_perspective();
                            }
                            if ui.selectable_label(preset_lbl == "Iso", "Iso").clicked() {
                                app.camera_3d.reset_isometric();
                            }
                            if ui.selectable_label(preset_lbl == "Front", "Front").clicked() {
                                app.camera_3d.set_front();
                            }
                            if ui.selectable_label(preset_lbl == "Side", "Side").clicked() {
                                app.camera_3d.set_side();
                            }
                            ui.separator();
                            if ui.button("Reset").clicked() {
                                app.camera_3d.reset_perspective();
                            }
                        });
                }
                ui.separator();

                let sel_nodes = app.bridge.selection.selected_nodes.clone();
                let sel_edges = app.bridge.selection.selected_edges.clone();

                let arrow_label = |arr: EdgeArrowStyle| -> &'static str {
                    match arr {
                        EdgeArrowStyle::OneWay => "1-Way",
                        EdgeArrowStyle::TwoWay => "2-Way",
                        EdgeArrowStyle::None => "No Head",
                        EdgeArrowStyle::Open => "Open",
                        EdgeArrowStyle::Diamond => "Diamond",
                    }
                };
                let anim_label = |a: &EdgeAnimation| -> &'static str {
                    match a {
                        EdgeAnimation::None => "Static",
                        EdgeAnimation::MarchingAnts { .. } => "Ants",
                        EdgeAnimation::PulseParticles { .. } => "Pulse",
                        EdgeAnimation::DataPackets { .. } => "Packets",
                        EdgeAnimation::ErrorPacket { .. } => "Error",
                        EdgeAnimation::WarningIssue { .. } => "Warning",
                        _ => "Animated",
                    }
                };
                let border_label = |bs: BorderStyle| -> &'static str {
                    match bs {
                        BorderStyle::Solid => "Solid",
                        BorderStyle::Dashed => "Dashed",
                        BorderStyle::Dotted => "Dotted",
                        BorderStyle::DashDot => "Dash-Dot",
                        BorderStyle::Double => "Double",
                        BorderStyle::None => "No Border",
                    }
                };
                let text_pos_label = |tp: NodeTextPosition| -> &'static str {
                    match tp {
                        NodeTextPosition::Auto => "Text: Auto",
                        NodeTextPosition::Center => "Text: Center",
                        NodeTextPosition::Top => "Text: Top",
                        NodeTextPosition::Bottom => "Text: Bottom",
                        NodeTextPosition::Above => "Text: Above",
                        NodeTextPosition::Below => "Text: Below",
                        NodeTextPosition::Left => "Text: Left",
                        NodeTextPosition::Right => "Text: Right",
                    }
                };

                if !sel_nodes.is_empty() && sel_edges.is_empty() {
                    // Contextual Symbol controls (single or multi-select with Mixed handling)
                    let mut common_border: Option<Option<BorderStyle>> = None;
                    let mut common_tpos: Option<Option<NodeTextPosition>> = None;
                    let mut locked_count = 0usize;
                    let mut valid_count = 0usize;
                    for &nid in &sel_nodes {
                        if let Some(n) = app.bridge.scene.get_node(nid) {
                            valid_count += 1;
                            if n.locked {
                                locked_count += 1;
                            }
                            common_border = Some(match common_border {
                                None => Some(n.style.border_style),
                                Some(Some(prev)) if prev == n.style.border_style => Some(prev),
                                _ => None,
                            });
                            common_tpos = Some(match common_tpos {
                                None => Some(n.text_style.position),
                                Some(Some(prev)) if prev == n.text_style.position => Some(prev),
                                _ => None,
                            });
                        }
                    }

                    let border_text = match common_border.flatten() {
                        Some(bs) => border_label(bs),
                        None => "Mixed",
                    };
                    let mut picked_border: Option<BorderStyle> = None;
                    egui::ComboBox::from_id_salt("tb_node_border")
                        .width(86.0)
                        .selected_text(border_text)
                        .show_ui(ui, |ui| {
                            for bs in [
                                BorderStyle::Solid,
                                BorderStyle::Dashed,
                                BorderStyle::Dotted,
                                BorderStyle::DashDot,
                                BorderStyle::Double,
                                BorderStyle::None,
                            ] {
                                let selected = common_border.flatten() == Some(bs);
                                if ui.selectable_label(selected, border_label(bs)).clicked() {
                                    picked_border = Some(bs);
                                }
                            }
                        });
                    if let Some(bs) = picked_border {
                        app.push_undo();
                        for &nid in &sel_nodes {
                            if let Some(n) = app.bridge.scene.get_node_mut(nid) {
                                n.style.border_style = bs;
                            }
                        }
                        app.broadcast_scene_snapshot();
                    }

                    let tpos_text = match common_tpos.flatten() {
                        Some(tp) => text_pos_label(tp),
                        None => "Text: Mixed",
                    };
                    let mut picked_tpos: Option<NodeTextPosition> = None;
                    egui::ComboBox::from_id_salt("tb_node_text_pos")
                        .width(96.0)
                        .selected_text(tpos_text)
                        .show_ui(ui, |ui| {
                            for (lbl, tp) in [
                                ("Auto", NodeTextPosition::Auto),
                                ("Center", NodeTextPosition::Center),
                                ("Top", NodeTextPosition::Top),
                                ("Bottom", NodeTextPosition::Bottom),
                                ("Above", NodeTextPosition::Above),
                                ("Below", NodeTextPosition::Below),
                                ("Left", NodeTextPosition::Left),
                                ("Right", NodeTextPosition::Right),
                            ] {
                                let selected = common_tpos.flatten() == Some(tp);
                                if ui.selectable_label(selected, lbl).clicked() {
                                    picked_tpos = Some(tp);
                                }
                            }
                        });
                    if let Some(tp) = picked_tpos {
                        app.push_undo();
                        for &nid in &sel_nodes {
                            if let Some(n) = app.bridge.scene.get_node_mut(nid) {
                                n.text_style.position = tp;
                            }
                        }
                        app.broadcast_scene_snapshot();
                    }

                    let all_locked = valid_count > 0 && locked_count == valid_count;
                    let lock_btn_lbl = if all_locked {
                        if valid_count > 1 { "Unlock All" } else { "Unlock" }
                    } else if locked_count > 0 {
                        "Lock Mixed"
                    } else if valid_count > 1 {
                        "Lock All"
                    } else {
                        "Lock"
                    };
                    if ui
                        .selectable_label(all_locked, lock_btn_lbl)
                        .on_hover_text("Lock or unlock selected symbol(s)")
                        .clicked()
                    {
                        app.push_undo();
                        let target_lock = !all_locked;
                        for &nid in &sel_nodes {
                            if let Some(n) = app.bridge.scene.get_node_mut(nid) {
                                n.locked = target_lock;
                            }
                        }
                        app.broadcast_scene_snapshot();
                    }
                } else if !sel_edges.is_empty() {
                    // Contextual Edge controls (single, multi-edge, or mixed node+edge selection)
                    if !sel_nodes.is_empty() {
                        ui.label(
                            RichText::new(format!("{}S / {}E", sel_nodes.len(), sel_edges.len()))
                                .small()
                                .color(Color32::from_rgb(100, 116, 139)),
                        );
                    }
                    let mut common_kind: Option<Option<EdgeKind>> = None;
                    let mut common_arrow: Option<Option<EdgeArrowStyle>> = None;
                    let mut common_anim_lbl: Option<Option<&'static str>> = None;
                    for &eid in &sel_edges {
                        if let Some(e) = app.bridge.scene.get_edge(eid) {
                            common_kind = Some(match common_kind {
                                None => Some(e.kind),
                                Some(Some(prev)) if prev == e.kind => Some(prev),
                                _ => None,
                            });
                            common_arrow = Some(match common_arrow {
                                None => Some(e.arrow),
                                Some(Some(prev)) if prev == e.arrow => Some(prev),
                                _ => None,
                            });
                            let al = anim_label(&e.animation);
                            common_anim_lbl = Some(match common_anim_lbl {
                                None => Some(al),
                                Some(Some(prev)) if prev == al => Some(prev),
                                _ => None,
                            });
                        }
                    }

                    let kind_text = match common_kind.flatten() {
                        Some(k) => format!("{k:?}"),
                        None => "Mixed".to_string(),
                    };
                    let mut picked_kind: Option<EdgeKind> = None;
                    egui::ComboBox::from_id_salt("tb_edge_kind")
                        .width(86.0)
                        .selected_text(kind_text)
                        .show_ui(ui, |ui| {
                            for k in [
                                EdgeKind::Bezier,
                                EdgeKind::SmoothStep,
                                EdgeKind::Orthogonal,
                                EdgeKind::Straight,
                            ] {
                                let selected = common_kind.flatten() == Some(k);
                                if ui.selectable_label(selected, format!("{k:?}")).clicked() {
                                    picked_kind = Some(k);
                                }
                            }
                        });
                    if let Some(kind) = picked_kind {
                        app.push_undo();
                        for &eid in &sel_edges {
                            if let Some(e) = app.bridge.scene.get_edge_mut(eid) {
                                e.kind = kind;
                            }
                        }
                        app.broadcast_scene_snapshot();
                    }

                    let arrow_text = match common_arrow.flatten() {
                        Some(a) => arrow_label(a),
                        None => "Mixed",
                    };
                    let mut picked_arrow: Option<EdgeArrowStyle> = None;
                    egui::ComboBox::from_id_salt("tb_edge_arrow")
                        .width(74.0)
                        .selected_text(arrow_text)
                        .show_ui(ui, |ui| {
                            for arr in [
                                EdgeArrowStyle::OneWay,
                                EdgeArrowStyle::TwoWay,
                                EdgeArrowStyle::None,
                                EdgeArrowStyle::Open,
                                EdgeArrowStyle::Diamond,
                            ] {
                                let selected = common_arrow.flatten() == Some(arr);
                                if ui.selectable_label(selected, arrow_label(arr)).clicked() {
                                    picked_arrow = Some(arr);
                                }
                            }
                        });
                    if let Some(arrow) = picked_arrow {
                        app.push_undo();
                        for &eid in &sel_edges {
                            if let Some(e) = app.bridge.scene.get_edge_mut(eid) {
                                e.arrow = arrow;
                            }
                        }
                        app.broadcast_scene_snapshot();
                    }

                    let anim_text = common_anim_lbl.flatten().unwrap_or("Mixed");
                    let mut picked_anim: Option<u8> = None;
                    egui::ComboBox::from_id_salt("tb_edge_anim")
                        .width(74.0)
                        .selected_text(anim_text)
                        .show_ui(ui, |ui| {
                            for (code, lbl) in [(0u8, "Static"), (1u8, "Ants"), (2u8, "Pulse")] {
                                let selected = common_anim_lbl.flatten() == Some(lbl);
                                if ui.selectable_label(selected, lbl).clicked() {
                                    picked_anim = Some(code);
                                }
                            }
                        });
                    if let Some(code) = picked_anim {
                        app.push_undo();
                        let prev_default = app.default_edge_anim;
                        app.default_edge_anim = code;
                        for &eid in &sel_edges {
                            let anim = app
                                .bridge
                                .scene
                                .get_edge(eid)
                                .map(|e| app.default_edge_animation(e.stroke));
                            if let (Some(e), Some(a)) = (app.bridge.scene.get_edge_mut(eid), anim) {
                                e.animation = a;
                            }
                        }
                        app.default_edge_anim = prev_default;
                        app.broadcast_scene_snapshot();
                    }
                } else {
                    // Nothing selected (out of focus): show & edit user default settings for new edges
                    egui::ComboBox::from_id_salt("tb_edge_kind")
                        .width(86.0)
                        .selected_text(format!("{:?}", app.default_edge_kind))
                        .show_ui(ui, |ui| {
                            for k in [
                                EdgeKind::Bezier,
                                EdgeKind::SmoothStep,
                                EdgeKind::Orthogonal,
                                EdgeKind::Straight,
                            ] {
                                ui.selectable_value(&mut app.default_edge_kind, k, format!("{k:?}"));
                            }
                        });

                    egui::ComboBox::from_id_salt("tb_edge_arrow")
                        .width(74.0)
                        .selected_text(arrow_label(app.default_edge_arrow))
                        .show_ui(ui, |ui| {
                            for arr in [
                                EdgeArrowStyle::OneWay,
                                EdgeArrowStyle::TwoWay,
                                EdgeArrowStyle::None,
                                EdgeArrowStyle::Open,
                                EdgeArrowStyle::Diamond,
                            ] {
                                ui.selectable_value(&mut app.default_edge_arrow, arr, arrow_label(arr));
                            }
                        });

                    egui::ComboBox::from_id_salt("tb_edge_anim")
                        .width(74.0)
                        .selected_text(match app.default_edge_anim {
                            1 => "Ants",
                            2 => "Pulse",
                            _ => "Static",
                        })
                        .show_ui(ui, |ui| {
                            ui.selectable_value(&mut app.default_edge_anim, 0, "Static");
                            ui.selectable_value(&mut app.default_edge_anim, 1, "Ants");
                            ui.selectable_value(&mut app.default_edge_anim, 2, "Pulse");
                        });
                }
                ui.separator();

                if icon_button(ui, ToolIcon::Image, None, "Add Image or Set Selected Image", true, false).clicked() {
                    let target = app
                        .bridge
                        .selection
                        .selected_nodes
                        .first()
                        .copied()
                        .filter(|&id| {
                            app.bridge
                                .scene
                                .get_node(id)
                                .is_some_and(|n| matches!(n.shape, ShapeKind::ImageNode))
                        });
                    app.trigger_image_upload(target, ctx);
                }
                if icon_button(ui, ToolIcon::Symbol, None, "Open Symbol Studio", true, false).clicked() {
                    app.show_symbol_studio = true;
                }
                if icon_button(ui, ToolIcon::Png, Some("PNG"), "Copy as 2x PNG", true, false).clicked() {
                    app.copy_diagram_png();
                }
                if icon_button(ui, ToolIcon::Gif, Some("GIF"), "Copy as Animated GIF", true, true).clicked() {
                    app.copy_diagram_gif();
                }
                if icon_button(ui, ToolIcon::Layout, None, "Hierarchical Auto-Layout", true, false).clicked() {
                    app.push_undo();
                    app.bridge.trigger_auto_layout(LayoutAlgorithm::Hierarchical, 0.35);
                    app.broadcast_scene_snapshot();
                }
                let share_lbl = if app.collab.connected {
                    format!("Share ({})", app.collab.peers.len())
                } else {
                    "Share".to_string()
                };
                let link_resp = icon_button(
                    ui,
                    ToolIcon::Share,
                    Some(&share_lbl),
                    "Copy room link to clipboard (Right-click for Room settings)",
                    true,
                    app.collab.connected,
                );
                if link_resp.clicked() {
                    let room = if app.collab.connected {
                        app.collab.room_id.clone()
                    } else {
                        let current = app.collab_room_input.trim().to_string();
                        let unique = if current.is_empty() || current == "lobby" {
                            crate::platform::generate_unique_room_id()
                        } else {
                            current
                        };
                        app.collab_room_input = unique.clone();
                        app.collab_ws_url = crate::platform::default_ws_url(&unique);
                        app.collab.connect(&app.collab_ws_url, &unique, ctx.clone());
                        unique
                    };
                    let share_url = crate::platform::share_room_url(&room);
                    ctx.copy_text(share_url.clone());
                    app.set_status(format!("Copied unique link: {share_url}"));
                }
                let templates_active =
                    app.show_palette && app.palette_tab == crate::app::PaletteTab::Templates;
                if ui
                    .add(
                        egui::Button::new(
                            RichText::new("Templates")
                                .size(11.0)
                                .strong()
                                .color(if templates_active {
                                    Color32::WHITE
                                } else {
                                    Color32::from_rgb(15, 118, 110)
                                }),
                        )
                        .fill(if templates_active {
                            Color32::from_rgb(15, 118, 110)
                        } else {
                            Color32::from_rgb(240, 253, 250)
                        })
                        .stroke(Stroke::new(1.0_f32, Color32::from_rgb(94, 234, 212))),
                    )
                    .on_hover_text("Open Templates tab in the left Symbols panel")
                    .clicked()
                {
                    if templates_active {
                        app.palette_tab = crate::app::PaletteTab::Symbols;
                    } else {
                        app.show_palette = true;
                        app.palette_tab = crate::app::PaletteTab::Templates;
                        if narrow {
                            app.show_inspector = false;
                        }
                    }
                }
                if ui
                    .add(
                        egui::Button::new(
                            RichText::new("AI")
                                .size(11.0)
                                .strong()
                                .color(if app.show_ai_modal {
                                    Color32::WHITE
                                } else {
                                    Color32::from_rgb(79, 70, 229)
                                }),
                        )
                        .fill(if app.show_ai_modal {
                            Color32::from_rgb(79, 70, 229)
                        } else {
                            Color32::from_rgb(238, 242, 255)
                        })
                        .stroke(Stroke::new(1.0_f32, Color32::from_rgb(165, 180, 252))),
                    )
                    .on_hover_text("Connect AI agents (MCP / REST API) to read & draw diagrams live")
                    .clicked()
                {
                    app.show_ai_modal = !app.show_ai_modal;
                    if app.show_ai_modal {
                        if !app.collab.connected {
                            let current = app.collab_room_input.trim().to_string();
                            let unique = if current.is_empty() || current == "lobby" {
                                crate::platform::generate_unique_room_id()
                            } else {
                                current
                            };
                            app.collab_room_input = unique.clone();
                            app.collab_ws_url = crate::platform::default_ws_url(&unique);
                            app.collab.connect(&app.collab_ws_url, &unique, ctx.clone());
                        }
                        if app.inventory.user.is_some() {
                            app.inventory.fetch_ai_tokens(ctx.clone());
                        }
                    }
                }
                if link_resp.secondary_clicked() {
                    app.show_collab_modal = !app.show_collab_modal;
                }
                if icon_button(ui, ToolIcon::Help, None, "Keyboard Shortcuts (?)", true, false).clicked() {
                    app.show_shortcuts = true;
                }
                if icon_button(ui, ToolIcon::Search, Some("Ctrl+K"), "Command Palette (Ctrl+K)", true, false).clicked() {
                    app.show_cmd_palette = true;
                }
            });
            });
        });

    if app.recovered_draft.is_some() {
        render_draft_recovery_banner(app, ctx);
    }
}

fn render_draft_recovery_banner(app: &mut BohatDrawApp, ctx: &egui::Context) {
    let is_phone = ctx.screen_rect().width() <= 640.0;
    egui::TopBottomPanel::top("draft_recovery_banner")
        .frame(
            Frame::new()
                .fill(Color32::from_rgb(254, 249, 195))
                .stroke(Stroke::new(1.0_f32, Color32::from_rgb(234, 179, 8)))
                .inner_margin(Margin::symmetric(if is_phone { 6 } else { 12 }, if is_phone { 2 } else { 4 })),
        )
        .show(ctx, |ui| {
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 6.0;
                let msg = if is_phone {
                    "Unsaved draft found"
                } else {
                    "Recovered an unsaved local draft from your last session."
                };
                ui.label(
                    RichText::new(msg)
                        .size(if is_phone { 11.0 } else { 11.5 })
                        .strong()
                        .color(Color32::from_rgb(113, 63, 18)),
                );
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    ui.spacing_mut().item_spacing.x = 4.0;
                    if ui
                        .small_button(if is_phone { "X" } else { "Dismiss" })
                        .on_hover_text("Dismiss recovered draft")
                        .clicked()
                    {
                        app.dismiss_recovered_draft();
                    }
                    if ui
                        .add(
                            egui::Button::new(
                                RichText::new(if is_phone { "Restore" } else { "Restore Draft" })
                                    .size(10.5)
                                    .color(Color32::WHITE),
                            )
                            .fill(Color32::from_rgb(37, 99, 235)),
                        )
                        .clicked()
                    {
                        app.restore_recovered_draft();
                    }
                });
            });
        });
}

/// Compact, zero-horizontal-scroll smartphone top bar + thumb-friendly bottom dock.
fn render_phone_topbar_and_dock(app: &mut BohatDrawApp, ctx: &egui::Context) {
    let dark = matches!(app.theme_mode, ThemeMode::Dark);
    let bar_bg = if dark {
        Color32::from_rgb(30, 33, 42)
    } else {
        Color32::from_rgb(234, 236, 242)
    };
    let bar_border = if dark {
        Color32::from_rgb(56, 62, 78)
    } else {
        Color32::from_rgb(168, 174, 188)
    };

    // 1. Single compact top bar (fits 360px+ with zero horizontal scrolling)
    egui::TopBottomPanel::top("phone_topbar")
        .frame(
            Frame::new()
                .fill(bar_bg)
                .stroke(Stroke::new(1.0_f32, bar_border))
                .inner_margin(Margin::symmetric(5, 2)),
        )
        .show(ctx, |ui| {
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 4.0;
                draw_prism_badge(ui);

                // High-contrast Menu button (File / Edit / View / Pages / Help)
                ui.scope(|ui| {
                    ui.spacing_mut().button_padding = egui::vec2(8.0, 5.0);
                    let v = ui.visuals_mut();
                    v.button_frame = true;
                    let menu_fill = Color32::from_rgb(30, 64, 175);
                    let menu_hover = Color32::from_rgb(37, 99, 235);
                    let menu_border = Stroke::new(1.2_f32, Color32::from_rgb(23, 37, 84));
                    v.widgets.inactive.corner_radius = egui::CornerRadius::same(5);
                    v.widgets.hovered.corner_radius = egui::CornerRadius::same(5);
                    v.widgets.open.corner_radius = egui::CornerRadius::same(5);
                    v.widgets.inactive.bg_fill = menu_fill;
                    v.widgets.inactive.weak_bg_fill = menu_fill;
                    v.widgets.inactive.bg_stroke = menu_border;
                    v.widgets.inactive.fg_stroke = Stroke::new(1.5_f32, Color32::WHITE);
                    v.widgets.hovered.bg_fill = menu_hover;
                    v.widgets.hovered.weak_bg_fill = menu_hover;
                    v.widgets.hovered.bg_stroke = menu_border;
                    v.widgets.hovered.fg_stroke = Stroke::new(1.5_f32, Color32::WHITE);
                    v.widgets.open.bg_fill = menu_hover;
                    v.widgets.open.weak_bg_fill = menu_hover;
                    v.widgets.open.bg_stroke = menu_border;
                    v.widgets.open.fg_stroke = Stroke::new(1.5_f32, Color32::WHITE);
                    let drill_id = egui::Id::new("mobile_menu_drill_page");
                    let menu_resp = ui.menu_button(
                        RichText::new("Menu").strong().size(11.0).color(Color32::WHITE),
                        |ui| {
                            let is_dark = matches!(app.theme_mode, ThemeMode::Dark);
                            // Suppress egui's default menu popup frame so only our crisp rounded card shows
                            let v = ui.visuals_mut();
                            v.window_fill = Color32::TRANSPARENT;
                            v.window_stroke = Stroke::NONE;
                            v.window_shadow = egui::epaint::Shadow::NONE;
                            let card_bg = if is_dark {
                                Color32::from_rgb(30, 34, 44)
                            } else {
                                Color32::WHITE
                            };
                            let card_border = if is_dark {
                                Color32::from_rgb(56, 63, 80)
                            } else {
                                Color32::from_rgb(226, 232, 240)
                            };
                            let text_col = if is_dark {
                                Color32::from_rgb(241, 245, 249)
                            } else {
                                Color32::from_rgb(15, 23, 42)
                            };
                            let icon_col = if is_dark {
                                Color32::from_rgb(148, 163, 184)
                            } else {
                                Color32::from_rgb(100, 116, 139)
                            };
                            let hover_bg = if is_dark {
                                Color32::from_rgb(44, 50, 64)
                            } else {
                                Color32::from_rgb(248, 250, 252)
                            };
                            let divider_col = if is_dark {
                                Color32::from_rgb(48, 54, 68)
                            } else {
                                Color32::from_rgb(241, 245, 249)
                            };

                            let screen = ctx.screen_rect();
                            let menu_w = (screen.width() - 28.0).clamp(240.0, 296.0);
                            let max_h = (screen.height() - 120.0).clamp(240.0, 500.0);
                            let mut page = ui.data(|d| d.get_temp::<u8>(drill_id).unwrap_or(0));
                            let mut close_now = false;

                            egui::Frame::new()
                                .fill(card_bg)
                                .stroke(Stroke::new(1.0_f32, card_border))
                                .corner_radius(egui::CornerRadius::same(12))
                                .shadow(egui::epaint::Shadow {
                                    offset: [0, 6],
                                    blur: 20,
                                    spread: 0,
                                    color: Color32::from_black_alpha(if is_dark { 90 } else { 28 }),
                                })
                                .inner_margin(Margin::symmetric(8, 8))
                                .show(ui, |ui| {
                                    ui.set_min_width(menu_w);
                                    ui.set_max_width(menu_w);

                                    let draw_divider = |ui: &mut egui::Ui| {
                                        let (rect, _) = ui.allocate_exact_size(
                                            egui::vec2(menu_w, 9.0),
                                            egui::Sense::hover(),
                                        );
                                        let y = rect.center().y;
                                        ui.painter().line_segment(
                                            [
                                                egui::pos2(rect.min.x + 6.0, y),
                                                egui::pos2(rect.max.x - 6.0, y),
                                            ],
                                            Stroke::new(1.0_f32, divider_col),
                                        );
                                    };

                                    let flat_row = |ui: &mut egui::Ui,
                                                    icon: MobileMenuIcon,
                                                    label: &str,
                                                    has_chevron: bool,
                                                    active: bool,
                                                    accent_text: Option<Color32>|
                                     -> bool {
                                        let (rect, resp) = ui.allocate_exact_size(
                                            egui::vec2(menu_w, 34.0),
                                            egui::Sense::click(),
                                        );
                                        if resp.hovered() || active {
                                            ui.painter().rect_filled(
                                                rect,
                                                8.0,
                                                if active {
                                                    if is_dark {
                                                        Color32::from_rgb(38, 52, 78)
                                                    } else {
                                                        Color32::from_rgb(239, 246, 255)
                                                    }
                                                } else {
                                                    hover_bg
                                                },
                                            );
                                        }
                                        let ic_rect = egui::Rect::from_center_size(
                                            egui::pos2(rect.min.x + 20.0, rect.center().y),
                                            egui::vec2(16.0, 16.0),
                                        );
                                        let tc = accent_text.unwrap_or(text_col);
                                        let ic = accent_text.unwrap_or(icon_col);
                                        draw_mobile_menu_icon(ui.painter(), ic_rect, icon, ic);
                                        ui.painter().text(
                                            egui::pos2(rect.min.x + 38.0, rect.center().y),
                                            egui::Align2::LEFT_CENTER,
                                            label,
                                            egui::FontId::proportional(13.0),
                                            tc,
                                        );
                                        if has_chevron {
                                            let cx = rect.max.x - 14.0;
                                            let cy = rect.center().y;
                                            let s = Stroke::new(1.5_f32, icon_col);
                                            ui.painter().line_segment(
                                                [egui::pos2(cx - 3.0, cy - 4.0), egui::pos2(cx + 1.5, cy)],
                                                s,
                                            );
                                            ui.painter().line_segment(
                                                [egui::pos2(cx + 1.5, cy), egui::pos2(cx - 3.0, cy + 4.0)],
                                                s,
                                            );
                                        }
                                        resp.clicked()
                                    };

                                    let toggle_row = |ui: &mut egui::Ui,
                                                      icon: MobileMenuIcon,
                                                      label: &str,
                                                      checked: &mut bool|
                                     -> bool {
                                        let (rect, resp) = ui.allocate_exact_size(
                                            egui::vec2(menu_w, 34.0),
                                            egui::Sense::click(),
                                        );
                                        if resp.hovered() || *checked {
                                            ui.painter().rect_filled(rect, 8.0, hover_bg);
                                        }
                                        let ic_rect = egui::Rect::from_center_size(
                                            egui::pos2(rect.min.x + 20.0, rect.center().y),
                                            egui::vec2(16.0, 16.0),
                                        );
                                        draw_mobile_menu_icon(ui.painter(), ic_rect, icon, icon_col);
                                        ui.painter().text(
                                            egui::pos2(rect.min.x + 38.0, rect.center().y),
                                            egui::Align2::LEFT_CENTER,
                                            label,
                                            egui::FontId::proportional(13.0),
                                            text_col,
                                        );
                                        let cb_rect = egui::Rect::from_center_size(
                                            egui::pos2(rect.max.x - 18.0, rect.center().y),
                                            egui::vec2(18.0, 18.0),
                                        );
                                        if *checked {
                                            ui.painter().rect_filled(
                                                cb_rect,
                                                4.5,
                                                Color32::from_rgb(30, 41, 59),
                                            );
                                            let ws = Stroke::new(1.8_f32, Color32::WHITE);
                                            ui.painter().line_segment(
                                                [
                                                    egui::pos2(cb_rect.min.x + 4.2, cb_rect.center().y + 0.5),
                                                    egui::pos2(cb_rect.center().x - 1.0, cb_rect.max.y - 4.8),
                                                ],
                                                ws,
                                            );
                                            ui.painter().line_segment(
                                                [
                                                    egui::pos2(cb_rect.center().x - 1.0, cb_rect.max.y - 4.8),
                                                    egui::pos2(cb_rect.max.x - 4.0, cb_rect.min.y + 4.8),
                                                ],
                                                ws,
                                            );
                                        } else {
                                            ui.painter().rect_stroke(
                                                cb_rect,
                                                4.5,
                                                Stroke::new(1.4_f32, icon_col),
                                                egui::StrokeKind::Inside,
                                            );
                                        }
                                        if resp.clicked() {
                                            *checked = !*checked;
                                            true
                                        } else {
                                            false
                                        }
                                    };

                                    // Drill-down header (< Back + centered bold title)
                                    if page != 0 {
                                        let title = match page {
                                            1 => "File",
                                            2 => "Edit",
                                            3 => "View & Grid",
                                            4 => "Pages",
                                            _ => "Menu",
                                        };
                                        let (hdr_rect, _) = ui.allocate_exact_size(
                                            egui::vec2(menu_w, 34.0),
                                            egui::Sense::hover(),
                                        );
                                        let back_rect = egui::Rect::from_min_max(
                                            hdr_rect.min,
                                            egui::pos2(hdr_rect.min.x + 74.0, hdr_rect.max.y),
                                        );
                                        let back_resp = ui.interact(
                                            back_rect,
                                            ui.id().with("mobile_menu_back"),
                                            egui::Sense::click(),
                                        );
                                        if back_resp.hovered() {
                                            ui.painter().rect_filled(back_rect, 6.0, hover_bg);
                                        }
                                        let bx = back_rect.min.x + 14.0;
                                        let by = back_rect.center().y;
                                        let bs = Stroke::new(1.5_f32, icon_col);
                                        ui.painter().line_segment(
                                            [egui::pos2(bx + 3.0, by - 4.5), egui::pos2(bx - 1.5, by)],
                                            bs,
                                        );
                                        ui.painter().line_segment(
                                            [egui::pos2(bx - 1.5, by), egui::pos2(bx + 3.0, by + 4.5)],
                                            bs,
                                        );
                                        ui.painter().text(
                                            egui::pos2(bx + 10.0, by),
                                            egui::Align2::LEFT_CENTER,
                                            "Back",
                                            egui::FontId::proportional(13.0),
                                            icon_col,
                                        );
                                        ui.painter().text(
                                            hdr_rect.center(),
                                            egui::Align2::CENTER_CENTER,
                                            title,
                                            egui::FontId::new(14.0, egui::FontFamily::Proportional),
                                            text_col,
                                        );
                                        if back_resp.clicked() {
                                            page = 0;
                                        }
                                        draw_divider(ui);
                                    }

                                    egui::ScrollArea::vertical()
                                        .max_height(max_h)
                                        .auto_shrink([false, true])
                                        .show(ui, |ui| {
                                            ui.spacing_mut().item_spacing.y = 2.0;
                                            match page {
                                                0 => {
                                                    if flat_row(ui, MobileMenuIcon::Folder, "File", true, false, None) {
                                                        page = 1;
                                                    }
                                                    if flat_row(ui, MobileMenuIcon::Copy, "Edit", true, false, None) {
                                                        page = 2;
                                                    }
                                                    if flat_row(ui, MobileMenuIcon::Grid, "View & Grid", true, false, None) {
                                                        page = 3;
                                                    }
                                                    if flat_row(ui, MobileMenuIcon::Pages, "Pages", true, false, None) {
                                                        page = 4;
                                                    }
                                                    draw_divider(ui);
                                                    if flat_row(ui, MobileMenuIcon::Image, "Add Image...", false, false, None) {
                                                        app.trigger_image_upload(None, ctx);
                                                        close_now = true;
                                                    }
                                                    if flat_row(ui, MobileMenuIcon::Bezier, "Symbol Studio...", false, false, None) {
                                                        app.show_symbol_studio = true;
                                                        close_now = true;
                                                    }
                                                    if flat_row(ui, MobileMenuIcon::Link, "Copy Share Link", false, false, None) {
                                                        let room = if app.collab.connected {
                                                            app.collab.room_id.clone()
                                                        } else {
                                                            let current = app.collab_room_input.trim().to_string();
                                                            let unique = if current.is_empty() || current == "lobby" {
                                                                crate::platform::generate_unique_room_id()
                                                            } else {
                                                                current
                                                            };
                                                            app.collab_room_input = unique.clone();
                                                            app.collab_ws_url = crate::platform::default_ws_url(&unique);
                                                            app.collab.connect(&app.collab_ws_url, &unique, ctx.clone());
                                                            unique
                                                        };
                                                        let share_url = crate::platform::share_room_url(&room);
                                                        ctx.copy_text(share_url.clone());
                                                        app.set_status(format!("Copied link: {share_url}"));
                                                        close_now = true;
                                                    }
                                                    if flat_row(ui, MobileMenuIcon::Search, "Command Search...", false, false, None) {
                                                        app.show_cmd_palette = true;
                                                        close_now = true;
                                                    }
                                                    if flat_row(ui, MobileMenuIcon::Help, "Shortcuts & Help", false, false, None) {
                                                        app.show_shortcuts = true;
                                                        close_now = true;
                                                    }
                                                    if app.inventory.is_admin {
                                                        draw_divider(ui);
                                                        if flat_row(
                                                            ui,
                                                            MobileMenuIcon::Shield,
                                                            "Admin Dashboard",
                                                            false,
                                                            false,
                                                            Some(Color32::from_rgb(79, 70, 229)),
                                                        ) {
                                                            app.inventory.open_admin_dashboard();
                                                            close_now = true;
                                                        }
                                                    }
                                                }
                                                1 => {
                                                    if flat_row(ui, MobileMenuIcon::NewDoc, "New Empty Space", false, false, None) {
                                                        app.new_blank_diagram();
                                                        close_now = true;
                                                    }
                                                    if flat_row(ui, MobileMenuIcon::Layout, "Templates / Welcome...", false, false, None) {
                                                        app.show_welcome = true;
                                                        close_now = true;
                                                    }
                                                    if flat_row(ui, MobileMenuIcon::Folder, "Open Local (.json / .drawio)...", false, false, None) {
                                                        app.open_file(ctx);
                                                        close_now = true;
                                                    }
                                                    if flat_row(ui, MobileMenuIcon::Code, "Import / Export Mermaid...", false, false, None) {
                                                        app.open_mermaid_modal();
                                                        close_now = true;
                                                    }
                                                    draw_divider(ui);
                                                    if flat_row(ui, MobileMenuIcon::Save, "Save Local (.json)", false, false, None) {
                                                        app.export_json_file();
                                                        close_now = true;
                                                    }
                                                    let _ = toggle_row(
                                                        ui,
                                                        MobileMenuIcon::Checker,
                                                        "Transparent Export BG",
                                                        &mut app.export_transparent,
                                                    );
                                                    if flat_row(ui, MobileMenuIcon::Image, "Export PNG", false, false, None) {
                                                        app.export_png_file();
                                                        close_now = true;
                                                    }
                                                    if flat_row(ui, MobileMenuIcon::GifDoc, "Export Animated GIF", false, false, None) {
                                                        app.export_gif_file();
                                                        close_now = true;
                                                    }
                                                    if flat_row(ui, MobileMenuIcon::Bezier, "Export SVG", false, false, None) {
                                                        app.export_svg_file();
                                                        close_now = true;
                                                    }
                                                    if flat_row(ui, MobileMenuIcon::Cloud, "Google Drive...", false, false, None) {
                                                        if app.inventory.user.is_some() {
                                                            app.inventory.show_modal = true;
                                                            let fid = app.inventory.current_folder_id();
                                                            app.inventory.fetch_folder(fid, ctx.clone());
                                                        } else {
                                                            app.inventory.start_google_login(ctx.clone());
                                                        }
                                                        close_now = true;
                                                    }
                                                    if crate::platform::can_install_pwa() {
                                                        draw_divider(ui);
                                                        if flat_row(
                                                            ui,
                                                            MobileMenuIcon::Plus,
                                                            "Install Bohat Draw App",
                                                            false,
                                                            false,
                                                            Some(Color32::from_rgb(29, 78, 216)),
                                                        ) {
                                                            crate::platform::trigger_pwa_install();
                                                            close_now = true;
                                                        }
                                                    }
                                                }
                                                2 => {
                                                    if flat_row(ui, MobileMenuIcon::Copy, "Copy", false, false, None) {
                                                        app.copy_selection(ctx);
                                                        close_now = true;
                                                    }
                                                    if flat_row(ui, MobileMenuIcon::NewDoc, "Paste", false, false, None) {
                                                        app.paste_clipboard_with_text(None);
                                                        close_now = true;
                                                    }
                                                    if flat_row(ui, MobileMenuIcon::Pages, "Duplicate", false, false, None) {
                                                        app.duplicate_selection();
                                                        close_now = true;
                                                    }
                                                    if flat_row(ui, MobileMenuIcon::Layout, "Select All", false, false, None) {
                                                        app.select_all();
                                                        close_now = true;
                                                    }
                                                    draw_divider(ui);
                                                    if flat_row(
                                                        ui,
                                                        MobileMenuIcon::Trash,
                                                        "Delete Selected",
                                                        false,
                                                        false,
                                                        Some(Color32::from_rgb(220, 38, 38)),
                                                    ) {
                                                        app.delete_selection();
                                                        close_now = true;
                                                    }
                                                }
                                                3 => {
                                                    if flat_row(ui, MobileMenuIcon::Layout, "Fit View", false, false, None) {
                                                        app.fit_view();
                                                        close_now = true;
                                                    }
                                                    if flat_row(ui, MobileMenuIcon::Plus, "Zoom In", false, false, None) {
                                                        app.zoom_step(1.2);
                                                        close_now = true;
                                                    }
                                                    if flat_row(ui, MobileMenuIcon::Search, "Zoom Out", false, false, None) {
                                                        app.zoom_step(0.82);
                                                        close_now = true;
                                                    }
                                                    draw_divider(ui);
                                                    for (lbl, st) in [
                                                        ("Dot Grid", CanvasBgStyle::Dots),
                                                        ("Line Grid", CanvasBgStyle::Grid),
                                                        ("Isometric Grid", CanvasBgStyle::Isometric),
                                                        ("Solid Background", CanvasBgStyle::None),
                                                    ] {
                                                        let active = app.bg_style == st;
                                                        if flat_row(ui, MobileMenuIcon::Grid, lbl, false, active, None) {
                                                            app.bg_style = st;
                                                            app.show_grid = !matches!(st, CanvasBgStyle::None);
                                                            close_now = true;
                                                        }
                                                    }
                                                    draw_divider(ui);
                                                    if flat_row(ui, MobileMenuIcon::Bezier, "Auto-Layout (Hierarchical)", false, false, None) {
                                                        app.push_undo();
                                                        app.bridge.trigger_auto_layout(LayoutAlgorithm::Hierarchical, 0.35);
                                                        app.broadcast_scene_snapshot();
                                                        close_now = true;
                                                    }
                                                    if flat_row(
                                                        ui,
                                                        MobileMenuIcon::Theme,
                                                        if dark { "Light Theme" } else { "Dark Theme" },
                                                        false,
                                                        false,
                                                        None,
                                                    ) {
                                                        app.theme_mode = if dark { ThemeMode::Light } else { ThemeMode::Dark };
                                                        close_now = true;
                                                    }
                                                }
                                                _ => {
                                                    let active_id = app.bridge.document.active_page_id();
                                                    let pages: Vec<(u64, String, rustflow_core::PageKind)> = app
                                                        .bridge
                                                        .document
                                                        .pages()
                                                        .iter()
                                                        .map(|p| (p.id, p.name.clone(), p.kind))
                                                        .collect();
                                                    let page_count = pages.len();
                                                    for (pid, pname, pkind) in pages {
                                                        let lbl = if pkind == rustflow_core::PageKind::Document {
                                                            format!("[Doc] {pname}")
                                                        } else {
                                                            pname.clone()
                                                        };
                                                        let ic = if pkind == rustflow_core::PageKind::Document {
                                                            MobileMenuIcon::NewDoc
                                                        } else {
                                                            MobileMenuIcon::Pages
                                                        };
                                                        let is_cur = pid == active_id;
                                                        ui.horizontal(|ui| {
                                                            ui.spacing_mut().item_spacing.x = 4.0;
                                                            let action_w = if page_count > 1 { 56.0 } else { 28.0 };
                                                            let row_w = (ui.available_width() - action_w).max(120.0);
                                                            let (rect, resp) = ui.allocate_exact_size(
                                                                Vec2::new(row_w, 34.0),
                                                                egui::Sense::click(),
                                                            );
                                                            let active_bg = if is_dark {
                                                                Color32::from_rgb(38, 52, 78)
                                                            } else {
                                                                Color32::from_rgb(239, 246, 255)
                                                            };
                                                            if is_cur || resp.hovered() {
                                                                ui.painter().rect_filled(
                                                                    rect,
                                                                    7.0,
                                                                    if is_cur { active_bg } else { hover_bg },
                                                                );
                                                            }
                                                            let icon_rect = egui::Rect::from_center_size(
                                                                egui::pos2(rect.min.x + 18.0, rect.center().y),
                                                                Vec2::splat(16.0),
                                                            );
                                                            draw_mobile_menu_icon(
                                                                ui.painter(),
                                                                icon_rect,
                                                                ic,
                                                                if is_cur { Color32::from_rgb(37, 99, 235) } else { icon_col },
                                                            );
                                                            ui.painter().text(
                                                                egui::pos2(rect.min.x + 34.0, rect.center().y),
                                                                Align2::LEFT_CENTER,
                                                                &lbl,
                                                                FontId::proportional(13.0),
                                                                if is_cur { Color32::from_rgb(37, 99, 235) } else { text_col },
                                                            );
                                                            if resp.clicked() {
                                                                app.bridge.switch_page(pid);
                                                                close_now = true;
                                                            }

                                                            // Touch-friendly Rename (pencil) button
                                                            let (er, eresp) = ui.allocate_exact_size(Vec2::splat(26.0), egui::Sense::click());
                                                            if eresp.hovered() {
                                                                ui.painter().rect_filled(er, 6.0, hover_bg);
                                                            }
                                                            let pr = er.shrink(6.0);
                                                            let pp = |fx: f32, fy: f32| egui::pos2(pr.min.x + pr.width() * fx, pr.min.y + pr.height() * fy);
                                                            let ps = Stroke::new(1.4_f32, icon_col);
                                                            ui.painter().add(egui::Shape::line(
                                                                vec![pp(0.14, 0.86), pp(0.22, 0.60), pp(0.70, 0.12), pp(0.88, 0.30), pp(0.40, 0.78), pp(0.14, 0.86)],
                                                                ps,
                                                            ));
                                                            if eresp.on_hover_text("Rename page").clicked() {
                                                                app.renaming_page = Some((pid, pname.clone()));
                                                                close_now = true;
                                                            }

                                                            // Touch-friendly Delete (trash) button when > 1 page
                                                            if page_count > 1 {
                                                                let (dr, dresp) = ui.allocate_exact_size(Vec2::splat(26.0), egui::Sense::click());
                                                                if dresp.hovered() {
                                                                    ui.painter().rect_filled(dr, 6.0, hover_bg);
                                                                }
                                                                let tr = dr.shrink(6.0);
                                                                let tp = |fx: f32, fy: f32| egui::pos2(tr.min.x + tr.width() * fx, tr.min.y + tr.height() * fy);
                                                                let ts = Stroke::new(1.4_f32, Color32::from_rgb(220, 38, 38));
                                                                ui.painter().line_segment([tp(0.14, 0.26), tp(0.86, 0.26)], ts);
                                                                ui.painter().line_segment([tp(0.36, 0.12), tp(0.64, 0.12)], ts);
                                                                ui.painter().rect_stroke(
                                                                    egui::Rect::from_min_max(tp(0.22, 0.26), tp(0.78, 0.88)),
                                                                    1.2,
                                                                    ts,
                                                                    egui::StrokeKind::Inside,
                                                                );
                                                                if dresp.on_hover_text("Delete page").clicked() {
                                                                    app.bridge.sync_active_page_to_document();
                                                                    if app.bridge.document.remove_page(pid) {
                                                                        app.bridge.load_active_page_from_document();
                                                                        app.mark_dirty();
                                                                        app.broadcast_scene_snapshot();
                                                                    }
                                                                }
                                                            }
                                                        });
                                                    }
                                                    draw_divider(ui);
                                                    if flat_row(
                                                        ui,
                                                        MobileMenuIcon::NewDoc,
                                                        "+ Add Doc Page",
                                                        false,
                                                        false,
                                                        Some(Color32::from_rgb(0, 82, 204)),
                                                    ) {
                                                        let idx = app.bridge.document.pages().len() + 1;
                                                        let new_id = app.bridge.add_doc_page(format!("Doc {idx}"));
                                                        app.bridge.switch_page(new_id);
                                                        app.mark_dirty();
                                                        app.broadcast_scene_snapshot();
                                                        close_now = true;
                                                    }
                                                    if flat_row(
                                                        ui,
                                                        MobileMenuIcon::Plus,
                                                        "+ Add Diagram Page",
                                                        false,
                                                        false,
                                                        Some(Color32::from_rgb(15, 118, 110)),
                                                    ) {
                                                        let idx = app.bridge.document.pages().len() + 1;
                                                        let new_id = app.bridge.add_page(format!("Page {idx}"));
                                                        app.bridge.switch_page(new_id);
                                                        app.mark_dirty();
                                                        app.broadcast_scene_snapshot();
                                                        close_now = true;
                                                    }
                                                }
                                            }
                                        });
                                });

                            if close_now {
                                ui.data_mut(|d| d.insert_temp::<u8>(drill_id, 0));
                                ui.close_menu();
                            } else {
                                ui.data_mut(|d| d.insert_temp::<u8>(drill_id, page));
                            }
                        },
                    );
                    if menu_resp.response.clicked() {
                        ui.data_mut(|d| d.insert_temp::<u8>(drill_id, 0));
                    }
                });

                // Keep Undo & Redo on the left next to Menu (clear of center front-camera cutout!)
                if modern_mobile_icon_btn(ui, ToolIcon::Undo, "Undo", !app.undo_stack.is_empty(), dark).clicked() {
                    app.undo();
                }
                if modern_mobile_icon_btn(ui, ToolIcon::Redo, "Redo", !app.redo_stack.is_empty(), dark).clicked() {
                    app.redo();
                }

                // Right-aligned essential 1-tap controls
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    ui.spacing_mut().item_spacing.x = 4.0;

                    // Story / Interactive Presentation Mode toggle
                    let story_on = app.story_panel_open || app.presenting;
                    let step_n = app.bridge.scene.story_steps.len();
                    let story_lbl = if step_n > 0 {
                        format!("Story ({step_n})")
                    } else {
                        "Story".to_string()
                    };
                    let btn_story = egui::Button::new(
                        RichText::new(story_lbl)
                            .size(11.0)
                            .strong()
                            .color(if story_on {
                                Color32::WHITE
                            } else if dark {
                                Color32::from_rgb(241, 245, 249)
                            } else {
                                Color32::from_rgb(15, 23, 42)
                            }),
                    )
                    .fill(if story_on {
                        Color32::from_rgb(15, 118, 110)
                    } else if dark {
                        Color32::from_rgb(51, 58, 74)
                    } else {
                        Color32::WHITE
                    })
                    .stroke(Stroke::new(
                        1.2_f32,
                        if story_on {
                            Color32::from_rgb(13, 148, 136)
                        } else if dark {
                            Color32::from_rgb(100, 116, 139)
                        } else {
                            Color32::from_rgb(148, 163, 184)
                        },
                    ))
                    .corner_radius(5.0);
                    let story_w = if step_n > 0 { 60.0 } else { 44.0 };
                    if ui
                        .add_sized([story_w, 26.0], btn_story)
                        .on_hover_text("Interactive Step-by-Step Story & Presentation Mode")
                        .clicked()
                    {
                        app.story_panel_open = !app.story_panel_open;
                        if app.story_panel_open {
                            app.show_palette = false;
                            app.show_inspector = false;
                        }
                    }

                    // Whole Studio Fullscreen toggle
                    let is_fs = if cfg!(target_arch = "wasm32") {
                        crate::platform::is_browser_fullscreen()
                    } else {
                        app.studio_fullscreen
                    };
                    let btn_fs = egui::Button::new(
                        RichText::new(if is_fs { "Exit" } else { "Full" })
                            .size(11.0)
                            .strong()
                            .color(if is_fs {
                                Color32::WHITE
                            } else if dark {
                                Color32::from_rgb(241, 245, 249)
                            } else {
                                Color32::from_rgb(15, 23, 42)
                            }),
                    )
                    .fill(if is_fs {
                        Color32::from_rgb(37, 99, 235)
                    } else if dark {
                        Color32::from_rgb(51, 58, 74)
                    } else {
                        Color32::WHITE
                    })
                    .stroke(Stroke::new(
                        1.2_f32,
                        if is_fs {
                            Color32::from_rgb(29, 78, 216)
                        } else if dark {
                            Color32::from_rgb(100, 116, 139)
                        } else {
                            Color32::from_rgb(148, 163, 184)
                        },
                    ))
                    .corner_radius(5.0);
                    if ui
                        .add_sized([40.0, 26.0], btn_fs)
                        .on_hover_text(if is_fs {
                            "Exit Fullscreen"
                        } else {
                            "Enter Studio Fullscreen"
                        })
                        .clicked()
                    {
                        if cfg!(target_arch = "wasm32") {
                            crate::platform::toggle_browser_fullscreen();
                        } else {
                            app.studio_fullscreen = !app.studio_fullscreen;
                            ui.ctx().send_viewport_cmd(egui::ViewportCommand::Fullscreen(
                                app.studio_fullscreen,
                            ));
                        }
                    }

                    // Quick 3D toggle pill (crisp high-contrast border & fill)
                    let is_3d_on = app.camera_3d.enabled;
                    let btn_3d = egui::Button::new(
                        RichText::new("3D")
                            .size(11.5)
                            .strong()
                            .color(if is_3d_on {
                                Color32::WHITE
                            } else if dark {
                                Color32::from_rgb(241, 245, 249)
                            } else {
                                Color32::from_rgb(15, 23, 42)
                            }),
                    )
                    .fill(if is_3d_on {
                        Color32::from_rgb(37, 99, 235)
                    } else if dark {
                        Color32::from_rgb(51, 58, 74)
                    } else {
                        Color32::WHITE
                    })
                    .stroke(Stroke::new(
                        1.2_f32,
                        if is_3d_on {
                            Color32::from_rgb(29, 78, 216)
                        } else if dark {
                            Color32::from_rgb(100, 116, 139)
                        } else {
                            Color32::from_rgb(148, 163, 184)
                        },
                    ))
                    .corner_radius(5.0);
                    if ui.add_sized([36.0, 26.0], btn_3d).clicked() {
                        app.camera_3d.enabled = !app.camera_3d.enabled;
                    }

                    // Quick Fit View
                    if modern_mobile_icon_btn(ui, ToolIcon::FitView, "Fit View", true, dark).clicked() {
                        app.fit_view();
                    }
                });
            });
        });

    // Skip the diagram-only bottom dock when reading/editing a Confluence Document page
    if app.bridge.document.active_page().kind == rustflow_core::PageKind::Document {
        return;
    }

    // 2. Thumb-friendly Bottom Action Dock (5-6 evenly spaced buttons, zero scrolling)
    let has_sel = !app.bridge.selection.selected_nodes.is_empty()
        || !app.bridge.selection.selected_edges.is_empty();
    let is_single_group = app.selected_is_single_group();
    let can_group = !is_single_group && app.bridge.selection.selected_nodes.len() >= 2;
    let can_ungroup = is_single_group || app.selected_has_group();
    let show_group_btn = has_sel && (can_group || can_ungroup);
    egui::TopBottomPanel::bottom("phone_action_dock")
        .frame(
            Frame::new()
                .fill(bar_bg)
                .stroke(Stroke::new(1.0_f32, bar_border))
                .inner_margin(Margin {
                    left: 6,
                    right: 6,
                    top: 5,
                    bottom: 14,
                }),
        )
        .show(ctx, |ui| {
            let btn_count = if show_group_btn { 6.0_f32 } else { 5.0_f32 };
            let gap = if show_group_btn { 4.0_f32 } else { 5.0_f32 };
            ui.spacing_mut().item_spacing.x = gap;
            let bw = ((ui.available_width() - gap * (btn_count - 1.0)) / btn_count)
                .floor()
                .max(44.0);
            let bh = 32.0_f32;
            let font_sz = if show_group_btn { 10.2 } else { 11.5 };
            let dock_btn = |ui: &mut egui::Ui, label: &str, active: bool, danger: bool| -> egui::Response {
                let (fill, border, txt) = if danger {
                    (Color32::from_rgb(220, 38, 38), Color32::from_rgb(153, 27, 27), Color32::WHITE)
                } else if active {
                    (Color32::from_rgb(37, 99, 235), Color32::from_rgb(29, 78, 216), Color32::WHITE)
                } else if dark {
                    (Color32::from_rgb(51, 58, 74), Color32::from_rgb(100, 116, 139), Color32::from_rgb(241, 245, 249))
                } else {
                    (Color32::WHITE, Color32::from_rgb(148, 163, 184), Color32::from_rgb(15, 23, 42))
                };
                ui.add_sized(
                    [bw, bh],
                    egui::Button::new(RichText::new(label).size(font_sz).strong().color(txt))
                        .fill(fill)
                        .stroke(Stroke::new(1.1_f32, border))
                        .corner_radius(6.0),
                )
            };

            ui.horizontal(|ui| {
                if dock_btn(ui, "Symbols", app.show_palette, false).clicked() {
                    app.show_palette = !app.show_palette;
                    if app.show_palette {
                        app.show_inspector = false;
                    }
                }
                let pan_lbl = if app.hand_pan_mode { "Pan" } else { "Select" };
                if dock_btn(ui, pan_lbl, app.hand_pan_mode, false).clicked() {
                    app.hand_pan_mode = !app.hand_pan_mode;
                }
                if has_sel {
                    if show_group_btn {
                        if can_group {
                            if ui
                                .add_sized(
                                    [bw, bh],
                                    egui::Button::new(
                                        RichText::new("Group")
                                            .size(font_sz)
                                            .strong()
                                            .color(Color32::WHITE),
                                    )
                                    .fill(Color32::from_rgb(15, 118, 110))
                                    .stroke(Stroke::new(1.1_f32, Color32::from_rgb(13, 148, 136)))
                                    .corner_radius(6.0),
                                )
                                .clicked()
                            {
                                app.group_selected_nodes();
                            }
                        } else if ui
                            .add_sized(
                                [bw, bh],
                                egui::Button::new(
                                    RichText::new("Ungrp")
                                        .size(font_sz)
                                        .strong()
                                        .color(Color32::WHITE),
                                )
                                .fill(Color32::from_rgb(217, 119, 6))
                                .stroke(Stroke::new(1.1_f32, Color32::from_rgb(180, 83, 9)))
                                .corner_radius(6.0),
                            )
                            .clicked()
                        {
                            app.ungroup_selected_nodes();
                        }
                    }
                    if dock_btn(ui, "Dup", false, false).clicked() {
                        app.duplicate_selection();
                    }
                    if dock_btn(ui, "Del", false, true).clicked() {
                        app.delete_selection();
                    }
                } else {
                    if dock_btn(ui, "Zoom -", false, false).clicked() {
                        app.zoom_step(0.82);
                    }
                    if dock_btn(ui, "Zoom +", false, false).clicked() {
                        app.zoom_step(1.22);
                    }
                }
                if dock_btn(ui, "Style", app.show_inspector, false).clicked() {
                    app.show_inspector = !app.show_inspector;
                    if app.show_inspector {
                        app.show_palette = false;
                    }
                }
            });
        });
}

fn render_rename_page_modal(app: &mut BohatDrawApp, ctx: &egui::Context) {
    if let Some((rpid, mut draft_name)) = app.renaming_page.clone() {
        let mut done = false;
        let mut cancel = false;
        egui::Window::new("Rename Page")
            .collapsible(false)
            .resizable(false)
            .anchor(Align2::CENTER_CENTER, [0.0, 0.0])
            .show(ctx, |ui| {
                ui.set_min_width(240.0);
                let ed = ui.add(
                    egui::TextEdit::singleline(&mut draft_name)
                        .desired_width(230.0)
                        .hint_text("Page name..."),
                );
                if ed.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter)) {
                    done = true;
                }
                ui.add_space(6.0);
                ui.horizontal(|ui| {
                    if ui
                        .add(
                            egui::Button::new(RichText::new("Save").strong().color(Color32::WHITE))
                                .fill(Color32::from_rgb(37, 99, 235))
                                .corner_radius(5.0),
                        )
                        .clicked()
                    {
                        done = true;
                    }
                    if ui.button("Cancel").clicked() {
                        cancel = true;
                    }
                });
            });
        if done {
            let clean = draft_name.trim();
            if !clean.is_empty() {
                app.bridge.document.rename_page(rpid, clean.to_string());
                if let Some(page) = app.bridge.document.pages_mut().iter_mut().find(|p| p.id == rpid) {
                    if page.kind == rustflow_core::PageKind::Document {
                        page.doc.title = clean.to_string();
                    }
                }
                app.mark_dirty();
                app.broadcast_scene_snapshot();
            }
            app.renaming_page = None;
        } else if cancel {
            app.renaming_page = None;
        } else {
            app.renaming_page = Some((rpid, draft_name));
        }
    }
}

pub fn render_bottom_bar(app: &mut BohatDrawApp, ctx: &egui::Context) {
    render_rename_page_modal(app, ctx);
    let screen_w = ctx.screen_rect().width();
    let is_phone = screen_w <= 640.0;
    if is_phone && app.bridge.document.pages().len() <= 1 {
        return;
    }
    egui::TopBottomPanel::bottom("platinum_bottom")
        .frame(
            Frame::new()
                .fill(match app.theme_mode {
                    ThemeMode::Dark => Color32::from_rgb(28, 31, 40),
                    _ => Color32::from_rgb(220, 220, 224),
                })
                .stroke(Stroke::new(1.0_f32, Color32::from_rgb(124, 124, 136)))
                .inner_margin(if is_phone {
                    Margin {
                        left: 6,
                        right: 6,
                        top: 5,
                        bottom: 18,
                    }
                } else {
                    Margin::symmetric(8, 3)
                }),
        )
        .show(ctx, |ui| {
            ui.horizontal(|ui| {
                let active_id = app.bridge.document.active_page_id();
                let pages: Vec<(u64, String, rustflow_core::PageKind)> = app
                    .bridge
                    .document
                    .pages()
                    .iter()
                    .map(|p| (p.id, p.name.clone(), p.kind))
                    .collect();
                for (pid, pname, pkind) in pages {
                    let selected = pid == active_id;
                    let is_doc = pkind == rustflow_core::PageKind::Document;
                    let tab_label = if is_doc {
                        format!("[Doc] {pname}")
                    } else {
                        pname.clone()
                    };
                    let resp = if is_phone {
                        ui.add_sized(
                            [if is_doc { 82.0 } else { 68.0 }, 24.0],
                            egui::Button::new(
                                RichText::new(&tab_label).size(11.0).color(if selected {
                                    Color32::WHITE
                                } else {
                                    Color32::from_rgb(20, 24, 36)
                                }),
                            )
                            .fill(if selected {
                                if is_doc {
                                    Color32::from_rgb(0, 82, 204)
                                } else {
                                    Color32::from_rgb(0, 0, 128)
                                }
                            } else {
                                Color32::from_rgb(238, 239, 244)
                            }),
                        )
                    } else {
                        ui.selectable_label(selected, &tab_label)
                    };
                    if resp.double_clicked() {
                        app.renaming_page = Some((pid, pname.clone()));
                    } else if resp.clicked() && !selected {
                        app.bridge.switch_page(pid);
                    }
                    let page_count = app.bridge.document.pages().len();
                    resp.context_menu(|ui| {
                        if ui.button("Rename Page...").clicked() {
                            app.renaming_page = Some((pid, pname.clone()));
                            ui.close_menu();
                        }
                        if ui.button("Duplicate Page").clicked() {
                            app.bridge.sync_active_page_to_document();
                            let cloned_scene = app
                                .bridge
                                .document
                                .pages()
                                .iter()
                                .find(|p| p.id == pid)
                                .map(|p| p.scene.clone());
                            if let Some(sc) = cloned_scene {
                                let new_id = app.bridge.add_page(format!("{pname} Copy"));
                                app.bridge.switch_page(new_id);
                                app.bridge.scene = sc;
                                app.bridge.sync_active_page_to_document();
                                app.mark_dirty();
                            }
                            ui.close_menu();
                        }
                        if page_count > 1 && ui.button("Delete Page").clicked() {
                            app.bridge.sync_active_page_to_document();
                            if app.bridge.document.remove_page(pid) {
                                app.bridge.load_active_page_from_document();
                                app.mark_dirty();
                            }
                            ui.close_menu();
                        }
                    });
                }
                if crate::theme::page_add_icon_button(ui, false, "New Diagram Page") {
                    let next_num = app.bridge.document.pages().len() + 1;
                    app.bridge.add_page(format!("Page-{next_num}"));
                    app.mark_dirty();
                    app.broadcast_scene_snapshot();
                }
                if crate::theme::page_add_icon_button(ui, true, "New Document Page") {
                    let next_num = app.bridge.document.pages().len() + 1;
                    app.bridge.add_doc_page(format!("Doc-{next_num}"));
                    app.mark_dirty();
                    app.broadcast_scene_snapshot();
                }

                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    let sel_count = app.bridge.selection.selected_nodes.len()
                        + app.bridge.selection.selected_edges.len();
                    if is_phone {
                        ui.label(
                            RichText::new(format!(
                                "{:.0}% | {}n {}e",
                                app.bridge.viewport.zoom * 100.0,
                                app.bridge.scene.nodes().len(),
                                app.bridge.scene.edges().len()
                            ))
                            .monospace()
                            .size(10.0),
                        );
                    } else {
                        ui.label(
                            RichText::new(format!(
                                "FPS: {:.0} | Zoom: {:.0}% | Selected: {} | Nodes: {} | Edges: {}",
                                app.fps,
                                app.bridge.viewport.zoom * 100.0,
                                sel_count,
                                app.bridge.scene.nodes().len(),
                                app.bridge.scene.edges().len()
                            ))
                            .monospace()
                            .size(10.5),
                        );
                        ui.separator();
                        ui.label(RichText::new(&app.status_message).size(10.5).weak());
                    }
                });
            });
        });
}

fn modern_mobile_icon_btn(
    ui: &mut egui::Ui,
    icon: ToolIcon,
    tooltip: &str,
    enabled: bool,
    dark: bool,
) -> egui::Response {
    let (rect, resp) = ui.allocate_exact_size(
        Vec2::splat(26.0),
        if enabled { egui::Sense::click() } else { egui::Sense::hover() },
    );
    let bg = if !enabled {
        if dark {
            Color32::from_rgb(38, 43, 56)
        } else {
            Color32::from_rgb(241, 245, 249)
        }
    } else if resp.hovered() {
        if dark {
            Color32::from_rgb(63, 72, 92)
        } else {
            Color32::from_rgb(239, 246, 255)
        }
    } else if dark {
        Color32::from_rgb(51, 58, 74)
    } else {
        Color32::WHITE
    };
    let border = if !enabled {
        if dark {
            Color32::from_rgb(64, 72, 90)
        } else {
            Color32::from_rgb(203, 213, 225)
        }
    } else if resp.hovered() {
        Color32::from_rgb(59, 130, 246)
    } else if dark {
        Color32::from_rgb(100, 116, 139)
    } else {
        Color32::from_rgb(148, 163, 184)
    };
    let fg = if !enabled {
        if dark {
            Color32::from_rgb(100, 116, 139)
        } else {
            Color32::from_rgb(148, 163, 184)
        }
    } else if dark {
        Color32::from_rgb(241, 245, 249)
    } else {
        Color32::from_rgb(15, 23, 42)
    };
    let painter = ui.painter();
    painter.rect_filled(rect, 5.0, bg);
    painter.rect_stroke(rect, 5.0, Stroke::new(1.2_f32, border), egui::StrokeKind::Inside);

    let r = rect.shrink(6.5);
    let p = |fx: f32, fy: f32| egui::pos2(r.min.x + r.width() * fx, r.min.y + r.height() * fy);
    let st = Stroke::new(1.6_f32, fg);
    match icon {
        ToolIcon::Undo => {
            painter.line_segment([p(0.18, 0.44), p(0.84, 0.44)], st);
            painter.line_segment([p(0.18, 0.44), p(0.42, 0.20)], st);
            painter.line_segment([p(0.18, 0.44), p(0.42, 0.68)], st);
            painter.line_segment([p(0.84, 0.44), p(0.84, 0.78)], st);
            painter.line_segment([p(0.56, 0.78), p(0.84, 0.78)], st);
        }
        ToolIcon::Redo => {
            painter.line_segment([p(0.16, 0.44), p(0.82, 0.44)], st);
            painter.line_segment([p(0.82, 0.44), p(0.58, 0.20)], st);
            painter.line_segment([p(0.82, 0.44), p(0.58, 0.68)], st);
            painter.line_segment([p(0.16, 0.44), p(0.16, 0.78)], st);
            painter.line_segment([p(0.16, 0.78), p(0.44, 0.78)], st);
        }
        ToolIcon::FitView => {
            // Crisp corner-bracket frame icon
            painter.line_segment([p(0.08, 0.34), p(0.08, 0.08)], st);
            painter.line_segment([p(0.08, 0.08), p(0.34, 0.08)], st);
            painter.line_segment([p(0.66, 0.08), p(0.92, 0.08)], st);
            painter.line_segment([p(0.92, 0.08), p(0.92, 0.34)], st);
            painter.line_segment([p(0.08, 0.66), p(0.08, 0.92)], st);
            painter.line_segment([p(0.08, 0.92), p(0.34, 0.92)], st);
            painter.line_segment([p(0.66, 0.92), p(0.92, 0.92)], st);
            painter.line_segment([p(0.92, 0.92), p(0.92, 0.66)], st);
        }
        _ => {}
    }
    resp.on_hover_text(tooltip)
}

#[derive(Clone, Copy)]
enum MobileMenuIcon {
    NewDoc,
    Layout,
    Folder,
    Code,
    Save,
    Checker,
    Image,
    GifDoc,
    Bezier,
    Cloud,
    Copy,
    Trash,
    Grid,
    Pages,
    Plus,
    Link,
    Search,
    Help,
    Shield,
    Theme,
}

fn draw_mobile_menu_icon(
    painter: &egui::Painter,
    r: egui::Rect,
    kind: MobileMenuIcon,
    color: Color32,
) {
    let s = Stroke::new(1.35_f32, color);
    let c = r.center();
    let w = r.width();
    let h = r.height();
    let p = |fx: f32, fy: f32| egui::pos2(r.min.x + w * fx, r.min.y + h * fy);
    match kind {
        MobileMenuIcon::NewDoc => {
            let doc = egui::Rect::from_min_max(p(0.18, 0.10), p(0.76, 0.88));
            painter.rect_stroke(doc, 2.0, s, egui::StrokeKind::Inside);
            painter.line_segment([p(0.55, 0.10), p(0.76, 0.30)], s);
            painter.line_segment([p(0.68, 0.68), p(0.92, 0.68)], s);
            painter.line_segment([p(0.80, 0.56), p(0.80, 0.80)], s);
        }
        MobileMenuIcon::Layout => {
            let box_r = egui::Rect::from_min_max(p(0.12, 0.14), p(0.88, 0.86));
            painter.rect_stroke(box_r, 2.0, s, egui::StrokeKind::Inside);
            painter.line_segment([p(0.12, 0.38), p(0.88, 0.38)], s);
            painter.line_segment([p(0.42, 0.38), p(0.42, 0.86)], s);
        }
        MobileMenuIcon::Folder => {
            let pts = vec![
                p(0.12, 0.24),
                p(0.42, 0.24),
                p(0.52, 0.34),
                p(0.88, 0.34),
                p(0.88, 0.82),
                p(0.12, 0.82),
                p(0.12, 0.24),
            ];
            painter.add(egui::Shape::line(pts, s));
        }
        MobileMenuIcon::Code => {
            painter.line_segment([p(0.38, 0.28), p(0.16, 0.50)], s);
            painter.line_segment([p(0.16, 0.50), p(0.38, 0.72)], s);
            painter.line_segment([p(0.62, 0.28), p(0.84, 0.50)], s);
            painter.line_segment([p(0.84, 0.50), p(0.62, 0.72)], s);
        }
        MobileMenuIcon::Save => {
            let outer = egui::Rect::from_min_max(p(0.14, 0.14), p(0.86, 0.86));
            painter.rect_stroke(outer, 2.0, s, egui::StrokeKind::Inside);
            let top = egui::Rect::from_min_max(p(0.30, 0.14), p(0.68, 0.42));
            painter.rect_stroke(top, 1.0, s, egui::StrokeKind::Inside);
            let bot = egui::Rect::from_min_max(p(0.28, 0.58), p(0.72, 0.86));
            painter.rect_stroke(bot, 1.0, s, egui::StrokeKind::Inside);
        }
        MobileMenuIcon::Checker => {
            let outer = egui::Rect::from_min_max(p(0.12, 0.12), p(0.88, 0.88));
            painter.rect_stroke(outer, 2.0, Stroke::new(1.0_f32, color), egui::StrokeKind::Inside);
            let cell = outer.width() / 3.0;
            let light = Color32::from_rgba_unmultiplied(color.r(), color.g(), color.b(), 95);
            for row in 0..3 {
                for col in 0..3 {
                    if (row + col) % 2 == 0 {
                        let cr = egui::Rect::from_min_size(
                            egui::pos2(outer.min.x + col as f32 * cell, outer.min.y + row as f32 * cell),
                            egui::vec2(cell, cell),
                        );
                        painter.rect_filled(cr, 0.0, light);
                    }
                }
            }
        }
        MobileMenuIcon::Image => {
            let outer = egui::Rect::from_min_max(p(0.12, 0.16), p(0.88, 0.84));
            painter.rect_stroke(outer, 2.0, s, egui::StrokeKind::Inside);
            painter.circle_filled(p(0.34, 0.36), 1.6, color);
            let mtn = vec![p(0.18, 0.78), p(0.46, 0.50), p(0.64, 0.66), p(0.76, 0.54), p(0.84, 0.78)];
            painter.add(egui::Shape::line(mtn, s));
        }
        MobileMenuIcon::GifDoc => {
            let doc = egui::Rect::from_min_max(p(0.18, 0.10), p(0.82, 0.90));
            painter.rect_stroke(doc, 2.0, s, egui::StrokeKind::Inside);
            let tri = vec![p(0.42, 0.36), p(0.66, 0.52), p(0.42, 0.68), p(0.42, 0.36)];
            painter.add(egui::Shape::line(tri, s));
        }
        MobileMenuIcon::Bezier => {
            painter.line_segment([p(0.20, 0.24), p(0.80, 0.24)], s);
            painter.circle_stroke(p(0.50, 0.24), 2.0, s);
            let arc = vec![p(0.22, 0.76), p(0.28, 0.42), p(0.50, 0.28), p(0.72, 0.42), p(0.78, 0.76)];
            painter.add(egui::Shape::line(arc, s));
            painter.rect_stroke(egui::Rect::from_center_size(p(0.22, 0.78), egui::vec2(4.0, 4.0)), 0.5, s, egui::StrokeKind::Inside);
            painter.rect_stroke(egui::Rect::from_center_size(p(0.78, 0.78), egui::vec2(4.0, 4.0)), 0.5, s, egui::StrokeKind::Inside);
        }
        MobileMenuIcon::Cloud => {
            let pts = vec![
                p(0.26, 0.76),
                p(0.76, 0.76),
                p(0.88, 0.68),
                p(0.88, 0.54),
                p(0.76, 0.44),
                p(0.68, 0.44),
                p(0.58, 0.26),
                p(0.38, 0.26),
                p(0.28, 0.44),
                p(0.16, 0.50),
                p(0.14, 0.66),
                p(0.26, 0.76),
            ];
            painter.add(egui::Shape::line(pts, s));
        }
        MobileMenuIcon::Copy => {
            let r1 = egui::Rect::from_min_max(p(0.14, 0.14), p(0.66, 0.68));
            let r2 = egui::Rect::from_min_max(p(0.34, 0.32), p(0.86, 0.86));
            painter.rect_stroke(r1, 2.0, s, egui::StrokeKind::Inside);
            painter.rect_stroke(r2, 2.0, s, egui::StrokeKind::Inside);
        }
        MobileMenuIcon::Trash => {
            painter.line_segment([p(0.16, 0.26), p(0.84, 0.26)], s);
            painter.line_segment([p(0.38, 0.14), p(0.62, 0.14)], s);
            let bin = egui::Rect::from_min_max(p(0.24, 0.26), p(0.76, 0.86));
            painter.rect_stroke(bin, 1.5, s, egui::StrokeKind::Inside);
            painter.line_segment([p(0.42, 0.40), p(0.42, 0.74)], s);
            painter.line_segment([p(0.58, 0.40), p(0.58, 0.74)], s);
        }
        MobileMenuIcon::Grid => {
            for t in [0.24, 0.50, 0.76] {
                for u in [0.24, 0.50, 0.76] {
                    painter.circle_filled(p(t, u), 1.3, color);
                }
            }
        }
        MobileMenuIcon::Pages => {
            let r1 = egui::Rect::from_min_max(p(0.14, 0.22), p(0.72, 0.84));
            painter.rect_stroke(r1, 2.0, s, egui::StrokeKind::Inside);
            painter.line_segment([p(0.32, 0.14), p(0.84, 0.14)], s);
            painter.line_segment([p(0.84, 0.14), p(0.84, 0.70)], s);
        }
        MobileMenuIcon::Plus => {
            painter.line_segment([p(0.50, 0.18), p(0.50, 0.82)], s);
            painter.line_segment([p(0.18, 0.50), p(0.82, 0.50)], s);
        }
        MobileMenuIcon::Link => {
            painter.rect_stroke(egui::Rect::from_min_max(p(0.12, 0.34), p(0.54, 0.66)), 4.0, s, egui::StrokeKind::Inside);
            painter.rect_stroke(egui::Rect::from_min_max(p(0.46, 0.34), p(0.88, 0.66)), 4.0, s, egui::StrokeKind::Inside);
        }
        MobileMenuIcon::Search => {
            painter.circle_stroke(p(0.44, 0.44), w * 0.26, s);
            painter.line_segment([p(0.64, 0.64), p(0.86, 0.86)], s);
        }
        MobileMenuIcon::Help => {
            painter.circle_stroke(c, w * 0.38, s);
            painter.text(c, egui::Align2::CENTER_CENTER, "?", egui::FontId::proportional(11.0), color);
        }
        MobileMenuIcon::Shield => {
            let pts = vec![p(0.50, 0.12), p(0.84, 0.24), p(0.80, 0.62), p(0.50, 0.88), p(0.20, 0.62), p(0.16, 0.24), p(0.50, 0.12)];
            painter.add(egui::Shape::line(pts, s));
        }
        MobileMenuIcon::Theme => {
            painter.circle_stroke(c, w * 0.26, s);
            for i in 0..8 {
                let a = i as f32 * std::f32::consts::FRAC_PI_4;
                painter.line_segment(
                    [
                        egui::pos2(c.x + a.cos() * w * 0.34, c.y + a.sin() * w * 0.34),
                        egui::pos2(c.x + a.cos() * w * 0.44, c.y + a.sin() * w * 0.44),
                    ],
                    s,
                );
            }
        }
    }
}

