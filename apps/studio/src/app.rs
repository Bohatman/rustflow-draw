use crate::canvas::render_canvas;
use crate::collab::CollabClient;
use crate::inventory::{InventoryEvent, InventoryState};
use crate::panels::{
    render_bottom_bar, render_collab_and_duel_modals, render_confluence_doc_view,
    render_extra_modals, render_inspector_panel, render_inventory_modals, render_menu_and_toolbar,
    render_palette_panel, render_presentation_hud, render_story_panel,
};
use crate::platform;
use crate::theme::{apply_theme, canvas_clear_rgba, desktop_bg_color, draw_platinum_titlebar, platinum_window_frame};
use egui::{Color32, Margin, Pos2};
use rustflow_collab_protocol::{AdminAppConfig, AdminGlobalSymbol, ClientMsg, ServerMsg};
use rustflow_core::{
    build_dogfood_architecture_scene, ColorRgba, Edge, EdgeAnimation, EdgeArrowStyle, EdgeId,
    EdgeKind, Node, NodeId, Point, PortId, Rect, SceneGraph, ShapeKind, SymbolIcon, SymbolLayer,
    ThemeMode,
};
use rustflow_io_formats::{
    compute_export_dimensions, compute_fit_viewport, export_animated_gif_bytes_with_camera,
    export_animated_svg_with_bg, export_document_serde_json, export_drawio_xml,
    export_mermaid_flowchart, export_png_bytes_with_camera, export_scene_serde_json,
    import_document_serde_json, import_drawio_xml, import_mermaid_flowchart,
    import_scene_serde_json,
};
use rustflow_renderer::{ExportBgStyle, HeadlessFramebuffer};
use rustflow_ui_bridge::{EngineBridge, StencilCategory};
use std::cell::RefCell;
use std::collections::HashMap;
use std::rc::Rc;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum StudioInspectorTab {
    Style,
    Text,
    Arrange,
    Layers,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PaletteTab {
    Symbols,
    Templates,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PaletteViewMode {
    IconOnly,
    IconAndName,
    NameList,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ResizeHandle {
    NW,
    N,
    NE,
    E,
    SE,
    S,
    SW,
    W,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CanvasBgStyle {
    Dots,
    Grid,
    Crosshair,
    Isometric,
    None,
}

#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
pub struct CustomStencil {
    #[serde(default = "default_custom_stencil_id")]
    pub id: String,
    pub label: String,
    pub width: f32,
    pub height: f32,
    pub shape: ShapeKind,
    #[serde(default)]
    pub layers: Vec<SymbolLayer>,
    #[serde(default)]
    pub image_b64: Option<String>,
    #[serde(default)]
    pub depth_25d: f32,
    #[serde(default)]
    pub height_3d: f32,
    #[serde(default)]
    pub updated_at: u64,
    #[serde(default)]
    pub deleted: bool,
}

fn default_custom_stencil_id() -> String {
    platform::generate_unique_room_id()
}

impl CustomStencil {
    pub fn image_bytes(&self) -> Option<Vec<u8>> {
        use base64::Engine;
        let b64 = self.image_b64.as_deref()?;
        if b64.len() > 4 * 1024 * 1024 {
            return None;
        }
        base64::engine::general_purpose::STANDARD.decode(b64).ok()
    }
}

#[derive(Debug, Clone)]
pub struct DragStencilPayload {
    pub label: String,
    pub width: f32,
    pub height: f32,
    pub shape: ShapeKind,
    pub icon: Option<SymbolIcon>,
    pub layers: Vec<SymbolLayer>,
    pub image_data: Option<Vec<u8>>,
    pub depth_25d: f32,
    pub height_3d: f32,
    pub fill: Option<ColorRgba>,
    pub stroke: Option<ColorRgba>,
}

#[derive(Clone, Copy, Debug)]
pub struct SymmetryGuide {
    /// true = horizontal mirror across a vertical axis (X = axis_coord),
    /// false = vertical mirror across a horizontal axis (Y = axis_coord).
    pub is_vertical_axis: bool,
    pub axis_coord: f32,
    pub cross_coord: f32,
    pub distance: f32,
    pub axis_ref_cross: f32,
}

#[derive(Debug, Clone)]
pub struct LinkedFlowPacket {
    pub edge_id: EdgeId,
    pub progress: f32,
    pub speed: f32,
    pub color: ColorRgba,
    pub radius: f32,
    pub delay: f32,
}

#[derive(Debug, Clone, Default)]
pub struct LinkedFlowState {
    pub packets: Vec<LinkedFlowPacket>,
    pub counters: HashMap<NodeId, u32>,
    pub rr_cursor: HashMap<NodeId, usize>,
    pub last_free_cycles: HashMap<(EdgeId, u32), i64>,
    pub recent_hits: Vec<(NodeId, EdgeId, rustflow_core::NodeHitEffect, ColorRgba, f32)>,
    pub last_time: Option<f64>,
}

impl LinkedFlowState {
    pub fn clear(&mut self) {
        self.packets.clear();
        self.counters.clear();
        self.rr_cursor.clear();
        self.last_free_cycles.clear();
        self.recent_hits.clear();
        self.last_time = None;
    }
}

#[derive(Debug, Clone, Copy, Default)]
pub struct NodeLoadState {
    pub incoming_tps: f32,
    #[allow(dead_code)]
    pub handled_tps: f32,
    pub redirected_tps: f32,
    pub effective_capacity: f32,
    pub unit: rustflow_core::FlowUnit,
    pub overloaded: bool,
    pub warning: bool,
    pub speed_multiplier: f32,
    pub base_latency_ms: f32,
    pub effective_latency_ms: f32,
    pub e2e_latency_ms: f32,
    pub on_critical_path: bool,
}

#[derive(Debug, Clone, Copy, Default)]
pub struct EdgeLoadState {
    pub tps: f32,
    pub unit: rustflow_core::FlowUnit,
    pub is_redirect: bool,
    pub overloaded: bool,
    pub speed_multiplier: f32,
    pub latency_ms: f32,
    pub on_critical_path: bool,
}

#[derive(Debug, Clone, Default)]
pub struct CapacitySimState {
    pub nodes: HashMap<NodeId, NodeLoadState>,
    pub edges: HashMap<EdgeId, EdgeLoadState>,
    pub has_latency: bool,
    pub max_e2e_ms: f32,
    pub critical_hops: usize,
    pub critical_nodes: std::collections::HashSet<NodeId>,
    pub critical_edges: std::collections::HashSet<EdgeId>,
    pub highlight_critical_path: bool,
}

pub struct BohatDrawApp {
    pub bridge: EngineBridge,
    pub theme_mode: ThemeMode,
    pub show_grid: bool,
    pub bg_style: CanvasBgStyle,
    pub export_transparent: bool,
    pub snap_to_grid: bool,
    pub show_minimap: bool,
    pub show_palette: bool,
    pub show_inspector: bool,
    pub embed_mode: bool,
    pub hand_pan_mode: bool,
    pub layout_initialized: bool,
    pub last_was_narrow: bool,
    pub inspector_tab: StudioInspectorTab,
    pub palette_search: String,
    pub palette_selected_cats: Vec<StencilCategory>,
    pub palette_cat_dropdown_open: bool,
    pub palette_cat_filter: String,
    pub palette_subgroup: Option<String>,
    pub palette_view_mode: PaletteViewMode,
    pub panning: bool,
    pub camera_3d: rustflow_core::Camera3D,
    pub orbiting_3d: bool,
    pub dragging_z_node: Option<(NodeId, f32, f32)>,
    pub rmb_press_origin: Option<Pos2>,
    pub rmb_panning: bool,
    pub suppress_context_menu: bool,
    pub dragging_minimap: bool,
    pub dragging_nodes: bool,
    pub drag_origin_world: Point,
    pub drag_start_positions: Vec<(NodeId, Point)>,
    pub active_guides: Vec<(bool, f32, bool)>,
    pub active_symmetry_guides: Vec<SymmetryGuide>,
    pub resizing_node: Option<(NodeId, ResizeHandle, Rect)>,
    pub connecting_from: Option<(NodeId, PortId)>,
    pub tap_connecting: bool,
    pub dragging_waypoint: Option<(EdgeId, usize)>,
    pub dragging_edge_end: Option<(EdgeId, bool)>,
    pub marquee_screen: Option<(Pos2, Pos2)>,
    pub long_press_start: Option<(f64, Pos2, Option<NodeId>)>,
    pub long_press_fired: bool,
    pub editing_node: Option<NodeId>,
    pub editing_focus_body: bool,
    pub editing_needs_focus: bool,
    pub editing_snapshot: Option<(String, String)>,
    pub editing_edge: Option<EdgeId>,
    pub editing_edge_needs_focus: bool,
    pub editing_edge_snapshot: Option<String>,
    pub drawing_pad_node: Option<NodeId>,
    pub sketch_pad_fullscreen: bool,
    pub studio_fullscreen: bool,
    pub story_panel_open: bool,
    pub presenting: bool,
    pub active_story_step: usize,
    pub story_cam_target: Option<(Point, f32)>,
    pub story_autoplay: bool,
    pub story_autoplay_elapsed: f64,
    pub sketch_pen_style: rustflow_core::PenStyle,
    pub sketch_pen_color: ColorRgba,
    pub sketch_pen_width: f32,
    pub sketch_eraser_mode: bool,
    pub sketch_pressure_enabled: bool,
    pub active_sketch_stroke: Option<Vec<[f32; 2]>>,
    pub active_sketch_pressures: Option<Vec<f32>>,
    pub active_sketch_last_pt_time: f64,
    pub last_sketch_live_sent_at: f64,
    pub sketch_eraser_snapshot_pushed: bool,
    pub default_edge_kind: EdgeKind,
    pub default_edge_arrow: EdgeArrowStyle,
    pub default_edge_anim: u8,
    pub linked_flow: LinkedFlowState,
    pub capacity_sim: CapacitySimState,
    pub is_dirty: bool,
    pub last_edit_at: f64,
    pub last_zoom_at: f64,
    pub last_local_autosave_at: f64,
    pub last_drive_autosave_at: f64,
    pub autosave_to_drive: bool,
    pub recovered_draft: Option<String>,
    pub pending_fit_view: bool,
    pub splash_hidden: bool,
    pub show_mermaid_modal: bool,
    pub mermaid_text: String,
    pub mermaid_error: Option<String>,
    pub renaming_page: Option<(u64, String)>,
    pub undo_stack: Vec<SceneGraph>,
    pub redo_stack: Vec<SceneGraph>,
    pub clipboard_nodes: Vec<Node>,
    pub clipboard_edges: Vec<Edge>,
    pub collab: CollabClient,
    pub inventory: InventoryState,
    pub admin_config: AdminAppConfig,
    pub admin_config_fetched: bool,
    pub admin_global_textures: HashMap<String, egui::TextureHandle>,
    pub show_collab_modal: bool,
    pub show_ai_modal: bool,
    pub ai_key_label: String,
    pub ai_tokens: Vec<crate::inventory::AiTokenInfo>,
    pub ai_last_created_token: Option<String>,
    pub ai_tokens_loaded: bool,
    pub palette_tab: PaletteTab,
    pub template_category: crate::templates::TemplateCategory,
    pub template_search: String,
    pub selected_template_id: String,
    pub selected_variant_id: String,
    pub template_config: crate::templates::TemplateConfig,
    pub show_template_preview: bool,
    pub show_cmd_palette: bool,
    pub cmd_query: String,
    pub show_shortcuts: bool,
    pub show_guide_tour: bool,
    pub guide_tour_step: usize,
    pub show_welcome: bool,
    pub welcome_doc_name: String,
    pub show_symbol_studio: bool,
    pub sym_editing_id: Option<String>,
    pub sym_editing_node_id: Option<NodeId>,
    pub sym_preview_dim: u8,
    pub sym_name: String,
    pub sym_w: f32,
    pub sym_h: f32,
    pub sym_depth_25d: f32,
    pub sym_height_3d: f32,
    pub sym_fill: Color32,
    pub sym_stroke: Color32,
    pub sym_shape_idx: usize,
    pub sym_layers: Vec<SymbolLayer>,
    pub sym_selected_layer: Option<usize>,
    pub sym_image_bytes: Option<Vec<u8>>,
    pub sym_image_tex: Option<egui::TextureHandle>,
    pub dragging_stencil: Option<DragStencilPayload>,
    pub dragging_layer_id: Option<NodeId>,
    pub custom_stencils: Vec<CustomStencil>,
    pub custom_symbols_drive_dirty: bool,
    pub custom_symbols_last_changed_at: f64,
    pub custom_stencil_textures: HashMap<String, egui::TextureHandle>,
    pub image_textures: HashMap<NodeId, egui::TextureHandle>,
    pub image_texture_hashes: HashMap<NodeId, u64>,
    pub bg_tile_tex: Option<(CanvasBgStyle, ThemeMode, egui::TextureHandle)>,
    pub glyph_cache: HashMap<(char, u16, Color32), (std::sync::Arc<egui::Galley>, f32)>,
    pub edge_path_cache: HashMap<EdgeId, (u64, std::sync::Arc<Vec<Point>>, Rect)>,
    pub scratch_screen_pts: Vec<Pos2>,
    pub anim_time: f32,
    pub festival: crate::festival::FestivalEffectState,
    #[cfg(not(target_arch = "wasm32"))]
    pub frame_pacing_anchor: Option<std::time::Instant>,
    pub palette_cache_key: (String, u16, String),
    pub palette_cache: Vec<rustflow_ui_bridge::StencilItem>,
    pub pending_image_upload: Rc<RefCell<Option<(Option<NodeId>, String, Vec<u8>)>>>,
    pub pending_symbol_image_upload: Rc<RefCell<Option<(Option<NodeId>, String, Vec<u8>)>>>,
    pub pending_file_open: Rc<RefCell<Option<(String, String)>>>,
    pub collab_room_input: String,
    pub collab_ws_url: String,
    pub status_message: String,
    pub toast: Option<(String, f64)>,
    pub fps: f32,
    pub last_time: f64,
    pub target_zoom: Option<(f32, f32, f32)>,
    last_cursor_sent: f64,
    theme_applied: bool,
}

const MAX_IMAGE_BYTES: usize = 16 * 1024 * 1024;
pub const SYMBOL_IMAGE_MAX_SIDE: u32 = 512;
pub const NODE_IMAGE_MAX_SIDE: u32 = 1600;
pub const SYMBOL_IMAGE_TARGET_BYTES: usize = 300 * 1024;
pub const MAX_CUSTOM_SYMBOLS_JSON_BYTES: usize = 3_500_000;
pub const TOMBSTONE_TTL_MS: u64 = 30 * 24 * 60 * 60 * 1000;
const MAX_COLLAB_SNAPSHOT_BYTES: usize = 1_800_000;
const CUSTOM_SYMBOLS_DRIVE_DEBOUNCE_SECS: f64 = 2.0;

pub fn parse_hex_color32(hex: &str) -> Option<Color32> {
    let raw = hex.trim().strip_prefix('#').unwrap_or(hex.trim());
    match raw.len() {
        6 => {
            let r = u8::from_str_radix(&raw[0..2], 16).ok()?;
            let g = u8::from_str_radix(&raw[2..4], 16).ok()?;
            let b = u8::from_str_radix(&raw[4..6], 16).ok()?;
            Some(Color32::from_rgb(r, g, b))
        }
        8 => {
            let r = u8::from_str_radix(&raw[0..2], 16).ok()?;
            let g = u8::from_str_radix(&raw[2..4], 16).ok()?;
            let b = u8::from_str_radix(&raw[4..6], 16).ok()?;
            let a = u8::from_str_radix(&raw[6..8], 16).ok()?;
            Some(Color32::from_rgba_unmultiplied(r, g, b, a))
        }
        _ => None,
    }
}

pub fn parse_hex_color(hex: &str) -> Option<ColorRgba> {
    let c = parse_hex_color32(hex)?;
    Some(ColorRgba::new(
        c.r() as f32 / 255.0,
        c.g() as f32 / 255.0,
        c.b() as f32 / 255.0,
        c.a() as f32 / 255.0,
    ))
}

pub fn decode_base64_image(b64: &str) -> Option<Vec<u8>> {
    use base64::Engine;
    let trimmed = b64.trim();
    let payload = if let Some((_, rest)) = trimmed.split_once(";base64,") {
        rest.trim()
    } else {
        trimmed
    };
    if payload.is_empty() || payload.len() > 4 * 1024 * 1024 {
        return None;
    }
    base64::engine::general_purpose::STANDARD.decode(payload).ok()
}

pub fn parse_shape_kind(name: &str) -> ShapeKind {
    let norm: String = name
        .trim()
        .chars()
        .filter(|c| c.is_ascii_alphanumeric())
        .map(|c| c.to_ascii_lowercase())
        .collect();
    match norm.as_str() {
        "reactflowcard" | "card" => ShapeKind::ReactFlowCard,
        "rectangle" | "rect" => ShapeKind::Rectangle,
        "roundedrect" | "roundedrectangle" | "rounded" => ShapeKind::RoundedRect,
        "diamond" | "decision" => ShapeKind::Diamond,
        "ellipse" | "oval" | "circle" => ShapeKind::Ellipse,
        "cylinder" | "database" | "db" => ShapeKind::Cylinder,
        "parallelogram" | "io" => ShapeKind::Parallelogram,
        "hexagon" => ShapeKind::Hexagon,
        "cloud" => ShapeKind::Cloud,
        "actor" | "user" => ShapeKind::Actor,
        "document" | "doc" => ShapeKind::Document,
        "note" => ShapeKind::Note,
        "textbox" | "text_box" | "text" => ShapeKind::TextBox,
        "callout" => ShapeKind::Callout,
        "queue" => ShapeKind::Queue,
        "server" => ShapeKind::Server,
        "firewall" => ShapeKind::Firewall,
        "shield" => ShapeKind::Shield,
        "gatewayxor" | "xor" => ShapeKind::GatewayXor,
        "gatewayparallel" | "parallel" => ShapeKind::GatewayParallel,
        "timerevent" | "timer" => ShapeKind::TimerEvent,
        "package" => ShapeKind::Package,
        "component" => ShapeKind::Component,
        "interface" => ShapeKind::Interface,
        "browserwindow" | "browser" => ShapeKind::BrowserWindow,
        "mobilescreen" | "mobile" => ShapeKind::MobileScreen,
        "section" | "container" => ShapeKind::Section,
        "imagenode" | "image" => ShapeKind::ImageNode,
        "sketchpad" | "sketch" | "drawpad" => ShapeKind::SketchPad,
        "foldertree" | "folder" => ShapeKind::FolderTree,
        "ertable" | "table" | "entity" => ShapeKind::ErTable,
        "timeline" | "roadmap" => ShapeKind::Timeline,
        "gantt" | "ganttchart" => ShapeKind::GanttChart,
        "chart" | "graph" | "chartgraph" | "barchart" | "linechart" | "piechart" => ShapeKind::ChartGraph,
        "collapsible" => ShapeKind::Collapsible,
        "subprocess" => ShapeKind::Subprocess,
        "delay" => ShapeKind::Delay,
        "manualinput" => ShapeKind::ManualInput,
        "offpage" => ShapeKind::OffPage,
        "triangle" => ShapeKind::Triangle,
        "isocube" => ShapeKind::IsoCube,
        "isoserver" => ShapeKind::IsoServer,
        "isodatabase" => ShapeKind::IsoDatabase,
        "isoplatform" => ShapeKind::IsoPlatform,
        "isorouter" => ShapeKind::IsoRouter,
        "isofirewall" => ShapeKind::IsoFirewall,
        "isoloadbalancer" => ShapeKind::IsoLoadBalancer,
        "isodisk" => ShapeKind::IsoDisk,
        "isolaptop" => ShapeKind::IsoLaptop,
        "isocloud" => ShapeKind::IsoCloud,
        _ => ShapeKind::RoundedRect,
    }
}

fn hash_image_bytes(bytes: &[u8]) -> u64 {
    use std::hash::{Hash, Hasher};
    let mut h = std::collections::hash_map::DefaultHasher::new();
    bytes.len().hash(&mut h);
    bytes.hash(&mut h);
    h.finish()
}

fn decode_image_bounded(bytes: &[u8]) -> Result<image::DynamicImage, String> {
    if bytes.len() > MAX_IMAGE_BYTES {
        return Err("Image exceeds 16 MiB limit".to_string());
    }
    let mut reader = image::ImageReader::new(std::io::Cursor::new(bytes))
        .with_guessed_format()
        .map_err(|e| e.to_string())?;
    let mut limits = image::Limits::default();
    limits.max_image_width = Some(4096);
    limits.max_image_height = Some(4096);
    limits.max_alloc = Some(64 * 1024 * 1024);
    reader.limits(limits);
    reader.decode().map_err(|e| e.to_string())
}

fn has_meaningful_alpha(rgba: &image::RgbaImage) -> bool {
    rgba.pixels().any(|p| p.0[3] < 250)
}

fn encode_optimized_image(img: &image::DynamicImage, has_alpha: bool) -> Result<Vec<u8>, String> {
    use image::ImageEncoder;
    let mut out = Vec::new();
    if has_alpha {
        let rgba = img.to_rgba8();
        let (w, h) = rgba.dimensions();
        image::codecs::png::PngEncoder::new(&mut out)
            .write_image(rgba.as_raw(), w, h, image::ExtendedColorType::Rgba8)
            .map_err(|e| format!("PNG encode failed: {e}"))?;
    } else {
        let rgb = img.to_rgb8();
        let (w, h) = rgb.dimensions();
        image::codecs::jpeg::JpegEncoder::new_with_quality(&mut out, 82)
            .encode(rgb.as_raw(), w, h, image::ExtendedColorType::Rgb8)
            .map_err(|e| format!("JPEG encode failed: {e}"))?;
    }
    Ok(out)
}

/// Decodes, downscales to `max_side` on the longest edge, and re-encodes as PNG (if it has
/// meaningful alpha) or JPEG quality 82 (otherwise). If `max_output_bytes` is set and the
/// encoded output still exceeds it, steps down dimensions until it fits (down to 64px).
pub(crate) fn optimize_image_bytes(
    bytes: &[u8],
    max_side: u32,
    max_output_bytes: Option<usize>,
) -> Result<(Vec<u8>, image::RgbaImage), String> {
    let decoded = decode_image_bounded(bytes)?;
    let has_alpha = has_meaningful_alpha(&decoded.to_rgba8());
    let mut cur = if decoded.width().max(decoded.height()) > max_side {
        decoded.resize(max_side, max_side, image::imageops::FilterType::Lanczos3)
    } else {
        decoded
    };
    let mut encoded = encode_optimized_image(&cur, has_alpha)?;
    if let Some(target) = max_output_bytes {
        while encoded.len() > target && cur.width().max(cur.height()) > 64 {
            let longest = cur.width().max(cur.height());
            let next_side = ((longest as f32 * 0.75).round() as u32).clamp(64, longest - 1);
            cur = cur.resize(next_side, next_side, image::imageops::FilterType::Triangle);
            encoded = encode_optimized_image(&cur, has_alpha)?;
        }
    }
    let rgba = cur.to_rgba8();
    Ok((encoded, rgba))
}

/// Removes deleted tombstones whose `updated_at` is older than 30 days.
pub(crate) fn purge_old_tombstones(stencils: &mut Vec<CustomStencil>, now_ms: u64) {
    stencils.retain(|s| !s.deleted || now_ms.saturating_sub(s.updated_at) <= TOMBSTONE_TTL_MS);
}

/// Per-id last-writer-wins merge by `updated_at` (with tombstones).
/// Returns `(local_changed, needs_push_to_drive)`.
pub(crate) fn merge_custom_stencils(
    local: &mut Vec<CustomStencil>,
    remote: Vec<CustomStencil>,
) -> (bool, bool) {
    let mut local_changed = false;
    let mut needs_push = false;
    let mut remote_ids = std::collections::HashSet::with_capacity(remote.len());

    for item in remote {
        remote_ids.insert(item.id.clone());
        if let Some(existing) = local.iter_mut().find(|c| c.id == item.id) {
            if item.updated_at > existing.updated_at {
                *existing = item;
                local_changed = true;
            } else if existing.updated_at > item.updated_at {
                needs_push = true;
            } else if item.deleted && !existing.deleted {
                *existing = item;
                local_changed = true;
            } else if existing.deleted && !item.deleted {
                needs_push = true;
            }
        } else {
            local.push(item);
            local_changed = true;
        }
    }

    if local.iter().any(|c| !remote_ids.contains(&c.id)) {
        needs_push = true;
    }

    (local_changed, needs_push)
}

fn build_base_utf8_fonts() -> egui::FontDefinitions {
    let mut fonts = egui::FontDefinitions::default();
    // Always register embedded Thai + Latin fallback font (Sarabun Regular, ~89 KB) on both WASM & Native
    fonts.font_data.insert(
        "utf8_thai_sarabun".to_string(),
        std::sync::Arc::new(egui::FontData::from_static(rustflow_renderer::EMBEDDED_THAI_FONT)),
    );
    fonts.font_data.insert(
        "utf8_bold_sarabun".to_string(),
        std::sync::Arc::new(egui::FontData::from_static(rustflow_renderer::EMBEDDED_BOLD_FONT)),
    );
    if let Some(fam) = fonts.families.get_mut(&egui::FontFamily::Proportional) {
        fam.push("utf8_thai_sarabun".to_string());
    }
    if let Some(fam) = fonts.families.get_mut(&egui::FontFamily::Monospace) {
        fam.push("utf8_thai_sarabun".to_string());
    }
    // Dedicated real Bold font family (`FontFamily::Name("bold".into())`) with full UTF-8 fallback chain
    let mut bold_chain = vec!["utf8_bold_sarabun".to_string()];
    if let Some(prop) = fonts.families.get(&egui::FontFamily::Proportional) {
        bold_chain.extend(prop.iter().cloned());
    }
    fonts
        .families
        .insert(egui::FontFamily::Name("bold".into()), bold_chain);

    #[cfg(not(target_arch = "wasm32"))]
    {
        let candidates: &[(&str, &str)] = &[
            // Thai fonts (Linux / macOS / Windows)
            ("utf8_thai_noto", "/usr/share/fonts/truetype/noto/NotoSansThai-Regular.ttf"),
            ("utf8_thai_loma", "/usr/share/fonts/opentype/tlwg/Loma.otf"),
            ("utf8_thai_garuda", "/usr/share/fonts/truetype/tlwg/Garuda.ttf"),
            ("utf8_thai_mac", "/System/Library/Fonts/Thonburi.ttc"),
            ("utf8_thai_win", "C:\\Windows\\Fonts\\leelawui.ttf"),
            // Broad Unicode / Symbols / Cyrillic / Greek
            ("utf8_dejavu", "/usr/share/fonts/truetype/dejavu/DejaVuSans.ttf"),
            ("utf8_noto_sans", "/usr/share/fonts/truetype/noto/NotoSans-Regular.ttf"),
            ("utf8_freesans", "/usr/share/fonts/truetype/freefont/FreeSans.ttf"),
            ("utf8_mac_uni", "/System/Library/Fonts/Supplemental/Arial Unicode.ttf"),
            ("utf8_win_sym", "C:\\Windows\\Fonts\\seguisym.ttf"),
            // CJK & full BMP fallback
            ("utf8_jp", "/usr/share/fonts/opentype/ipafont-gothic/ipagp.ttf"),
            ("utf8_unifont", "/usr/share/fonts/opentype/unifont/unifont.otf"),
            ("utf8_win_cjk", "C:\\Windows\\Fonts\\msyh.ttc"),
        ];
        for &(name, path) in candidates {
            if let Ok(bytes) = std::fs::read(path) {
                fonts
                    .font_data
                    .insert(name.to_string(), std::sync::Arc::new(egui::FontData::from_owned(bytes)));
                if let Some(fam) = fonts.families.get_mut(&egui::FontFamily::Proportional) {
                    fam.push(name.to_string());
                }
                if let Some(fam) = fonts.families.get_mut(&egui::FontFamily::Monospace) {
                    fam.push(name.to_string());
                }
            }
        }
    }
    fonts
}

static RUNTIME_UTF8_FONTS: std::sync::OnceLock<std::sync::Mutex<Vec<(String, Vec<u8>)>>> =
    std::sync::OnceLock::new();

fn install_utf8_fallback_fonts(ctx: &egui::Context) {
    let fonts = build_base_utf8_fonts();
    ctx.set_fonts(fonts);
    platform::start_utf8_font_fetch();
}

fn poll_runtime_utf8_fonts(ctx: &egui::Context) {
    let newly_loaded = platform::take_loaded_utf8_fonts();
    if newly_loaded.is_empty() {
        return;
    }
    let store = RUNTIME_UTF8_FONTS.get_or_init(|| std::sync::Mutex::new(Vec::new()));
    if let Ok(mut guard) = store.lock() {
        for (name, bytes) in newly_loaded {
            if !guard.iter().any(|(n, _)| n == &name) {
                rustflow_renderer::register_fallback_font_bytes(bytes.clone());
                guard.push((name, bytes));
            }
        }
        let mut fonts = build_base_utf8_fonts();
        for (name, bytes) in guard.iter() {
            fonts.font_data.insert(
                name.clone(),
                std::sync::Arc::new(egui::FontData::from_owned(bytes.clone())),
            );
            if let Some(fam) = fonts.families.get_mut(&egui::FontFamily::Proportional) {
                fam.push(name.clone());
            }
            if let Some(fam) = fonts.families.get_mut(&egui::FontFamily::Monospace) {
                fam.push(name.clone());
            }
            if let Some(fam) = fonts.families.get_mut(&egui::FontFamily::Name("bold".into())) {
                fam.push(name.clone());
            }
        }
        ctx.set_fonts(fonts);
        ctx.request_repaint();
    }
}

impl BohatDrawApp {
    pub fn new(cc: &eframe::CreationContext<'_>) -> Self {
        install_utf8_fallback_fonts(&cc.egui_ctx);
        let mut bridge = EngineBridge::new(1280.0, 720.0);
        bridge.scene = SceneGraph::new();
        bridge.document.active_page_mut().name = "Page-1".to_string();
        bridge.sync_active_page_to_document();

        let initial_room = platform::initial_room_from_url();
        let embed_mode = platform::url_query_param("embed").as_deref() == Some("1");
        let start_present = platform::url_query_param("present").as_deref() == Some("1");
        let initial_template = platform::url_query_param("template");
        let initial_variant = platform::url_query_param("variant");
        let room_str = initial_room
            .clone()
            .unwrap_or_else(platform::generate_unique_room_id);
        let ws_url = platform::default_ws_url(&room_str);

        let mut app = Self {
            bridge,
            theme_mode: ThemeMode::Light,
            show_grid: true,
            bg_style: CanvasBgStyle::Dots,
            export_transparent: true,
            snap_to_grid: true,
            show_minimap: !embed_mode,
            show_palette: !embed_mode,
            show_inspector: !embed_mode,
            embed_mode,
            hand_pan_mode: false,
            layout_initialized: false,
            last_was_narrow: false,
            inspector_tab: StudioInspectorTab::Style,
            palette_search: String::new(),
            palette_selected_cats: Vec::new(),
            palette_cat_dropdown_open: false,
            palette_cat_filter: String::new(),
            palette_subgroup: None,
            palette_view_mode: PaletteViewMode::IconOnly,
            panning: false,
            camera_3d: rustflow_core::Camera3D::default(),
            orbiting_3d: false,
            dragging_z_node: None,
            rmb_press_origin: None,
            rmb_panning: false,
            suppress_context_menu: false,
            dragging_minimap: false,
            dragging_nodes: false,
            drag_origin_world: Point::ZERO,
            drag_start_positions: Vec::new(),
            active_guides: Vec::new(),
            active_symmetry_guides: Vec::new(),
            resizing_node: None,
            connecting_from: None,
            tap_connecting: false,
            dragging_waypoint: None,
            dragging_edge_end: None,
            marquee_screen: None,
            long_press_start: None,
            long_press_fired: false,
            editing_node: None,
            editing_focus_body: false,
            editing_needs_focus: false,
            editing_snapshot: None,
            editing_edge: None,
            editing_edge_needs_focus: false,
            editing_edge_snapshot: None,
            drawing_pad_node: None,
            sketch_pad_fullscreen: false,
            studio_fullscreen: false,
            story_panel_open: false,
            presenting: start_present,
            active_story_step: 0,
            story_cam_target: None,
            story_autoplay: false,
            story_autoplay_elapsed: 0.0,
            sketch_pen_style: rustflow_core::PenStyle::Ballpoint,
            sketch_pen_color: ColorRgba::new(0.06, 0.09, 0.16, 1.0),
            sketch_pen_width: 4.0,
            sketch_eraser_mode: false,
            sketch_pressure_enabled: true,
            active_sketch_stroke: None,
            active_sketch_pressures: None,
            active_sketch_last_pt_time: 0.0,
            last_sketch_live_sent_at: 0.0,
            sketch_eraser_snapshot_pushed: false,
            default_edge_kind: EdgeKind::Bezier,
            default_edge_arrow: EdgeArrowStyle::OneWay,
            default_edge_anim: 0,
            linked_flow: LinkedFlowState::default(),
            capacity_sim: CapacitySimState::default(),
            is_dirty: false,
            last_edit_at: 0.0,
            last_zoom_at: 0.0,
            last_local_autosave_at: 0.0,
            last_drive_autosave_at: 0.0,
            autosave_to_drive: false,
            recovered_draft: if initial_room.is_none() {
                platform::load_local_autosave()
            } else {
                None
            },
            pending_fit_view: false,
            splash_hidden: false,
            show_mermaid_modal: false,
            mermaid_text: "flowchart LR\n  U((User)) -->|HTTPS| GW[API Gateway]\n  GW --> SVC(Core Service)\n  SVC -.->|Async| Q[Message Queue]\n  SVC --> DB[(Primary DB)]\n".to_string(),
            mermaid_error: None,
            renaming_page: None,
            undo_stack: Vec::new(),
            redo_stack: Vec::new(),
            clipboard_nodes: Vec::new(),
            clipboard_edges: Vec::new(),
            collab: CollabClient::default(),
            inventory: InventoryState::new(),
            admin_config: AdminAppConfig::default(),
            admin_config_fetched: false,
            admin_global_textures: HashMap::new(),
            show_collab_modal: false,
            show_ai_modal: false,
            ai_key_label: "My AI Agent".to_string(),
            ai_tokens: Vec::new(),
            ai_last_created_token: None,
            ai_tokens_loaded: false,
            palette_tab: PaletteTab::Symbols,
            template_category: crate::templates::TemplateCategory::All,
            template_search: String::new(),
            selected_template_id: "apache-kafka".to_string(),
            selected_variant_id: "kraft".to_string(),
            template_config: crate::templates::TemplateConfig::default(),
            show_template_preview: false,
            show_cmd_palette: false,
            cmd_query: String::new(),
            show_shortcuts: false,
            show_guide_tour: false,
            guide_tour_step: 0,
            show_welcome: false,
            welcome_doc_name: "Untitled Diagram".to_string(),
            show_symbol_studio: false,
            sym_editing_id: None,
            sym_editing_node_id: None,
            sym_preview_dim: 0,
            sym_name: "Custom Service".to_string(),
            sym_w: 170.0,
            sym_h: 96.0,
            sym_depth_25d: 0.0,
            sym_height_3d: 28.0,
            sym_fill: Color32::WHITE,
            sym_stroke: Color32::from_rgb(0, 0, 128),
            sym_shape_idx: 0,
            sym_layers: vec![SymbolLayer {
                shape: ShapeKind::RoundedRect,
                x: 0.1,
                y: 0.15,
                w: 0.8,
                h: 0.7,
                fill: ColorRgba::WHITE,
                stroke: ColorRgba::new(0.0, 0.0, 0.5, 1.0),
                z_offset: 0.0,
                depth: 20.0,
                stroke_width: 1.8,
            }],
            sym_selected_layer: Some(0),
            sym_image_bytes: None,
            sym_image_tex: None,
            dragging_stencil: None,
            dragging_layer_id: None,
            custom_stencils: platform::load_custom_symbols_local()
                .and_then(|raw| serde_json::from_str::<Vec<CustomStencil>>(&raw).ok())
                .unwrap_or_default(),
            custom_symbols_drive_dirty: false,
            custom_symbols_last_changed_at: 0.0,
            custom_stencil_textures: HashMap::new(),
            image_textures: HashMap::new(),
            image_texture_hashes: HashMap::new(),
            bg_tile_tex: None,
            glyph_cache: HashMap::new(),
            edge_path_cache: HashMap::new(),
            scratch_screen_pts: Vec::with_capacity(64),
            anim_time: 0.0,
            festival: crate::festival::FestivalEffectState::new_for_today(),
            #[cfg(not(target_arch = "wasm32"))]
            frame_pacing_anchor: None,
            palette_cache_key: (String::new(), u16::MAX, String::new()),
            palette_cache: Vec::new(),
            pending_image_upload: Rc::new(RefCell::new(None)),
            pending_symbol_image_upload: Rc::new(RefCell::new(None)),
            pending_file_open: Rc::new(RefCell::new(None)),
            collab_room_input: room_str.clone(),
            collab_ws_url: ws_url.clone(),
            status_message: "Ready — 100% Rust Platinum Engine".to_string(),
            toast: None,
            fps: 60.0,
            last_time: 0.0,
            target_zoom: None,
            last_cursor_sent: 0.0,
            theme_applied: false,
        };

        apply_theme(&cc.egui_ctx, app.theme_mode);
        cc.egui_ctx.options_mut(|o| {
            o.input_options.max_click_dist = 4.0;
        });
        app.theme_applied = true;

        if let Some(tid) = initial_template {
            if let Some(tpl) = crate::templates::TEMPLATES.iter().find(|t| t.id == tid) {
                let vid = initial_variant
                    .as_deref()
                    .filter(|v| tpl.variants.iter().any(|tv| tv.id == *v))
                    .unwrap_or_else(|| tpl.variants.first().map(|v| v.id).unwrap_or(""));
                app.selected_template_id = tpl.id.to_string();
                app.selected_variant_id = vid.to_string();
                app.apply_diagram_template(tpl.id, vid, false);
                app.undo_stack.clear();
                app.is_dirty = false;
                app.recovered_draft = None;
            }
        }
        if let Some(room) = initial_room {
            app.collab.connect(&ws_url, &room, cc.egui_ctx.clone());
        }
        app.inventory.fetch_auth_me(cc.egui_ctx.clone());
        app.inventory.fetch_app_config(cc.egui_ctx.clone());
        app.admin_config_fetched = true;
        app
    }

    pub fn set_status(&mut self, msg: impl Into<String>) {
        let s = msg.into();
        self.status_message = s.clone();
        self.toast = Some((s, self.last_time + 2.6));
    }

    pub fn start_inline_edit(&mut self, nid: NodeId, focus_body: bool) {
        if let Some(node) = self.bridge.scene.get_node(nid) {
            self.editing_snapshot = Some((node.title.clone(), node.body.clone()));
            self.push_undo();
            self.editing_node = Some(nid);
            self.editing_focus_body = focus_body;
            self.editing_needs_focus = true;
        }
    }

    pub fn finish_inline_edit(&mut self, commit: bool) {
        if let Some(edit_id) = self.editing_node.take() {
            let snap = self.editing_snapshot.take();
            self.editing_needs_focus = false;
            self.editing_focus_body = false;
            if commit {
                self.broadcast_scene_snapshot();
            } else if let Some((orig_title, orig_body)) = snap {
                if let Some(node) = self.bridge.scene.get_node_mut(edit_id) {
                    node.title = orig_title;
                    node.body = orig_body;
                }
            }
        }
    }

    pub fn start_edge_inline_edit(&mut self, eid: EdgeId) {
        if let Some(edge) = self.bridge.scene.get_edge(eid) {
            self.editing_edge_snapshot = Some(edge.label.clone());
            self.push_undo();
            self.editing_edge = Some(eid);
            self.editing_edge_needs_focus = true;
        }
    }

    pub fn finish_edge_inline_edit(&mut self, commit: bool) {
        if let Some(eid) = self.editing_edge.take() {
            let snap = self.editing_edge_snapshot.take();
            self.editing_edge_needs_focus = false;
            if commit {
                self.mark_dirty();
                self.broadcast_scene_snapshot();
            } else if let Some(orig) = snap {
                if let Some(edge) = self.bridge.scene.get_edge_mut(eid) {
                    edge.label = orig;
                }
            }
        }
    }

    pub fn mark_dirty(&mut self) {
        self.is_dirty = true;
        self.last_edit_at = self.last_time;
        platform::set_browser_dirty_flag(true);
    }

    pub fn mark_clean(&mut self) {
        self.is_dirty = false;
        platform::set_browser_dirty_flag(false);
    }

    pub fn push_undo(&mut self) {
        self.undo_stack.push(self.bridge.scene.clone());
        if self.undo_stack.len() > 80 {
            self.undo_stack.remove(0);
        }
        self.redo_stack.clear();
        self.mark_dirty();
    }

    pub fn undo(&mut self) {
        if let Some(prev) = self.undo_stack.pop() {
            self.redo_stack.push(self.bridge.scene.clone());
            self.bridge.scene = prev;
            self.bridge.selection.clear();
            self.status_message = "Undo".to_string();
            self.mark_dirty();
            self.broadcast_scene_snapshot();
        }
    }

    pub fn redo(&mut self) {
        if let Some(next) = self.redo_stack.pop() {
            self.undo_stack.push(self.bridge.scene.clone());
            self.bridge.scene = next;
            self.bridge.selection.clear();
            self.status_message = "Redo".to_string();
            self.mark_dirty();
            self.broadcast_scene_snapshot();
        }
    }

    pub fn copy_selection(&mut self, ctx: &egui::Context) {
        let mut selected_ids: Vec<NodeId> = self.bridge.selection.selected_nodes.clone();
        for &id in &self.bridge.selection.selected_nodes {
            for desc in self.bridge.scene.descendant_ids(id) {
                if !selected_ids.contains(&desc) {
                    selected_ids.push(desc);
                }
            }
        }
        let copied: Vec<Node> = selected_ids
            .iter()
            .filter_map(|&id| self.bridge.scene.get_node(id).cloned())
            .collect();
        let copied_edges: Vec<Edge> = self
            .bridge
            .scene
            .edges()
            .iter()
            .filter(|e| {
                selected_ids.contains(&e.source_node) && selected_ids.contains(&e.target_node)
            })
            .cloned()
            .collect();

        if !copied.is_empty() {
            let count = copied.len();
            self.clipboard_nodes = copied.clone();
            self.clipboard_edges = copied_edges.clone();
            // Store lossless vector payload in localStorage for cross-tab Bohat Draw paste
            // without polluting the OS clipboard with raw JSON text.
            if let Ok(j) = serde_json::to_string(&(&copied, &copied_edges)) {
                platform::save_local_clipboard(&format!("BOHAT_CLIP_V1:{j}"));
            }
            // Put a crisp 2x transparent PNG of the selected items on the OS/browser clipboard
            // so pasting into PowerPoint, Google Slides, Word, Slack, or Notion pastes an image!
            let mut sub_scene = SceneGraph::new();
            for n in &copied {
                sub_scene.insert_node(n.clone());
            }
            for e in &copied_edges {
                sub_scene.insert_edge(e.clone());
            }
            sub_scene.normalize_layer_order();
            let (clear, bg) = self.current_export_clear_and_bg();
            let cam = if self.camera_3d.is_active() {
                Some(self.camera_3d)
            } else {
                None
            };
            let (w, h) = compute_export_dimensions(&sub_scene, 2.0, 24.0, 240, 140, 3200, 2000);
            match export_png_bytes_with_camera(&sub_scene, w, h, 0.0, clear, bg, cam) {
                Ok(bytes) => {
                    let _ = platform::copy_png_to_clipboard(&bytes);
                    self.set_status(format!(
                        "Copied {count} item(s) as 2x PNG (paste in PPT/Slides or Ctrl+V here)"
                    ));
                }
                Err(_) => {
                    self.set_status(format!("Copied {count} item(s) — press Ctrl/Cmd+V to paste"));
                }
            }
            let _ = ctx;
        } else if !self.bridge.scene.nodes().is_empty() {
            self.copy_diagram_png();
        }
    }

    pub fn paste_clipboard_with_text(&mut self, pasted_text: Option<&str>) {
        if let Some(raw) = pasted_text.map(str::trim).filter(|s| !s.is_empty()) {
            // 1. Lossless Bohat Draw vector payload
            if let Some(json) = raw.strip_prefix("BOHAT_CLIP_V1:") {
                if let Ok((nodes, edges)) = serde_json::from_str::<(Vec<Node>, Vec<Edge>)>(json) {
                    if !nodes.is_empty() {
                        self.clipboard_nodes = nodes;
                        self.clipboard_edges = edges;
                    }
                }
                self.paste_clipboard();
                return;
            }
            // 2. Auto-detect Draw.io XML diagram
            if raw.starts_with("<mxfile") || raw.starts_with("<mxGraphModel") {
                self.load_diagram_text("Pasted Diagram.drawio", raw);
                return;
            }
            // 3. Auto-detect Mermaid flowchart
            let lower = raw.to_ascii_lowercase();
            if lower.starts_with("flowchart ")
                || lower.starts_with("flowchart\n")
                || lower.starts_with("graph ")
                || lower.starts_with("graph\n")
            {
                self.load_diagram_text("Pasted Diagram.mmd", raw);
                return;
            }
            // 4. Auto-detect plain text -> create a TextBox directly on the canvas
            let center = self.bridge.viewport.screen_to_world(Point::new(
                self.bridge.viewport.screen_width * 0.5,
                self.bridge.viewport.screen_height * 0.5,
            ));
            let longest_line = raw.lines().map(|l| l.chars().count()).max().unwrap_or(10);
            let line_count = raw.lines().count().max(1);
            let w = (longest_line as f32 * 8.5 + 32.0).clamp(140.0, 420.0);
            let h = (line_count as f32 * 22.0 + 24.0).clamp(44.0, 260.0);
            self.push_undo();
            let id = self.bridge.scene.allocate_id();
            let mut node = Node::new_shape(
                id,
                raw,
                Rect::new(center.x - w * 0.5, center.y - h * 0.5, w, h),
                ShapeKind::TextBox,
            );
            node.rebuild_ports();
            self.bridge.scene.insert_node(node);
            self.bridge.scene.normalize_layer_order();
            self.bridge.selection.select_node(id, false);
            self.set_status("Pasted text as TextBox on canvas");
            self.broadcast_scene_snapshot();
            return;
        }

        // Empty text (e.g. own 2x PNG copy or toolbar Paste): paste Bohat Draw vector selection
        if self.clipboard_nodes.is_empty() {
            if let Some(local_raw) = platform::load_local_clipboard() {
                if let Some(json) = local_raw.strip_prefix("BOHAT_CLIP_V1:") {
                    if let Ok((nodes, edges)) = serde_json::from_str::<(Vec<Node>, Vec<Edge>)>(json) {
                        if !nodes.is_empty() {
                            self.clipboard_nodes = nodes;
                            self.clipboard_edges = edges;
                        }
                    }
                }
            }
        }
        self.paste_clipboard();
    }

    pub fn paste_clipboard(&mut self) {
        if self.clipboard_nodes.is_empty() {
            return;
        }
        self.push_undo();
        let mut id_map: HashMap<NodeId, NodeId> = HashMap::new();
        let mut new_ids = Vec::new();
        for orig in self.clipboard_nodes.clone() {
            let nid = self.bridge.scene.allocate_id();
            id_map.insert(orig.id, nid);
            let mut n = orig;
            n.id = nid;
            n.bounds.x += 32.0;
            n.bounds.y += 32.0;
            n.rebuild_ports();
            self.bridge.scene.insert_node(n);
            new_ids.push(nid);
        }
        for &nid in &new_ids {
            let mapped_parent = self
                .bridge
                .scene
                .get_node(nid)
                .and_then(|n| n.parent_id)
                .and_then(|old_p| id_map.get(&old_p).copied());
            if let Some(n) = self.bridge.scene.get_node_mut(nid) {
                n.parent_id = mapped_parent;
            }
        }
        let mut new_edge_ids = Vec::new();
        for orig_e in self.clipboard_edges.clone() {
            if let (Some(&src), Some(&dst)) = (
                id_map.get(&orig_e.source_node),
                id_map.get(&orig_e.target_node),
            ) {
                let eid = self.bridge.scene.allocate_id();
                let mut e = orig_e;
                e.id = eid;
                e.source_node = src;
                e.target_node = dst;
                for wp in &mut e.waypoints {
                    wp.x += 32.0;
                    wp.y += 32.0;
                }
                self.bridge.scene.insert_edge(e);
                new_edge_ids.push(eid);
            }
        }
        self.bridge.scene.normalize_layer_order();
        self.bridge.selection.clear();
        self.bridge.selection.selected_nodes = new_ids;
        self.bridge.selection.selected_edges = new_edge_ids;
        self.status_message = "Pasted selection".to_string();
        self.broadcast_scene_snapshot();
    }

    pub fn select_all(&mut self) {
        self.bridge.selection.clear();
        self.bridge.selection.selected_nodes = self
            .bridge
            .scene
            .nodes()
            .iter()
            .filter(|n| n.visible)
            .map(|n| n.id)
            .collect();
        self.bridge.selection.selected_edges = self
            .bridge
            .scene
            .edges()
            .iter()
            .map(|e| e.id)
            .collect();
        let n_cnt = self.bridge.selection.selected_nodes.len();
        let e_cnt = self.bridge.selection.selected_edges.len();
        self.set_status(format!(
            "Selected all ({n_cnt} nodes, {e_cnt} edges) — press Ctrl+C to copy as picture for PowerPoint"
        ));
    }

    pub fn default_edge_animation(&self, stroke: ColorRgba) -> EdgeAnimation {
        match self.default_edge_anim {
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
                color: stroke,
            },
            3 => EdgeAnimation::DataPackets {
                speed: 58.0,
                packet_count: 3,
                color: stroke,
            },
            4 => EdgeAnimation::NeonBeam {
                speed: 78.0,
                beam_length: 0.22,
                color: stroke,
            },
            5 => EdgeAnimation::ErrorPacket {
                speed: 55.0,
                packet_count: 3,
            },
            6 => EdgeAnimation::WarningIssue {
                speed: 42.0,
                packet_count: 2,
            },
            _ => EdgeAnimation::None,
        }
    }

    pub fn has_any_linked_flow(&self) -> bool {
        self.bridge.scene.nodes().iter().any(|n| n.visible && n.flow_rule.enabled)
    }

    pub fn has_any_capacity_sim(&self) -> bool {
        self.bridge.scene.nodes().iter().any(|n| {
            n.visible
                && (n.flow_rule.emit_tps > 0.0
                    || n.flow_rule.capacity_tps > 0.0
                    || n.flow_rule.latency_ms > 0.0)
        }) || self.bridge.scene.edges().iter().any(|e| e.latency_ms > 0.0)
    }

    /// Computes live TPS load, automatic overflow redirect to sibling/downstream nodes,
    /// overload warnings, backpressure slowdown (`speed_multiplier < 1.0`),
    /// and per-symbol + end-to-end (E2E) critical-path latency.
    pub fn recompute_capacity_sim(&mut self) {
        self.capacity_sim.nodes.clear();
        self.capacity_sim.edges.clear();
        self.capacity_sim.has_latency = false;
        self.capacity_sim.max_e2e_ms = 0.0;
        self.capacity_sim.critical_hops = 0;
        self.capacity_sim.critical_nodes.clear();
        self.capacity_sim.critical_edges.clear();
        if !self.has_any_capacity_sim() {
            return;
        }

        // Build adjacency + effective capacities (capacity_tps * instance_count) & units
        let mut cap_map: HashMap<NodeId, f32> = HashMap::new();
        let mut emit_map: HashMap<NodeId, f32> = HashMap::new();
        let mut unit_map: HashMap<NodeId, rustflow_core::FlowUnit> = HashMap::new();
        let mut redirect_map: HashMap<NodeId, bool> = HashMap::new();
        let mut outgoing: HashMap<NodeId, Vec<(EdgeId, NodeId)>> = HashMap::new();
        let mut incoming_edges: HashMap<NodeId, Vec<EdgeId>> = HashMap::new();

        for n in self.bridge.scene.nodes() {
            if !n.visible {
                continue;
            }
            let mult = n.instance_count.max(1) as f32;
            let eff_cap = if n.flow_rule.capacity_tps > 0.0 {
                n.flow_rule.capacity_tps * mult
            } else {
                0.0
            };
            cap_map.insert(n.id, eff_cap);
            unit_map.insert(n.id, n.flow_rule.flow_unit);
            if n.flow_rule.emit_tps > 0.0 {
                emit_map.insert(n.id, n.flow_rule.emit_tps);
            }
            redirect_map.insert(n.id, n.flow_rule.redirect_overflow);
        }

        for e in self.bridge.scene.edges() {
            if !self.bridge.scene.is_edge_visible(e) {
                continue;
            }
            if cap_map.contains_key(&e.source_node) && cap_map.contains_key(&e.target_node) && e.source_node != e.target_node {
                outgoing.entry(e.source_node).or_default().push((e.id, e.target_node));
                incoming_edges.entry(e.target_node).or_default().push(e.id);
            }
        }

        // Track incoming TPS, handled TPS, redirected TPS, and per-edge TPS
        let mut node_in: HashMap<NodeId, f32> = HashMap::new();
        let mut node_handled: HashMap<NodeId, f32> = HashMap::new();
        let mut node_redir: HashMap<NodeId, f32> = HashMap::new();
        let mut edge_tps: HashMap<EdgeId, f32> = HashMap::new();
        let mut edge_redir: HashMap<EdgeId, bool> = HashMap::new();

        // BFS/wave propagation from traffic sources (up to 12 hops, cycle-safe)
        let mut frontier: HashMap<NodeId, f32> = HashMap::new();
        for (&nid, &tps) in &emit_map {
            *frontier.entry(nid).or_insert(0.0) += tps;
        }

        for _hop in 0..12 {
            if frontier.is_empty() {
                break;
            }
            let mut next_frontier: HashMap<NodeId, f32> = HashMap::new();
            let mut keys: Vec<NodeId> = frontier.keys().copied().collect();
            keys.sort_unstable();

            for src in keys {
                let flow_tps = frontier[&src];
                if flow_tps <= 0.01 {
                    continue;
                }
                let is_pure_source = emit_map.contains_key(&src) && !node_in.contains_key(&src);
                let src_cap = cap_map.get(&src).copied().unwrap_or(0.0);
                let src_unit = unit_map.get(&src).copied().unwrap_or_default();
                let src_can_redir = redirect_map.get(&src).copied().unwrap_or(true);
                let outs = outgoing.get(&src).cloned().unwrap_or_default();

                // Determine how much traffic this node forwards downstream
                let forward_tps = if is_pure_source {
                    flow_tps
                } else {
                    let already_handled = node_handled.get(&src).copied().unwrap_or(0.0);
                    if src_cap > 0.0 {
                        let spare = (src_cap - already_handled).max(0.0);
                        let absorbed = flow_tps.min(spare);
                        *node_handled.entry(src).or_insert(0.0) += absorbed;
                        let excess = (flow_tps - absorbed).max(0.0);
                        if excess > 0.01 && src_can_redir && !outs.is_empty() {
                            // Spillover redirect: send excess to downstream node(s)
                            *node_redir.entry(src).or_insert(0.0) += excess;
                            excess
                        } else {
                            // No redirect target: node absorbs the overload (triggers warning + slowdown)
                            *node_handled.entry(src).or_insert(0.0) += excess;
                            // If this node also has downstream edges, forward only what it can handle
                            if !outs.is_empty() && !src_can_redir {
                                absorbed
                            } else {
                                0.0
                            }
                        }
                    } else {
                        // Unlimited pass-through node (e.g. Load Balancer / Router): forwards all traffic
                        *node_handled.entry(src).or_insert(0.0) += flow_tps;
                        flow_tps
                    }
                };

                if forward_tps <= 0.01 || outs.is_empty() {
                    continue;
                }

                // Capacity-aware fair water-filling distribution across outgoing edges:
                // Splits load fairly across ALL connected targets up to each target's spare capacity,
                // then redirects any overflow from saturated siblings to remaining targets with spare capacity!
                let mut remaining = forward_tps;
                let mut allocs: Vec<(EdgeId, NodeId, f32, bool)> = outs
                    .iter()
                    .map(|&(eid, dst)| (eid, dst, 0.0, false))
                    .collect();

                if outs.len() > 1 {
                    let mut spares: Vec<f32> = outs
                        .iter()
                        .map(|&(_, dst)| {
                            let dst_cap = cap_map.get(&dst).copied().unwrap_or(0.0);
                            if dst_cap > 0.0 {
                                let dst_unit = unit_map.get(&dst).copied().unwrap_or(src_unit);
                                let dst_cap_in_src = dst_unit.convert_to(dst_cap, src_unit);
                                let dst_used = dst_unit
                                    .convert_to(node_in.get(&dst).copied().unwrap_or(0.0), src_unit);
                                (dst_cap_in_src - dst_used).max(0.0)
                            } else {
                                f32::INFINITY
                            }
                        })
                        .collect();

                    let mut any_saturated = false;
                    for _round in 0..outs.len() {
                        if remaining <= 0.01 {
                            break;
                        }
                        let active_idxs: Vec<usize> = spares
                            .iter()
                            .enumerate()
                            .filter_map(|(i, &sp)| if sp > 0.01 { Some(i) } else { None })
                            .collect();
                        if active_idxs.is_empty() {
                            break;
                        }
                        let equal_share = remaining / active_idxs.len() as f32;
                        let mut distributed = 0.0_f32;
                        let mut saturated_this_round = false;
                        for &i in &active_idxs {
                            let take = equal_share.min(spares[i]);
                            if take > 0.001 {
                                allocs[i].2 += take;
                                if any_saturated {
                                    allocs[i].3 = true; // received overflow redirected from a full sibling
                                }
                                if spares[i].is_finite() {
                                    spares[i] = (spares[i] - take).max(0.0);
                                    if spares[i] <= 0.01 {
                                        saturated_this_round = true;
                                    }
                                }
                                distributed += take;
                            }
                        }
                        remaining = (remaining - distributed).max(0.0);
                        if saturated_this_round {
                            any_saturated = true;
                        }
                        if distributed <= 0.001 {
                            break;
                        }
                    }
                    // Any leftover excess that NO sibling can handle spills across all targets -> overload & slowdown!
                    if remaining > 0.01 {
                        let share = remaining / outs.len() as f32;
                        for a in &mut allocs {
                            a.2 += share;
                        }
                    }
                } else {
                    allocs[0].2 = remaining;
                    if !is_pure_source && src_cap > 0.0 {
                        allocs[0].3 = true;
                    }
                }

                for (eid, dst, amt, is_r) in allocs {
                    if amt <= 0.01 {
                        continue;
                    }
                    let dst_unit = unit_map.get(&dst).copied().unwrap_or(src_unit);
                    let amt_in_dst = src_unit.convert_to(amt, dst_unit);
                    *edge_tps.entry(eid).or_insert(0.0) += amt;
                    if is_r {
                        edge_redir.insert(eid, true);
                    }
                    *node_in.entry(dst).or_insert(0.0) += amt_in_dst;
                    *next_frontier.entry(dst).or_insert(0.0) += amt_in_dst;
                }
            }
            frontier = next_frontier;
        }

        // Compute per-node overload, warning, and slowdown speed_multiplier
        for (&nid, &eff_cap) in &cap_map {
            let inc = node_in.get(&nid).copied().unwrap_or(0.0);
            let redir = node_redir.get(&nid).copied().unwrap_or(0.0);
            let handled = node_handled.get(&nid).copied().unwrap_or(0.0);
            let effective_load = (inc - redir).max(0.0);
            let overloaded = eff_cap > 0.0 && effective_load > eff_cap + 0.05;
            let warning = overloaded || redir > 0.1;
            let speed_multiplier = if overloaded && effective_load > 0.01 {
                (eff_cap / effective_load).clamp(0.18, 1.0)
            } else {
                1.0
            };
            let node_unit = unit_map.get(&nid).copied().unwrap_or_default();
            let base_lat = self
                .bridge
                .scene
                .get_node(nid)
                .map(|n| n.flow_rule.latency_ms.max(0.0))
                .unwrap_or(0.0);
            let eff_lat = if base_lat > 0.0 {
                base_lat / speed_multiplier.clamp(0.18, 1.0)
            } else {
                0.0
            };
            self.capacity_sim.nodes.insert(
                nid,
                NodeLoadState {
                    incoming_tps: inc,
                    handled_tps: handled,
                    redirected_tps: redir,
                    effective_capacity: eff_cap,
                    unit: node_unit,
                    overloaded,
                    warning,
                    speed_multiplier,
                    base_latency_ms: base_lat,
                    effective_latency_ms: eff_lat,
                    e2e_latency_ms: eff_lat,
                    on_critical_path: false,
                },
            );
        }

        // Propagate downstream backpressure slowdown to edges feeding overloaded nodes
        for e in self.bridge.scene.edges() {
            if !self.bridge.scene.is_edge_visible(e) {
                continue;
            }
            let tps = edge_tps.get(&e.id).copied().unwrap_or(0.0);
            let elat = e.latency_ms.max(0.0);
            if tps <= 0.01 && elat <= 0.01 {
                continue;
            }
            let dst_state = self.capacity_sim.nodes.get(&e.target_node).copied().unwrap_or_default();
            let src_state = self.capacity_sim.nodes.get(&e.source_node).copied().unwrap_or_default();
            let speed_mul = if tps > 0.01 {
                dst_state.speed_multiplier.min(src_state.speed_multiplier).clamp(0.18, 1.0)
            } else {
                1.0
            };
            let overloaded = tps > 0.01 && (dst_state.overloaded || speed_mul < 0.99);
            let edge_unit = unit_map.get(&e.source_node).copied().unwrap_or_default();
            self.capacity_sim.edges.insert(
                e.id,
                EdgeLoadState {
                    tps,
                    unit: edge_unit,
                    is_redirect: edge_redir.get(&e.id).copied().unwrap_or(false),
                    overloaded,
                    speed_multiplier: speed_mul,
                    latency_ms: elat,
                    on_critical_path: false,
                },
            );
            // If a redirected downstream node is overloaded, also slow down the upstream node that redirected to it
            if tps > 0.01 && dst_state.overloaded {
                if let Some(st) = self.capacity_sim.nodes.get_mut(&e.source_node) {
                    if st.redirected_tps > 0.01 {
                        st.speed_multiplier = st.speed_multiplier.min(dst_state.speed_multiplier);
                        st.warning = true;
                        st.overloaded = true;
                        if st.base_latency_ms > 0.0 {
                            st.effective_latency_ms = st.base_latency_ms / st.speed_multiplier.clamp(0.18, 1.0);
                        }
                    }
                }
            }
        }
        // Refresh incoming edge slowdown for any upstream node that received backpressure
        for (nid, eids) in incoming_edges {
            if let Some(nst) = self.capacity_sim.nodes.get(&nid).copied() {
                if nst.overloaded {
                    for eid in eids {
                        if let Some(est) = self.capacity_sim.edges.get_mut(&eid) {
                            if est.tps > 0.01 {
                                est.speed_multiplier = est.speed_multiplier.min(nst.speed_multiplier);
                                est.overloaded = true;
                            }
                        }
                    }
                }
            }
        }

        // Compute End-to-End (E2E) cumulative latency & slowest critical path (cycle-safe DAG relaxation)
        let any_latency = self.capacity_sim.nodes.values().any(|n| n.effective_latency_ms > 0.01)
            || self.bridge.scene.edges().iter().any(|e| self.bridge.scene.is_edge_visible(e) && e.latency_ms > 0.01);
        if any_latency {
            self.capacity_sim.has_latency = true;
            let mut e2e_ms: HashMap<NodeId, f32> = HashMap::new();
            let mut e2e_hops: HashMap<NodeId, usize> = HashMap::new();
            let mut pred: HashMap<NodeId, (NodeId, EdgeId)> = HashMap::new();

            for (&nid, st) in &self.capacity_sim.nodes {
                e2e_ms.insert(nid, st.effective_latency_ms);
                e2e_hops.insert(nid, if st.effective_latency_ms > 0.01 { 1 } else { 0 });
            }

            let lat_edges: Vec<(EdgeId, NodeId, NodeId, f32)> = self
                .bridge
                .scene
                .edges()
                .iter()
                .filter(|e| {
                    self.bridge.scene.is_edge_visible(e)
                        && e.source_node != e.target_node
                        && cap_map.contains_key(&e.source_node)
                        && cap_map.contains_key(&e.target_node)
                })
                .map(|e| (e.id, e.source_node, e.target_node, e.latency_ms.max(0.0)))
                .collect();

            for _pass in 0..16 {
                let mut changed = false;
                for &(eid, src, dst, elat) in &lat_edges {
                    let src_e2e = e2e_ms.get(&src).copied().unwrap_or(0.0);
                    let src_hops = e2e_hops.get(&src).copied().unwrap_or(0);
                    if src_hops >= 16 || (src_e2e <= 0.01 && elat <= 0.01) {
                        continue;
                    }
                    let dst_self = self
                        .capacity_sim
                        .nodes
                        .get(&dst)
                        .map(|n| n.effective_latency_ms)
                        .unwrap_or(0.0);
                    let cand = src_e2e + elat + dst_self;
                    let cur = e2e_ms.get(&dst).copied().unwrap_or(0.0);
                    if cand > cur + 0.01 {
                        e2e_ms.insert(dst, cand);
                        e2e_hops.insert(dst, src_hops + 1);
                        pred.insert(dst, (src, eid));
                        changed = true;
                    }
                }
                if !changed {
                    break;
                }
            }

            let mut best_node: Option<NodeId> = None;
            let mut best_val = 0.0_f32;
            let mut best_hops = 0usize;
            for (&nid, &val) in &e2e_ms {
                if let Some(st) = self.capacity_sim.nodes.get_mut(&nid) {
                    st.e2e_latency_ms = val;
                }
                let h = e2e_hops.get(&nid).copied().unwrap_or(0);
                let better = if val > best_val + 0.01 {
                    true
                } else if (val - best_val).abs() <= 0.01 && best_node.is_some() {
                    h > best_hops || (h == best_hops && nid < best_node.unwrap_or(u64::MAX))
                } else {
                    false
                };
                if better {
                    best_val = val;
                    best_hops = h;
                    best_node = Some(nid);
                }
            }

            self.capacity_sim.max_e2e_ms = best_val;
            // Mark ALL terminal/tied nodes that achieve the slowest E2E latency (within 0.05ms)
            // so symmetric parallel branches all highlight cleanly on the critical path!
            let mut tied_best: Vec<NodeId> = e2e_ms
                .iter()
                .filter(|&(&nid, &val)| {
                    best_val > 0.01
                        && (val - best_val).abs() <= 0.05
                        && e2e_hops.get(&nid).copied().unwrap_or(0) >= best_hops
                })
                .map(|(&nid, _)| nid)
                .collect();
            if tied_best.is_empty() {
                if let Some(bn) = best_node {
                    tied_best.push(bn);
                }
            }
            tied_best.sort_unstable();
            let mut max_hops = 0usize;
            for start_node in tied_best {
                let mut cur = start_node;
                let mut visited = std::collections::HashSet::new();
                let mut hops = 0usize;
                while visited.insert(cur) {
                    self.capacity_sim.critical_nodes.insert(cur);
                    if let Some(st) = self.capacity_sim.nodes.get_mut(&cur) {
                        st.on_critical_path = true;
                    }
                    hops += 1;
                    if let Some(&(prev_n, prev_e)) = pred.get(&cur) {
                        self.capacity_sim.critical_edges.insert(prev_e);
                        self.capacity_sim
                            .edges
                            .entry(prev_e)
                            .and_modify(|e| e.on_critical_path = true)
                            .or_insert_with(|| EdgeLoadState {
                                tps: 0.0,
                                unit: rustflow_core::FlowUnit::Tps,
                                is_redirect: false,
                                overloaded: false,
                                speed_multiplier: 1.0,
                                latency_ms: self
                                    .bridge
                                    .scene
                                    .get_edge(prev_e)
                                    .map(|e| e.latency_ms.max(0.0))
                                    .unwrap_or(0.0),
                                on_critical_path: true,
                            });
                        cur = prev_n;
                    } else {
                        break;
                    }
                }
                max_hops = max_hops.max(hops);
            }
            self.capacity_sim.critical_hops = max_hops;
        }
    }

    pub fn edge_is_flow_controlled(&self, edge: &Edge) -> bool {
        matches!(edge.animation, EdgeAnimation::None)
            && self
                .bridge
                .scene
                .get_node(edge.source_node)
                .is_some_and(|n| n.visible && n.flow_rule.enabled)
    }

    pub fn step_linked_flows(&mut self, now_sec: f64) {
        if !self.has_any_linked_flow() {
            if self.linked_flow.last_time.is_some() || !self.linked_flow.packets.is_empty() {
                self.linked_flow.clear();
            }
            return;
        }
        let dt = match self.linked_flow.last_time {
            Some(prev) => ((now_sec - prev) as f32).clamp(0.0, 0.1),
            None => 0.0,
        };
        self.linked_flow.last_time = Some(now_sec);

        let edge_anim_params = |edge: &Edge| -> (u32, f32, ColorRgba, f32) {
            let h = edge.id.wrapping_mul(0x9E37_79B9_7F4A_7C15);
            let speed_factor = 0.86 + (((h & 0xFFFF) as u32 as f32) / 65535.0) * 0.28;
            let approx_len = self
                .bridge
                .scene
                .edge_endpoints(edge)
                .map(|(a, b, _, _)| a.distance_to(b).max(48.0))
                .unwrap_or(160.0);
            match &edge.animation {
                EdgeAnimation::PulseParticles {
                    speed,
                    particle_count,
                    radius,
                    color,
                } => {
                    let vel = (if *speed > 4.0 { *speed * 1.65 } else { *speed * 145.0 }) * speed_factor;
                    let rate = (vel / approx_len).clamp(0.12, 2.2);
                    ((*particle_count).clamp(1, 12), rate, *color, (*radius).clamp(3.0, 8.0))
                }
                EdgeAnimation::DataPackets {
                    speed,
                    packet_count,
                    color,
                } => {
                    let vel = (if *speed > 4.0 { *speed * 1.65 } else { *speed * 145.0 }) * speed_factor;
                    let rate = (vel / approx_len).clamp(0.12, 2.2);
                    ((*packet_count).clamp(1, 12), rate, *color, 4.8)
                }
                EdgeAnimation::MarchingAnts { speed, .. } => {
                    let rate = (*speed * 0.015 * speed_factor).clamp(0.18, 2.0);
                    (1, rate, edge.stroke, 4.5)
                }
                EdgeAnimation::ErrorPacket { speed, .. } => {
                    let vel = (if *speed > 4.0 { *speed * 1.65 } else { *speed * 145.0 }) * speed_factor;
                    let rate = (vel / approx_len).clamp(0.15, 2.4);
                    (1, rate, ColorRgba::new(0.94, 0.27, 0.27, 1.0), 5.2)
                }
                EdgeAnimation::WarningIssue { speed, .. } => {
                    let vel = (if *speed > 4.0 { *speed * 1.65 } else { *speed * 145.0 }) * speed_factor;
                    let rate = (vel / approx_len).clamp(0.15, 2.4);
                    (1, rate, ColorRgba::new(0.96, 0.62, 0.04, 1.0), 5.0)
                }
                EdgeAnimation::NeonBeam { speed, color, .. } => {
                    let vel = (if *speed > 4.0 { *speed * 2.0 } else { *speed * 180.0 }) * speed_factor;
                    let rate = (vel / approx_len).clamp(0.15, 2.6);
                    (1, rate, *color, 4.8)
                }
                EdgeAnimation::None => (0, 0.85 * speed_factor, edge.stroke, 4.5),
            }
        };

        // (target_node, incoming_speed, incoming_color)
        let mut arrivals: Vec<(NodeId, f32, ColorRgba)> = Vec::new();

        // 1. Detect arrivals from free-running animated edges into linked-flow nodes.
        let edges_snapshot: Vec<(EdgeId, NodeId, NodeId, bool, u32, f32, ColorRgba)> = self
            .bridge
            .scene
            .edges()
            .iter()
            .filter_map(|e| {
                if !self.bridge.scene.is_edge_visible(e) {
                    return None;
                }
                let dst_linked = self
                    .bridge
                    .scene
                    .get_node(e.target_node)
                    .is_some_and(|n| n.visible && n.flow_rule.enabled);
                if !dst_linked {
                    return None;
                }
                let src_linked = self.edge_is_flow_controlled(e);
                if src_linked {
                    return None;
                }
                let (count, rate, col, _) = edge_anim_params(e);
                if count == 0 {
                    return None;
                }
                Some((e.id, e.source_node, e.target_node, src_linked, count, rate, col))
            })
            .collect();

        for (eid, _src, dst, _src_linked, count, rate, col) in edges_snapshot {
            let h = eid.wrapping_mul(0x9E37_79B9_7F4A_7C15);
            let edge_phase = ((h >> 32) as u32 as f32) / (u32::MAX as f32);
            for i in 0..count {
                let phase = (now_sec as f32) * rate + edge_phase + (i as f32 / count as f32);
                let cycle = phase.floor() as i64;
                let key = (eid, i);
                if let Some(&prev) = self.linked_flow.last_free_cycles.get(&key) {
                    if cycle > prev {
                        let hits = (cycle - prev).min(4);
                        for _ in 0..hits {
                            arrivals.push((dst, rate, col));
                        }
                    }
                }
                self.linked_flow.last_free_cycles.insert(key, cycle);
            }
        }

        // 1b. Self-emit continuously from Source nodes (emit_tps > 0) with Linked Flow enabled,
        // scaling cadence smoothly by log10(emit_tps) so 10 TPS vs 100 TPS vs 1M TPS feel distinct without strobing.
        let incoming_targets: std::collections::HashSet<NodeId> = self
            .bridge
            .scene
            .edges()
            .iter()
            .filter(|e| self.bridge.scene.is_edge_visible(e) && e.source_node != e.target_node)
            .map(|e| e.target_node)
            .collect();
        let source_linked: Vec<(NodeId, f32)> = self
            .bridge
            .scene
            .nodes()
            .iter()
            .filter(|n| n.visible && n.flow_rule.enabled && n.flow_rule.emit_tps > 0.0 && !incoming_targets.contains(&n.id))
            .map(|n| (n.id, n.flow_rule.emit_tps))
            .collect();
        for (nid, emit_tps) in source_linked {
            let log_scale = emit_tps.max(1.0).log10().clamp(0.0, 7.0); // 0 (1 TPS) .. 6 (1M TPS)
            let out_count_edges = self
                .bridge
                .scene
                .edges()
                .iter()
                .filter(|e| self.bridge.scene.is_edge_visible(e) && e.source_node == nid && e.target_node != nid)
                .count()
                .max(1);
            let is_single_rr = self
                .bridge
                .scene
                .get_node(nid)
                .is_some_and(|n| {
                    n.flow_rule.dispatch == rustflow_core::FlowDispatchMode::RoundRobin
                        && n.flow_rule.out_count == 1
                });
            // Smooth continuous rate: ~0.75/s at 10 TPS, ~1.4/s at 100 TPS, ~2.1/s at 10K TPS, capped at ~2.8/s at 1M+ TPS
            let base_rate = (0.45 + log_scale * 0.38).clamp(0.55, 2.8);
            let rate = if is_single_rr {
                (base_rate * (out_count_edges as f32).min(3.0)).clamp(0.9, 4.2)
            } else {
                base_rate
            };
            let pkt_vel = (0.42 + log_scale * 0.11).clamp(0.45, 1.10);
            let h = nid.wrapping_mul(0x9E37_79B9_7F4A_7C15);
            let node_phase = ((h >> 32) as u32 as f32) / (u32::MAX as f32);
            let phase = (now_sec as f32) * rate + node_phase;
            let cycle = phase.floor() as i64;
            let key = (nid ^ 0x5053_5243_u64, 0);
            if let Some(&prev) = self.linked_flow.last_free_cycles.get(&key) {
                if cycle > prev {
                    let hits = (cycle - prev).min(4);
                    let src_col = ColorRgba::new(0.15, 0.55, 0.96, 1.0);
                    for _ in 0..hits {
                        arrivals.push((nid, pkt_vel, src_col));
                    }
                }
            }
            self.linked_flow.last_free_cycles.insert(key, cycle);
        }

        // 2. Advance active linked-flow packets and detect arrivals.
        let mut completed: Vec<(EdgeId, f32, ColorRgba)> = Vec::new();
        for pkt in &mut self.linked_flow.packets {
            if pkt.delay > 0.0 {
                pkt.delay = (pkt.delay - dt).max(0.0);
            } else {
                pkt.progress += pkt.speed * dt;
                if pkt.progress >= 1.0 {
                    completed.push((pkt.edge_id, pkt.speed, pkt.color));
                }
            }
        }
        self.linked_flow.packets.retain(|p| {
            p.progress < 1.0 && self.bridge.scene.get_edge(p.edge_id).is_some()
        });

        for (eid, spd, col) in completed {
            if let Some(edge) = self.bridge.scene.get_edge(eid) {
                let dst = edge.target_node;
                if !matches!(edge.hit_effect, rustflow_core::NodeHitEffect::None) {
                    self.linked_flow
                        .recent_hits
                        .push((dst, eid, edge.hit_effect, col, 0.0));
                }
                if self
                    .bridge
                    .scene
                    .get_node(dst)
                    .is_some_and(|n| n.visible && n.flow_rule.enabled)
                {
                    arrivals.push((dst, spd, col));
                }
            }
        }

        // 3. Process arrivals through each node's FlowRule and spawn outgoing packets.
        for (nid, in_speed, in_col) in arrivals {
            let Some(rule) = self.bridge.scene.get_node(nid).map(|n| n.flow_rule) else {
                continue;
            };
            if !rule.enabled {
                continue;
            }
            let threshold = rule.in_count.max(1);
            let counter = self.linked_flow.counters.entry(nid).or_insert(0);
            *counter = counter.saturating_add(1);
            if *counter < threshold {
                continue;
            }
            *counter -= threshold;

            let mut out_edges: Vec<EdgeId> = self
                .bridge
                .scene
                .edges()
                .iter()
                .filter(|e| {
                    self.bridge.scene.is_edge_visible(e)
                        && e.source_node == nid
                        && e.target_node != nid
                        && matches!(e.animation, EdgeAnimation::None)
                })
                .map(|e| e.id)
                .collect();
            if out_edges.is_empty() {
                continue;
            }
            out_edges.sort_unstable();

            let emit_count = rule.out_count.clamp(1, 20);
            let mul = rule.out_speed_multiplier.clamp(0.1, 10.0);

            match rule.dispatch {
                rustflow_core::FlowDispatchMode::Broadcast => {
                    for oeid in out_edges {
                        if self.linked_flow.packets.len() >= 256 {
                            break;
                        }
                        let Some(oe) = self.bridge.scene.get_edge(oeid) else {
                            continue;
                        };
                        let (_, base_rate, base_col, base_r) = edge_anim_params(oe);
                        let cap_mul = self
                            .capacity_sim
                            .edges
                            .get(&oeid)
                            .map(|el| el.speed_multiplier.clamp(0.20, 1.0))
                            .unwrap_or(1.0);
                        let pkt_speed = if rule.sync_speed {
                            (in_speed * mul * cap_mul).clamp(0.12, 2.5)
                        } else {
                            (base_rate * mul * cap_mul).clamp(0.12, 2.5)
                        };
                        let pkt_col = if self
                            .capacity_sim
                            .edges
                            .get(&oeid)
                            .is_some_and(|el| el.overloaded)
                        {
                            ColorRgba::new(0.94, 0.27, 0.27, 1.0)
                        } else if matches!(oe.animation, EdgeAnimation::None) {
                            in_col
                        } else {
                            base_col
                        };
                        for burst_idx in 0..emit_count {
                            if self.linked_flow.packets.len() >= 256 {
                                break;
                            }
                            self.linked_flow.packets.push(LinkedFlowPacket {
                                edge_id: oeid,
                                progress: 0.0,
                                speed: pkt_speed,
                                color: pkt_col,
                                radius: base_r,
                                delay: burst_idx as f32 * 0.14,
                            });
                        }
                    }
                }
                rustflow_core::FlowDispatchMode::RoundRobin => {
                    // Distribute each emitted packet across outgoing edges in round-robin order
                    // so e.g. "1 -> 3 RR" fans out concurrently across all 3 edges instead of sequentially on 1 edge.
                    let cur = self.linked_flow.rr_cursor.entry(nid).or_insert(0);
                    let start_idx = *cur;
                    *cur = cur.wrapping_add(emit_count as usize);
                    for burst_idx in 0..emit_count {
                        if self.linked_flow.packets.len() >= 256 {
                            break;
                        }
                        let oeid = out_edges[(start_idx + burst_idx as usize) % out_edges.len()];
                        let Some(oe) = self.bridge.scene.get_edge(oeid) else {
                            continue;
                        };
                        let (_, base_rate, base_col, base_r) = edge_anim_params(oe);
                        let cap_mul = self
                            .capacity_sim
                            .edges
                            .get(&oeid)
                            .map(|el| el.speed_multiplier.clamp(0.20, 1.0))
                            .unwrap_or(1.0);
                        let pkt_speed = if rule.sync_speed {
                            (in_speed * mul * cap_mul).clamp(0.12, 2.5)
                        } else {
                            (base_rate * mul * cap_mul).clamp(0.12, 2.5)
                        };
                        let pkt_col = if self
                            .capacity_sim
                            .edges
                            .get(&oeid)
                            .is_some_and(|el| el.overloaded)
                        {
                            ColorRgba::new(0.94, 0.27, 0.27, 1.0)
                        } else if matches!(oe.animation, EdgeAnimation::None) {
                            in_col
                        } else {
                            base_col
                        };
                        let wave = (burst_idx as usize) / out_edges.len();
                        let lane = (burst_idx as usize) % out_edges.len();
                        self.linked_flow.packets.push(LinkedFlowPacket {
                            edge_id: oeid,
                            progress: 0.0,
                            speed: pkt_speed,
                            color: pkt_col,
                            radius: base_r,
                            delay: wave as f32 * 0.16 + lane as f32 * 0.04,
                        });
                    }
                }
            }
        }

        // 4. Advance hit-effect flash timers.
        for hit in &mut self.linked_flow.recent_hits {
            hit.4 += dt;
        }
        self.linked_flow.recent_hits.retain(|h| h.4 <= 0.42);
    }

    pub fn is_interacting(&self) -> bool {
        self.panning
            || self.orbiting_3d
            || self.dragging_z_node.is_some()
            || self.dragging_minimap
            || self.dragging_nodes
            || self.resizing_node.is_some()
            || self.connecting_from.is_some()
            || self.dragging_waypoint.is_some()
            || self.dragging_edge_end.is_some()
            || self.marquee_screen.is_some()
            || self.dragging_stencil.is_some()
            || self.target_zoom.is_some()
            || (self.last_time - self.last_zoom_at) < 0.25
    }

    #[allow(dead_code)]
    pub fn has_live_animations(&self) -> bool {
        if self.collab.active_duel.is_some() || self.bridge.active_transition.is_some() {
            return true;
        }
        for e in self.bridge.scene.edges() {
            if !matches!(e.animation, EdgeAnimation::None) {
                return true;
            }
        }
        for n in self.bridge.scene.nodes() {
            if n.style.border_anim {
                return true;
            }
        }
        false
    }

    pub fn new_blank_diagram(&mut self) {
        let w = self.bridge.viewport.screen_width.max(1280.0);
        let h = self.bridge.viewport.screen_height.max(720.0);
        self.bridge.document = rustflow_core::Document::new("Untitled Diagram", w, h);
        self.bridge.scene = SceneGraph::new();
        self.bridge.selection.clear();
        self.bridge.viewport.zoom = 1.0;
        self.bridge.viewport.pan = Point::ZERO;
        self.bridge.sync_active_page_to_document();
        self.image_textures.clear();
        self.image_texture_hashes.clear();
        self.undo_stack.clear();
        self.redo_stack.clear();
        self.inventory.active_file_id = None;
        self.inventory.active_file_name = "Untitled Diagram".to_string();
        self.inventory.save_as_name = "Untitled Diagram".to_string();
        if !self.collab.connected {
            let fresh = platform::generate_unique_room_id();
            self.collab_ws_url = platform::default_ws_url(&fresh);
            self.collab_room_input = fresh;
        }
        self.set_status("Created blank diagram");
        self.broadcast_scene_snapshot();
    }

    pub fn load_demo_scene(&mut self) {
        let w = self.bridge.viewport.screen_width.max(1280.0);
        let h = self.bridge.viewport.screen_height.max(720.0);
        self.bridge.document = rustflow_core::Document::new("RustFlow Architecture", w, h);
        self.bridge.document.active_page_mut().name = "Page-1: RustFlow Architecture".to_string();
        self.bridge.scene = build_dogfood_architecture_scene();
        self.bridge.scene.normalize_layer_order();
        self.bridge.selection.clear();
        self.fit_view();
        self.bridge.sync_active_page_to_document();
        self.undo_stack.clear();
        self.redo_stack.clear();
        self.set_status("Loaded sample architecture");
        self.broadcast_scene_snapshot();
    }

    pub fn load_flowchart_template(&mut self) {
        let w = self.bridge.viewport.screen_width.max(1280.0);
        let h = self.bridge.viewport.screen_height.max(720.0);
        self.bridge.document = rustflow_core::Document::new("Flowchart", w, h);
        self.bridge.document.active_page_mut().name = "Page-1: Flowchart".to_string();
        let mut s = SceneGraph::new();
        let a = Node::new_shape(1, "Start", Rect::new(140.0, 80.0, 140.0, 56.0), ShapeKind::RoundedRect);
        let b = Node::new_shape(2, "Valid?", Rect::new(140.0, 190.0, 140.0, 86.0), ShapeKind::Diamond);
        let c = Node::new_shape(3, "Process Data", Rect::new(360.0, 200.0, 160.0, 66.0), ShapeKind::ReactFlowCard);
        let d = Node::new_shape(4, "Retry", Rect::new(140.0, 330.0, 140.0, 56.0), ShapeKind::RoundedRect);
        for n in [a, b, c, d] {
            s.insert_node(n);
        }
        let mut e1 = Edge::new_bezier(10, 1, 2);
        e1.kind = EdgeKind::SmoothStep;
        let mut e2 = Edge::new_bezier(11, 2, 3);
        e2.kind = EdgeKind::SmoothStep;
        e2.label = "Yes".into();
        e2.animation = EdgeAnimation::MarchingAnts {
            speed: 45.0,
            dash_length: 8.0,
            gap_length: 5.0,
            reverse: false,
        };
        let mut e3 = Edge::new_bezier(12, 2, 4);
        e3.kind = EdgeKind::SmoothStep;
        e3.label = "No".into();
        for e in [e1, e2, e3] {
            s.insert_edge(e);
        }
        s.normalize_layer_order();
        self.bridge.scene = s;
        self.bridge.selection.clear();
        self.fit_view();
        self.bridge.sync_active_page_to_document();
        self.undo_stack.clear();
        self.redo_stack.clear();
        self.set_status("Loaded Flowchart template");
        self.broadcast_scene_snapshot();
    }

    pub fn selected_has_group(&self) -> bool {
        self.bridge
            .selection
            .selected_nodes
            .iter()
            .any(|&id| self.bridge.scene.get_node(id).and_then(|n| n.group_id).is_some())
    }

    pub fn selected_is_single_group(&self) -> bool {
        let sel = &self.bridge.selection.selected_nodes;
        if sel.len() < 2 {
            return false;
        }
        let Some(first_gid) = self.bridge.scene.get_node(sel[0]).and_then(|n| n.group_id) else {
            return false;
        };
        sel.iter()
            .all(|&id| self.bridge.scene.get_node(id).and_then(|n| n.group_id) == Some(first_gid))
    }

    pub fn expand_selection_to_groups(&mut self) {
        let mut gids: Vec<u64> = Vec::new();
        for &id in &self.bridge.selection.selected_nodes {
            if let Some(gid) = self.bridge.scene.get_node(id).and_then(|n| n.group_id) {
                if !gids.contains(&gid) {
                    gids.push(gid);
                }
            }
        }
        if gids.is_empty() {
            return;
        }
        let members: Vec<NodeId> = self
            .bridge
            .scene
            .nodes()
            .iter()
            .filter(|n| n.visible && n.group_id.is_some_and(|g| gids.contains(&g)))
            .map(|n| n.id)
            .collect();
        for mid in members {
            if !self.bridge.selection.selected_nodes.contains(&mid) {
                self.bridge.selection.selected_nodes.push(mid);
            }
        }
    }

    pub fn group_selected_nodes(&mut self) {
        self.expand_selection_to_groups();
        let ids = self.bridge.selection.selected_nodes.clone();
        if ids.len() < 2 {
            self.set_status("Select 2 or more symbols to group");
            return;
        }
        self.push_undo();
        let gid = self.bridge.scene.allocate_id();
        for &id in &ids {
            if let Some(n) = self.bridge.scene.get_node_mut(id) {
                n.group_id = Some(gid);
            }
        }
        self.mark_dirty();
        self.set_status(format!("Grouped {} items (Ctrl+Shift+G to ungroup)", ids.len()));
        self.broadcast_scene_snapshot();
    }

    pub fn ungroup_selected_nodes(&mut self) {
        let mut gids: Vec<u64> = Vec::new();
        for &id in &self.bridge.selection.selected_nodes {
            if let Some(gid) = self.bridge.scene.get_node(id).and_then(|n| n.group_id) {
                if !gids.contains(&gid) {
                    gids.push(gid);
                }
            }
        }
        if gids.is_empty() {
            self.set_status("Selected items are not grouped");
            return;
        }
        self.push_undo();
        let mut count = 0usize;
        let all_ids: Vec<NodeId> = self
            .bridge
            .scene
            .nodes()
            .iter()
            .filter(|n| n.group_id.is_some_and(|g| gids.contains(&g)))
            .map(|n| n.id)
            .collect();
        for id in all_ids {
            if let Some(n) = self.bridge.scene.get_node_mut(id) {
                n.group_id = None;
                count += 1;
            }
        }
        self.mark_dirty();
        self.set_status(format!("Ungrouped {} items", count));
        self.broadcast_scene_snapshot();
    }

    pub fn apply_diagram_template(&mut self, template_id: &str, variant_id: &str, append: bool) {
        let tpl = crate::templates::TEMPLATES
            .iter()
            .find(|t| t.id == template_id);
        let title = tpl.map(|t| t.name).unwrap_or("Template");
        let variant_label = tpl
            .and_then(|t| t.variants.iter().find(|v| v.id == variant_id))
            .map(|v| v.label)
            .unwrap_or(variant_id);

        self.push_undo();
        let (ox, oy) = if append {
            if let Some(b) = self.bridge.scene.world_bounds() {
                (b.x, b.y + b.height + 90.0)
            } else {
                (0.0, 0.0)
            }
        } else {
            self.bridge.scene = SceneGraph::new();
            self.linked_flow.clear();
            (0.0, 0.0)
        };

        let created = crate::templates::instantiate_template(
            &mut self.bridge.scene,
            template_id,
            variant_id,
            self.template_config,
            ox,
            oy,
        );
        self.bridge.scene.normalize_layer_order();
        self.bridge.scene.rebuild_spatial_index();

        self.bridge.selection.clear();
        if append {
            for nid in &created {
                self.bridge.selection.selected_nodes.push(*nid);
            }
        }
        self.fit_view();
        self.bridge.sync_active_page_to_document();
        self.mark_dirty();
        self.set_status(format!(
            "{} template: {} ({})",
            if append { "Inserted" } else { "Loaded" },
            title,
            variant_label
        ));
        self.broadcast_scene_snapshot();
    }

    pub fn spawn_stencil_at_world(
        &mut self,
        label: &str,
        w: f32,
        h: f32,
        shape: ShapeKind,
        icon: Option<SymbolIcon>,
        layers: Vec<SymbolLayer>,
        world_center: Point,
    ) {
        self.push_undo();
        let id = self.bridge.scene.allocate_id();
        let mut x = world_center.x - w * 0.5;
        let mut y = world_center.y - h * 0.5;
        if self.snap_to_grid {
            let g = self.bridge.viewport.grid_size.max(4.0);
            x = (x / g).round() * g;
            y = (y / g).round() * g;
        }
        let mut node = Node::new_shape(id, label, Rect::new(x, y, w, h), shape);
        node.icon = icon;
        node.custom_layers = layers;
        if label.eq_ignore_ascii_case("Instance Group") {
            node.instance_count = 3;
            node.body = "3x Instances".to_string();
        }
        if let Some(ref drag) = self.dragging_stencil {
            if let Some(fill) = drag.fill {
                node.style.fill = fill;
            }
            if let Some(stroke) = drag.stroke {
                node.style.stroke = stroke;
            }
        }
        self.bridge.scene.insert_node(node);
        self.bridge.scene.normalize_layer_order();
        self.bridge.selection.select_node(id, false);
        self.broadcast_scene_snapshot();
    }

    pub fn spawn_global_symbol_at_world(&mut self, sym: &AdminGlobalSymbol, world_center: Point) {
        self.push_undo();
        let id = self.bridge.scene.allocate_id();
        let w = if sym.width.is_finite() {
            sym.width.clamp(32.0, 640.0)
        } else {
            140.0
        };
        let h = if sym.height.is_finite() {
            sym.height.clamp(32.0, 640.0)
        } else {
            88.0
        };
        let mut x = world_center.x - w * 0.5;
        let mut y = world_center.y - h * 0.5;
        if self.snap_to_grid {
            let g = self.bridge.viewport.grid_size.max(4.0);
            x = (x / g).round() * g;
            y = (y / g).round() * g;
        }
        let img_bytes = sym.image_b64.as_deref().and_then(decode_base64_image);
        let shape = parse_shape_kind(&sym.shape);
        let mut node = Node::new_shape(id, &sym.label, Rect::new(x, y, w, h), shape);
        if let Some(fill) = parse_hex_color(&sym.fill_hex) {
            node.style.fill = fill;
        }
        if let Some(stroke) = parse_hex_color(&sym.stroke_hex) {
            node.style.stroke = stroke;
        }
        if sym.depth_25d.is_finite() && sym.depth_25d > 0.0 {
            node.style.depth_25d = sym.depth_25d.clamp(0.0, 48.0);
        }
        if sym.height_3d.is_finite() && sym.height_3d > 0.0 {
            node.style.height_3d = sym.height_3d.clamp(0.0, 120.0);
        }
        node.image_data = img_bytes;
        self.bridge.scene.insert_node(node);
        self.bridge.scene.normalize_layer_order();
        self.bridge.selection.select_node(id, false);
        self.broadcast_scene_snapshot();
    }

    #[allow(dead_code)]
    pub fn apply_default_edge_style(&self, edge: &mut Edge) {
        edge.kind = self.default_edge_kind;
        edge.arrow = self.default_edge_arrow;
        edge.animation = self.default_edge_animation(edge.stroke);
        edge.hit_effect = match self.admin_config.defaults.default_hit_effect.as_str() {
            "glow" => rustflow_core::NodeHitEffect::PulseGlow,
            "ripple" => rustflow_core::NodeHitEffect::RippleRing,
            "bounce" => rustflow_core::NodeHitEffect::Bounce,
            "spark" => rustflow_core::NodeHitEffect::SparkBurst,
            "error_shake" => rustflow_core::NodeHitEffect::ErrorShake,
            "warning_alert" => rustflow_core::NodeHitEffect::WarningAlert,
            _ => rustflow_core::NodeHitEffect::None,
        };
    }

    pub fn spawn_custom_stencil_at_world(&mut self, c: &CustomStencil, world_center: Point) {
        self.push_undo();
        let id = self.bridge.scene.allocate_id();
        let w = c.width.clamp(32.0, 640.0);
        let h = c.height.clamp(32.0, 640.0);
        let mut x = world_center.x - w * 0.5;
        let mut y = world_center.y - h * 0.5;
        if self.snap_to_grid {
            let g = self.bridge.viewport.grid_size.max(4.0);
            x = (x / g).round() * g;
            y = (y / g).round() * g;
        }
        let img_bytes = c.image_bytes();
        let shape = if img_bytes.is_some() && c.layers.is_empty() {
            ShapeKind::ImageNode
        } else {
            c.shape.clone()
        };
        let mut node = Node::new_shape(id, &c.label, Rect::new(x, y, w, h), shape);
        node.custom_layers = c.layers.clone();
        node.image_data = img_bytes;
        node.style.depth_25d = c.depth_25d;
        node.style.height_3d = c.height_3d;
        self.bridge.scene.insert_node(node);
        self.bridge.scene.normalize_layer_order();
        self.bridge.selection.select_node(id, false);
        self.broadcast_scene_snapshot();
    }

    pub fn active_custom_stencil_count(&self) -> usize {
        self.custom_stencils.iter().filter(|c| !c.deleted).count()
    }

    pub fn upsert_custom_stencil(
        &mut self,
        mut stencil: CustomStencil,
        ctx: &egui::Context,
    ) -> Result<(), String> {
        let now_ms = platform::now_unix_ms();
        stencil.updated_at = now_ms;
        stencil.deleted = false;
        let stencil_id = stencil.id.clone();

        let mut candidate = self.custom_stencils.clone();
        if let Some(pos) = candidate.iter().position(|c| c.id == stencil_id) {
            candidate[pos] = stencil;
        } else {
            candidate.push(stencil);
        }
        purge_old_tombstones(&mut candidate, now_ms);

        let json = serde_json::to_string(&candidate)
            .map_err(|e| format!("Failed to serialize custom symbols: {e}"))?;
        if json.len() > MAX_CUSTOM_SYMBOLS_JSON_BYTES {
            return Err(format!(
                "Custom symbols library exceeds 3.5 MB budget ({:.1} MB). Delete unused symbols or use smaller images.",
                json.len() as f64 / 1_000_000.0
            ));
        }

        self.custom_stencils = candidate;
        self.custom_stencil_textures.remove(&stencil_id);
        if let Err(err) = platform::save_custom_symbols_local(&json) {
            self.set_status(format!("Local symbol save failed: {err}"));
        }
        if self.inventory.user.is_some() {
            self.custom_symbols_drive_dirty = true;
            self.custom_symbols_last_changed_at = self.last_time;
            ctx.request_repaint_after(std::time::Duration::from_millis(500));
        }
        Ok(())
    }

    pub fn delete_custom_stencil(&mut self, idx: usize, ctx: &egui::Context) {
        let Some(c) = self.custom_stencils.get_mut(idx) else {
            return;
        };
        let label = c.label.clone();
        let id = c.id.clone();
        c.deleted = true;
        c.updated_at = platform::now_unix_ms();
        c.image_b64 = None;
        c.layers.clear();
        self.custom_stencil_textures.remove(&id);
        let save_res = self.persist_custom_symbols(ctx);
        if save_res.is_ok() {
            self.set_status(format!("Deleted custom symbol '{label}'"));
        }
    }

    pub fn persist_custom_symbols(&mut self, ctx: &egui::Context) -> Result<(), String> {
        let now_ms = platform::now_unix_ms();
        purge_old_tombstones(&mut self.custom_stencils, now_ms);
        let json = serde_json::to_string(&self.custom_stencils)
            .map_err(|e| format!("Failed to serialize custom symbols: {e}"))?;
        if json.len() > MAX_CUSTOM_SYMBOLS_JSON_BYTES {
            let msg = format!(
                "Custom symbols library exceeds 3.5 MB budget ({:.1} MB). Delete unused symbols or use smaller images.",
                json.len() as f64 / 1_000_000.0
            );
            self.set_status(msg.clone());
            return Err(msg);
        }
        if let Err(err) = platform::save_custom_symbols_local(&json) {
            let msg = format!("Local symbol save failed: {err}");
            self.set_status(msg.clone());
            return Err(msg);
        }
        if self.inventory.user.is_some() {
            self.custom_symbols_drive_dirty = true;
            self.custom_symbols_last_changed_at = self.last_time;
            ctx.request_repaint_after(std::time::Duration::from_millis(500));
        }
        Ok(())
    }

    fn tick_custom_symbols_sync(&mut self, ctx: &egui::Context) {
        if !self.custom_symbols_drive_dirty || self.inventory.user.is_none() {
            return;
        }
        let elapsed = self.last_time - self.custom_symbols_last_changed_at;
        if elapsed < CUSTOM_SYMBOLS_DRIVE_DEBOUNCE_SECS {
            let rem_ms = ((CUSTOM_SYMBOLS_DRIVE_DEBOUNCE_SECS - elapsed.max(0.0)) * 1000.0)
                .clamp(100.0, 2000.0) as u64;
            ctx.request_repaint_after(std::time::Duration::from_millis(rem_ms));
            return;
        }
        self.custom_symbols_drive_dirty = false;
        let now_ms = platform::now_unix_ms();
        purge_old_tombstones(&mut self.custom_stencils, now_ms);
        match serde_json::to_string(&self.custom_stencils) {
            Ok(json) => {
                if json.len() > MAX_CUSTOM_SYMBOLS_JSON_BYTES {
                    self.set_status(format!(
                        "Cannot sync custom symbols to Drive: library exceeds 3.5 MB ({:.1} MB)",
                        json.len() as f64 / 1_000_000.0
                    ));
                    return;
                }
                self.inventory.save_custom_symbols_to_drive(json, ctx.clone());
            }
            Err(e) => {
                self.set_status(format!("Failed to serialize custom symbols: {e}"));
            }
        }
    }

    pub fn open_symbol_studio_new(&mut self) {
        self.sym_editing_id = None;
        self.sym_editing_node_id = None;
        self.sym_name = "Custom Symbol".to_string();
        self.sym_w = 160.0;
        self.sym_h = 96.0;
        self.sym_depth_25d = 0.0;
        self.sym_height_3d = 28.0;
        self.sym_layers = vec![SymbolLayer {
            shape: ShapeKind::RoundedRect,
            x: 0.1,
            y: 0.15,
            w: 0.8,
            h: 0.7,
            fill: ColorRgba::WHITE,
            stroke: ColorRgba::new(0.0, 0.0, 0.5, 1.0),
            z_offset: 0.0,
            depth: 20.0,
            stroke_width: 1.8,
        }];
        self.sym_selected_layer = Some(0);
        self.sym_image_bytes = None;
        self.sym_image_tex = None;
        self.show_symbol_studio = true;
    }

    pub fn open_symbol_studio_edit(&mut self, idx: usize, ctx: &egui::Context) {
        let Some(c) = self.custom_stencils.get(idx).cloned() else {
            return;
        };
        self.sym_editing_id = Some(c.id.clone());
        self.sym_editing_node_id = None;
        self.sym_name = c.label.clone();
        self.sym_w = c.width;
        self.sym_h = c.height;
        self.sym_depth_25d = c.depth_25d;
        self.sym_height_3d = c.height_3d;
        self.sym_layers = c.layers.clone();
        self.sym_selected_layer = if self.sym_layers.is_empty() { None } else { Some(0) };
        if let Some(bytes) = c.image_bytes() {
            if bytes.len() <= SYMBOL_IMAGE_TARGET_BYTES {
                if let Ok(img) = decode_image_bounded(&bytes) {
                    let rgba = img.to_rgba8();
                    let (iw, ih) = rgba.dimensions();
                    if iw.max(ih) <= SYMBOL_IMAGE_MAX_SIDE {
                        let color_img = egui::ColorImage::from_rgba_unmultiplied(
                            [iw as usize, ih as usize],
                            rgba.as_raw(),
                        );
                        let tex = ctx.load_texture(
                            format!("sym_studio_img_{}", hash_image_bytes(&bytes)),
                            color_img,
                            egui::TextureOptions::LINEAR,
                        );
                        self.sym_image_bytes = Some(bytes);
                        self.sym_image_tex = Some(tex);
                    } else {
                        self.apply_symbol_image_bytes(c.label, bytes, ctx);
                    }
                } else {
                    self.sym_image_bytes = None;
                    self.sym_image_tex = None;
                }
            } else {
                self.apply_symbol_image_bytes(c.label, bytes, ctx);
            }
        } else {
            self.sym_image_bytes = None;
            self.sym_image_tex = None;
        }
        self.show_symbol_studio = true;
    }

    /// Captures the currently selected node(s) on the canvas into Symbol Studio as editable layers / image.
    pub fn open_symbol_studio_from_selection(&mut self, ctx: &egui::Context) {
        let selected: Vec<Node> = self
            .bridge
            .selection
            .selected_nodes
            .iter()
            .filter_map(|&id| self.bridge.scene.get_node(id).cloned())
            .collect();
        if selected.is_empty() {
            self.open_symbol_studio_new();
            return;
        }
        self.sym_editing_id = None;
        self.sym_image_bytes = None;
        self.sym_image_tex = None;
        if selected.len() == 1 {
            let n = &selected[0];
            self.sym_editing_node_id = Some(n.id);
            self.sym_name = if n.title.trim().is_empty() {
                "Custom Symbol".to_string()
            } else {
                n.title.clone()
            };
            self.sym_w = n.bounds.width.clamp(48.0, 420.0);
            self.sym_h = n.bounds.height.clamp(48.0, 320.0);
            self.sym_depth_25d = n.style.depth_25d;
            self.sym_height_3d = if n.style.height_3d > 0.5 { n.style.height_3d } else { 28.0 };
            if !n.custom_layers.is_empty() {
                self.sym_layers = n.custom_layers.clone();
            } else if n.image_data.is_some() {
                self.sym_layers = Vec::new();
            } else {
                self.sym_layers = vec![SymbolLayer {
                    shape: n.shape.clone(),
                    x: 0.08,
                    y: 0.08,
                    w: 0.84,
                    h: 0.84,
                    fill: n.style.fill,
                    stroke: n.style.stroke,
                    z_offset: 0.0,
                    depth: if n.style.height_3d > 0.5 { n.style.height_3d } else if n.style.depth_25d > 0.5 { n.style.depth_25d } else { 22.0 },
                    stroke_width: n.style.stroke_width.max(1.2),
                }];
            }
            if let Some(bytes) = n.image_data.clone() {
                self.apply_symbol_image_bytes(self.sym_name.clone(), bytes, ctx);
            }
        } else {
            self.sym_editing_node_id = None;
            let mut min_x = f32::INFINITY;
            let mut min_y = f32::INFINITY;
            let mut max_x = f32::NEG_INFINITY;
            let mut max_y = f32::NEG_INFINITY;
            for n in &selected {
                min_x = min_x.min(n.bounds.x);
                min_y = min_y.min(n.bounds.y);
                max_x = max_x.max(n.bounds.right());
                max_y = max_y.max(n.bounds.bottom());
            }
            let span_w = (max_x - min_x).max(1.0);
            let span_h = (max_y - min_y).max(1.0);
            let mut sorted = selected.clone();
            sorted.sort_by_key(|n| n.z_index);
            let mut layers = Vec::new();
            for (idx, n) in sorted.iter().enumerate() {
                if !n.custom_layers.is_empty() {
                    for l in &n.custom_layers {
                        layers.push(SymbolLayer {
                            shape: l.shape.clone(),
                            x: ((n.bounds.x + l.x * n.bounds.width - min_x) / span_w).clamp(0.0, 0.98),
                            y: ((n.bounds.y + l.y * n.bounds.height - min_y) / span_h).clamp(0.0, 0.98),
                            w: ((l.w * n.bounds.width) / span_w).clamp(0.04, 1.0),
                            h: ((l.h * n.bounds.height) / span_h).clamp(0.04, 1.0),
                            fill: l.fill,
                            stroke: l.stroke,
                            z_offset: l.z_offset + (idx as f32) * 8.0,
                            depth: if l.depth > 0.5 { l.depth } else { 18.0 },
                            stroke_width: l.stroke_width,
                        });
                    }
                } else {
                    layers.push(SymbolLayer {
                        shape: n.shape.clone(),
                        x: ((n.bounds.x - min_x) / span_w).clamp(0.0, 0.98),
                        y: ((n.bounds.y - min_y) / span_h).clamp(0.0, 0.98),
                        w: (n.bounds.width / span_w).clamp(0.04, 1.0),
                        h: (n.bounds.height / span_h).clamp(0.04, 1.0),
                        fill: n.style.fill,
                        stroke: n.style.stroke,
                        z_offset: (idx as f32) * 10.0,
                        depth: if n.style.height_3d > 0.5 { n.style.height_3d } else if n.style.depth_25d > 0.5 { n.style.depth_25d } else { 20.0 },
                        stroke_width: n.style.stroke_width.max(1.2),
                    });
                }
            }
            self.sym_name = format!("Composite ({} shapes)", selected.len());
            self.sym_w = span_w.clamp(80.0, 360.0);
            self.sym_h = span_h.clamp(60.0, 280.0);
            self.sym_depth_25d = 0.0;
            self.sym_height_3d = 28.0;
            self.sym_layers = layers;
        }
        self.sym_selected_layer = if self.sym_layers.is_empty() { None } else { Some(0) };
        self.show_symbol_studio = true;
    }

    pub fn trigger_symbol_image_upload(&mut self, ctx: &egui::Context) {
        if let Some((name, bytes)) = platform::pick_image_file_sync() {
            self.apply_symbol_image_bytes(name, bytes, ctx);
        } else {
            platform::trigger_wasm_image_picker(
                None,
                Rc::clone(&self.pending_symbol_image_upload),
                ctx.clone(),
            );
        }
    }

    pub fn apply_symbol_image_bytes(
        &mut self,
        name: String,
        bytes: Vec<u8>,
        ctx: &egui::Context,
    ) {
        let (optimized_bytes, decoded) =
            match optimize_image_bytes(&bytes, SYMBOL_IMAGE_MAX_SIDE, Some(SYMBOL_IMAGE_TARGET_BYTES))
            {
                Ok(res) => res,
                Err(err) => {
                    self.set_status(format!("Invalid symbol image: {err}"));
                    return;
                }
            };
        let (iw, ih) = decoded.dimensions();
        let color_img = egui::ColorImage::from_rgba_unmultiplied(
            [iw as usize, ih as usize],
            decoded.as_raw(),
        );
        let tex = ctx.load_texture(
            format!("sym_studio_img_{}", hash_image_bytes(&optimized_bytes)),
            color_img,
            egui::TextureOptions::LINEAR,
        );
        if self.sym_name == "Custom Symbol" || self.sym_name == "Custom Service" || self.sym_name.trim().is_empty() {
            let stem = name.rsplit_once('.').map(|(a, _)| a).unwrap_or(&name);
            self.sym_name = stem.chars().take(32).collect();
        }
        self.sym_image_bytes = Some(optimized_bytes);
        self.sym_image_tex = Some(tex);
    }

    pub fn spawn_stencil_at_center(
        &mut self,
        label: &str,
        w: f32,
        h: f32,
        shape: ShapeKind,
        icon: Option<SymbolIcon>,
    ) {
        let center = self.bridge.viewport.screen_to_world(Point::new(
            self.bridge.viewport.screen_width * 0.5,
            self.bridge.viewport.screen_height * 0.5,
        ));
        let offset = ((self.bridge.scene.nodes().len() % 6) as f32) * 18.0;
        self.spawn_stencil_at_world(
            label,
            w,
            h,
            shape,
            icon,
            Vec::new(),
            Point::new(center.x + offset, center.y + offset),
        );
    }

    pub fn fit_view(&mut self) {
        let mut bounds: Option<Rect> = None;
        for n in self.bridge.scene.nodes() {
            if !n.visible {
                continue;
            }
            bounds = Some(match bounds {
                Some(acc) => acc.union(&n.bounds),
                None => n.bounds,
            });
        }
        let Some(rect) = bounds else {
            self.bridge.viewport.zoom = 1.0;
            self.bridge.viewport.pan = Point::ZERO;
            return;
        };
        let padded = rect.expand(48.0);
        let sw = self.bridge.viewport.screen_width.max(320.0);
        let sh = self.bridge.viewport.screen_height.max(240.0);
        let zoom = (sw / padded.width.max(1.0))
            .min(sh / padded.height.max(1.0))
            .clamp(0.15, 2.0);
        self.bridge.viewport.zoom = zoom;
        self.bridge.viewport.pan = Point::new(
            (sw - padded.width * zoom) * 0.5 - padded.x * zoom,
            (sh - padded.height * zoom) * 0.5 - padded.y * zoom,
        );
    }

    pub fn zoom_step(&mut self, factor: f32) {
        let cx = self.bridge.viewport.screen_width * 0.5;
        let cy = self.bridge.viewport.screen_height * 0.5;
        let nz = (self.bridge.viewport.zoom * factor).clamp(0.15, 4.0);
        self.last_zoom_at = self.last_time;
        self.bridge.zoom_at(nz, cx, cy);
    }

    pub fn duplicate_selection(&mut self) {
        let ids = self.bridge.selection.selected_nodes.clone();
        if ids.is_empty() {
            return;
        }
        self.push_undo();
        let mut new_ids = Vec::new();
        for id in ids {
            if let Some(orig) = self.bridge.scene.get_node(id).cloned() {
                let nid = self.bridge.scene.allocate_id();
                let mut dup = orig;
                dup.id = nid;
                dup.bounds.x += 28.0;
                dup.bounds.y += 28.0;
                dup.rebuild_ports();
                self.bridge.scene.insert_node(dup);
                new_ids.push(nid);
            }
        }
        self.bridge.scene.normalize_layer_order();
        self.bridge.selection.clear();
        self.bridge.selection.selected_nodes = new_ids;
        self.broadcast_scene_snapshot();
    }

    pub fn delete_selection(&mut self) {
        let nids: Vec<NodeId> = self
            .bridge
            .selection
            .selected_nodes
            .iter()
            .copied()
            .filter(|&id| self.bridge.scene.get_node(id).is_some_and(|n| !n.locked))
            .collect();
        let skipped_locked = nids.len() < self.bridge.selection.selected_nodes.len();
        let eids = self.bridge.selection.selected_edges.clone();
        if nids.is_empty() && eids.is_empty() {
            if skipped_locked {
                self.set_status("Locked items cannot be deleted — right-click to Unlock");
            }
            return;
        }
        self.push_undo();
        for id in nids {
            self.bridge.scene.delete_node_respecting_scenario(id);
        }
        for id in eids {
            self.bridge.scene.delete_edge_respecting_scenario(id);
        }
        if skipped_locked {
            self.bridge
                .selection
                .selected_nodes
                .retain(|&id| self.bridge.scene.get_node(id).is_some_and(|n| n.locked));
            self.bridge.selection.selected_edges.clear();
            self.set_status("Locked items were kept — right-click to Unlock");
        } else {
            self.bridge.selection.clear();
        }
        self.broadcast_scene_snapshot();
    }

    fn current_export_bg(&self) -> ExportBgStyle {
        if !self.show_grid {
            return ExportBgStyle::None;
        }
        match self.bg_style {
            CanvasBgStyle::Dots => ExportBgStyle::Dots,
            CanvasBgStyle::Grid => ExportBgStyle::Grid,
            CanvasBgStyle::Crosshair => ExportBgStyle::Crosshair,
            CanvasBgStyle::Isometric => ExportBgStyle::Isometric,
            CanvasBgStyle::None => ExportBgStyle::None,
        }
    }

    fn current_export_clear_and_bg(&self) -> ([u8; 4], ExportBgStyle) {
        if self.export_transparent {
            ([0, 0, 0, 0], ExportBgStyle::None)
        } else {
            (canvas_clear_rgba(self.theme_mode), self.current_export_bg())
        }
    }

    pub fn copy_diagram_png(&mut self) {
        let (clear, bg) = self.current_export_clear_and_bg();
        let cam = if self.camera_3d.is_active() {
            Some(self.camera_3d)
        } else {
            None
        };
        let (w, h) = compute_export_dimensions(&self.bridge.scene, 2.0, 36.0, 800, 480, 3200, 2000);
        match export_png_bytes_with_camera(&self.bridge.scene, w, h, 0.0, clear, bg, cam) {
            Ok(bytes) => match platform::copy_png_to_clipboard(&bytes) {
                Ok(msg) => self.set_status(msg),
                Err(err) => self.set_status(err),
            },
            Err(err) => self.set_status(format!("PNG error: {err}")),
        }
    }

    pub fn copy_diagram_gif(&mut self) {
        let (clear, bg) = self.current_export_clear_and_bg();
        let cam = if self.camera_3d.is_active() {
            Some(self.camera_3d)
        } else {
            None
        };
        let (w, h) = compute_export_dimensions(&self.bridge.scene, 1.5, 36.0, 720, 420, 1080, 720);
        match export_animated_gif_bytes_with_camera(&self.bridge.scene, w, h, 16, 10, clear, bg, cam) {
            Ok(bytes) => match platform::copy_animated_gif_or_save(&bytes) {
                Ok(msg) => self.set_status(msg),
                Err(err) => self.set_status(err),
            },
            Err(err) => self.set_status(format!("GIF error: {err}")),
        }
    }

    fn current_canvas_bg_meta(&self) -> rustflow_core::CanvasBackgroundMeta {
        let bg_style = match self.bg_style {
            CanvasBgStyle::Dots => "dots",
            CanvasBgStyle::Grid => "grid",
            CanvasBgStyle::Crosshair => "crosshair",
            CanvasBgStyle::Isometric => "isometric",
            CanvasBgStyle::None => "none",
        }
        .to_string();
        let theme_mode = match self.theme_mode {
            ThemeMode::Light => "light",
            ThemeMode::Dark => "dark",
            ThemeMode::HighContrast => "high_contrast",
        }
        .to_string();
        rustflow_core::CanvasBackgroundMeta {
            bg_style,
            show_grid: self.show_grid,
            theme_mode,
        }
    }

    fn apply_document_canvas_bg(&mut self) {
        let Some(meta) = self.bridge.document.canvas_bg.clone() else {
            return;
        };
        self.bg_style = match meta.bg_style.trim().to_ascii_lowercase().as_str() {
            "dots" => CanvasBgStyle::Dots,
            "grid" => CanvasBgStyle::Grid,
            "crosshair" => CanvasBgStyle::Crosshair,
            "isometric" => CanvasBgStyle::Isometric,
            "none" => CanvasBgStyle::None,
            _ => self.bg_style,
        };
        self.show_grid = meta.show_grid;
        self.theme_mode = match meta.theme_mode.trim().to_ascii_lowercase().as_str() {
            "dark" => ThemeMode::Dark,
            "high_contrast" => ThemeMode::HighContrast,
            "light" => ThemeMode::Light,
            _ => self.theme_mode,
        };
        self.bg_tile_tex = None;
    }

    pub fn serialize_full_document_json(&mut self) -> Result<String, String> {
        self.bridge.sync_active_page_to_document();
        self.bridge.document.canvas_bg = Some(self.current_canvas_bg_meta());
        export_document_serde_json(&self.bridge.document).map_err(|e| e.to_string())
    }

    pub fn export_json_file(&mut self) {
        match self.serialize_full_document_json() {
            Ok(json) => match platform::save_local_json_in_place("diagram.bohat.json", json.as_bytes()) {
                Ok(msg) => {
                    self.mark_clean();
                    platform::clear_local_autosave();
                    self.status_message = msg;
                }
                Err(err) => self.status_message = err,
            },
            Err(err) => self.status_message = format!("JSON error: {err}"),
        }
    }

    pub fn load_starter_template(&mut self, name: &str, mermaid: &str) {
        match import_mermaid_flowchart(mermaid) {
            Ok(scene) => {
                let w = self.bridge.viewport.screen_width.max(1280.0);
                let h = self.bridge.viewport.screen_height.max(720.0);
                self.bridge.document = rustflow_core::Document::new(name, w, h);
                self.bridge.document.active_page_mut().name = format!("Page-1: {name}");
                self.bridge.scene = scene;
                self.bridge.selection.clear();
                self.fit_view();
                self.pending_fit_view = true;
                self.bridge.sync_active_page_to_document();
                self.undo_stack.clear();
                self.redo_stack.clear();
                self.inventory.active_file_id = None;
                self.inventory.active_file_name = name.to_string();
                self.inventory.save_as_name = name.to_string();
                self.show_welcome = false;
                self.mark_dirty();
                self.set_status(format!("Loaded template: {name}"));
                self.broadcast_scene_snapshot();
            }
            Err(err) => self.set_status(format!("Template error: {err}")),
        }
    }

    pub fn open_mermaid_modal(&mut self) {
        if !self.bridge.scene.nodes().is_empty() {
            self.mermaid_text = export_mermaid_flowchart(&self.bridge.scene);
        }
        self.mermaid_error = None;
        self.show_mermaid_modal = true;
    }

    pub fn apply_mermaid_import(&mut self) {
        match import_mermaid_flowchart(&self.mermaid_text) {
            Ok(scene) => {
                self.push_undo();
                self.bridge.scene = scene;
                self.bridge.selection.clear();
                self.fit_view();
                self.pending_fit_view = true;
                self.bridge.sync_active_page_to_document();
                self.show_mermaid_modal = false;
                self.mermaid_error = None;
                self.set_status("Imported Mermaid flowchart");
                self.broadcast_scene_snapshot();
            }
            Err(err) => {
                self.mermaid_error = Some(err.to_string());
            }
        }
    }

    pub fn restore_recovered_draft(&mut self) {
        if let Some(json) = self.recovered_draft.take() {
            self.load_diagram_text("Recovered Draft", &json);
            self.pending_fit_view = true;
            self.mark_dirty();
            self.set_status("Restored unsaved local draft");
        }
    }

    pub fn dismiss_recovered_draft(&mut self) {
        self.recovered_draft = None;
        platform::clear_local_autosave();
    }

    fn tick_autosave(&mut self, ctx: &egui::Context) {
        if !self.is_dirty || self.is_interacting() {
            return;
        }
        let now = self.last_time;
        if now - self.last_edit_at >= 1.8 && now - self.last_local_autosave_at >= 1.8 {
            if let Ok(json) = self.serialize_full_document_json() {
                platform::save_local_autosave(&json);
                self.last_local_autosave_at = now;
            }
        }
        if self.autosave_to_drive
            && !self.inventory.loading
            && self.inventory.user.is_some()
            && self.inventory.active_file_id.is_some()
            && now - self.last_edit_at >= 4.0
            && now - self.last_drive_autosave_at >= 4.0
        {
            self.last_drive_autosave_at = now;
            if let Some(fid) = self.inventory.active_file_id.clone() {
                let name = self.inventory.active_file_name.clone();
                let folder = self.inventory.active_folder_id.clone();
                self.save_current_to_drive(Some(fid), folder, name, ctx);
            }
        }
    }

    pub fn export_drawio_file(&mut self) {
        let xml = export_drawio_xml(&self.bridge.scene, "Page-1");
        match platform::save_bytes_dialog("diagram.drawio", xml.as_bytes()) {
            Ok(msg) => self.status_message = msg,
            Err(err) => self.status_message = err,
        }
    }

    pub fn export_svg_file(&mut self) {
        let (clear, bg) = self.current_export_clear_and_bg();
        let svg = export_animated_svg_with_bg(&self.bridge.scene, clear, bg);
        match platform::save_bytes_dialog("diagram.svg", svg.as_bytes()) {
            Ok(msg) => self.status_message = msg,
            Err(err) => self.status_message = err,
        }
    }

    pub fn export_png_file(&mut self) {
        let (clear, bg) = self.current_export_clear_and_bg();
        let cam = if self.camera_3d.is_active() {
            Some(self.camera_3d)
        } else {
            None
        };
        let (w, h) = compute_export_dimensions(&self.bridge.scene, 2.0, 36.0, 960, 540, 3840, 2400);
        match export_png_bytes_with_camera(&self.bridge.scene, w, h, 0.0, clear, bg, cam) {
            Ok(bytes) => match platform::save_bytes_dialog("diagram-2x.png", &bytes) {
                Ok(msg) => self.set_status(msg),
                Err(err) => self.set_status(err),
            },
            Err(err) => self.set_status(format!("PNG error: {err}")),
        }
    }

    pub fn export_gif_file(&mut self) {
        let (clear, bg) = self.current_export_clear_and_bg();
        let cam = if self.camera_3d.is_active() {
            Some(self.camera_3d)
        } else {
            None
        };
        let (w, h) = compute_export_dimensions(&self.bridge.scene, 1.5, 36.0, 800, 480, 1200, 800);
        match export_animated_gif_bytes_with_camera(&self.bridge.scene, w, h, 18, 10, clear, bg, cam) {
            Ok(bytes) => match platform::save_bytes_dialog("diagram-animated.gif", &bytes) {
                Ok(msg) => self.set_status(msg),
                Err(err) => self.set_status(err),
            },
            Err(err) => self.set_status(format!("GIF error: {err}")),
        }
    }

    pub fn trigger_image_upload(&mut self, target_node: Option<NodeId>, ctx: &egui::Context) {
        if let Some((name, bytes)) = platform::pick_image_file_sync() {
            self.apply_image_bytes(target_node, name, bytes, ctx);
        } else {
            platform::trigger_wasm_image_picker(
                target_node,
                Rc::clone(&self.pending_image_upload),
                ctx.clone(),
            );
        }
    }

    pub fn apply_image_bytes(
        &mut self,
        target_node: Option<NodeId>,
        name: String,
        bytes: Vec<u8>,
        ctx: &egui::Context,
    ) {
        let (optimized_bytes, decoded) =
            match optimize_image_bytes(&bytes, NODE_IMAGE_MAX_SIDE, None) {
                Ok(res) => res,
                Err(err) => {
                    self.set_status(format!("Invalid image: {err}"));
                    return;
                }
            };
        let img_hash = hash_image_bytes(&optimized_bytes);
        let (iw, ih) = decoded.dimensions();
        let color_img = egui::ColorImage::from_rgba_unmultiplied(
            [iw as usize, ih as usize],
            decoded.as_raw(),
        );
        self.push_undo();
        let nid = if let Some(existing_id) = target_node {
            if let Some(node) = self.bridge.scene.get_node_mut(existing_id) {
                node.shape = ShapeKind::ImageNode;
                node.image_data = Some(optimized_bytes);
                if node.title == "Image Node" || node.title == "Image" {
                    node.title = name.clone();
                }
            }
            existing_id
        } else {
            let center = self.bridge.viewport.screen_to_world(Point::new(
                self.bridge.viewport.screen_width * 0.5,
                self.bridge.viewport.screen_height * 0.5,
            ));
            let aspect = (iw as f32 / ih.max(1) as f32).clamp(0.35, 3.0);
            let w = 220.0_f32;
            let h = (w / aspect).clamp(90.0, 260.0);
            let id = self.bridge.scene.allocate_id();
            let mut node = Node::new_shape(
                id,
                &name,
                Rect::new(center.x - w * 0.5, center.y - h * 0.5, w, h),
                ShapeKind::ImageNode,
            );
            node.image_data = Some(optimized_bytes);
            self.bridge.scene.insert_node(node);
            self.bridge.scene.normalize_layer_order();
            self.bridge.selection.select_node(id, false);
            id
        };
        let tex = ctx.load_texture(format!("img_node_{nid}"), color_img, egui::TextureOptions::LINEAR);
        self.image_textures.insert(nid, tex);
        self.image_texture_hashes.insert(nid, img_hash);
        self.set_status(format!("Loaded image '{name}' ({iw}x{ih})"));
        self.broadcast_scene_snapshot();
    }

    fn sync_image_uploads_and_textures(&mut self, ctx: &egui::Context) {
        let pending_file = self.pending_file_open.borrow_mut().take();
        if let Some((name, content)) = pending_file {
            self.load_diagram_text(&name, &content);
        }

        let pending = self.pending_image_upload.borrow_mut().take();
        if let Some((target_node, name, bytes)) = pending {
            self.apply_image_bytes(target_node, name, bytes, ctx);
        }

        let pending_sym = self.pending_symbol_image_upload.borrow_mut().take();
        if let Some((_, name, bytes)) = pending_sym {
            self.apply_symbol_image_bytes(name, bytes, ctx);
        }

        // Prune textures for deleted or removed custom stencils
        self.custom_stencil_textures.retain(|cid, _| {
            self.custom_stencils
                .iter()
                .any(|c| !c.deleted && c.id == *cid && c.image_b64.is_some())
        });

        // Hydrate custom stencil image textures for left palette thumbnails
        let mut to_load_custom: Vec<(String, Vec<u8>)> = Vec::new();
        for c in &self.custom_stencils {
            if !c.deleted
                && c.image_b64.is_some()
                && !self.custom_stencil_textures.contains_key(&c.id)
            {
                if let Some(bytes) = c.image_bytes() {
                    to_load_custom.push((c.id.clone(), bytes));
                }
            }
        }
        for (cid, bytes) in to_load_custom {
            if let Ok(decoded) = decode_image_bounded(&bytes) {
                let rgba = decoded.to_rgba8();
                let (iw, ih) = rgba.dimensions();
                let color_img = egui::ColorImage::from_rgba_unmultiplied(
                    [iw as usize, ih as usize],
                    rgba.as_raw(),
                );
                let tex = ctx.load_texture(
                    format!("custom_stencil_{cid}"),
                    color_img,
                    egui::TextureOptions::LINEAR,
                );
                self.custom_stencil_textures.insert(cid, tex);
            }
        }

        let dropped: Vec<(String, Vec<u8>)> = ctx.input(|i| {
            i.raw
                .dropped_files
                .iter()
                .filter_map(|f| {
                    let bytes = if let Some(b) = &f.bytes {
                        if b.len() > MAX_IMAGE_BYTES {
                            return None;
                        }
                        b.to_vec()
                    } else if let Some(p) = &f.path {
                        let meta = std::fs::metadata(p).ok()?;
                        if meta.len() > MAX_IMAGE_BYTES as u64 {
                            return None;
                        }
                        std::fs::read(p).ok()?
                    } else {
                        return None;
                    };
                    let name = if !f.name.is_empty() {
                        f.name.clone()
                    } else {
                        f.path
                            .as_ref()
                            .and_then(|p| p.file_name())
                            .map(|s| s.to_string_lossy().to_string())
                            .unwrap_or_else(|| "Image".to_string())
                    };
                    Some((name, bytes))
                })
                .collect()
        });
        for (name, bytes) in dropped {
            let target = self
                .bridge
                .selection
                .selected_nodes
                .first()
                .copied()
                .filter(|&id| {
                    self.bridge
                        .scene
                        .get_node(id)
                        .is_some_and(|n| matches!(n.shape, ShapeKind::ImageNode))
                });
            self.apply_image_bytes(target, name, bytes, ctx);
        }

        // Prune textures & hashes for nodes that no longer exist or no longer have image_data
        let scene = &self.bridge.scene;
        self.image_textures
            .retain(|nid, _| scene.get_node(*nid).is_some_and(|n| n.image_data.is_some()));
        self.image_texture_hashes
            .retain(|nid, _| scene.get_node(*nid).is_some_and(|n| n.image_data.is_some()));

        let missing: Vec<(NodeId, u64, Vec<u8>)> = self
            .bridge
            .scene
            .nodes()
            .iter()
            .filter_map(|n| {
                let data = n.image_data.as_ref()?;
                let h = hash_image_bytes(data);
                if self.image_texture_hashes.get(&n.id) != Some(&h) {
                    Some((n.id, h, data.clone()))
                } else {
                    None
                }
            })
            .collect();
        for (nid, img_hash, data) in missing {
            self.image_texture_hashes.insert(nid, img_hash);
            if let Ok(img) = decode_image_bounded(&data) {
                let rgba = img.to_rgba8();
                let (iw, ih) = rgba.dimensions();
                let ci = egui::ColorImage::from_rgba_unmultiplied(
                    [iw as usize, ih as usize],
                    rgba.as_raw(),
                );
                let tex = ctx.load_texture(format!("img_node_{nid}"), ci, egui::TextureOptions::LINEAR);
                self.image_textures.insert(nid, tex);
            } else {
                self.image_textures.remove(&nid);
            }
        }
    }

    pub fn load_diagram_text(&mut self, name: &str, content: &str) {
        let w = self.bridge.viewport.screen_width.max(1280.0);
        let h = self.bridge.viewport.screen_height.max(720.0);
        let clean = name
            .strip_suffix(".bohat.json")
            .or_else(|| name.strip_suffix(".json"))
            .or_else(|| name.strip_suffix(".drawio"))
            .unwrap_or(name)
            .to_string();
        let loaded_doc = if content.trim_start().starts_with('<') {
            import_drawio_xml(content).map(|scene| {
                let mut doc = rustflow_core::Document::new(&clean, w, h);
                doc.active_page_mut().name = format!("Page-1: {clean}");
                doc.active_page_mut().scene = scene;
                doc
            })
        } else {
            import_document_serde_json(content, &clean, w, h)
        };
        match loaded_doc {
            Ok(doc) => {
                let page_count = doc.pages().len();
                self.bridge.document = doc;
                self.apply_document_canvas_bg();
                self.bridge.load_active_page_from_document();
                self.bridge.scene.normalize_layer_order();
                self.bridge.selection.clear();
                self.fit_view();
                self.pending_fit_view = true;
                self.bridge.sync_active_page_to_document();
                self.undo_stack.clear();
                self.redo_stack.clear();
                self.inventory.active_file_id = None;
                self.inventory.active_file_name = clean.clone();
                self.inventory.save_as_name = clean;
                self.mark_clean();
                self.set_status(if page_count > 1 {
                    format!("Opened {name} ({page_count} pages)")
                } else {
                    format!("Opened {name}")
                });
                self.broadcast_scene_snapshot();
            }
            Err(err) => self.set_status(format!("Open error: {err}")),
        }
    }

    pub fn open_file(&mut self, ctx: &egui::Context) {
        if let Some((name, content)) = platform::open_text_dialog() {
            self.load_diagram_text(&name, &content);
        } else {
            platform::trigger_wasm_text_picker(Rc::clone(&self.pending_file_open), ctx.clone());
        }
    }

    pub fn broadcast_scene_snapshot(&mut self) {
        if !self.collab.connected {
            return;
        }
        self.bridge.document.active_page_mut().scene = self.bridge.scene.clone();
        let use_doc_format = self.bridge.document.pages().len() > 1
            || self
                .bridge
                .document
                .pages()
                .iter()
                .any(|p| p.kind == rustflow_core::PageKind::Document);
        let Ok(scene_json) = (if use_doc_format {
            export_document_serde_json(&self.bridge.document)
        } else {
            export_scene_serde_json(&self.bridge.scene)
        }) else {
            return;
        };
        if scene_json.len() <= MAX_COLLAB_SNAPSHOT_BYTES {
            self.collab.send(&ClientMsg::Snapshot { scene_json });
            return;
        }

        // Snapshot exceeds ~1.8 MB: strip image_data from nodes with large images
        // (keeping shape/title so peers see a placeholder).
        let mut trimmed = self.bridge.scene.clone();
        let mut img_nodes: Vec<(NodeId, usize)> = trimmed
            .nodes()
            .iter()
            .filter_map(|n| n.image_data.as_ref().map(|d| (n.id, d.len())))
            .collect();
        // Strip largest images first
        img_nodes.sort_by(|a, b| b.1.cmp(&a.1));

        let mut stripped_any = false;
        let mut trimmed_json = scene_json;
        for (nid, _) in img_nodes {
            if let Some(node) = trimmed.get_node_mut(nid) {
                node.image_data = None;
                stripped_any = true;
            }
            if let Ok(candidate) = export_scene_serde_json(&trimmed) {
                trimmed_json = candidate;
                if trimmed_json.len() <= MAX_COLLAB_SNAPSHOT_BYTES {
                    break;
                }
            }
        }
        if stripped_any {
            self.set_status("Large images aren't shared live; save to Drive to share");
        }
        if trimmed_json.len() <= MAX_COLLAB_SNAPSHOT_BYTES {
            self.collab
                .send(&ClientMsg::Snapshot { scene_json: trimmed_json });
        }
    }

    pub fn maybe_send_cursor(&mut self, world_pt: Point) {
        if !self.collab.connected {
            return;
        }
        self.last_cursor_sent += 1.0;
        if (self.last_cursor_sent as u64) % 3 == 0 {
            self.collab.send(&ClientMsg::Cursor {
                x: world_pt.x,
                y: world_pt.y,
            });
        }
    }

    fn handle_shortcuts(&mut self, ctx: &egui::Context) {
        let (js_copy, js_cut, js_paste) = platform::take_browser_clipboard_action();
        let js_paste_image = platform::take_browser_pasted_image();
        if self.bridge.document.active_page().kind == rustflow_core::PageKind::Document
            || ctx.wants_keyboard_input()
            || self.editing_node.is_some()
            || self.editing_edge.is_some()
        {
            return;
        }
        if let Some((img_name, img_bytes)) = js_paste_image {
            self.apply_image_bytes(None, img_name, img_bytes, ctx);
        }
        let (
            do_delete,
            do_undo,
            do_redo,
            do_copy,
            do_cut,
            do_paste,
            pasted_text,
            do_save,
            do_select_all,
            do_duplicate,
            do_group,
            do_ungroup,
            do_cmd_palette,
            do_fit,
            do_zoom_in,
            do_zoom_out,
            do_shortcuts,
            nudge_dx,
            nudge_dy,
        ) = ctx.input(|i| {
            let cmd = i.modifiers.command || i.modifiers.mac_cmd || i.modifiers.ctrl;
            let do_delete = i.key_pressed(egui::Key::Delete) || i.key_pressed(egui::Key::Backspace);
            let do_undo = cmd && i.key_pressed(egui::Key::Z) && !i.modifiers.shift;
            let do_redo =
                (cmd && i.key_pressed(egui::Key::Z) && i.modifiers.shift) || (cmd && i.key_pressed(egui::Key::Y));
            let has_copy_ev = i.events.iter().any(|ev| matches!(ev, egui::Event::Copy));
            let has_cut_ev = i.events.iter().any(|ev| matches!(ev, egui::Event::Cut));
            let pasted_text: Option<String> = i.events.iter().find_map(|ev| match ev {
                egui::Event::Paste(text) => Some(text.clone()),
                _ => None,
            });
            let do_copy = has_copy_ev || (cmd && i.key_pressed(egui::Key::C));
            let do_cut = has_cut_ev || (cmd && i.key_pressed(egui::Key::X));
            let do_paste = pasted_text.is_some() || (cmd && i.key_pressed(egui::Key::V));
            let do_save = cmd && i.key_pressed(egui::Key::S);
            let do_select_all = cmd && i.key_pressed(egui::Key::A);
            let do_duplicate = cmd && i.key_pressed(egui::Key::D);
            let do_group = cmd && !i.modifiers.shift && i.key_pressed(egui::Key::G);
            let do_ungroup = cmd && i.modifiers.shift && i.key_pressed(egui::Key::G);
            let do_cmd_palette = cmd && i.key_pressed(egui::Key::K);
            let do_fit = cmd && (i.key_pressed(egui::Key::Num0) || i.key_pressed(egui::Key::Num1));
            let do_zoom_in = cmd && i.key_pressed(egui::Key::Plus);
            let do_zoom_out = cmd && i.key_pressed(egui::Key::Minus);
            let do_shortcuts = i.key_pressed(egui::Key::Questionmark);
            let step = if i.modifiers.shift { 10.0 } else { 2.0 };
            let mut dx = 0.0;
            let mut dy = 0.0;
            if i.key_pressed(egui::Key::ArrowLeft) {
                dx -= step;
            }
            if i.key_pressed(egui::Key::ArrowRight) {
                dx += step;
            }
            if i.key_pressed(egui::Key::ArrowUp) {
                dy -= step;
            }
            if i.key_pressed(egui::Key::ArrowDown) {
                dy += step;
            }
            (
                do_delete,
                do_undo,
                do_redo,
                do_copy,
                do_cut,
                do_paste,
                pasted_text,
                do_save,
                do_select_all,
                do_duplicate,
                do_group,
                do_ungroup,
                do_cmd_palette,
                do_fit,
                do_zoom_in,
                do_zoom_out,
                do_shortcuts,
                dx,
                dy,
            )
        });

        // Execute actions AFTER ctx.input() releases the egui::Context RwLock (prevents deadlock on ctx.copy_text).
        let now_t = ctx.input(|i| i.time);
        let clip_dedup_id = egui::Id::new("bohat_last_clip_paste_t");
        let last_paste_t = ctx.data(|d| d.get_temp::<f64>(clip_dedup_id).unwrap_or(-10.0));
        let do_copy = do_copy || js_copy;
        let do_cut = do_cut || js_cut;
        let pasted_text = pasted_text.or(js_paste);
        let do_paste = (do_paste || pasted_text.is_some()) && (now_t - last_paste_t > 0.12);

        if do_delete {
            self.delete_selection();
        }
        if do_undo {
            self.undo();
        }
        if do_redo {
            self.redo();
        }
        if do_copy {
            self.copy_selection(ctx);
        }
        if do_cut {
            self.copy_selection(ctx);
            self.delete_selection();
        }
        if do_paste {
            ctx.data_mut(|d| d.insert_temp::<f64>(clip_dedup_id, now_t));
            self.paste_clipboard_with_text(pasted_text.as_deref());
        }
        if do_save {
            self.quick_save(ctx);
        }
        if do_select_all {
            self.select_all();
        }
        if do_duplicate {
            self.duplicate_selection();
        }
        if do_group {
            self.group_selected_nodes();
        }
        if do_ungroup {
            self.ungroup_selected_nodes();
        }
        if do_cmd_palette {
            self.show_cmd_palette = !self.show_cmd_palette;
        }
        if do_fit {
            self.fit_view();
        }
        if do_zoom_in {
            self.zoom_step(1.15);
        }
        if do_zoom_out {
            self.zoom_step(0.85);
        }
        if do_shortcuts {
            self.show_shortcuts = !self.show_shortcuts;
        }
        if nudge_dx != 0.0 || nudge_dy != 0.0 {
            let ids = self.bridge.selection.selected_nodes.clone();
            for id in ids {
                self.bridge.scene.move_node_with_descendants(id, nudge_dx, nudge_dy);
            }
        }
    }

    fn poll_collab(&mut self) {
        let mut latest_snapshot: Option<String> = None;
        let mut follow_step: Option<(String, bool, usize)> = None;
        for msg in self.collab.poll() {
            match msg {
                ServerMsg::Welcome {
                    snapshot: Some(json),
                    ..
                }
                | ServerMsg::Snapshot {
                    scene_json: json, ..
                } => {
                    latest_snapshot = Some(json);
                }
                ServerMsg::PresentStep {
                    presenter_name,
                    active,
                    step_index,
                    ..
                } => {
                    follow_step = Some((presenter_name, active, step_index));
                }
                ServerMsg::DuelEnded {
                    winner_name,
                    challenger_taps,
                    defender_taps,
                    ..
                } => {
                    self.status_message = format!(
                        "Duel winner: {winner_name} ({challenger_taps} vs {defender_taps})"
                    );
                }
                ServerMsg::Notice { message } => {
                    self.set_status(message);
                }
                _ => {}
            }
        }
        if let Some(json) = latest_snapshot {
            let vw = self.bridge.viewport.screen_width.max(640.0);
            let vh = self.bridge.viewport.screen_height.max(360.0);
            let is_doc_payload = json.contains("\"pages\"");
            if is_doc_payload {
                if let Ok(mut doc) =
                    import_document_serde_json(&json, &self.bridge.document.title, vw, vh)
                {
                    let mut local_images: HashMap<NodeId, Vec<u8>> = HashMap::new();
                    for n in self.bridge.scene.nodes() {
                        if let Some(ref data) = n.image_data {
                            local_images.insert(n.id, data.clone());
                        }
                    }
                    if !local_images.is_empty() {
                        let remote_ids: Vec<NodeId> =
                            doc.active_page().scene.nodes().iter().map(|n| n.id).collect();
                        for nid in remote_ids {
                            if let Some(local_img) = local_images.remove(&nid) {
                                if let Some(remote_node) =
                                    doc.active_page_mut().scene.get_node_mut(nid)
                                {
                                    if remote_node.image_data.is_none() {
                                        remote_node.image_data = Some(local_img);
                                    }
                                }
                            }
                        }
                    }
                    let cur_active_id = self.bridge.document.active_page_id();
                    let cur_idx = self
                        .bridge
                        .document
                        .pages()
                        .iter()
                        .position(|p| p.id == cur_active_id)
                        .unwrap_or(0);
                    let target_pid = doc
                        .pages()
                        .get(cur_idx)
                        .map(|p| p.id)
                        .unwrap_or_else(|| doc.active_page_id());
                    doc.switch_page(target_pid);
                    self.bridge.scene = doc.active_page().scene.clone();
                    self.bridge.document = doc;
                    self.image_textures.clear();
                    self.image_texture_hashes.clear();
                }
            } else if let Ok(mut scene) = import_scene_serde_json(&json) {
                let mut local_images: HashMap<NodeId, Vec<u8>> = HashMap::new();
                for n in self.bridge.scene.nodes() {
                    if let Some(ref data) = n.image_data {
                        local_images.insert(n.id, data.clone());
                    }
                }
                if !local_images.is_empty() {
                    let remote_ids: Vec<NodeId> = scene.nodes().iter().map(|n| n.id).collect();
                    for nid in remote_ids {
                        if let Some(local_img) = local_images.remove(&nid) {
                            if let Some(remote_node) = scene.get_node_mut(nid) {
                                if remote_node.image_data.is_none() {
                                    remote_node.image_data = Some(local_img);
                                }
                            }
                        }
                    }
                }
                if !self.bridge.scene.nodes().is_empty() || !self.bridge.scene.edges().is_empty() {
                    self.undo_stack.push(self.bridge.scene.clone());
                    if self.undo_stack.len() > 80 {
                        self.undo_stack.remove(0);
                    }
                }
                self.bridge.scene = scene.clone();
                self.bridge.document.active_page_mut().scene = scene;
                self.image_textures.clear();
                self.image_texture_hashes.clear();
            }
        }
        if let Some((presenter_name, active, step_index)) = follow_step {
            if self.collab.follow_presenter && !self.presenting {
                if active {
                    if !self.bridge.scene.story_steps.is_empty() {
                        let sz = egui::Vec2::new(
                            self.bridge.viewport.screen_width.max(400.0),
                            self.bridge.viewport.screen_height.max(300.0),
                        );
                        crate::panels::story::apply_story_step(self, step_index, sz);
                        self.set_status(format!(
                            "Following {presenter_name} (Step {})",
                            step_index + 1
                        ));
                    }
                } else {
                    self.story_cam_target = None;
                    self.set_status(format!("{presenter_name} ended presentation"));
                }
            }
        }
    }

    pub fn quick_save(&mut self, ctx: &egui::Context) {
        if self.inventory.user.is_some() {
            if let Some(fid) = self.inventory.active_file_id.clone() {
                let name = self.inventory.active_file_name.clone();
                let folder = self.inventory.active_folder_id.clone();
                self.save_current_to_drive(Some(fid), folder, name, ctx);
            } else {
                self.inventory.show_modal = true;
                let folder = self.inventory.current_folder_id();
                self.inventory.fetch_folder(folder, ctx.clone());
            }
        } else {
            self.export_json_file();
        }
    }

    pub fn save_current_to_drive(
        &mut self,
        file_id: Option<String>,
        folder_id: Option<String>,
        name: String,
        ctx: &egui::Context,
    ) {
        match self.serialize_full_document_json() {
            Ok(json) => {
                self.inventory
                    .save_diagram(file_id, folder_id, name, json, ctx.clone());
            }
            Err(err) => self.set_status(format!("Serialize error: {err}")),
        }
    }

    fn poll_inventory(&mut self, ctx: &egui::Context) {
        for ev in self.inventory.drain_events() {
            match ev {
                InventoryEvent::AuthLoaded(me) => {
                    self.inventory.auth_checked = true;
                    self.inventory.google_enabled = me.google_enabled;
                    if let Some(ref u) = me.user {
                        self.collab.display_name = u.name.clone();
                    }
                    let signed_in = me.user.is_some();
                    self.inventory.user = me.user;
                    if signed_in {
                        self.inventory.fetch_admin_me(ctx.clone());
                        if !self.inventory.custom_symbols_synced {
                            self.inventory.custom_symbols_synced = true;
                            self.inventory.load_custom_symbols_from_drive(ctx.clone());
                        }
                    } else {
                        self.inventory.is_admin = false;
                    }
                }
                InventoryEvent::AdminStatusLoaded(is_admin) => {
                    self.inventory.is_admin = is_admin;
                }
                InventoryEvent::AppConfigLoaded(mut cfg) => {
                    cfg.sanitize();
                    self.admin_config = cfg.clone();
                    self.palette_cache.clear();
                    self.palette_cache_key = (String::new(), u16::MAX, String::new());
                    self.palette_selected_cats.retain(|cat| {
                        let key = match cat {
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
                        };
                        !self
                            .admin_config
                            .disabled_categories
                            .iter()
                            .any(|d| d.eq_ignore_ascii_case(key))
                    });

                    // Hydrate global symbol image textures
                    self.admin_global_textures.clear();
                    for sym in &self.admin_config.global_symbols {
                        if !sym.enabled {
                            continue;
                        }
                        if let Some(ref b64) = sym.image_b64 {
                            if let Some(bytes) = decode_base64_image(b64) {
                                if let Ok(decoded) = decode_image_bounded(&bytes) {
                                    let rgba = decoded.to_rgba8();
                                    let (iw, ih) = rgba.dimensions();
                                    let color_img = egui::ColorImage::from_rgba_unmultiplied(
                                        [iw as usize, ih as usize],
                                        rgba.as_raw(),
                                    );
                                    let tex = ctx.load_texture(
                                        format!("admin_global_sym_{}", sym.id),
                                        color_img,
                                        egui::TextureOptions::LINEAR,
                                    );
                                    self.admin_global_textures.insert(sym.id.clone(), tex);
                                }
                            }
                        }
                    }

                    // Apply default workspace settings ONLY if user hasn't edited yet
                    if self.bridge.scene.nodes().is_empty()
                        && !self.is_dirty
                        && self.recovered_draft.is_none()
                    {
                        let d = &cfg.defaults;
                        match d.theme_mode.as_str() {
                            "dark" => {
                                self.theme_mode = ThemeMode::Dark;
                                self.theme_applied = false;
                            }
                            "light" => {
                                self.theme_mode = ThemeMode::Light;
                                self.theme_applied = false;
                            }
                            _ => {}
                        }
                        match d.canvas_bg.as_str() {
                            "dots" => self.bg_style = CanvasBgStyle::Dots,
                            "grid" => self.bg_style = CanvasBgStyle::Grid,
                            "crosshair" => self.bg_style = CanvasBgStyle::Crosshair,
                            "isometric" => self.bg_style = CanvasBgStyle::Isometric,
                            "none" => self.bg_style = CanvasBgStyle::None,
                            _ => {}
                        }
                        self.snap_to_grid = d.snap_to_grid;
                        self.show_grid = d.show_grid;
                        if d.default_3d_mode {
                            self.camera_3d.enabled = true;
                        }
                        match d.default_edge_routing.as_str() {
                            "bezier" => self.default_edge_kind = EdgeKind::Bezier,
                            "smooth" => self.default_edge_kind = EdgeKind::SmoothStep,
                            "orthogonal" => self.default_edge_kind = EdgeKind::Orthogonal,
                            "straight" => self.default_edge_kind = EdgeKind::Straight,
                            _ => {}
                        }
                        self.default_edge_anim = match d.default_edge_anim.as_str() {
                            "marching_ants" => 1,
                            "pulse_particles" => 2,
                            "data_packets" => 3,
                            "neon_beam" => 4,
                            "error" => 5,
                            "issue" => 6,
                            _ => 0,
                        };
                    }
                }
                InventoryEvent::NativeTokenReceived(tok) => {
                    self.inventory.bearer_token = Some(tok);
                    self.inventory.fetch_auth_me(ctx.clone());
                    self.inventory.show_modal = true;
                    self.set_status("Signed in with Google!");
                }
                InventoryEvent::LoggedOut => {
                    self.inventory.is_admin = false;
                    self.set_status("Signed out (Guest Mode)");
                }
                InventoryEvent::ListLoaded(list) => {
                    self.inventory.loading = false;
                    self.inventory.last_error = None;
                    let rname = if list.root_folder_name.is_empty() {
                        "Bohat Draw.io".to_string()
                    } else {
                        list.root_folder_name.clone()
                    };
                    self.inventory.root_folder_id = Some(list.root_folder_id.clone());
                    self.inventory.root_folder_name = rname.clone();
                    if self.inventory.folder_stack.is_empty() {
                        self.inventory
                            .folder_stack
                            .push((list.root_folder_id, rname));
                    }
                    self.inventory.items = list
                        .items
                        .into_iter()
                        .filter(|it| {
                            it.is_folder
                                || !it
                                    .name
                                    .starts_with(crate::inventory::CUSTOM_SYMBOLS_DRIVE_NAME)
                        })
                        .collect();
                }
                InventoryEvent::CustomSymbolsLoaded(fid, raw_json) => {
                    self.inventory.custom_symbols_file_id = Some(fid);
                    match serde_json::from_str::<Vec<CustomStencil>>(&raw_json) {
                        Ok(remote) => {
                            let (local_changed, needs_push) =
                                merge_custom_stencils(&mut self.custom_stencils, remote);
                            purge_old_tombstones(
                                &mut self.custom_stencils,
                                platform::now_unix_ms(),
                            );
                            if local_changed {
                                self.custom_stencil_textures.clear();
                                match serde_json::to_string(&self.custom_stencils) {
                                    Ok(merged) => {
                                        if let Err(err) =
                                            platform::save_custom_symbols_local(&merged)
                                        {
                                            self.set_status(format!(
                                                "Synced from Drive, but local save failed: {err}"
                                            ));
                                        } else {
                                            self.set_status(format!(
                                                "Synced {} custom symbols from Google Drive",
                                                self.active_custom_stencil_count()
                                            ));
                                        }
                                    }
                                    Err(err) => {
                                        self.set_status(format!(
                                            "Failed to serialize merged symbols: {err}"
                                        ));
                                    }
                                }
                            }
                            if needs_push {
                                self.custom_symbols_drive_dirty = true;
                                self.custom_symbols_last_changed_at = self.last_time;
                                ctx.request_repaint_after(std::time::Duration::from_millis(500));
                            }
                        }
                        Err(err) => {
                            self.set_status(format!("Invalid custom symbols in Drive: {err}"));
                        }
                    }
                }
                InventoryEvent::CustomSymbolsNotFound => {
                    if !self.custom_stencils.is_empty() {
                        self.custom_symbols_drive_dirty = true;
                        self.custom_symbols_last_changed_at = self.last_time;
                        ctx.request_repaint_after(std::time::Duration::from_millis(500));
                    }
                }
                InventoryEvent::CustomSymbolsSaved(fid) => {
                    self.inventory.custom_symbols_file_id = Some(fid);
                    self.set_status("Custom symbols saved to Google Drive");
                }
                InventoryEvent::PickerFoldersLoaded(resp) => {
                    self.inventory.loading = false;
                    self.inventory.last_error = None;
                    self.inventory.picker_folders = resp.folders;
                }
                InventoryEvent::RootFolderChanged(fid, fname) => {
                    self.inventory.loading = false;
                    self.inventory.last_error = None;
                    self.inventory.show_folder_picker = false;
                    self.inventory.root_folder_id = Some(fid.clone());
                    self.inventory.root_folder_name = fname.clone();
                    self.inventory.folder_stack = vec![(fid.clone(), fname.clone())];
                    self.inventory.fetch_folder(Some(fid), ctx.clone());
                    self.set_status(format!("Drive workspace folder set to '{fname}'"));
                }
                InventoryEvent::DiagramLoaded(loaded) => {
                    self.inventory.loading = false;
                    self.inventory.last_error = None;
                    let display_name = loaded
                        .name
                        .strip_suffix(".bohat.json")
                        .unwrap_or(&loaded.name)
                        .to_string();
                    let w = self.bridge.viewport.screen_width.max(1280.0);
                    let h = self.bridge.viewport.screen_height.max(720.0);
                    match import_document_serde_json(&loaded.scene_json, &display_name, w, h) {
                        Ok(doc) => {
                            let page_count = doc.pages().len();
                            self.bridge.document = doc;
                            self.apply_document_canvas_bg();
                            self.bridge.load_active_page_from_document();
                            self.bridge.scene.normalize_layer_order();
                            self.bridge.selection.clear();
                            self.fit_view();
                            self.bridge.sync_active_page_to_document();
                            self.undo_stack.clear();
                            self.redo_stack.clear();
                            self.inventory.active_file_id = Some(loaded.id);
                            self.inventory.active_file_name = display_name.clone();
                            self.inventory.save_as_name = display_name.clone();
                            self.inventory.active_folder_id = loaded.parent_folder_id;
                            self.inventory.show_modal = false;
                            self.recovered_draft = None;
                            self.mark_clean();
                            self.set_status(if page_count > 1 {
                                format!("Opened '{display_name}' ({page_count} pages) from Google Drive")
                            } else {
                                format!("Opened '{display_name}' from Google Drive")
                            });
                            self.broadcast_scene_snapshot();
                        }
                        Err(err) => {
                            self.inventory.last_error = Some(format!("Invalid diagram: {err}"));
                        }
                    }
                }
                InventoryEvent::PreviewLoaded(cache_key, scene_json) => {
                    let parsed = if scene_json.trim_start().starts_with('<') {
                        import_drawio_xml(&scene_json).ok()
                    } else {
                        import_scene_serde_json(&scene_json).ok()
                    };
                    if let Some(mut scene) = parsed {
                        scene.normalize_layer_order();
                        let w = 220u32;
                        let h = 140u32;
                        let vp = compute_fit_viewport(&scene, w, h, 24.0);
                        let mut fb = HeadlessFramebuffer::new(w, h, [248, 250, 253, 255]);
                        fb.render_scene_with_bg(&scene, &vp, 0.0, ExportBgStyle::Dots);
                        let mut rgba = Vec::with_capacity((w * h * 4) as usize);
                        for px in &fb.pixels {
                            rgba.extend_from_slice(px);
                        }
                        let ci = egui::ColorImage::from_rgba_unmultiplied(
                            [w as usize, h as usize],
                            &rgba,
                        );
                        let tex = ctx.load_texture(
                            format!("drive_prev_{cache_key}"),
                            ci,
                            egui::TextureOptions::LINEAR,
                        );
                        self.inventory.preview_textures.insert(cache_key, tex);
                    }
                }
                InventoryEvent::DiagramSaved(saved) => {
                    self.inventory.loading = false;
                    self.inventory.last_error = None;
                    let display_name = saved
                        .name
                        .strip_suffix(".bohat.json")
                        .unwrap_or(&saved.name)
                        .to_string();
                    self.inventory.active_file_id = Some(saved.id);
                    self.inventory.active_file_name = display_name.clone();
                    self.inventory.save_as_name = display_name.clone();
                    self.inventory.active_folder_id = Some(saved.parent_folder_id);
                    self.mark_clean();
                    platform::clear_local_autosave();
                    let cur_fid = self.inventory.current_folder_id();
                    self.inventory.fetch_folder(cur_fid, ctx.clone());
                    self.set_status(format!("Saved '{display_name}' to Google Drive"));
                }
                InventoryEvent::AiTokensLoaded(tokens) => {
                    self.ai_tokens = tokens;
                    self.ai_tokens_loaded = true;
                }
                InventoryEvent::AiTokenCreated(secret, info) => {
                    self.ai_last_created_token = Some(secret);
                    self.ai_tokens.push(info);
                    self.ai_tokens_loaded = true;
                    self.set_status("AI API Key created — copy it now!");
                }
                InventoryEvent::AiTokenRevoked(id) => {
                    self.ai_tokens.retain(|t| t.id != id);
                    self.set_status("AI API Key revoked");
                }
                InventoryEvent::Mutated(msg) => {
                    self.inventory.loading = false;
                    self.inventory.last_error = None;
                    let cur_fid = self.inventory.current_folder_id();
                    self.inventory.fetch_folder(cur_fid, ctx.clone());
                    self.set_status(msg);
                }
                InventoryEvent::Error(err) => {
                    self.inventory.loading = false;
                    self.inventory.last_error = Some(err.clone());
                    self.set_status(err);
                }
            }
        }
    }
}

impl eframe::App for BohatDrawApp {
    fn clear_color(&self, _visuals: &egui::Visuals) -> [f32; 4] {
        desktop_bg_color(self.theme_mode).to_normalized_gamma_f32()
    }

    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        if !self.splash_hidden {
            platform::hide_browser_splash();
            self.splash_hidden = true;
        }
        if !self.theme_applied {
            apply_theme(ctx, self.theme_mode);
            self.theme_applied = true;
        }
        poll_runtime_utf8_fonts(ctx);

        // On Web/WASM, when the browser tab is hidden/out-of-focus, pause GPU/WebGL rendering
        // and stop requesting repaints so the browser never kills the background tab (OOM / context loss).
        if platform::is_page_hidden() {
            if self.is_dirty && (self.last_time - self.last_local_autosave_at >= 1.0) {
                if let Ok(json) = self.serialize_full_document_json() {
                    platform::save_local_autosave(&json);
                    self.last_local_autosave_at = self.last_time;
                }
            }
            return;
        }

        let (dt, now) = ctx.input(|i| (i.stable_dt.clamp(0.004, 0.05), i.time));
        let raw_frame_dt = if self.last_time > 0.0 {
            (now - self.last_time) as f32
        } else {
            dt
        };
        self.last_time = now;
        // Advance animation clock by clamped dt (max 33ms) so OS hiccups never cause visual jumps
        self.anim_time += raw_frame_dt.clamp(0.0, 0.033);
        // Only update FPS EMA on active frames (ignore idle wakeups > 120ms)
        if raw_frame_dt > 0.001 && raw_frame_dt < 0.12 {
            self.fps = self.fps * 0.90 + (1.0 / raw_frame_dt).clamp(1.0, 240.0) * 0.10;
        }

        if let Some((tz, sx, sy)) = self.target_zoom {
            let cur = self.bridge.viewport.zoom;
            let diff = tz - cur;
            if diff.abs() < 0.002 {
                self.bridge.zoom_at(tz, sx, sy);
                self.target_zoom = None;
            } else {
                let alpha = 1.0 - (-26.0 * dt).exp();
                self.bridge.zoom_at(cur + diff * alpha, sx, sy);
                ctx.request_repaint();
            }
        }

        if let Some(mut tr) = self.bridge.active_transition.take() {
            if !tr.step(dt, &mut self.bridge.scene) {
                self.bridge.active_transition = Some(tr);
            }
        }
        self.sync_image_uploads_and_textures(ctx);
        self.poll_collab();
        self.poll_inventory(ctx);
        self.handle_shortcuts(ctx);
        self.tick_autosave(ctx);
        self.tick_custom_symbols_sync(ctx);

        let screen_w = ctx.screen_rect().width();
        let narrow = screen_w <= 960.0;
        let is_phone = screen_w <= 640.0;
        if !self.layout_initialized && screen_w > 64.0 {
            self.layout_initialized = true;
            self.last_was_narrow = narrow;
            if narrow {
                self.show_palette = false;
                self.show_inspector = false;
                self.hand_pan_mode = true;
            }
        } else if narrow && !self.last_was_narrow {
            self.last_was_narrow = true;
            if is_phone {
                self.show_palette = false;
                self.show_inspector = false;
            } else if self.show_palette && self.show_inspector {
                self.show_inspector = false;
            }
            self.hand_pan_mode = true;
        } else if !narrow && self.last_was_narrow {
            self.last_was_narrow = false;
            self.show_palette = true;
            self.show_inspector = true;
        }
        if narrow && self.show_palette && self.show_inspector {
            self.show_inspector = false;
        }

        // Smooth Keynote-style camera glide for Story / Presentation steps
        if let Some((target_pan, target_zoom)) = self.story_cam_target {
            let dt = ctx.input(|i| i.stable_dt.clamp(0.001, 0.05));
            let alpha = 1.0 - (-8.5 * dt).exp();
            self.bridge.viewport.pan.x += (target_pan.x - self.bridge.viewport.pan.x) * alpha;
            self.bridge.viewport.pan.y += (target_pan.y - self.bridge.viewport.pan.y) * alpha;
            self.bridge.viewport.zoom += (target_zoom - self.bridge.viewport.zoom) * alpha;
            let done = (target_pan.x - self.bridge.viewport.pan.x).abs() < 0.6
                && (target_pan.y - self.bridge.viewport.pan.y).abs() < 0.6
                && (target_zoom - self.bridge.viewport.zoom).abs() < 0.002;
            if done {
                self.bridge.viewport.pan = target_pan;
                self.bridge.viewport.zoom = target_zoom;
                self.story_cam_target = None;
            } else {
                ctx.request_repaint();
            }
        }

        // Auto-generate steps on the fly if ?present=1 opened a diagram without explicit steps
        if self.presenting && self.bridge.scene.story_steps.is_empty() && !self.bridge.scene.nodes().is_empty() {
            crate::panels::story::auto_generate_story_steps(&mut self.bridge.scene);
            let sz = egui::Vec2::new(
                self.bridge.viewport.screen_width.max(400.0),
                self.bridge.viewport.screen_height.max(300.0),
            );
            crate::panels::story::apply_story_step(self, 0, sz);
        }

        let is_doc_page =
            self.bridge.document.active_page().kind == rustflow_core::PageKind::Document;

        if !self.embed_mode && !self.presenting {
            render_menu_and_toolbar(self, ctx, narrow);
            render_bottom_bar(self, ctx);
            if !is_doc_page {
                render_palette_panel(self, ctx);
                if self.story_panel_open {
                    render_story_panel(self, ctx);
                } else {
                    render_inspector_panel(self, ctx);
                }
            }
        } else if self.embed_mode {
            // Subtle PLG attribution pill on embedded diagrams
            egui::Area::new(egui::Id::new("embed_attribution_pill"))
                .anchor(egui::Align2::RIGHT_BOTTOM, egui::Vec2::new(-10.0, -10.0))
                .order(egui::Order::Foreground)
                .show(ctx, |ui| {
                    let room = self.collab_room_input.trim();
                    let open_url = if !room.is_empty() && self.collab.connected {
                        platform::share_room_url(room)
                    } else {
                        "https://draw.bohat.info/".to_string()
                    };
                    let btn = egui::Button::new(
                        egui::RichText::new("Open in Bohat Draw ->")
                            .size(11.0)
                            .strong()
                            .color(Color32::WHITE),
                    )
                    .fill(Color32::from_rgba_unmultiplied(15, 118, 110, 232))
                    .corner_radius(14.0);
                    if ui.add(btn).clicked() {
                        ctx.open_url(egui::OpenUrl::new_tab(open_url));
                    }
                });
        }

        egui::CentralPanel::default()
            .frame(
                egui::Frame::new()
                    .fill(desktop_bg_color(self.theme_mode))
                    .inner_margin(Margin::same(if is_phone { 0 } else { 4 })),
            )
            .show(ctx, |ui| {
                platinum_window_frame(self.theme_mode).show(ui, |ui| {
                    ui.vertical(|ui| {
                        if is_doc_page {
                            render_confluence_doc_view(self, ui);
                        } else {
                            if !self.presenting && !is_phone {
                                let canvas_title = match self.theme_mode {
                                    ThemeMode::Light => "Bohat Draw Canvas — Platinum 90s",
                                    ThemeMode::Dark => "Bohat Draw Canvas — Classic Dark",
                                    ThemeMode::HighContrast => "Bohat Draw Canvas — High Contrast",
                                };
                                let _ = draw_platinum_titlebar(ui, self.theme_mode, canvas_title, None);
                            }
                            render_canvas(self, ui);
                        }
                    });
                });
            });

        if self.presenting {
            render_presentation_hud(self, ctx);
        } else if self.collab.active_presenter.is_some() {
            crate::panels::story::render_follow_presenter_pill(self, ctx);
        }

        render_collab_and_duel_modals(self, ctx);
        render_extra_modals(self, ctx);
        render_inventory_modals(self, ctx);
        crate::festival::render_festival_overlay(ctx, &mut self.festival, raw_frame_dt, self.embed_mode);

        // Fixed 120 FPS frame pacer on desktop (8,333 us per frame)
        #[cfg(not(target_arch = "wasm32"))]
        {
            const TARGET_FRAME: std::time::Duration = std::time::Duration::from_micros(8_333);
            let now_inst = std::time::Instant::now();
            if let Some(prev) = self.frame_pacing_anchor {
                let target = prev + TARGET_FRAME;
                if target > now_inst {
                    let rem = target - now_inst;
                    if rem > std::time::Duration::from_millis(2) {
                        std::thread::sleep(rem - std::time::Duration::from_millis(1));
                    }
                    while std::time::Instant::now() < target {
                        std::hint::spin_loop();
                    }
                }
            }
            self.frame_pacing_anchor = Some(std::time::Instant::now());
            ctx.request_repaint();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn make_stencil(id: &str, label: &str, updated_at: u64, deleted: bool) -> CustomStencil {
        CustomStencil {
            id: id.to_string(),
            label: label.to_string(),
            width: 120.0,
            height: 80.0,
            shape: ShapeKind::RoundedRect,
            layers: Vec::new(),
            image_b64: None,
            depth_25d: 0.0,
            height_3d: 24.0,
            updated_at,
            deleted,
        }
    }

    #[test]
    fn test_lww_merge_with_tombstones() {
        let mut local = vec![
            make_stencil("a", "Local Old", 100, false),
            make_stencil("b", "Local Newer", 300, false),
            make_stencil("c", "Local Deleted Newer", 500, true),
            make_stencil("d", "Local Only", 200, false),
            make_stencil("e", "Local Active Older", 150, false),
        ];
        let remote = vec![
            make_stencil("a", "Remote Newer", 250, false),
            make_stencil("b", "Remote Older", 200, false),
            make_stencil("c", "Remote Active Older", 400, false),
            make_stencil("e", "Remote Deleted Newer", 600, true),
            make_stencil("f", "Remote Only", 350, false),
        ];

        let (local_changed, needs_push) = merge_custom_stencils(&mut local, remote);
        assert!(local_changed);
        assert!(needs_push);

        let by_id = |id: &str| local.iter().find(|s| s.id == id).expect("stencil present");
        // Remote newer won
        assert_eq!(by_id("a").label, "Remote Newer");
        assert!(!by_id("a").deleted);
        // Local newer kept
        assert_eq!(by_id("b").label, "Local Newer");
        assert!(!by_id("b").deleted);
        // Local tombstone newer kept
        assert!(by_id("c").deleted);
        assert_eq!(by_id("c").updated_at, 500);
        // Local-only kept
        assert_eq!(by_id("d").label, "Local Only");
        // Remote tombstone newer won
        assert!(by_id("e").deleted);
        assert_eq!(by_id("e").updated_at, 600);
        // Remote-only added
        assert_eq!(by_id("f").label, "Remote Only");
    }

    #[test]
    fn test_lww_merge_no_push_when_remote_is_superset_and_newer() {
        let mut local = vec![make_stencil("a", "Old", 100, false)];
        let remote = vec![
            make_stencil("a", "New", 200, false),
            make_stencil("b", "Extra", 300, false),
        ];
        let (local_changed, needs_push) = merge_custom_stencils(&mut local, remote);
        assert!(local_changed);
        assert!(!needs_push);
        assert_eq!(local.len(), 2);
    }

    #[test]
    fn test_tombstone_purge() {
        let now_ms: u64 = 1_750_000_000_000;
        let mut stencils = vec![
            // Active symbol older than 30 days: must NOT be purged
            make_stencil("active_old", "Active Old", now_ms - TOMBSTONE_TTL_MS - 10_000, false),
            // Tombstone older than 30 days: MUST be purged
            make_stencil("dead_old", "Dead Old", now_ms - TOMBSTONE_TTL_MS - 1, true),
            // Tombstone exactly at 30 days boundary: kept
            make_stencil("dead_boundary", "Dead Boundary", now_ms - TOMBSTONE_TTL_MS, true),
            // Recent tombstone: kept
            make_stencil("dead_recent", "Dead Recent", now_ms - 60_000, true),
        ];

        purge_old_tombstones(&mut stencils, now_ms);
        let ids: Vec<&str> = stencils.iter().map(|s| s.id.as_str()).collect();
        assert_eq!(ids, vec!["active_old", "dead_boundary", "dead_recent"]);
    }

    fn make_synthetic_png(w: u32, h: u32, with_alpha: bool) -> Vec<u8> {
        use image::ImageEncoder;
        let mut out = Vec::new();
        if with_alpha {
            let mut buf = vec![0u8; (w * h * 4) as usize];
            for y in 0..h {
                for x in 0..w {
                    let idx = ((y * w + x) * 4) as usize;
                    // High-frequency deterministic pseudo-noise to stress encoder size
                    let v = x.wrapping_mul(2654435761) ^ y.wrapping_mul(2246822519);
                    buf[idx] = (v & 0xFF) as u8;
                    buf[idx + 1] = ((v >> 8) & 0xFF) as u8;
                    buf[idx + 2] = ((v >> 16) & 0xFF) as u8;
                    buf[idx + 3] = if (x + y) % 3 == 0 { 128 } else { 255 };
                }
            }
            image::codecs::png::PngEncoder::new(&mut out)
                .write_image(&buf, w, h, image::ExtendedColorType::Rgba8)
                .expect("encode rgba png");
        } else {
            let mut buf = vec![0u8; (w * h * 3) as usize];
            for y in 0..h {
                for x in 0..w {
                    let idx = ((y * w + x) * 3) as usize;
                    let v = x.wrapping_mul(2654435761) ^ y.wrapping_mul(2246822519);
                    buf[idx] = (v & 0xFF) as u8;
                    buf[idx + 1] = ((v >> 8) & 0xFF) as u8;
                    buf[idx + 2] = ((v >> 16) & 0xFF) as u8;
                }
            }
            image::codecs::png::PngEncoder::new(&mut out)
                .write_image(&buf, w, h, image::ExtendedColorType::Rgb8)
                .expect("encode rgb png");
        }
        out
    }

    #[test]
    fn test_image_downscale_2000x2000_opaque_jpeg_under_target() {
        let src = make_synthetic_png(2000, 2000, false);
        let (encoded, rgba) =
            optimize_image_bytes(&src, SYMBOL_IMAGE_MAX_SIDE, Some(SYMBOL_IMAGE_TARGET_BYTES))
                .expect("optimize opaque 2000x2000");
        assert!(
            encoded.len() <= SYMBOL_IMAGE_TARGET_BYTES,
            "encoded {} bytes > target {}",
            encoded.len(),
            SYMBOL_IMAGE_TARGET_BYTES
        );
        assert!(rgba.width() <= SYMBOL_IMAGE_MAX_SIDE);
        assert!(rgba.height() <= SYMBOL_IMAGE_MAX_SIDE);
        // Should be JPEG (SOI marker 0xFF 0xD8)
        assert!(encoded.starts_with(&[0xFF, 0xD8]));
    }

    #[test]
    fn test_image_downscale_2000x2000_alpha_png_under_target() {
        let src = make_synthetic_png(2000, 2000, true);
        let (encoded, rgba) =
            optimize_image_bytes(&src, SYMBOL_IMAGE_MAX_SIDE, Some(SYMBOL_IMAGE_TARGET_BYTES))
                .expect("optimize alpha 2000x2000");
        assert!(
            encoded.len() <= SYMBOL_IMAGE_TARGET_BYTES,
            "encoded {} bytes > target {}",
            encoded.len(),
            SYMBOL_IMAGE_TARGET_BYTES
        );
        assert!(rgba.width() <= SYMBOL_IMAGE_MAX_SIDE);
        assert!(rgba.height() <= SYMBOL_IMAGE_MAX_SIDE);
        // Should be PNG
        assert!(encoded.starts_with(b"\x89PNG\r\n\x1a\n"));
    }

    #[test]
    fn test_image_downscale_node_1600() {
        let src = make_synthetic_png(2000, 1000, false);
        let (_encoded, rgba) =
            optimize_image_bytes(&src, NODE_IMAGE_MAX_SIDE, None).expect("optimize node image");
        assert_eq!(rgba.width(), 1600);
        assert_eq!(rgba.height(), 800);
    }

    #[test]
    fn test_parse_hex_color_and_shape_kind() {
        let c = parse_hex_color32("#4F46E5").expect("valid hex");
        assert_eq!(c, Color32::from_rgb(0x4F, 0x46, 0xE5));
        assert!(parse_hex_color32("not-a-hex").is_none());
        let rgba = parse_hex_color("#FF0080").expect("valid rgba");
        assert!((rgba.r - 1.0).abs() < 1e-4);
        assert!(rgba.g.abs() < 1e-4);

        assert!(matches!(parse_shape_kind("RoundedRect"), ShapeKind::RoundedRect));
        assert!(matches!(parse_shape_kind("cylinder"), ShapeKind::Cylinder));
        assert!(matches!(parse_shape_kind("iso_server"), ShapeKind::IsoServer));
        assert!(matches!(parse_shape_kind("Diamond"), ShapeKind::Diamond));
        assert!(matches!(parse_shape_kind("unknown_shape"), ShapeKind::RoundedRect));

        // Base64 decode supports raw and data-URI prefix
        let b64 = "data:image/png;base64,SGVsbG8=";
        assert_eq!(decode_base64_image(b64).as_deref(), Some(b"Hello".as_slice()));
        assert!(decode_base64_image("!!!invalid!!!").is_none());
    }
}
