//! Native JSON serializer, bidirectional .drawio XML parser/exporter,
//! animated SVG exporter, high-DPI rasterizer, and PDF exporter.

use rustflow_core::{
    ColorRgba, Document, Edge, EdgeAnimation, EdgeArrowStyle, EdgeKind, Node, Point, Rect,
    SceneGraph, SemVer, ShapeKind, Viewport,
};
use rustflow_renderer::{tessellate_edge_path, ExportBgStyle, HeadlessFramebuffer};

pub const NATIVE_FORMAT_VERSION: &str = "1.0.0";

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum FormatError {
    InvalidJson(String),
    InvalidDrawioXml(String),
    UnsupportedVersion(String),
    EncodeError(String),
}

impl std::fmt::Display for FormatError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            FormatError::InvalidJson(msg) => write!(f, "Invalid native JSON: {msg}"),
            FormatError::InvalidDrawioXml(msg) => write!(f, "Invalid .drawio XML: {msg}"),
            FormatError::UnsupportedVersion(v) => write!(f, "Unsupported format version: {v}"),
            FormatError::EncodeError(msg) => write!(f, "Encode error: {msg}"),
        }
    }
}

impl std::error::Error for FormatError {}

fn escape_xml(input: &str) -> String {
    let mut out = String::with_capacity(input.len());
    for ch in input.chars() {
        match ch {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '"' => out.push_str("&quot;"),
            '\'' => out.push_str("&apos;"),
            '\t' | '\n' | '\r' => out.push(ch),
            c if (c as u32) < 0x20 || c == '\u{FFFE}' || c == '\u{FFFF}' => {}
            c => out.push(c),
        }
    }
    out
}

fn unescape_xml(input: &str) -> String {
    input
        .replace("&quot;", "\"")
        .replace("&apos;", "'")
        .replace("&lt;", "<")
        .replace("&gt;", ">")
        .replace("&amp;", "&")
}

fn escape_json(input: &str) -> String {
    let mut out = String::with_capacity(input.len());
    for ch in input.chars() {
        match ch {
            '\\' => out.push_str("\\\\"),
            '"' => out.push_str("\\\""),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            c if (c as u32) < 0x20 => {
                out.push_str(&format!("\\u{:04x}", c as u32));
            }
            c => out.push(c),
        }
    }
    out
}

fn unescape_json(input: &str) -> String {
    let mut out = String::with_capacity(input.len());
    let mut chars = input.chars();
    while let Some(ch) = chars.next() {
        if ch == '\\' {
            match chars.next() {
                Some('n') => out.push('\n'),
                Some('r') => out.push('\r'),
                Some('t') => out.push('\t'),
                Some('"') => out.push('"'),
                Some('\\') => out.push('\\'),
                Some('/') => out.push('/'),
                Some('u') => {
                    let mut hex = String::with_capacity(4);
                    for _ in 0..4 {
                        if let Some(h) = chars.next() {
                            hex.push(h);
                        }
                    }
                    if hex.len() == 4 {
                        if let Ok(code) = u32::from_str_radix(&hex, 16) {
                            if let Some(decoded) = char::from_u32(code) {
                                out.push(decoded);
                                continue;
                            }
                        }
                    }
                    out.push_str("\\u");
                    out.push_str(&hex);
                }
                Some(other) => {
                    out.push('\\');
                    out.push(other);
                }
                None => out.push('\\'),
            }
        } else {
            out.push(ch);
        }
    }
    out
}

pub const MAX_PAGES: usize = 64;
pub const MAX_NODES_PER_SCENE: usize = 10_000;
pub const MAX_EDGES_PER_SCENE: usize = 20_000;
pub const MAX_WAYPOINTS_PER_EDGE: usize = 256;
pub const MAX_NODE_SUBITEMS: usize = 128;
pub const MAX_IMAGE_DATA_BYTES: usize = 8 * 1024 * 1024;
const MAX_SAFE_NODE_ID: u64 = u64::MAX / 256;

#[inline]
fn sanitize_f32(v: f32, default: f32, min: f32, max: f32) -> f32 {
    if v.is_finite() {
        v.clamp(min, max)
    } else {
        default
    }
}

fn sanitize_color(c: &mut ColorRgba) {
    c.r = sanitize_f32(c.r, 0.0, 0.0, 1.0);
    c.g = sanitize_f32(c.g, 0.0, 0.0, 1.0);
    c.b = sanitize_f32(c.b, 0.0, 0.0, 1.0);
    c.a = sanitize_f32(c.a, 1.0, 0.0, 1.0);
}

fn validate_imported_node(node: &Node) -> Result<(), FormatError> {
    if node.ports.len() > MAX_NODE_SUBITEMS {
        return Err(FormatError::InvalidJson(format!(
            "node {} exceeds maximum port count ({MAX_NODE_SUBITEMS})",
            node.id
        )));
    }
    if node.custom_layers.len() > MAX_NODE_SUBITEMS {
        return Err(FormatError::InvalidJson(format!(
            "node {} exceeds maximum custom layer count ({MAX_NODE_SUBITEMS})",
            node.id
        )));
    }
    if node.tree_items.len() > MAX_NODE_SUBITEMS {
        return Err(FormatError::InvalidJson(format!(
            "node {} exceeds maximum tree item count ({MAX_NODE_SUBITEMS})",
            node.id
        )));
    }
    if node
        .image_data
        .as_ref()
        .is_some_and(|bytes| bytes.len() > MAX_IMAGE_DATA_BYTES)
    {
        return Err(FormatError::InvalidJson(format!(
            "node {} image data exceeds 8 MB limit",
            node.id
        )));
    }
    Ok(())
}

fn validate_imported_edge(edge: &Edge) -> Result<(), FormatError> {
    if edge.waypoints.len() > MAX_WAYPOINTS_PER_EDGE {
        return Err(FormatError::InvalidJson(format!(
            "edge {} exceeds maximum waypoint count ({MAX_WAYPOINTS_PER_EDGE})",
            edge.id
        )));
    }
    Ok(())
}

pub fn sanitize_imported_node(node: &mut Node) {
    node.id = node.id.min(MAX_SAFE_NODE_ID);
    if let Some(pid) = node.parent_id {
        node.parent_id = Some(pid.min(MAX_SAFE_NODE_ID));
    }
    node.bounds.x = sanitize_f32(node.bounds.x, 0.0, -1_000_000.0, 1_000_000.0);
    node.bounds.y = sanitize_f32(node.bounds.y, 0.0, -1_000_000.0, 1_000_000.0);
    node.bounds.width = sanitize_f32(node.bounds.width, 140.0, 4.0, 50_000.0);
    node.bounds.height = sanitize_f32(node.bounds.height, 60.0, 4.0, 50_000.0);
    node.rotation_deg = sanitize_f32(node.rotation_deg, 0.0, -3600.0, 3600.0);
    node.z_index = node.z_index.clamp(-1_000_000, 1_000_000);

    sanitize_color(&mut node.style.fill);
    if let Some(ref mut grad) = node.style.gradient_to {
        sanitize_color(grad);
    }
    sanitize_color(&mut node.style.stroke);
    if let Some(ref mut hf) = node.style.header_fill {
        sanitize_color(hf);
    }
    node.style.stroke_width = sanitize_f32(node.style.stroke_width, 1.5, 0.0, 64.0);
    node.style.opacity = sanitize_f32(node.style.opacity, 1.0, 0.0, 1.0);
    node.style.corner_radius = sanitize_f32(node.style.corner_radius, 8.0, 0.0, 500.0);
    node.style.shadow_blur = sanitize_f32(node.style.shadow_blur, 0.0, 0.0, 128.0);
    node.style.shadow_elevation = sanitize_f32(node.style.shadow_elevation, 0.0, 0.0, 128.0);
    node.style.depth_25d = sanitize_f32(node.style.depth_25d, 0.0, 0.0, 500.0);
    node.style.elevation_z = sanitize_f32(node.style.elevation_z, 0.0, -10_000.0, 10_000.0);
    node.style.height_3d = sanitize_f32(node.style.height_3d, 0.0, 0.0, 5_000.0);

    node.text_style.font_size = sanitize_f32(node.text_style.font_size, 14.0, 6.0, 256.0);
    node.text_style.padding = sanitize_f32(node.text_style.padding, 12.0, 0.0, 256.0);
    node.text_style.offset_x = sanitize_f32(node.text_style.offset_x, 0.0, -240.0, 240.0);
    node.text_style.offset_y = sanitize_f32(node.text_style.offset_y, 0.0, -240.0, 240.0);
    sanitize_color(&mut node.text_style.color);

    if let ShapeKind::CustomSvg { view_box, .. } = &mut node.shape {
        view_box.x = sanitize_f32(view_box.x, 0.0, -100_000.0, 100_000.0);
        view_box.y = sanitize_f32(view_box.y, 0.0, -100_000.0, 100_000.0);
        view_box.width = sanitize_f32(view_box.width, 100.0, 1.0, 50_000.0);
        view_box.height = sanitize_f32(view_box.height, 100.0, 1.0, 50_000.0);
    }

    for port in &mut node.ports {
        port.offset = sanitize_f32(port.offset, 0.5, 0.0, 1.0);
    }
    for layer in &mut node.custom_layers {
        layer.x = sanitize_f32(layer.x, 0.0, -10.0, 10.0);
        layer.y = sanitize_f32(layer.y, 0.0, -10.0, 10.0);
        layer.w = sanitize_f32(layer.w, 1.0, 0.01, 10.0);
        layer.h = sanitize_f32(layer.h, 1.0, 0.01, 10.0);
        layer.z_offset = sanitize_f32(layer.z_offset, 0.0, -500.0, 500.0);
        layer.depth = sanitize_f32(layer.depth, 0.0, 0.0, 500.0);
        layer.stroke_width = sanitize_f32(layer.stroke_width, 0.0, 0.0, 24.0);
        sanitize_color(&mut layer.fill);
        sanitize_color(&mut layer.stroke);
    }

    if node.ports.is_empty() {
        node.rebuild_ports();
    }
}

pub fn sanitize_imported_edge(edge: &mut Edge) {
    edge.id = edge.id.min(MAX_SAFE_NODE_ID);
    edge.source_node = edge.source_node.min(MAX_SAFE_NODE_ID);
    edge.target_node = edge.target_node.min(MAX_SAFE_NODE_ID);
    edge.z_index = edge.z_index.clamp(-1_000_000, 1_000_000);
    sanitize_color(&mut edge.stroke);
    edge.stroke_width = sanitize_f32(edge.stroke_width, 2.0, 0.0, 64.0);

    edge.label_style.font_size = sanitize_f32(edge.label_style.font_size, 11.5, 6.0, 256.0);
    sanitize_color(&mut edge.label_style.text_color);
    sanitize_color(&mut edge.label_style.bg_color);
    edge.label_style.position = sanitize_f32(edge.label_style.position, 0.5, 0.0, 1.0);
    edge.label_style.offset_y = sanitize_f32(edge.label_style.offset_y, 0.0, -500.0, 500.0);

    for wp in &mut edge.waypoints {
        wp.x = sanitize_f32(wp.x, 0.0, -1_000_000.0, 1_000_000.0);
        wp.y = sanitize_f32(wp.y, 0.0, -1_000_000.0, 1_000_000.0);
    }

    match &mut edge.animation {
        EdgeAnimation::None => {}
        EdgeAnimation::MarchingAnts {
            speed,
            dash_length,
            gap_length,
            ..
        } => {
            *speed = sanitize_f32(*speed, 24.0, 0.0, 1000.0);
            *dash_length = sanitize_f32(*dash_length, 8.0, 1.0, 500.0);
            *gap_length = sanitize_f32(*gap_length, 6.0, 1.0, 500.0);
        }
        EdgeAnimation::PulseParticles {
            speed,
            particle_count,
            radius,
            color,
        } => {
            *speed = sanitize_f32(*speed, 0.5, 0.0, 1000.0);
            *particle_count = (*particle_count).clamp(1, 32);
            *radius = sanitize_f32(*radius, 4.0, 1.0, 32.0);
            sanitize_color(color);
        }
        EdgeAnimation::DataPackets {
            speed,
            packet_count,
            color,
        } => {
            *speed = sanitize_f32(*speed, 55.0, 0.0, 1000.0);
            *packet_count = (*packet_count).clamp(1, 32);
            sanitize_color(color);
        }
        EdgeAnimation::NeonBeam {
            speed,
            beam_length,
            color,
        } => {
            *speed = sanitize_f32(*speed, 75.0, 0.0, 1000.0);
            *beam_length = sanitize_f32(*beam_length, 0.22, 0.01, 1.0);
            sanitize_color(color);
        }
        EdgeAnimation::ErrorPacket {
            speed,
            packet_count,
        } => {
            *speed = sanitize_f32(*speed, 55.0, 0.0, 1000.0);
            *packet_count = (*packet_count).clamp(1, 32);
        }
        EdgeAnimation::WarningIssue {
            speed,
            packet_count,
        } => {
            *speed = sanitize_f32(*speed, 42.0, 0.0, 1000.0);
            *packet_count = (*packet_count).clamp(1, 32);
        }
    }
}

/// Export a `SceneGraph` into the versioned native JSON format preserving animations.
pub fn export_native_json(scene: &SceneGraph) -> String {
    let mut out = String::new();
    out.push_str("{\n");
    out.push_str(&format!("  \"version\": \"{}\",\n", NATIVE_FORMAT_VERSION));
    out.push_str("  \"nodes\": [\n");
    for (idx, n) in scene.nodes().iter().enumerate() {
        let comma = if idx + 1 < scene.nodes().len() {
            ","
        } else {
            ""
        };
        out.push_str(&format!(
            "    {{\"id\":{},\"title\":\"{}\",\"body\":\"{}\",\"x\":{:.2},\"y\":{:.2},\"width\":{:.2},\"height\":{:.2},\"rotation\":{:.2},\"zIndex\":{}}}{}\n",
            n.id,
            escape_json(&n.title),
            escape_json(&n.body),
            n.bounds.x,
            n.bounds.y,
            n.bounds.width,
            n.bounds.height,
            n.rotation_deg,
            n.z_index,
            comma
        ));
    }
    out.push_str("  ],\n  \"edges\": [\n");
    for (idx, e) in scene.edges().iter().enumerate() {
        let comma = if idx + 1 < scene.edges().len() {
            ","
        } else {
            ""
        };
        let kind_str = match e.kind {
            EdgeKind::Bezier => "bezier",
            EdgeKind::SmoothStep => "smoothstep",
            EdgeKind::Straight => "straight",
            EdgeKind::Orthogonal => "orthogonal",
        };
        let anim_str = match e.animation {
            EdgeAnimation::None => "none".to_string(),
            EdgeAnimation::MarchingAnts {
                speed,
                dash_length,
                gap_length,
                reverse,
            } => format!("ants:{speed:.2}:{dash_length:.2}:{gap_length:.2}:{reverse}"),
            EdgeAnimation::PulseParticles {
                speed,
                particle_count,
                radius,
                ..
            } => format!("pulse:{speed:.2}:{particle_count}:{radius:.2}"),
            EdgeAnimation::DataPackets {
                speed,
                packet_count,
                ..
            } => format!("packets:{speed:.2}:{packet_count}"),
            EdgeAnimation::NeonBeam {
                speed,
                beam_length,
                ..
            } => format!("beam:{speed:.2}:{beam_length:.2}"),
            EdgeAnimation::ErrorPacket {
                speed,
                packet_count,
            } => format!("error:{speed:.2}:{packet_count}"),
            EdgeAnimation::WarningIssue {
                speed,
                packet_count,
            } => format!("issue:{speed:.2}:{packet_count}"),
        };
        out.push_str(&format!(
            "    {{\"id\":{},\"source\":{},\"target\":{},\"label\":\"{}\",\"kind\":\"{}\",\"animation\":\"{}\"}}{}\n",
            e.id,
            e.source_node,
            e.target_node,
            escape_json(&e.label),
            kind_str,
            anim_str,
            comma
        ));
    }
    out.push_str("  ]\n}");
    out
}

fn extract_json_str_field(line: &str, key: &str) -> Option<String> {
    let pattern = format!("\"{key}\":");
    let start = line.find(&pattern)? + pattern.len();
    let rest = line.get(start..)?.trim_start();
    let rest = rest.strip_prefix('"')?;
    let mut escaped = false;
    for (idx, ch) in rest.char_indices() {
        if escaped {
            escaped = false;
            continue;
        }
        if ch == '\\' {
            escaped = true;
        } else if ch == '"' {
            return Some(unescape_json(&rest[..idx]));
        }
    }
    None
}

fn extract_json_num_field(line: &str, key: &str) -> Option<f64> {
    let pattern = format!("\"{key}\":");
    let start = line.find(&pattern)? + pattern.len();
    let rest = line.get(start..)?;
    let end = rest
        .find(|c: char| c == ',' || c == '}' || c.is_whitespace())
        .unwrap_or(rest.len());
    rest.get(..end)?.trim().parse::<f64>().ok()
}

const MAX_IMPORT_BYTES: usize = 16 * 1024 * 1024;

/// Import a `SceneGraph` from the native JSON format with zero-panic `Result` handling.
pub fn import_native_json(json: &str) -> Result<SceneGraph, FormatError> {
    if json.len() > MAX_IMPORT_BYTES {
        return Err(FormatError::InvalidJson("input exceeds 16 MB limit".into()));
    }
    let trimmed = json.trim();
    if !trimmed.starts_with('{') || !trimmed.ends_with('}') {
        return Err(FormatError::InvalidJson(
            "root must be a JSON object".into(),
        ));
    }
    if !trimmed.contains("\"version\"") {
        return Err(FormatError::InvalidJson("missing version field".into()));
    }
    let version_str = extract_json_str_field(trimmed, "version")
        .ok_or_else(|| FormatError::InvalidJson("malformed version string".into()))?;
    let parsed_ver = SemVer::parse(&version_str)
        .ok_or_else(|| FormatError::UnsupportedVersion(version_str.clone()))?;
    if !SemVer::V1_0_0.is_backward_compatible_with(&parsed_ver) {
        return Err(FormatError::UnsupportedVersion(version_str));
    }

    let mut scene = SceneGraph::new();
    let mut node_count = 0usize;
    let mut edge_count = 0usize;
    for line in trimmed.lines() {
        let l = line.trim();
        if l.starts_with("{\"id\":") && l.contains("\"title\":") {
            node_count += 1;
            if node_count > MAX_NODES_PER_SCENE {
                return Err(FormatError::InvalidJson(format!(
                    "node count exceeds limit ({MAX_NODES_PER_SCENE})"
                )));
            }
            let id_raw = extract_json_num_field(l, "id")
                .filter(|v| v.is_finite() && *v >= 0.0)
                .ok_or_else(|| FormatError::InvalidJson("missing node id".into()))?;
            let id = (id_raw as u64).min(MAX_SAFE_NODE_ID);
            let title = extract_json_str_field(l, "title").unwrap_or_default();
            let body = extract_json_str_field(l, "body").unwrap_or_default();
            let x = extract_json_num_field(l, "x").unwrap_or(0.0) as f32;
            let y = extract_json_num_field(l, "y").unwrap_or(0.0) as f32;
            let width = extract_json_num_field(l, "width").unwrap_or(140.0) as f32;
            let height = extract_json_num_field(l, "height").unwrap_or(60.0) as f32;
            let rotation = extract_json_num_field(l, "rotation").unwrap_or(0.0) as f32;
            let z_index = extract_json_num_field(l, "zIndex").unwrap_or(0.0) as i32;

            let mut node = Node::new_react_flow_card(id, title, Rect::new(x, y, width, height));
            node.body = body;
            node.rotation_deg = rotation;
            node.z_index = z_index;
            validate_imported_node(&node)?;
            sanitize_imported_node(&mut node);
            scene.insert_node(node);
        } else if l.starts_with("{\"id\":") && l.contains("\"source\":") {
            edge_count += 1;
            if edge_count > MAX_EDGES_PER_SCENE {
                return Err(FormatError::InvalidJson(format!(
                    "edge count exceeds limit ({MAX_EDGES_PER_SCENE})"
                )));
            }
            let id = (extract_json_num_field(l, "id")
                .filter(|v| v.is_finite() && *v >= 0.0)
                .ok_or_else(|| FormatError::InvalidJson("missing edge id".into()))?
                as u64)
                .min(MAX_SAFE_NODE_ID);
            let source = (extract_json_num_field(l, "source")
                .filter(|v| v.is_finite() && *v >= 0.0)
                .ok_or_else(|| FormatError::InvalidJson("missing edge source".into()))?
                as u64)
                .min(MAX_SAFE_NODE_ID);
            let target = (extract_json_num_field(l, "target")
                .filter(|v| v.is_finite() && *v >= 0.0)
                .ok_or_else(|| FormatError::InvalidJson("missing edge target".into()))?
                as u64)
                .min(MAX_SAFE_NODE_ID);
            let label = extract_json_str_field(l, "label").unwrap_or_default();
            let kind_str = extract_json_str_field(l, "kind").unwrap_or_else(|| "bezier".into());
            let anim_str = extract_json_str_field(l, "animation").unwrap_or_else(|| "none".into());

            let mut edge = Edge::new_bezier(id, source, target);
            edge.label = label;
            edge.kind = match kind_str.as_str() {
                "smoothstep" => EdgeKind::SmoothStep,
                "straight" => EdgeKind::Straight,
                "orthogonal" => EdgeKind::Orthogonal,
                _ => EdgeKind::Bezier,
            };
            edge.animation = parse_anim_token(&anim_str);
            validate_imported_edge(&edge)?;
            sanitize_imported_edge(&mut edge);
            scene.insert_edge(edge);
        }
    }

    Ok(scene)
}

fn parse_anim_token(token: &str) -> EdgeAnimation {
    let parts: Vec<&str> = token.split(':').collect();
    match parts.first().copied() {
        Some("ants") if parts.len() >= 5 => EdgeAnimation::MarchingAnts {
            speed: parts[1].parse().unwrap_or(24.0),
            dash_length: parts[2].parse().unwrap_or(8.0),
            gap_length: parts[3].parse().unwrap_or(6.0),
            reverse: parts[4].parse().unwrap_or(false),
        },
        Some("pulse") if parts.len() >= 4 => EdgeAnimation::PulseParticles {
            speed: parts[1].parse().unwrap_or(0.5),
            particle_count: parts[2].parse().unwrap_or(2),
            radius: parts[3].parse().unwrap_or(4.0),
            color: ColorRgba::INDIGO_500,
        },
        Some("packets") if parts.len() >= 3 => EdgeAnimation::DataPackets {
            speed: parts[1].parse().unwrap_or(55.0),
            packet_count: parts[2].parse().unwrap_or(3),
            color: ColorRgba::INDIGO_500,
        },
        Some("beam") if parts.len() >= 3 => EdgeAnimation::NeonBeam {
            speed: parts[1].parse().unwrap_or(75.0),
            beam_length: parts[2].parse().unwrap_or(0.22),
            color: ColorRgba::INDIGO_500,
        },
        Some("error") if parts.len() >= 3 => EdgeAnimation::ErrorPacket {
            speed: parts[1].parse().unwrap_or(55.0),
            packet_count: parts[2].parse().unwrap_or(3),
        },
        Some("issue") if parts.len() >= 3 => EdgeAnimation::WarningIssue {
            speed: parts[1].parse().unwrap_or(42.0),
            packet_count: parts[2].parse().unwrap_or(2),
        },
        _ => EdgeAnimation::None,
    }
}

/// Export a `SceneGraph` to Draw.io (`mxfile` / `mxGraphModel`) XML format.
pub fn export_drawio_xml(scene: &SceneGraph, diagram_name: &str) -> String {
    let mut xml = String::new();
    xml.push_str(&format!(
        "<mxfile host=\"RustFlowDraw\" version=\"{}\">\n",
        NATIVE_FORMAT_VERSION
    ));
    xml.push_str(&format!(
        "  <diagram id=\"page-1\" name=\"{}\">\n",
        escape_xml(diagram_name)
    ));
    xml.push_str("    <mxGraphModel dx=\"1280\" dy=\"720\" grid=\"1\" gridSize=\"20\">\n");
    xml.push_str("      <root>\n");
    xml.push_str("        <mxCell id=\"0\"/>\n");
    xml.push_str("        <mxCell id=\"1\" parent=\"0\"/>\n");

    for n in scene.nodes() {
        let font_size = sanitize_f32(n.text_style.font_size, 14.0, 6.0, 256.0);
        let rotation = sanitize_f32(n.rotation_deg, 0.0, -3600.0, 3600.0);
        let gx = sanitize_f32(n.bounds.x, 0.0, -1_000_000.0, 1_000_000.0);
        let gy = sanitize_f32(n.bounds.y, 0.0, -1_000_000.0, 1_000_000.0);
        let gw = sanitize_f32(n.bounds.width, 140.0, 4.0, 50_000.0);
        let gh = sanitize_f32(n.bounds.height, 60.0, 4.0, 50_000.0);
        let style = format!(
            "rounded=1;whiteSpace=wrap;html=0;fillColor={};strokeColor={};fontColor={};fontSize={:.0};rotation={:.1};",
            n.style.fill.to_css_hex(),
            n.style.stroke.to_css_hex(),
            n.text_style.color.to_css_hex(),
            font_size,
            rotation
        );
        xml.push_str(&format!(
            "        <mxCell id=\"node-{}\" value=\"{}\" style=\"{}\" vertex=\"1\" parent=\"1\">\n",
            n.id,
            escape_xml(&n.title),
            style
        ));
        xml.push_str(&format!(
            "          <mxGeometry x=\"{:.2}\" y=\"{:.2}\" width=\"{:.2}\" height=\"{:.2}\" as=\"geometry\"/>\n",
            gx, gy, gw, gh
        ));
        xml.push_str("        </mxCell>\n");
    }

    for e in scene.edges() {
        let anim_tag = match e.animation {
            EdgeAnimation::None => "none".to_string(),
            EdgeAnimation::MarchingAnts {
                speed,
                dash_length,
                gap_length,
                reverse,
            } => format!(
                "ants:{:.2}:{:.2}:{:.2}:{reverse}",
                sanitize_f32(speed, 24.0, 0.0, 1000.0),
                sanitize_f32(dash_length, 8.0, 1.0, 500.0),
                sanitize_f32(gap_length, 6.0, 1.0, 500.0)
            ),
            EdgeAnimation::PulseParticles {
                speed,
                particle_count,
                radius,
                ..
            } => format!(
                "pulse:{:.2}:{}:{:.2}",
                sanitize_f32(speed, 0.5, 0.0, 1000.0),
                particle_count.clamp(1, 32),
                sanitize_f32(radius, 4.0, 1.0, 32.0)
            ),
            EdgeAnimation::DataPackets {
                speed,
                packet_count,
                ..
            } => format!(
                "packets:{:.2}:{}",
                sanitize_f32(speed, 55.0, 0.0, 1000.0),
                packet_count.clamp(1, 32)
            ),
            EdgeAnimation::NeonBeam {
                speed,
                beam_length,
                ..
            } => format!(
                "beam:{:.2}:{:.2}",
                sanitize_f32(speed, 75.0, 0.0, 1000.0),
                sanitize_f32(beam_length, 0.22, 0.01, 1.0)
            ),
            EdgeAnimation::ErrorPacket {
                speed,
                packet_count,
            } => format!(
                "error:{:.2}:{}",
                sanitize_f32(speed, 55.0, 0.0, 1000.0),
                packet_count.clamp(1, 32)
            ),
            EdgeAnimation::WarningIssue {
                speed,
                packet_count,
            } => format!(
                "issue:{:.2}:{}",
                sanitize_f32(speed, 42.0, 0.0, 1000.0),
                packet_count.clamp(1, 32)
            ),
        };
        let edge_font_size = sanitize_f32(e.label_style.font_size, 11.5, 6.0, 256.0);
        let style = format!(
            "curved=1;endArrow=classic;html=0;strokeColor={};fontColor={};fontSize={:.0};rfdAnim={};",
            e.stroke.to_css_hex(),
            e.label_style.text_color.to_css_hex(),
            edge_font_size,
            anim_tag
        );
        xml.push_str(&format!(
            "        <mxCell id=\"edge-{}\" value=\"{}\" style=\"{}\" edge=\"1\" parent=\"1\" source=\"node-{}\" target=\"node-{}\">\n",
            e.id,
            escape_xml(&e.label),
            style,
            e.source_node,
            e.target_node
        ));
        xml.push_str("          <mxGeometry relative=\"1\" as=\"geometry\"/>\n");
        xml.push_str("        </mxCell>\n");
    }

    xml.push_str("      </root>\n");
    xml.push_str("    </mxGraphModel>\n");
    xml.push_str("  </diagram>\n");
    xml.push_str("</mxfile>");
    xml
}

fn extract_xml_attr(tag: &str, attr: &str) -> Option<String> {
    let pattern = format!("{attr}=\"");
    let start = tag.find(&pattern)? + pattern.len();
    let rest = tag.get(start..)?;
    let end = rest.find('"')?;
    Some(unescape_xml(rest.get(..end)?))
}

fn parse_cell_id(raw: &str) -> Option<u64> {
    raw.strip_prefix("node-")
        .or_else(|| raw.strip_prefix("edge-"))
        .unwrap_or(raw)
        .parse::<u64>()
        .ok()
}

fn parse_css_hex(hex: &str) -> Option<ColorRgba> {
    let clean = hex.trim().trim_start_matches('#');
    if clean.len() != 6 || !clean.is_ascii() {
        return None;
    }
    let r = u8::from_str_radix(&clean[0..2], 16).ok()? as f32 / 255.0;
    let g = u8::from_str_radix(&clean[2..4], 16).ok()? as f32 / 255.0;
    let b = u8::from_str_radix(&clean[4..6], 16).ok()? as f32 / 255.0;
    Some(ColorRgba::new(r, g, b, 1.0))
}

fn parse_drawio_shape(style: &str) -> ShapeKind {
    let s = style.to_ascii_lowercase();
    if s.contains("rhombus") {
        ShapeKind::Diamond
    } else if s.contains("ellipse") {
        ShapeKind::Ellipse
    } else if s.contains("cylinder") {
        ShapeKind::Cylinder
    } else if s.contains("cloud") {
        ShapeKind::Cloud
    } else if s.contains("hexagon") {
        ShapeKind::Hexagon
    } else if s.contains("parallelogram") {
        ShapeKind::Parallelogram
    } else if s.contains("umlactor") || s.contains("shape=actor") {
        ShapeKind::Actor
    } else if s.contains("document") {
        ShapeKind::Document
    } else if s.contains("text;") || s.starts_with("text;") || s.contains("textbox") {
        ShapeKind::TextBox
    } else if s.contains("note") {
        ShapeKind::Note
    } else if s.contains("callout") {
        ShapeKind::Callout
    } else if s.contains("swimlane") || s.contains("group") || s.contains("section") {
        ShapeKind::Section
    } else if s.contains("folder") || s.contains("package") {
        ShapeKind::Package
    } else if s.contains("component") {
        ShapeKind::Component
    } else if s.contains("server") {
        ShapeKind::Server
    } else if s.contains("firewall") {
        ShapeKind::Firewall
    } else if s.contains("shield") {
        ShapeKind::Shield
    } else if s.contains("queue") {
        ShapeKind::Queue
    } else if s.contains("rounded=1") {
        ShapeKind::RoundedRect
    } else {
        ShapeKind::ReactFlowCard
    }
}

fn extract_style_prop(style: &str, key: &str) -> Option<String> {
    let prefix = format!("{key}=");
    for part in style.split(';') {
        if let Some(val) = part.trim().strip_prefix(&prefix) {
            return Some(val.to_string());
        }
    }
    None
}

/// Import a `SceneGraph` from Draw.io (`mxfile` / `mxGraphModel`) XML with zero-panic error handling.
pub fn import_drawio_xml(xml: &str) -> Result<SceneGraph, FormatError> {
    if xml.len() > MAX_IMPORT_BYTES {
        return Err(FormatError::InvalidDrawioXml(
            "XML exceeds 16 MB limit".into(),
        ));
    }
    if !xml.contains("<mxfile") || !xml.contains("<mxGraphModel") {
        return Err(FormatError::InvalidDrawioXml(
            "missing <mxfile> or <mxGraphModel> root tags".into(),
        ));
    }

    let mut scene = SceneGraph::new();
    let mut id_map: std::collections::HashMap<String, u64> = std::collections::HashMap::new();
    let mut used_ids: std::collections::HashSet<u64> = std::collections::HashSet::new();
    let lines: Vec<&str> = xml.lines().map(str::trim).collect();
    let mut node_count = 0usize;
    let mut edge_count = 0usize;
    let mut i = 0;

    let mut resolve_unique_id = |scene: &mut SceneGraph, raw: &str| -> u64 {
        if let Some(parsed) = parse_cell_id(raw) {
            let safe = parsed.min(MAX_SAFE_NODE_ID);
            if safe > 0 && used_ids.insert(safe) {
                return safe;
            }
        }
        loop {
            let cand = scene.allocate_id().min(MAX_SAFE_NODE_ID);
            if used_ids.insert(cand) {
                return cand;
            }
        }
    };

    while i < lines.len() {
        let line = lines[i];
        if line.starts_with("<mxCell ") && line.contains("vertex=\"1\"") {
            node_count += 1;
            if node_count > MAX_NODES_PER_SCENE {
                return Err(FormatError::InvalidDrawioXml(format!(
                    "vertex count exceeds limit ({MAX_NODES_PER_SCENE})"
                )));
            }
            let id_str = extract_xml_attr(line, "id")
                .ok_or_else(|| FormatError::InvalidDrawioXml("vertex missing id".into()))?;
            let id = resolve_unique_id(&mut scene, &id_str);
            id_map.insert(id_str, id);
            let value = extract_xml_attr(line, "value").unwrap_or_default();
            let style = extract_xml_attr(line, "style").unwrap_or_default();
            let shape = parse_drawio_shape(&style);

            let mut x = 0.0;
            let mut y = 0.0;
            let mut width = 140.0;
            let mut height = 60.0;
            if i + 1 < lines.len() && lines[i + 1].starts_with("<mxGeometry ") {
                let geo = lines[i + 1];
                x = extract_xml_attr(geo, "x")
                    .and_then(|v| v.parse().ok())
                    .unwrap_or(0.0);
                y = extract_xml_attr(geo, "y")
                    .and_then(|v| v.parse().ok())
                    .unwrap_or(0.0);
                width = extract_xml_attr(geo, "width")
                    .and_then(|v| v.parse().ok())
                    .unwrap_or(140.0);
                height = extract_xml_attr(geo, "height")
                    .and_then(|v| v.parse().ok())
                    .unwrap_or(60.0);
            }
            let mut node = Node::new_shape(id, value, Rect::new(x, y, width, height), shape);
            if let Some(fill_hex) = extract_style_prop(&style, "fillColor") {
                if let Some(c) = parse_css_hex(&fill_hex) {
                    node.style.fill = c;
                }
            }
            if let Some(stroke_hex) = extract_style_prop(&style, "strokeColor") {
                if let Some(c) = parse_css_hex(&stroke_hex) {
                    node.style.stroke = c;
                }
            }
            validate_imported_node(&node)?;
            sanitize_imported_node(&mut node);
            scene.insert_node(node);
        } else if line.starts_with("<mxCell ") && line.contains("edge=\"1\"") {
            edge_count += 1;
            if edge_count > MAX_EDGES_PER_SCENE {
                return Err(FormatError::InvalidDrawioXml(format!(
                    "edge count exceeds limit ({MAX_EDGES_PER_SCENE})"
                )));
            }
            let id_str = extract_xml_attr(line, "id")
                .ok_or_else(|| FormatError::InvalidDrawioXml("edge missing id".into()))?;
            let id = resolve_unique_id(&mut scene, &id_str);
            let source_str = extract_xml_attr(line, "source")
                .ok_or_else(|| FormatError::InvalidDrawioXml("edge missing source".into()))?;
            let target_str = extract_xml_attr(line, "target")
                .ok_or_else(|| FormatError::InvalidDrawioXml("edge missing target".into()))?;
            let source = id_map
                .get(&source_str)
                .copied()
                .or_else(|| parse_cell_id(&source_str))
                .ok_or_else(|| FormatError::InvalidDrawioXml("invalid source id".into()))?;
            let target = id_map
                .get(&target_str)
                .copied()
                .or_else(|| parse_cell_id(&target_str))
                .ok_or_else(|| FormatError::InvalidDrawioXml("invalid target id".into()))?;
            let label = extract_xml_attr(line, "value").unwrap_or_default();
            let style = extract_xml_attr(line, "style").unwrap_or_default();

            let mut edge = Edge::new_bezier(id, source, target);
            edge.label = label;
            if let Some(anim_kv) = style.split(';').find_map(|kv| kv.strip_prefix("rfdAnim=")) {
                edge.animation = parse_anim_token(anim_kv);
            }
            validate_imported_edge(&edge)?;
            sanitize_imported_edge(&mut edge);
            scene.insert_edge(edge);
        }
        i += 1;
    }

    Ok(scene)
}

/// Sniff verified raster image MIME type strictly from magic bytes.
/// Only PNG, JPEG, and WebP are permitted (never `image/svg+xml`).
fn sniff_safe_image_mime(bytes: &[u8]) -> Option<&'static str> {
    if bytes.len() >= 8 && bytes[0..8] == [0x89, b'P', b'N', b'G', 0x0D, 0x0A, 0x1A, 0x0A] {
        Some("image/png")
    } else if bytes.len() >= 3 && bytes[0..3] == [0xFF, 0xD8, 0xFF] {
        Some("image/jpeg")
    } else if bytes.len() >= 12 && &bytes[0..4] == b"RIFF" && &bytes[8..12] == b"WEBP" {
        Some("image/webp")
    } else {
        None
    }
}

fn encode_base64(bytes: &[u8]) -> String {
    const TABLE: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut out = String::with_capacity(bytes.len().div_ceil(3) * 4);
    for chunk in bytes.chunks(3) {
        let b0 = chunk[0] as u32;
        let b1 = if chunk.len() > 1 { chunk[1] as u32 } else { 0 };
        let b2 = if chunk.len() > 2 { chunk[2] as u32 } else { 0 };
        let triple = (b0 << 16) | (b1 << 8) | b2;
        out.push(TABLE[((triple >> 18) & 0x3F) as usize] as char);
        out.push(TABLE[((triple >> 12) & 0x3F) as usize] as char);
        if chunk.len() > 1 {
            out.push(TABLE[((triple >> 6) & 0x3F) as usize] as char);
        } else {
            out.push('=');
        }
        if chunk.len() > 2 {
            out.push(TABLE[(triple & 0x3F) as usize] as char);
        } else {
            out.push('=');
        }
    }
    out
}

#[allow(clippy::too_many_arguments)]
fn emit_svg_layer_shape(
    svg: &mut String,
    shape: &ShapeKind,
    x: f32,
    y: f32,
    w: f32,
    h: f32,
    fill_hex: &str,
    fill_opacity: f32,
    stroke_hex: &str,
    stroke_opacity: f32,
    stroke_width: f32,
    class_name: &str,
) {
    let x2 = x + w;
    let y2 = y + h;
    let cx = x + w * 0.5;
    let cy = y + h * 0.5;
    let attrs = format!(
        "class=\"{class_name}\" fill=\"{fill_hex}\" fill-opacity=\"{fill_opacity:.2}\" stroke=\"{stroke_hex}\" stroke-opacity=\"{stroke_opacity:.2}\" stroke-width=\"{stroke_width:.2}\""
    );
    match shape {
        ShapeKind::Ellipse | ShapeKind::TimerEvent => {
            svg.push_str(&format!(
                "    <ellipse cx=\"{:.2}\" cy=\"{:.2}\" rx=\"{:.2}\" ry=\"{:.2}\" {attrs}/>\n",
                cx,
                cy,
                w * 0.5,
                h * 0.5
            ));
        }
        ShapeKind::Diamond | ShapeKind::GatewayXor | ShapeKind::GatewayParallel => {
            svg.push_str(&format!(
                "    <polygon points=\"{:.2},{:.2} {:.2},{:.2} {:.2},{:.2} {:.2},{:.2}\" {attrs}/>\n",
                cx, y, x2, cy, cx, y2, x, cy
            ));
        }
        ShapeKind::Hexagon => {
            let inset = w * 0.18;
            svg.push_str(&format!(
                "    <polygon points=\"{:.2},{:.2} {:.2},{:.2} {:.2},{:.2} {:.2},{:.2} {:.2},{:.2} {:.2},{:.2}\" {attrs}/>\n",
                x + inset, y, x2 - inset, y, x2, cy, x2 - inset, y2, x + inset, y2, x, cy
            ));
        }
        ShapeKind::Triangle => {
            svg.push_str(&format!(
                "    <polygon points=\"{:.2},{:.2} {:.2},{:.2} {:.2},{:.2}\" {attrs}/>\n",
                cx, y, x2, y2, x, y2
            ));
        }
        ShapeKind::Parallelogram => {
            let sk = w * 0.16;
            svg.push_str(&format!(
                "    <polygon points=\"{:.2},{:.2} {:.2},{:.2} {:.2},{:.2} {:.2},{:.2}\" {attrs}/>\n",
                x + sk, y, x2, y, x2 - sk, y2, x, y2
            ));
        }
        ShapeKind::Shield => {
            svg.push_str(&format!(
                "    <polygon points=\"{:.2},{:.2} {:.2},{:.2} {:.2},{:.2} {:.2},{:.2} {:.2},{:.2} {:.2},{:.2}\" {attrs}/>\n",
                cx, y,
                x2, y + h * 0.18,
                x2 - w * 0.12, y2 - h * 0.24,
                cx, y2,
                x + w * 0.12, y2 - h * 0.24,
                x, y + h * 0.18
            ));
        }
        ShapeKind::Document => {
            let wave = (h * 0.14).clamp(4.0, 18.0);
            svg.push_str(&format!(
                "    <path d=\"M {:.2} {:.2} L {:.2} {:.2} L {:.2} {:.2} Q {:.2} {:.2} {:.2} {:.2} Q {:.2} {:.2} {:.2} {:.2} Z\" {attrs}/>\n",
                x, y,
                x2, y,
                x2, y2 - wave,
                x + w * 0.72, y2 - wave * 1.6,
                cx, y2 - wave * 0.5,
                x + w * 0.25, y2 + wave * 0.4,
                x, y2 - wave * 0.5
            ));
        }
        ShapeKind::Cylinder | ShapeKind::IsoDatabase => {
            let ry = (h * 0.14).clamp(4.0, 16.0);
            let rx = w * 0.5;
            svg.push_str(&format!(
                "    <path d=\"M {:.2} {:.2} A {:.2} {:.2} 0 0 1 {:.2} {:.2} L {:.2} {:.2} A {:.2} {:.2} 0 0 1 {:.2} {:.2} Z\" {attrs}/>\n",
                x, y + ry,
                rx, ry,
                x2, y + ry,
                x2, y2 - ry,
                rx, ry,
                x, y2 - ry
            ));
        }
        ShapeKind::Cloud | ShapeKind::IsoCloud => {
            svg.push_str(&format!(
                "    <path d=\"M {:.2} {:.2} C {:.2} {:.2} {:.2} {:.2} {:.2} {:.2} C {:.2} {:.2} {:.2} {:.2} {:.2} {:.2} C {:.2} {:.2} {:.2} {:.2} {:.2} {:.2} Z\" {attrs}/>\n",
                x + w * 0.25, y2 - h * 0.16,
                x, y2 - h * 0.16, x, y + h * 0.36, x + w * 0.26, y + h * 0.36,
                x + w * 0.32, y, x + w * 0.68, y, x + w * 0.74, y + h * 0.34,
                x2, y + h * 0.34, x2, y2 - h * 0.16, x + w * 0.75, y2 - h * 0.16
            ));
        }
        ShapeKind::RoundedRect => {
            let rx = 6.0_f32.min(w.min(h) * 0.35);
            svg.push_str(&format!(
                "    <rect x=\"{:.2}\" y=\"{:.2}\" width=\"{:.2}\" height=\"{:.2}\" rx=\"{:.2}\" {attrs}/>\n",
                x, y, w, h, rx
            ));
        }
        _ => {
            svg.push_str(&format!(
                "    <rect x=\"{:.2}\" y=\"{:.2}\" width=\"{:.2}\" height=\"{:.2}\" rx=\"1.50\" {attrs}/>\n",
                x, y, w, h
            ));
        }
    }
}

/// Export a `SceneGraph` to animated SVG with embedded CSS `@keyframes` and `<animateMotion>`.
pub fn export_animated_svg(scene: &SceneGraph) -> String {
    export_animated_svg_with_bg(scene, [255, 255, 255, 0], ExportBgStyle::None)
}

pub fn export_animated_svg_with_bg(
    scene: &SceneGraph,
    clear_rgba: [u8; 4],
    bg_style: ExportBgStyle,
) -> String {
    let bounds = scene
        .world_bounds()
        .unwrap_or_else(|| Rect::new(0.0, 0.0, 800.0, 600.0))
        .expand(40.0);

    let mut svg = String::new();
    svg.push_str(&format!(
        "<svg xmlns=\"http://www.w3.org/2000/svg\" viewBox=\"{:.1} {:.1} {:.1} {:.1}\" width=\"{:.0}\" height=\"{:.0}\">\n",
        bounds.x, bounds.y, bounds.width, bounds.height, bounds.width, bounds.height
    ));
    svg.push_str("  <style>\n");
    svg.push_str("    @keyframes rfd-marching-ants { to { stroke-dashoffset: -28; } }\n");
    svg.push_str("    .rfd-edge-ants { animation: rfd-marching-ants 0.8s linear infinite; }\n");
    svg.push_str("    .rfd-node-title { font-family: Inter, -apple-system, BlinkMacSystemFont, \"Segoe UI\", Roboto, sans-serif; font-weight: 600; }\n");
    svg.push_str("    .rfd-node-body { font-family: Inter, -apple-system, BlinkMacSystemFont, \"Segoe UI\", Roboto, sans-serif; font-weight: 400; }\n");
    svg.push_str("    .rfd-edge-label { font-family: Inter, -apple-system, BlinkMacSystemFont, \"Segoe UI\", Roboto, sans-serif; font-weight: 500; }\n");
    svg.push_str("  </style>\n");

    let is_dark = (clear_rgba[0] as u32 * 299 + clear_rgba[1] as u32 * 587 + clear_rgba[2] as u32 * 114) < 128_000;
    if clear_rgba[3] > 0 {
        svg.push_str(&format!(
            "  <rect x=\"{:.1}\" y=\"{:.1}\" width=\"{:.1}\" height=\"{:.1}\" fill=\"rgb({},{},{})\" fill-opacity=\"{:.2}\"/>\n",
            bounds.x,
            bounds.y,
            bounds.width,
            bounds.height,
            clear_rgba[0],
            clear_rgba[1],
            clear_rgba[2],
            clear_rgba[3] as f32 / 255.0
        ));
    }
    if !matches!(bg_style, ExportBgStyle::None) {
        let (dot_col, minor_col, major_col, iso_col) = if is_dark {
            (
                "rgba(150,165,195,0.27)",
                "rgba(120,135,165,0.14)",
                "rgba(150,165,200,0.27)",
                "rgba(120,135,165,0.13)",
            )
        } else {
            (
                "rgba(92,104,134,0.35)",
                "rgba(130,142,168,0.20)",
                "rgba(100,114,146,0.34)",
                "rgba(130,142,168,0.17)",
            )
        };
        let step = 24.0_f32;
        svg.push_str("  <defs>\n");
        match bg_style {
            ExportBgStyle::Dots => {
                svg.push_str(&format!(
                    "    <pattern id=\"rfd-bg\" width=\"{step}\" height=\"{step}\" patternUnits=\"userSpaceOnUse\">\n      <rect x=\"0\" y=\"0\" width=\"2.2\" height=\"2.2\" fill=\"{dot_col}\"/>\n    </pattern>\n"
                ));
            }
            ExportBgStyle::Grid => {
                svg.push_str(&format!(
                    "    <pattern id=\"rfd-bg\" width=\"{step}\" height=\"{step}\" patternUnits=\"userSpaceOnUse\">\n      <path d=\"M {step} 0 L 0 0 0 {step}\" fill=\"none\" stroke=\"{minor_col}\" stroke-width=\"1\"/>\n      <rect x=\"0\" y=\"0\" width=\"1.5\" height=\"1.5\" fill=\"{major_col}\"/>\n    </pattern>\n"
                ));
            }
            ExportBgStyle::Crosshair => {
                let half = step * 0.5;
                svg.push_str(&format!(
                    "    <pattern id=\"rfd-bg\" width=\"{step}\" height=\"{step}\" patternUnits=\"userSpaceOnUse\">\n      <path d=\"M {:.1} {:.1} L {:.1} {:.1} M {:.1} {:.1} L {:.1} {:.1}\" stroke=\"{major_col}\" stroke-width=\"1\"/>\n    </pattern>\n",
                    half - 3.0, half, half + 3.0, half, half, half - 3.0, half, half + 3.0
                ));
            }
            ExportBgStyle::Isometric => {
                let iso_w = step * 1.6;
                let iso_h = iso_w / 1.732;
                svg.push_str(&format!(
                    "    <pattern id=\"rfd-bg\" width=\"{iso_w:.2}\" height=\"{iso_h:.2}\" patternUnits=\"userSpaceOnUse\">\n      <path d=\"M 0 0 L {iso_w:.2} {iso_h:.2} M {iso_w:.2} 0 L 0 {iso_h:.2}\" fill=\"none\" stroke=\"{iso_col}\" stroke-width=\"1\"/>\n    </pattern>\n"
                ));
            }
            ExportBgStyle::None => {}
        }
        svg.push_str("  </defs>\n");
        svg.push_str(&format!(
            "  <rect x=\"{:.1}\" y=\"{:.1}\" width=\"{:.1}\" height=\"{:.1}\" fill=\"url(#rfd-bg)\"/>\n",
            bounds.x, bounds.y, bounds.width, bounds.height
        ));
    }

    let emit_node_svg = |svg: &mut String, node: &Node| {
        if !node.visible {
            return;
        }
        let fill_opacity = (node.style.fill.a * node.style.opacity).clamp(0.0, 1.0);
        svg.push_str(&format!(
            "  <g class=\"rfd-node\" data-id=\"{}\">\n",
            node.id
        ));
        svg.push_str(&format!(
            "    <clipPath id=\"node-clip-{}\"><rect x=\"{:.2}\" y=\"{:.2}\" width=\"{:.2}\" height=\"{:.2}\" rx=\"{:.1}\"/></clipPath>\n",
            node.id,
            node.bounds.x,
            node.bounds.y,
            node.bounds.width,
            node.bounds.height,
            node.style.corner_radius
        ));
        if node.custom_layers.is_empty() || node.image_data.is_some() {
            let stroke_w = if matches!(node.style.border_style, rustflow_core::BorderStyle::None) {
                0.0
            } else {
                node.style.stroke_width
            };
            let stroke_attr = if stroke_w <= 0.01 {
                "none".to_string()
            } else {
                node.style.stroke.to_css_hex()
            };
            if node.instance_count > 1 && !node.is_section && !matches!(node.shape, ShapeKind::Section | ShapeKind::TextBox) {
                let layers = (node.instance_count - 1).min(2);
                for i in (1..=layers).rev() {
                    let dx = 5.0 * i as f32;
                    let dy = -5.0 * i as f32;
                    svg.push_str(&format!(
                        "    <rect x=\"{:.2}\" y=\"{:.2}\" width=\"{:.2}\" height=\"{:.2}\" rx=\"{:.1}\" fill=\"{}\" fill-opacity=\"{:.2}\" stroke=\"{}\" stroke-opacity=\"0.72\" stroke-width=\"{:.1}\"/>\n",
                        node.bounds.x + dx,
                        node.bounds.y + dy,
                        node.bounds.width,
                        node.bounds.height,
                        node.style.corner_radius,
                        node.style.fill.to_css_hex(),
                        (fill_opacity * 0.9).clamp(0.0, 1.0),
                        stroke_attr,
                        stroke_w
                    ));
                }
            }
            svg.push_str(&format!(
                "    <rect x=\"{:.2}\" y=\"{:.2}\" width=\"{:.2}\" height=\"{:.2}\" rx=\"{:.1}\" fill=\"{}\" fill-opacity=\"{:.2}\" stroke=\"{}\" stroke-width=\"{:.1}\"/>\n",
                node.bounds.x,
                node.bounds.y,
                node.bounds.width,
                node.bounds.height,
                node.style.corner_radius,
                node.style.fill.to_css_hex(),
                fill_opacity,
                stroke_attr,
                stroke_w
            ));
        }
        if let Some(bytes) = node.image_data.as_deref() {
            if bytes.len() <= MAX_IMAGE_DATA_BYTES {
                if let Some(mime) = sniff_safe_image_mime(bytes) {
                    let b64 = encode_base64(bytes);
                    let pad = 3.0_f32.min(node.bounds.width * 0.1).min(node.bounds.height * 0.1);
                    svg.push_str(&format!(
                        "    <image x=\"{:.2}\" y=\"{:.2}\" width=\"{:.2}\" height=\"{:.2}\" href=\"data:{};base64,{}\" preserveAspectRatio=\"xMidYMid meet\" clip-path=\"url(#node-clip-{})\"/>\n",
                        node.bounds.x + pad,
                        node.bounds.y + pad,
                        (node.bounds.width - pad * 2.0).max(1.0),
                        (node.bounds.height - pad * 2.0).max(1.0),
                        mime,
                        b64,
                        node.id
                    ));
                }
            }
        }
        if !node.custom_layers.is_empty() {
            let has_25d = node.style.depth_25d > 0.5;
            let opacity = node.style.opacity.clamp(0.0, 1.0);
            for layer in &node.custom_layers {
                let z_lift = if has_25d { layer.z_offset * 0.35 } else { 0.0 };
                let lx = node.bounds.x + layer.x * node.bounds.width;
                let ly = node.bounds.y + layer.y * node.bounds.height - z_lift;
                let lw = (layer.w * node.bounds.width).max(4.0);
                let lh = (layer.h * node.bounds.height).max(4.0);
                let sw = if layer.stroke_width > 0.1 { layer.stroke_width } else { 1.6 };
                let l_fill_opacity = (layer.fill.a * opacity).clamp(0.0, 1.0);
                let l_stroke_opacity = (layer.stroke.a * opacity).clamp(0.0, 1.0);
                let stroke_hex = layer.stroke.to_css_hex();
                let ext_depth = if has_25d {
                    if layer.depth > 0.5 {
                        layer.depth * 0.45
                    } else {
                        node.style.depth_25d
                    }
                } else {
                    0.0
                };
                if ext_depth > 0.5 {
                    let d = ext_depth.clamp(2.0, 28.0);
                    let shadow_fill = ColorRgba::new(
                        (layer.fill.r * 0.72).clamp(0.0, 1.0),
                        (layer.fill.g * 0.72).clamp(0.0, 1.0),
                        (layer.fill.b * 0.72).clamp(0.0, 1.0),
                        layer.fill.a,
                    )
                    .to_css_hex();
                    emit_svg_layer_shape(
                        svg,
                        &layer.shape,
                        lx + d * 0.75,
                        ly + d * 0.55,
                        lw,
                        lh,
                        &shadow_fill,
                        l_fill_opacity,
                        &stroke_hex,
                        l_stroke_opacity,
                        (sw * 0.7).max(0.8),
                        "rfd-layer-shadow",
                    );
                }
                emit_svg_layer_shape(
                    svg,
                    &layer.shape,
                    lx,
                    ly,
                    lw,
                    lh,
                    &layer.fill.to_css_hex(),
                    l_fill_opacity,
                    &stroke_hex,
                    l_stroke_opacity,
                    sw,
                    "rfd-layer",
                );
            }
        }
        let text_fill = node.text_style.color.to_css_hex();
        let font_size = node.text_style.font_size.clamp(9.0, 48.0);
        let center: Point = node.bounds.center();
        svg.push_str(&format!("    <g clip-path=\"url(#node-clip-{})\">\n", node.id));
        if matches!(node.shape, ShapeKind::SketchPad) {
            let body_raw = node.sketch_pad_body_rect();
            let body = node.sketch_fit_rect(body_raw);
            let hdr_y = body_raw.y - 2.0;
            svg.push_str(&format!(
                "      <line x1=\"{:.2}\" y1=\"{:.2}\" x2=\"{:.2}\" y2=\"{:.2}\" stroke=\"#cbd5e1\" stroke-width=\"1\"/>\n",
                node.bounds.x, hdr_y, node.bounds.right(), hdr_y
            ));
            svg.push_str(&format!(
                "      <text x=\"{:.2}\" y=\"{:.2}\" text-anchor=\"start\" dominant-baseline=\"middle\" class=\"rfd-node-title\" font-size=\"11.5\" fill=\"{}\">{}</text>\n",
                node.bounds.x + 10.0,
                (node.bounds.y + hdr_y) * 0.5,
                text_fill,
                escape_xml(&node.title)
            ));
            for sk in &node.sketch_strokes {
                if sk.points.len() < 2 {
                    continue;
                }
                let mut pts_attr = String::new();
                for &[nx, ny] in &sk.points {
                    if !pts_attr.is_empty() {
                        pts_attr.push(' ');
                    }
                    pts_attr.push_str(&format!("{:.2},{:.2}", body.x + nx * body.width, body.y + ny * body.height));
                }
                let (sw, opacity, dash) = match sk.pen_style {
                    rustflow_core::PenStyle::Ballpoint => (sk.width, 1.0_f32, ""),
                    rustflow_core::PenStyle::Marker => (sk.width * 2.1, 0.91, ""),
                    rustflow_core::PenStyle::Highlighter => (sk.width * 3.6, 0.33, ""),
                    rustflow_core::PenStyle::Calligraphy => (sk.width * 1.25, 1.0, ""),
                    rustflow_core::PenStyle::Dashed => (sk.width, 1.0, " stroke-dasharray=\"8 5\""),
                    rustflow_core::PenStyle::Dotted => (sk.width, 1.0, " stroke-dasharray=\"1 6\""),
                    rustflow_core::PenStyle::Pencil => (sk.width * 1.15, 0.62, ""),
                };
                if sk.pressures.len() == sk.points.len() && dash.is_empty() {
                    let hex = sk.color.to_css_hex();
                    for i in 0..(sk.points.len() - 1) {
                        let [x0, y0] = sk.points[i];
                        let [x1, y1] = sk.points[i + 1];
                        let p = ((sk.pressures[i] + sk.pressures[i + 1]) * 0.5).clamp(0.05, 1.0);
                        let pm = if matches!(sk.pen_style, rustflow_core::PenStyle::Highlighter) {
                            0.65 + 0.55 * p
                        } else {
                            0.25 + 1.15 * p
                        };
                        let seg_op = if matches!(sk.pen_style, rustflow_core::PenStyle::Pencil) {
                            (0.30 + 0.65 * p).clamp(0.15, 0.85)
                        } else {
                            opacity
                        };
                        svg.push_str(&format!(
                            "      <line x1=\"{:.2}\" y1=\"{:.2}\" x2=\"{:.2}\" y2=\"{:.2}\" stroke=\"{}\" stroke-width=\"{:.2}\" stroke-opacity=\"{:.2}\" stroke-linecap=\"round\"/>\n",
                            body.x + x0 * body.width,
                            body.y + y0 * body.height,
                            body.x + x1 * body.width,
                            body.y + y1 * body.height,
                            hex,
                            (sw * pm).max(0.6),
                            seg_op
                        ));
                    }
                } else {
                    svg.push_str(&format!(
                        "      <polyline points=\"{}\" fill=\"none\" stroke=\"{}\" stroke-width=\"{:.2}\" stroke-opacity=\"{:.2}\" stroke-linecap=\"round\" stroke-linejoin=\"round\"{}/>\n",
                        pts_attr,
                        sk.color.to_css_hex(),
                        sw,
                        opacity,
                        dash
                    ));
                }
            }
        } else if node.is_section || matches!(node.shape, ShapeKind::Section) {
            svg.push_str(&format!(
                "      <text x=\"{:.2}\" y=\"{:.2}\" text-anchor=\"start\" dominant-baseline=\"middle\" class=\"rfd-node-title\" font-size=\"{:.1}\" fill=\"{}\">{}</text>\n",
                node.bounds.x + 10.0,
                node.bounds.y + 14.0,
                font_size.min(14.0),
                text_fill,
                escape_xml(&node.title)
            ));
        } else if !node.body.trim().is_empty() {
            let title_y = node.bounds.y + font_size * 0.9 + 6.0;
            svg.push_str(&format!(
                "      <text x=\"{:.2}\" y=\"{:.2}\" text-anchor=\"middle\" dominant-baseline=\"middle\" class=\"rfd-node-title\" font-size=\"{:.1}\" fill=\"{}\">{}</text>\n",
                center.x,
                title_y,
                font_size,
                text_fill,
                escape_xml(&node.title)
            ));
            let body_size = (font_size * 0.82).clamp(9.0, 28.0);
            let mut by = title_y + font_size * 0.65 + body_size * 0.65 + 4.0;
            for line in node.body.lines() {
                if by > node.bounds.bottom() - 6.0 {
                    break;
                }
                svg.push_str(&format!(
                    "      <text x=\"{:.2}\" y=\"{:.2}\" text-anchor=\"middle\" dominant-baseline=\"middle\" class=\"rfd-node-body\" font-size=\"{:.1}\" fill=\"{}\">{}</text>\n",
                    center.x,
                    by,
                    body_size,
                    text_fill,
                    escape_xml(line)
                ));
                by += body_size + 4.0;
            }
        } else {
            svg.push_str(&format!(
                "      <text x=\"{:.2}\" y=\"{:.2}\" text-anchor=\"middle\" dominant-baseline=\"middle\" class=\"rfd-node-title\" font-size=\"{:.1}\" fill=\"{}\">{}</text>\n",
                center.x,
                center.y,
                font_size,
                text_fill,
                escape_xml(&node.title)
            ));
        }
        svg.push_str("    </g>\n");
        if node.instance_count > 1 && !node.is_section && !matches!(node.shape, ShapeKind::Section) {
            let badge = format!("x{}", node.instance_count);
            let bw = (badge.len() as f32 * 6.5 + 10.0).max(24.0);
            let bh = 16.0_f32;
            let bx = node.bounds.right() - bw + 4.0;
            let by = node.bounds.y - bh * 0.45;
            svg.push_str(&format!(
                "    <rect x=\"{:.2}\" y=\"{:.2}\" width=\"{:.2}\" height=\"{:.2}\" rx=\"7\" fill=\"#0f766e\" stroke=\"#ffffff\" stroke-width=\"1.2\"/>\n",
                bx, by, bw, bh
            ));
            svg.push_str(&format!(
                "    <text x=\"{:.2}\" y=\"{:.2}\" text-anchor=\"middle\" dominant-baseline=\"middle\" font-family=\"sans-serif\" font-size=\"10\" font-weight=\"bold\" fill=\"#ffffff\">{}</text>\n",
                bx + bw * 0.5,
                by + bh * 0.5 + 0.5,
                badge
            ));
        }
        svg.push_str("  </g>\n");
    };

    // Sections first (background containers)
    for node in scene.nodes() {
        if node.is_section || matches!(node.shape, ShapeKind::Section) {
            emit_node_svg(&mut svg, node);
        }
    }

    // Edges
    for edge in scene.edges() {
        let pts = tessellate_edge_path(scene, edge);
        if pts.len() >= 2 {
            let mut d = format!("M {:.2} {:.2}", pts[0].x, pts[0].y);
            for pt in &pts[1..] {
                d.push_str(&format!(" L {:.2} {:.2}", pt.x, pt.y));
            }
            let stroke = edge.stroke.to_css_hex();
            match edge.animation {
                EdgeAnimation::MarchingAnts {
                    dash_length,
                    gap_length,
                    ..
                } => {
                    svg.push_str(&format!(
                        "  <path id=\"edge-path-{}\" class=\"rfd-edge-ants\" d=\"{}\" fill=\"none\" stroke=\"{}\" stroke-width=\"{:.1}\" stroke-dasharray=\"{:.1} {:.1}\"/>\n",
                        edge.id, d, stroke, edge.stroke_width, dash_length, gap_length
                    ));
                }
                EdgeAnimation::PulseParticles {
                    speed,
                    radius,
                    color,
                    ..
                } => {
                    svg.push_str(&format!(
                        "  <path id=\"edge-path-{}\" d=\"{}\" fill=\"none\" stroke=\"{}\" stroke-width=\"{:.1}\"/>\n",
                        edge.id, d, stroke, edge.stroke_width
                    ));
                    let dur = (1.0 / speed.max(0.1)).clamp(0.2, 10.0);
                    svg.push_str(&format!(
                        "  <circle r=\"{:.1}\" fill=\"{}\"><animateMotion dur=\"{:.2}s\" repeatCount=\"indefinite\" path=\"{}\"/></circle>\n",
                        radius,
                        color.to_css_hex(),
                        dur,
                        d
                    ));
                }
                EdgeAnimation::DataPackets {
                    speed,
                    color,
                    ..
                } => {
                    svg.push_str(&format!(
                        "  <path id=\"edge-path-{}\" d=\"{}\" fill=\"none\" stroke=\"{}\" stroke-width=\"{:.1}\"/>\n",
                        edge.id, d, stroke, edge.stroke_width
                    ));
                    let dur = (1.0 / (speed / 60.0).max(0.15)).clamp(0.4, 8.0);
                    svg.push_str(&format!(
                        "  <rect x=\"-5\" y=\"-3\" width=\"10\" height=\"6\" rx=\"2\" fill=\"{}\"><animateMotion dur=\"{:.2}s\" repeatCount=\"indefinite\" rotate=\"auto\" path=\"{}\"/></rect>\n",
                        color.to_css_hex(),
                        dur,
                        d
                    ));
                }
                EdgeAnimation::NeonBeam {
                    speed,
                    color,
                    ..
                } => {
                    svg.push_str(&format!(
                        "  <path id=\"edge-path-{}\" d=\"{}\" fill=\"none\" stroke=\"{}\" stroke-width=\"{:.1}\"/>\n",
                        edge.id, d, stroke, edge.stroke_width
                    ));
                    let dur = (1.0 / (speed / 70.0).max(0.2)).clamp(0.3, 6.0);
                    svg.push_str(&format!(
                        "  <circle r=\"4.5\" fill=\"{}\"><animateMotion dur=\"{:.2}s\" repeatCount=\"indefinite\" path=\"{}\"/></circle>\n",
                        color.to_css_hex(),
                        dur,
                        d
                    ));
                }
                EdgeAnimation::ErrorPacket { .. } => {
                    svg.push_str(&format!(
                        "  <path id=\"edge-path-{}\" d=\"{}\" fill=\"none\" stroke=\"#DC2626\" stroke-width=\"{:.1}\" stroke-dasharray=\"7 5\"/>\n",
                        edge.id, d, edge.stroke_width
                    ));
                    let mid = pts[pts.len() / 2];
                    svg.push_str(&format!(
                        "  <circle cx=\"{:.2}\" cy=\"{:.2}\" r=\"6.5\" fill=\"#DC2626\" stroke=\"#FFFFFF\" stroke-width=\"1.2\"/>\n",
                        mid.x, mid.y
                    ));
                    svg.push_str(&format!(
                        "  <path d=\"M {:.2} {:.2} L {:.2} {:.2} M {:.2} {:.2} L {:.2} {:.2}\" stroke=\"#FFFFFF\" stroke-width=\"1.6\"/>\n",
                        mid.x - 2.8, mid.y - 2.8, mid.x + 2.8, mid.y + 2.8,
                        mid.x + 2.8, mid.y - 2.8, mid.x - 2.8, mid.y + 2.8
                    ));
                }
                EdgeAnimation::WarningIssue { speed, .. } => {
                    svg.push_str(&format!(
                        "  <path id=\"edge-path-{}\" class=\"rfd-edge-ants\" d=\"{}\" fill=\"none\" stroke=\"#D97706\" stroke-width=\"{:.1}\" stroke-dasharray=\"9 5\"/>\n",
                        edge.id, d, edge.stroke_width
                    ));
                    let dur = (1.0 / (speed / 45.0).max(0.15)).clamp(0.5, 9.0);
                    svg.push_str(&format!(
                        "  <circle r=\"4.2\" fill=\"#F59E0B\"><animateMotion dur=\"{:.2}s\" repeatCount=\"indefinite\" path=\"{}\"/></circle>\n",
                        dur, d
                    ));
                }
                EdgeAnimation::None => {
                    svg.push_str(&format!(
                        "  <path id=\"edge-path-{}\" d=\"{}\" fill=\"none\" stroke=\"{}\" stroke-width=\"{:.1}\"/>\n",
                        edge.id, d, stroke, edge.stroke_width
                    ));
                }
            }
            if !edge.label.trim().is_empty() {
                let mid = pts[pts.len() / 2];
                let ls = &edge.label_style;
                let fs = ls.font_size.clamp(9.0, 28.0);
                let lw = (edge.label.chars().count() as f32 * fs * 0.6 + 12.0).max(24.0);
                let lh = fs + 8.0;
                let lx = mid.x;
                let ly = mid.y - 10.0 + ls.offset_y;
                if ls.show_bg {
                    svg.push_str(&format!(
                        "  <rect x=\"{:.2}\" y=\"{:.2}\" width=\"{:.2}\" height=\"{:.2}\" rx=\"4\" fill=\"{}\" fill-opacity=\"{:.2}\" stroke=\"{}\" stroke-width=\"1\"/>\n",
                        lx - lw * 0.5,
                        ly - lh * 0.5,
                        lw,
                        lh,
                        ls.bg_color.to_css_hex(),
                        ls.bg_color.a.clamp(0.0, 1.0),
                        stroke
                    ));
                }
                svg.push_str(&format!(
                    "  <text x=\"{:.2}\" y=\"{:.2}\" text-anchor=\"middle\" dominant-baseline=\"middle\" class=\"rfd-edge-label\" font-size=\"{:.1}\" fill=\"{}\">{}</text>\n",
                    lx,
                    ly,
                    fs,
                    ls.text_color.to_css_hex(),
                    escape_xml(&edge.label)
                ));
            }
        }
    }

    // Foreground nodes
    for node in scene.nodes() {
        if !node.is_section && !matches!(node.shape, ShapeKind::Section) {
            emit_node_svg(&mut svg, node);
        }
    }

    svg.push_str("</svg>");
    svg
}

/// Render a high-DPI raster image (`scale_factor` 1x–4x) using the headless framebuffer.
pub fn export_high_dpi_raster(
    scene: &SceneGraph,
    base_viewport: &Viewport,
    scale_factor: u32,
) -> HeadlessFramebuffer {
    let scale = scale_factor.clamp(1, 4);
    let mut hi_vp = base_viewport.clone();
    let base_w = sanitize_f32(hi_vp.screen_width, 640.0, 1.0, 8192.0);
    let base_h = sanitize_f32(hi_vp.screen_height, 360.0, 1.0, 8192.0);
    let base_zoom = sanitize_f32(hi_vp.zoom, 1.0, Viewport::MIN_ZOOM, Viewport::MAX_ZOOM);
    let base_pan_x = sanitize_f32(hi_vp.pan.x, 0.0, -10_000_000.0, 10_000_000.0);
    let base_pan_y = sanitize_f32(hi_vp.pan.y, 0.0, -10_000_000.0, 10_000_000.0);

    hi_vp.screen_width = (base_w * scale as f32).clamp(1.0, 8192.0);
    hi_vp.screen_height = (base_h * scale as f32).clamp(1.0, 8192.0);
    hi_vp.zoom = (base_zoom * scale as f32).clamp(Viewport::MIN_ZOOM, Viewport::MAX_ZOOM);
    hi_vp.pan.x = (base_pan_x * scale as f32).clamp(-10_000_000.0, 10_000_000.0);
    hi_vp.pan.y = (base_pan_y * scale as f32).clamp(-10_000_000.0, 10_000_000.0);

    let mut fb = HeadlessFramebuffer::new(
        (hi_vp.screen_width.round() as u32).clamp(1, 8192),
        (hi_vp.screen_height.round() as u32).clamp(1, 8192),
        [248, 250, 252, 255],
    );
    fb.render_scene(scene, &hi_vp, 0.0);
    fb
}

/// Export a minimal standards-compliant vector PDF document (`%PDF-1.4`).
pub fn export_pdf_document(scene: &SceneGraph) -> Vec<u8> {
    let mut stream = String::new();
    for node in scene.nodes() {
        stream.push_str(&format!(
            "{:.2} {:.2} {:.2} {:.2} re S\n",
            node.bounds.x, node.bounds.y, node.bounds.width, node.bounds.height
        ));
    }
    let pdf = format!(
        "%PDF-1.4\n1 0 obj << /Type /Catalog /Pages 2 0 R >> endobj\n2 0 obj << /Type /Pages /Kids [3 0 R] /Count 1 >> endobj\n3 0 obj << /Type /Page /Parent 2 0 R /MediaBox [0 0 1280 720] /Contents 4 0 R >> endobj\n4 0 obj << /Length {} >>\nstream\n{}endstream\nendobj\n%%EOF\n",
        stream.len(),
        stream
    );
    pdf.into_bytes()
}

fn finite_rect(r: Rect) -> Option<Rect> {
    if r.x.is_finite()
        && r.y.is_finite()
        && r.width.is_finite()
        && r.height.is_finite()
        && r.width >= 0.0
        && r.height >= 0.0
    {
        Some(Rect::new(
            r.x.clamp(-1_000_000.0, 1_000_000.0),
            r.y.clamp(-1_000_000.0, 1_000_000.0),
            r.width.clamp(0.0, 50_000.0),
            r.height.clamp(0.0, 50_000.0),
        ))
    } else {
        None
    }
}

/// Compute natural HiDPI export dimensions that preserve the diagram's aspect ratio
/// so text stays crisp and never gets squashed into tiny fixed-size frames.
pub fn compute_export_dimensions(
    scene: &SceneGraph,
    scale: f32,
    padding: f32,
    min_w: u32,
    min_h: u32,
    max_w: u32,
    max_h: u32,
) -> (u32, u32) {
    let max_w = max_w.clamp(1, 8192);
    let max_h = max_h.clamp(1, 8192);
    let min_w = min_w.clamp(1, max_w);
    let min_h = min_h.clamp(1, max_h);
    let scale = if scale.is_finite() && scale > 0.0 {
        scale.clamp(0.1, 8.0)
    } else {
        1.0
    };
    let padding = sanitize_f32(padding, 0.0, 0.0, 2000.0);
    let mut bounds: Option<Rect> = None;
    for n in scene.nodes() {
        if !n.visible {
            continue;
        }
        let Some(nb) = finite_rect(n.bounds) else {
            continue;
        };
        bounds = Some(match bounds {
            Some(acc) => acc.union(&nb),
            None => nb,
        });
    }
    let Some(rect) = bounds else {
        return (640u32.clamp(min_w, max_w), 400u32.clamp(min_h, max_h));
    };
    let padded = rect.expand(padding);
    let mut w = padded.width.max(1.0) * scale;
    let mut h = padded.height.max(1.0) * scale;
    if !w.is_finite() || !h.is_finite() || w <= 0.0 || h <= 0.0 {
        return (640u32.clamp(min_w, max_w), 400u32.clamp(min_h, max_h));
    }
    if w > max_w as f32 || h > max_h as f32 {
        let down = (max_w as f32 / w).min(max_h as f32 / h);
        w *= down;
        h *= down;
    }
    (
        (w.round() as u32).clamp(min_w, max_w),
        (h.round() as u32).clamp(min_h, max_h),
    )
}

pub fn compute_fit_viewport(scene: &SceneGraph, width: u32, height: u32, padding: f32) -> Viewport {
    let w = width.clamp(1, 8192);
    let h = height.clamp(1, 8192);
    let padding = sanitize_f32(padding, 36.0, 0.0, 2000.0);
    let mut vp = Viewport::new(w as f32, h as f32);
    let mut bounds: Option<Rect> = None;
    for n in scene.nodes() {
        if !n.visible {
            continue;
        }
        let Some(nb) = finite_rect(n.bounds) else {
            continue;
        };
        bounds = Some(match bounds {
            Some(acc) => acc.union(&nb),
            None => nb,
        });
    }
    let Some(rect) = bounds else {
        return vp;
    };
    let padded = rect.expand(padding);
    let sx = (w as f32 / padded.width.max(1.0)).min(2.0);
    let sy = (h as f32 / padded.height.max(1.0)).min(2.0);
    let raw_zoom = sx.min(sy);
    let zoom = if raw_zoom.is_finite() {
        raw_zoom.clamp(Viewport::MIN_ZOOM, Viewport::MAX_ZOOM)
    } else {
        1.0
    };
    vp.zoom = zoom;
    let pan_x = (w as f32 - padded.width * zoom) * 0.5 - padded.x * zoom;
    let pan_y = (h as f32 - padded.height * zoom) * 0.5 - padded.y * zoom;
    vp.pan.x = if pan_x.is_finite() { pan_x } else { 0.0 };
    vp.pan.y = if pan_y.is_finite() { pan_y } else { 0.0 };
    vp
}

pub fn export_png_bytes(
    scene: &SceneGraph,
    width: u32,
    height: u32,
    time_seconds: f32,
    clear_rgba: [u8; 4],
) -> Result<Vec<u8>, FormatError> {
    export_png_bytes_with_bg(scene, width, height, time_seconds, clear_rgba, ExportBgStyle::Dots)
}

pub fn export_png_bytes_with_bg(
    scene: &SceneGraph,
    width: u32,
    height: u32,
    time_seconds: f32,
    clear_rgba: [u8; 4],
    bg_style: ExportBgStyle,
) -> Result<Vec<u8>, FormatError> {
    export_png_bytes_with_camera(
        scene,
        width,
        height,
        time_seconds,
        clear_rgba,
        bg_style,
        None,
    )
}

pub fn export_png_bytes_with_camera(
    scene: &SceneGraph,
    width: u32,
    height: u32,
    time_seconds: f32,
    clear_rgba: [u8; 4],
    bg_style: ExportBgStyle,
    camera_3d: Option<rustflow_core::Camera3D>,
) -> Result<Vec<u8>, FormatError> {
    if width == 0 || height == 0 || width > 8192 || height > 8192 {
        return Err(FormatError::EncodeError(format!(
            "PNG dimensions {width}x{height} out of allowed range (1..=8192)"
        )));
    }
    let safe_time = if time_seconds.is_finite() {
        time_seconds
    } else {
        0.0
    };
    let padding = if camera_3d.is_some_and(|c| c.is_active()) {
        72.0
    } else {
        36.0
    };
    let vp = compute_fit_viewport(scene, width, height, padding);
    let mut fb = HeadlessFramebuffer::new(width, height, clear_rgba);
    fb.render_scene_with_camera(scene, &vp, safe_time, bg_style, camera_3d);
    let byte_len = (width as usize)
        .saturating_mul(height as usize)
        .saturating_mul(4);
    let mut raw = Vec::with_capacity(byte_len);
    for px in &fb.pixels {
        raw.extend_from_slice(px);
    }
    let mut out = Vec::new();
    {
        let mut encoder = png::Encoder::new(&mut out, width, height);
        encoder.set_color(png::ColorType::Rgba);
        encoder.set_depth(png::BitDepth::Eight);
        let mut writer = encoder
            .write_header()
            .map_err(|e| FormatError::EncodeError(format!("PNG header error: {e}")))?;
        writer
            .write_image_data(&raw)
            .map_err(|e| FormatError::EncodeError(format!("PNG write error: {e}")))?;
    }
    Ok(out)
}

pub fn export_animated_gif_bytes(
    scene: &SceneGraph,
    width: u32,
    height: u32,
    frames: usize,
    fps: u16,
    clear_rgba: [u8; 4],
) -> Result<Vec<u8>, FormatError> {
    export_animated_gif_bytes_with_bg(
        scene,
        width,
        height,
        frames,
        fps,
        clear_rgba,
        ExportBgStyle::Dots,
    )
}

pub fn export_animated_gif_bytes_with_bg(
    scene: &SceneGraph,
    width: u32,
    height: u32,
    frames: usize,
    fps: u16,
    clear_rgba: [u8; 4],
    bg_style: ExportBgStyle,
) -> Result<Vec<u8>, FormatError> {
    export_animated_gif_bytes_with_camera(
        scene,
        width,
        height,
        frames,
        fps,
        clear_rgba,
        bg_style,
        None,
    )
}

#[allow(clippy::too_many_arguments)]
pub fn export_animated_gif_bytes_with_camera(
    scene: &SceneGraph,
    width: u32,
    height: u32,
    frames: usize,
    fps: u16,
    clear_rgba: [u8; 4],
    bg_style: ExportBgStyle,
    camera_3d: Option<rustflow_core::Camera3D>,
) -> Result<Vec<u8>, FormatError> {
    let pixel_count = (width as usize).saturating_mul(height as usize);
    if width == 0 || height == 0 || width > 4096 || height > 4096 || pixel_count > 4_194_304 {
        return Err(FormatError::EncodeError(format!(
            "GIF dimensions {width}x{height} out of allowed range (max 4096x4096 and 4M pixels)"
        )));
    }
    let frame_count = frames.clamp(2, 48).min(120);
    let fps_clamped = fps.clamp(4, 24);
    let delay_cs = (100u16 / fps_clamped).max(4);
    let padding = if camera_3d.is_some_and(|c| c.is_active()) {
        72.0
    } else {
        36.0
    };
    let vp = compute_fit_viewport(scene, width, height, padding);
    let mut out = Vec::new();
    {
        let mut encoder = gif::Encoder::new(&mut out, width as u16, height as u16, &[])
            .map_err(|e| FormatError::EncodeError(format!("GIF init error: {e}")))?;
        encoder
            .set_repeat(gif::Repeat::Infinite)
            .map_err(|e| FormatError::EncodeError(format!("GIF repeat error: {e}")))?;
        let mut fb = HeadlessFramebuffer::new(width, height, clear_rgba);
        let mut rgba = Vec::with_capacity(pixel_count.saturating_mul(4));
        for f in 0..frame_count {
            let t = f as f32 / fps_clamped as f32;
            if f > 0 {
                fb.pixels.fill(clear_rgba);
            }
            fb.render_scene_with_camera(scene, &vp, t, bg_style, camera_3d);
            rgba.clear();
            for px in &fb.pixels {
                rgba.extend_from_slice(px);
            }
            // Speed=6 balances sharp text palette quality with fast WASM main-thread encoding.
            let mut frame = gif::Frame::from_rgba_speed(width as u16, height as u16, &mut rgba, 6);
            frame.delay = delay_cs;
            if clear_rgba[3] == 0 {
                frame.dispose = gif::DisposalMethod::Background;
            }
            encoder
                .write_frame(&frame)
                .map_err(|e| FormatError::EncodeError(format!("GIF frame error: {e}")))?;
        }
    }
    Ok(out)
}

#[derive(serde::Serialize, serde::Deserialize)]
struct SerdeScenePayload {
    version: String,
    nodes: Vec<Node>,
    edges: Vec<Edge>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    story_steps: Vec<rustflow_core::StoryStep>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    scenario_scopes: Vec<rustflow_core::ScenarioScope>,
    // Legacy single-scope fields (read-only backward compatibility)
    #[serde(default, skip_serializing_if = "Option::is_none")]
    scenario_scope_node: Option<rustflow_core::NodeId>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    scenarios: Vec<rustflow_core::DiagramScenario>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    active_scenario_id: Option<String>,
}

#[derive(serde::Serialize, serde::Deserialize)]
struct SerdePagePayload {
    name: String,
    #[serde(default)]
    kind: rustflow_core::PageKind,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    doc: Option<rustflow_core::DocContent>,
    nodes: Vec<Node>,
    edges: Vec<Edge>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    story_steps: Vec<rustflow_core::StoryStep>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    scenario_scopes: Vec<rustflow_core::ScenarioScope>,
    // Legacy single-scope fields (read-only backward compatibility)
    #[serde(default, skip_serializing_if = "Option::is_none")]
    scenario_scope_node: Option<rustflow_core::NodeId>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    scenarios: Vec<rustflow_core::DiagramScenario>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    active_scenario_id: Option<String>,
}

#[derive(serde::Serialize, serde::Deserialize)]
struct SerdeDocumentPayload {
    version: String,
    #[serde(default)]
    title: String,
    #[serde(default)]
    active_page_index: usize,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    canvas_bg: Option<rustflow_core::CanvasBackgroundMeta>,
    pages: Vec<SerdePagePayload>,
}

#[derive(serde::Deserialize)]
#[serde(untagged)]
enum SerdeImportPayload {
    Document(SerdeDocumentPayload),
    Scene(SerdeScenePayload),
}

fn build_sanitized_scene(
    nodes: Vec<Node>,
    edges: Vec<Edge>,
    story_steps: Vec<rustflow_core::StoryStep>,
    mut scenario_scopes: Vec<rustflow_core::ScenarioScope>,
    legacy_scope_node: Option<rustflow_core::NodeId>,
    legacy_scenarios: Vec<rustflow_core::DiagramScenario>,
    legacy_active_id: Option<String>,
) -> Result<SceneGraph, FormatError> {
    if nodes.len() > MAX_NODES_PER_SCENE {
        return Err(FormatError::InvalidJson(format!(
            "node count {} exceeds limit ({MAX_NODES_PER_SCENE})",
            nodes.len()
        )));
    }
    if edges.len() > MAX_EDGES_PER_SCENE {
        return Err(FormatError::InvalidJson(format!(
            "edge count {} exceeds limit ({MAX_EDGES_PER_SCENE})",
            edges.len()
        )));
    }
    let mut scene = SceneGraph::new();
    for mut node in nodes {
        validate_imported_node(&node)?;
        sanitize_imported_node(&mut node);
        scene.insert_node(node);
    }
    for mut edge in edges {
        validate_imported_edge(&edge)?;
        sanitize_imported_edge(&mut edge);
        scene.insert_edge(edge);
    }
    scene.story_steps = story_steps.into_iter().take(64).collect();
    if scenario_scopes.is_empty() {
        if let Some(sec_id) = legacy_scope_node {
            let mut sc = rustflow_core::ScenarioScope::new(sec_id);
            sc.scenarios = legacy_scenarios.into_iter().take(32).collect();
            sc.active_scenario_id = legacy_active_id;
            scenario_scopes.push(sc);
        }
    }
    let mut activations: Vec<(rustflow_core::NodeId, String)> = Vec::new();
    for mut sc in scenario_scopes.into_iter().take(16) {
        if let Some(aid) = sc.active_scenario_id.take() {
            activations.push((sc.scope_node, aid));
        }
        sc.scenarios.truncate(32);
        scene.scenario_scopes.push(sc);
    }
    scene.normalize_layer_order();
    // Activate outermost-first so nested scopes snapshot cleanly
    activations.sort_by(|a, b| {
        let aa = scene.get_node(a.0).map(|n| n.bounds.width * n.bounds.height).unwrap_or(0.0);
        let ab = scene.get_node(b.0).map(|n| n.bounds.width * n.bounds.height).unwrap_or(0.0);
        ab.total_cmp(&aa)
    });
    for (sec_id, aid) in activations {
        scene.switch_scope_scenario(sec_id, Some(&aid));
    }
    Ok(scene)
}

pub fn export_scene_serde_json(scene: &SceneGraph) -> Result<String, FormatError> {
    let canonical = scene.canonical_base_clone();
    let payload = SerdeScenePayload {
        version: NATIVE_FORMAT_VERSION.to_string(),
        nodes: canonical.nodes().to_vec(),
        edges: canonical.edges().to_vec(),
        story_steps: canonical.story_steps.clone(),
        scenario_scopes: canonical.scenario_scopes.clone(),
        scenario_scope_node: None,
        scenarios: Vec::new(),
        active_scenario_id: None,
    };
    serde_json::to_string_pretty(&payload)
        .map_err(|e| FormatError::EncodeError(format!("JSON serialize error: {e}")))
}

pub fn import_scene_serde_json(json: &str) -> Result<SceneGraph, FormatError> {
    if json.len() > MAX_IMPORT_BYTES {
        return Err(FormatError::InvalidJson("JSON exceeds 16 MB limit".into()));
    }
    let parsed: SerdeImportPayload = serde_json::from_str(json)
        .map_err(|e| FormatError::EncodeError(format!("JSON parse error: {e}")))?;
    match parsed {
        SerdeImportPayload::Document(mut doc_payload) => {
            if doc_payload.pages.is_empty() {
                return Err(FormatError::InvalidJson("document contains no pages".into()));
            }
            if doc_payload.pages.len() > MAX_PAGES {
                return Err(FormatError::InvalidJson(format!(
                    "page count {} exceeds limit ({MAX_PAGES})",
                    doc_payload.pages.len()
                )));
            }
            let idx = doc_payload
                .active_page_index
                .min(doc_payload.pages.len() - 1);
            let page = doc_payload.pages.swap_remove(idx);
            build_sanitized_scene(
                page.nodes,
                page.edges,
                page.story_steps,
                page.scenario_scopes,
                page.scenario_scope_node,
                page.scenarios,
                page.active_scenario_id,
            )
        }
        SerdeImportPayload::Scene(payload) => build_sanitized_scene(
            payload.nodes,
            payload.edges,
            payload.story_steps,
            payload.scenario_scopes,
            payload.scenario_scope_node,
            payload.scenarios,
            payload.active_scenario_id,
        ),
    }
}

pub fn export_document_serde_json(doc: &Document) -> Result<String, FormatError> {
    let active_id = doc.active_page_id();
    let active_page_index = doc
        .pages()
        .iter()
        .position(|p| p.id == active_id)
        .unwrap_or(0);
    let pages = doc
        .pages()
        .iter()
        .map(|p| {
            let canonical = p.scene.canonical_base_clone();
            SerdePagePayload {
                name: p.name.clone(),
                kind: p.kind,
                doc: if p.kind == rustflow_core::PageKind::Document {
                    Some(p.doc.clone())
                } else {
                    None
                },
                nodes: canonical.nodes().to_vec(),
                edges: canonical.edges().to_vec(),
                story_steps: canonical.story_steps.clone(),
                scenario_scopes: canonical.scenario_scopes.clone(),
                scenario_scope_node: None,
                scenarios: Vec::new(),
                active_scenario_id: None,
            }
        })
        .collect();
    let payload = SerdeDocumentPayload {
        version: NATIVE_FORMAT_VERSION.to_string(),
        title: doc.title.clone(),
        active_page_index,
        canvas_bg: doc.canvas_bg.clone(),
        pages,
    };
    serde_json::to_string_pretty(&payload)
        .map_err(|e| FormatError::EncodeError(format!("Document JSON serialize error: {e}")))
}

pub fn import_document_serde_json(
    json: &str,
    default_title: &str,
    width: f32,
    height: f32,
) -> Result<Document, FormatError> {
    if json.len() > MAX_IMPORT_BYTES {
        return Err(FormatError::InvalidJson(
            "Document JSON exceeds 16 MB limit".into(),
        ));
    }
    let parsed: SerdeImportPayload = serde_json::from_str(json)
        .map_err(|e| FormatError::EncodeError(format!("Document JSON parse error: {e}")))?;
    let safe_w = sanitize_f32(width, 1280.0, 1.0, 8192.0);
    let safe_h = sanitize_f32(height, 720.0, 1.0, 8192.0);
    match parsed {
        SerdeImportPayload::Document(doc_payload) => {
            if doc_payload.pages.is_empty() {
                return Err(FormatError::InvalidJson("document contains no pages".into()));
            }
            if doc_payload.pages.len() > MAX_PAGES {
                return Err(FormatError::InvalidJson(format!(
                    "page count {} exceeds limit ({MAX_PAGES})",
                    doc_payload.pages.len()
                )));
            }
            let title = if doc_payload.title.trim().is_empty() {
                default_title.to_string()
            } else {
                doc_payload.title
            };
            let mut doc = Document::new(title, safe_w, safe_h);
            doc.canvas_bg = doc_payload.canvas_bg;
            let mut page_ids = Vec::with_capacity(doc_payload.pages.len());
            for (idx, p) in doc_payload.pages.into_iter().enumerate() {
                let scene = build_sanitized_scene(
                    p.nodes,
                    p.edges,
                    p.story_steps,
                    p.scenario_scopes,
                    p.scenario_scope_node,
                    p.scenarios,
                    p.active_scenario_id,
                )?;
                let pid = if idx == 0 {
                    let id = doc.active_page_id();
                    doc.rename_page(id, p.name);
                    id
                } else {
                    doc.add_page(p.name)
                };
                doc.switch_page(pid);
                let ap = doc.active_page_mut();
                ap.kind = p.kind;
                if let Some(dc) = p.doc {
                    ap.doc = dc;
                }
                ap.scene = scene;
                page_ids.push(pid);
            }
            let target_idx = doc_payload
                .active_page_index
                .min(page_ids.len().saturating_sub(1));
            if let Some(&pid) = page_ids.get(target_idx) {
                doc.switch_page(pid);
            }
            Ok(doc)
        }
        SerdeImportPayload::Scene(payload) => {
            let scene = build_sanitized_scene(
                payload.nodes,
                payload.edges,
                payload.story_steps,
                payload.scenario_scopes,
                payload.scenario_scope_node,
                payload.scenarios,
                payload.active_scenario_id,
            )?;
            let mut doc = Document::new(default_title, safe_w, safe_h);
            doc.active_page_mut().scene = scene;
            Ok(doc)
        }
    }
}

fn strip_ascii_prefix_ignore_case<'a>(s: &'a str, prefix: &str) -> Option<&'a str> {
    let head = s.get(..prefix.len())?;
    if head.eq_ignore_ascii_case(prefix) {
        s.get(prefix.len()..)
    } else {
        None
    }
}

fn sanitize_mermaid_label(input: &str) -> String {
    let mut out = String::with_capacity(input.len());
    for ch in input.chars() {
        match ch {
            '\r' | '\n' | '\t' => out.push(' '),
            '"' => out.push('\''),
            '|' => out.push('/'),
            '[' | '{' => out.push('('),
            ']' | '}' => out.push(')'),
            c if c.is_control() => {}
            c => out.push(c),
        }
    }
    out.trim().to_string()
}

fn parse_mermaid_node_token(raw: &str) -> Option<(String, Option<String>, ShapeKind)> {
    let s = raw.trim().trim_end_matches(';').trim();
    if s.is_empty() {
        return None;
    }
    let patterns: &[(&str, &str, ShapeKind)] = &[
        ("[(", ")]", ShapeKind::Cylinder),
        ("((", "))", ShapeKind::Ellipse),
        ("([", "])", ShapeKind::RoundedRect),
        ("[[", "]]", ShapeKind::Rectangle),
        ("[", "]", ShapeKind::Rectangle),
        ("(", ")", ShapeKind::RoundedRect),
        ("{", "}", ShapeKind::Diamond),
    ];
    for (open, close, shape) in patterns {
        if let Some(oi) = s.find(open) {
            if s.ends_with(close) && oi + open.len() <= s.len() - close.len() {
                let id = s.get(..oi)?.trim();
                if !id.is_empty()
                    && id
                        .chars()
                        .all(|c| c.is_alphanumeric() || c == '_' || c == '-')
                {
                    let inner = s
                        .get(oi + open.len()..s.len() - close.len())?
                        .trim()
                        .trim_matches('"')
                        .trim_matches('\'')
                        .to_string();
                    return Some((id.to_string(), Some(inner), shape.clone()));
                }
            }
        }
    }
    if s.chars()
        .all(|c| c.is_alphanumeric() || c == '_' || c == '-')
    {
        return Some((s.to_string(), None, ShapeKind::RoundedRect));
    }
    None
}

fn split_mermaid_edge(line: &str) -> Option<(String, String, String, EdgeArrowStyle, bool, bool)> {
    // Returns (lhs, rhs, label, arrow_style, is_dashed, is_thick)
    // Check labeled pipe syntax first: A -->|label| B, A -.->|label| B, A ==>|label| B, A <-->|label| B, A ---|label| B
    let ops: &[(&str, EdgeArrowStyle, bool, bool)] = &[
        ("<-->", EdgeArrowStyle::TwoWay, false, false),
        ("-.->", EdgeArrowStyle::OneWay, true, false),
        ("==>", EdgeArrowStyle::OneWay, false, true),
        ("-->", EdgeArrowStyle::OneWay, false, false),
        ("---", EdgeArrowStyle::None, false, false),
    ];
    for &(op, arrow, dashed, thick) in ops {
        if let Some(idx) = line.find(op) {
            let lhs = line.get(..idx)?.trim().to_string();
            let mut rhs_part = line.get(idx + op.len()..)?.trim();
            let mut label = String::new();
            if let Some(rest) = rhs_part.strip_prefix('|') {
                if let Some(end_pipe) = rest.find('|') {
                    label = rest.get(..end_pipe)?.trim().to_string();
                    rhs_part = rest.get(end_pipe + 1..)?.trim();
                }
            }
            if !lhs.is_empty() && !rhs_part.is_empty() {
                return Some((lhs, rhs_part.to_string(), label, arrow, dashed, thick));
            }
        }
    }
    // Check inline label syntax: A -- label --> B, A -. label .-> B, A == label ==> B
    let inline_ops: &[(&str, &str, EdgeArrowStyle, bool, bool)] = &[
        (" -- ", " --> ", EdgeArrowStyle::OneWay, false, false),
        (" -. ", " .-> ", EdgeArrowStyle::OneWay, true, false),
        (" == ", " ==> ", EdgeArrowStyle::OneWay, false, true),
    ];
    for &(start_tok, end_tok, arrow, dashed, thick) in inline_ops {
        if let Some(s_idx) = line.find(start_tok) {
            let after = line.get(s_idx + start_tok.len()..)?;
            if let Some(e_rel) = after.find(end_tok) {
                let lhs = line.get(..s_idx)?.trim().to_string();
                let label = after.get(..e_rel)?.trim().to_string();
                let rhs = after.get(e_rel + end_tok.len()..)?.trim().to_string();
                if !lhs.is_empty() && !rhs.is_empty() {
                    return Some((lhs, rhs, label, arrow, dashed, thick));
                }
            }
        }
    }
    None
}

/// Import a Mermaid `flowchart` / `graph` snippet into an auto-laid-out `SceneGraph`.
pub fn import_mermaid_flowchart(input: &str) -> Result<SceneGraph, FormatError> {
    if input.len() > MAX_IMPORT_BYTES {
        return Err(FormatError::InvalidJson(
            "Mermaid input exceeds 16 MB limit".into(),
        ));
    }
    use std::collections::{HashMap, VecDeque};

    let mut horizontal = true;
    let mut reverse_dir = false;
    let mut id_to_node_id: HashMap<String, u64> = HashMap::new();
    let mut node_order: Vec<String> = Vec::new();
    let mut node_meta: HashMap<String, (String, ShapeKind, Option<usize>)> = HashMap::new();
    let mut edges_raw: Vec<(String, String, String, EdgeArrowStyle, bool, bool)> = Vec::new();
    let mut subgraphs: Vec<String> = Vec::new();
    let mut subgraph_stack: Vec<usize> = Vec::new();

    let mut scene = SceneGraph::new();

    for raw_line in input.lines() {
        let line = raw_line.trim();
        if line.is_empty() || line.starts_with("%%") {
            continue;
        }
        if strip_ascii_prefix_ignore_case(line, "flowchart").is_some()
            || strip_ascii_prefix_ignore_case(line, "graph").is_some()
        {
            let dir = line
                .split_whitespace()
                .nth(1)
                .unwrap_or("LR")
                .to_ascii_uppercase();
            match dir.as_str() {
                "TD" | "TB" => {
                    horizontal = false;
                    reverse_dir = false;
                }
                "BT" => {
                    horizontal = false;
                    reverse_dir = true;
                }
                "RL" => {
                    horizontal = true;
                    reverse_dir = true;
                }
                _ => {
                    horizontal = true;
                    reverse_dir = false;
                }
            }
            continue;
        }
        if let Some(rest) = strip_ascii_prefix_ignore_case(line, "subgraph ") {
            if subgraphs.len().saturating_add(node_order.len()) >= MAX_NODES_PER_SCENE {
                return Err(FormatError::InvalidJson(format!(
                    "Mermaid node count exceeds limit ({MAX_NODES_PER_SCENE})"
                )));
            }
            let title = rest
                .trim()
                .trim_matches('"')
                .trim_matches('[')
                .trim_matches(']')
                .to_string();
            let sg_idx = subgraphs.len();
            subgraphs.push(if title.is_empty() {
                format!("Group {}", sg_idx + 1)
            } else {
                title
            });
            subgraph_stack.push(sg_idx);
            continue;
        }
        if line.eq_ignore_ascii_case("end") {
            subgraph_stack.pop();
            continue;
        }
        if strip_ascii_prefix_ignore_case(line, "classdef ").is_some()
            || strip_ascii_prefix_ignore_case(line, "class ").is_some()
            || strip_ascii_prefix_ignore_case(line, "style ").is_some()
            || strip_ascii_prefix_ignore_case(line, "linkstyle ").is_some()
        {
            continue;
        }

        let current_sg = subgraph_stack.last().copied();
        let mut register = |tok: &str| -> Result<Option<String>, FormatError> {
            let Some((id, label_opt, shape)) = parse_mermaid_node_token(tok) else {
                return Ok(None);
            };
            if !node_meta.contains_key(&id) {
                if subgraphs.len().saturating_add(node_order.len()) >= MAX_NODES_PER_SCENE {
                    return Err(FormatError::InvalidJson(format!(
                        "Mermaid node count exceeds limit ({MAX_NODES_PER_SCENE})"
                    )));
                }
                let lbl = label_opt.unwrap_or_else(|| id.clone());
                node_meta.insert(id.clone(), (lbl, shape, current_sg));
                node_order.push(id.clone());
            } else if let Some(lbl) = label_opt {
                if let Some(entry) = node_meta.get_mut(&id) {
                    entry.0 = lbl;
                    entry.1 = shape;
                    if entry.2.is_none() {
                        entry.2 = current_sg;
                    }
                }
            }
            Ok(Some(id))
        };

        if let Some((lhs, rhs, label, arrow, dashed, thick)) = split_mermaid_edge(line) {
            if let (Some(src), Some(dst)) = (register(&lhs)?, register(&rhs)?) {
                if edges_raw.len() >= MAX_EDGES_PER_SCENE {
                    return Err(FormatError::InvalidJson(format!(
                        "Mermaid edge count exceeds limit ({MAX_EDGES_PER_SCENE})"
                    )));
                }
                edges_raw.push((src, dst, label, arrow, dashed, thick));
            }
        } else {
            let _ = register(line)?;
        }
    }

    if node_order.is_empty() {
        return Err(FormatError::EncodeError(
            "No Mermaid nodes found (try e.g. `flowchart LR\\n  A[Client] --> B[API]`)"
                .to_string(),
        ));
    }

    // Topological BFS layering for clean auto-layout
    let mut indeg: HashMap<&str, usize> = node_order.iter().map(|k| (k.as_str(), 0)).collect();
    let mut adj: HashMap<&str, Vec<&str>> = HashMap::new();
    for (s, t, ..) in &edges_raw {
        adj.entry(s.as_str()).or_default().push(t.as_str());
        *indeg.entry(t.as_str()).or_insert(0) += 1;
    }
    let mut layer: HashMap<&str, usize> = HashMap::new();
    let mut q: VecDeque<&str> = VecDeque::new();
    for id in &node_order {
        if *indeg.get(id.as_str()).unwrap_or(&0) == 0 {
            layer.insert(id.as_str(), 0);
            q.push_back(id.as_str());
        }
    }
    while let Some(u) = q.pop_front() {
        let lu = *layer.get(u).unwrap_or(&0);
        if let Some(nbrs) = adj.get(u) {
            for &v in nbrs {
                let next_l = lu + 1;
                if next_l > *layer.get(v).unwrap_or(&0) && next_l < node_order.len() + 2 {
                    layer.insert(v, next_l);
                }
                if let Some(d) = indeg.get_mut(v) {
                    *d = d.saturating_sub(1);
                    if *d == 0 {
                        q.push_back(v);
                    }
                }
            }
        }
    }
    let max_layer = layer.values().copied().max().unwrap_or(0);
    let mut buckets: Vec<Vec<String>> = vec![Vec::new(); max_layer + 1];
    for id in &node_order {
        let mut l = *layer.get(id.as_str()).unwrap_or(&0);
        if reverse_dir {
            l = max_layer.saturating_sub(l);
        }
        buckets[l].push(id.clone());
    }

    // Create Section nodes for subgraphs first
    let mut sg_node_ids: Vec<u64> = Vec::with_capacity(subgraphs.len());
    for sg_title in &subgraphs {
        let sid = scene.allocate_id();
        let mut sec = Node::new_shape(
            sid,
            sg_title.clone(),
            Rect::new(0.0, 0.0, 240.0, 160.0),
            ShapeKind::Section,
        );
        sec.style.fill = ColorRgba::new(0.95, 0.97, 1.0, 0.55);
        sec.style.stroke = ColorRgba::new(0.38, 0.55, 0.85, 0.9);
        sec.style.stroke_width = 1.5;
        sanitize_imported_node(&mut sec);
        scene.insert_node(sec);
        sg_node_ids.push(sid);
    }

    let node_w = 170.0_f32;
    let node_h = 68.0_f32;
    let gap_x = 90.0_f32;
    let gap_y = 64.0_f32;

    for (l_idx, col) in buckets.iter().enumerate() {
        let count = col.len() as f32;
        for (r_idx, key) in col.iter().enumerate() {
            let (title, shape, sg_opt) = node_meta
                .get(key)
                .cloned()
                .unwrap_or_else(|| (key.clone(), ShapeKind::RoundedRect, None));
            let nid = scene.allocate_id();
            let (x, y) = if horizontal {
                let x = 80.0 + l_idx as f32 * (node_w + gap_x);
                let total_h = count * node_h + (count - 1.0).max(0.0) * gap_y;
                let y = 260.0 - total_h * 0.5 + r_idx as f32 * (node_h + gap_y);
                (x, y)
            } else {
                let total_w = count * node_w + (count - 1.0).max(0.0) * gap_x;
                let x = 420.0 - total_w * 0.5 + r_idx as f32 * (node_w + gap_x);
                let y = 80.0 + l_idx as f32 * (node_h + gap_y);
                (x, y)
            };
            let h = if matches!(shape, ShapeKind::Diamond) {
                86.0
            } else {
                node_h
            };
            let mut node = Node::new_shape(nid, title, Rect::new(x, y, node_w, h), shape);
            if let Some(sg_i) = sg_opt {
                if let Some(&parent_id) = sg_node_ids.get(sg_i) {
                    node.parent_id = Some(parent_id);
                }
            }
            sanitize_imported_node(&mut node);
            scene.insert_node(node);
            id_to_node_id.insert(key.clone(), nid);
        }
    }

    // Fit each subgraph Section tightly around its member nodes
    for &sid in &sg_node_ids {
        let mut bbox: Option<Rect> = None;
        for n in scene.nodes() {
            if n.parent_id == Some(sid) {
                bbox = Some(match bbox {
                    Some(b) => b.union(&n.bounds),
                    None => n.bounds,
                });
            }
        }
        if let Some(b) = bbox {
            if let Some(sec) = scene.get_node_mut(sid) {
                sec.bounds = Rect::new(b.x - 28.0, b.y - 44.0, b.width + 56.0, b.height + 72.0);
                sanitize_imported_node(sec);
            }
        }
    }

    for (src, dst, label, arrow, dashed, thick) in edges_raw {
        if let (Some(&s_id), Some(&t_id)) = (id_to_node_id.get(&src), id_to_node_id.get(&dst)) {
            let eid = scene.allocate_id();
            let mut edge = Edge::new_bezier(eid, s_id, t_id);
            edge.label = label;
            edge.arrow = arrow;
            if dashed {
                edge.animation = EdgeAnimation::MarchingAnts {
                    speed: 35.0,
                    dash_length: 8.0,
                    gap_length: 5.0,
                    reverse: false,
                };
            }
            if thick {
                edge.stroke_width = 2.8;
            }
            sanitize_imported_edge(&mut edge);
            scene.insert_edge(edge);
        }
    }

    scene.normalize_layer_order();
    Ok(scene)
}

/// Export a `SceneGraph` to a clean Mermaid `flowchart LR` snippet for Markdown / GitHub / Notion.
pub fn export_mermaid_flowchart(scene: &SceneGraph) -> String {
    use std::collections::HashMap;

    let mut out = String::from("flowchart LR\n");
    let mut id_map: HashMap<u64, String> = HashMap::new();
    let sections: Vec<&Node> = scene
        .nodes()
        .iter()
        .filter(|n| matches!(n.shape, ShapeKind::Section))
        .collect();

    let format_node = |n: &Node, key: &str| -> String {
        let label = sanitize_mermaid_label(&n.title);
        match n.shape {
            ShapeKind::Diamond => format!("{key}{{\"{label}\"}}"),
            ShapeKind::Cylinder => format!("{key}[(\"{label}\")]"),
            ShapeKind::Ellipse => format!("{key}((\"{label}\"))"),
            ShapeKind::RoundedRect => format!("{key}(\"{label}\")"),
            _ => format!("{key}[\"{label}\"]"),
        }
    };

    for n in scene.nodes() {
        if !matches!(n.shape, ShapeKind::Section) {
            id_map.insert(n.id, format!("N{}", n.id));
        }
    }

    for sec in &sections {
        let stitle = sanitize_mermaid_label(&sec.title);
        out.push_str(&format!("  subgraph S{}[\"{}\"]\n", sec.id, stitle));
        for n in scene.nodes() {
            if n.parent_id == Some(sec.id) {
                if let Some(k) = id_map.get(&n.id) {
                    out.push_str(&format!("    {}\n", format_node(n, k)));
                }
            }
        }
        out.push_str("  end\n");
    }

    for n in scene.nodes() {
        if !matches!(n.shape, ShapeKind::Section)
            && !sections.iter().any(|s| Some(s.id) == n.parent_id)
        {
            if let Some(k) = id_map.get(&n.id) {
                out.push_str(&format!("  {}\n", format_node(n, k)));
            }
        }
    }

    for e in scene.edges() {
        if let (Some(sk), Some(tk)) = (id_map.get(&e.source_node), id_map.get(&e.target_node)) {
            let op = match e.arrow {
                EdgeArrowStyle::None => "---",
                EdgeArrowStyle::TwoWay => "<-->",
                _ => {
                    if matches!(e.animation, EdgeAnimation::MarchingAnts { .. }) {
                        "-.->"
                    } else if e.stroke_width >= 2.5 {
                        "==>"
                    } else {
                        "-->"
                    }
                }
            };
            let lbl = sanitize_mermaid_label(&e.label);
            if lbl.is_empty() {
                out.push_str(&format!("  {sk} {op} {tk}\n"));
            } else {
                out.push_str(&format!("  {sk} {op}|{lbl}| {tk}\n"));
            }
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn drawio_xml_and_native_json_round_trip_and_svg_export() {
        let mut scene = SceneGraph::new();
        scene.insert_node(Node::new_react_flow_card(
            1,
            "Ingress Service",
            Rect::new(80.0, 100.0, 180.0, 80.0),
        ));
        scene.insert_node(Node::new_react_flow_card(
            2,
            "Billing Worker",
            Rect::new(380.0, 220.0, 180.0, 80.0),
        ));
        let mut edge = Edge::new_bezier(10, 1, 2);
        edge.label = "Events".into();
        edge.animation = EdgeAnimation::MarchingAnts {
            speed: 32.0,
            dash_length: 10.0,
            gap_length: 6.0,
            reverse: false,
        };
        scene.insert_edge(edge);

        // 1. Native JSON round-trip
        let json = export_native_json(&scene);
        let from_json = import_native_json(&json).expect("valid native JSON");
        assert_eq!(from_json.nodes().len(), 2);
        assert_eq!(from_json.edges().len(), 1);
        assert_eq!(from_json.get_node(1).unwrap().title, "Ingress Service");
        assert_eq!(from_json.get_edge(10).unwrap().label, "Events");

        // 2. .drawio XML round-trip
        let xml = export_drawio_xml(&scene, "System Diagram");
        let from_xml = import_drawio_xml(&xml).expect("valid drawio XML");
        assert_eq!(from_xml.nodes().len(), 2);
        assert_eq!(from_xml.edges().len(), 1);
        assert_eq!(from_xml.get_node(2).unwrap().title, "Billing Worker");
        assert!(matches!(
            from_xml.get_edge(10).unwrap().animation,
            EdgeAnimation::MarchingAnts { .. }
        ));

        // 3. Animated SVG, High-DPI raster, and PDF export
        let svg = export_animated_svg(&scene);
        assert!(svg.contains("@keyframes rfd-marching-ants"));
        assert!(svg.contains("Ingress Service"));

        let vp = Viewport::new(320.0, 180.0);
        let hi_dpi = export_high_dpi_raster(&scene, &vp, 2);
        assert_eq!(hi_dpi.width, 640);
        assert_eq!(hi_dpi.height, 360);

        let pdf = export_pdf_document(&scene);
        assert!(pdf.starts_with(b"%PDF-1.4"));
    }

    #[test]
    fn fuzz_malformed_xml_and_json_never_panic() {
        let malformed_inputs = [
            "",
            "{",
            "}",
            "{\"version\": \"9.9.9\"}",
            "{\"version\":\"1.0.0\",\"nodes\":[{\"id\":\"bad\"}]}",
            "<mxfile><unclosed>",
            "<mxfile><mxGraphModel><mxCell vertex=\"1\" id=\"not-a-number\"/></mxGraphModel></mxfile>",
            "<mxfile><mxGraphModel><mxCell edge=\"1\" id=\"1\" source=\"bad\" target=\"2\"/></mxGraphModel></mxfile>",
            "\0\0\x7f\"'<>\\n\\r",
        ];
        for sample in malformed_inputs {
            let _ = import_native_json(sample);
            let _ = import_drawio_xml(sample);
        }
    }

    #[test]
    fn multi_page_document_json_round_trip_and_legacy_compat() {
        let mut doc = Document::new("Cloud Platform", 1280.0, 720.0);
        doc.active_page_mut().name = "Frontend".into();
        doc.active_page_mut().scene.insert_node(Node::new_react_flow_card(
            1,
            "CDN",
            Rect::new(40.0, 40.0, 160.0, 70.0),
        ));
        let p2 = doc.add_page("Backend");
        doc.switch_page(p2);
        doc.active_page_mut().scene.insert_node(Node::new_react_flow_card(
            2,
            "API",
            Rect::new(120.0, 80.0, 160.0, 70.0),
        ));
        let json = export_document_serde_json(&doc).expect("export doc");
        let restored = import_document_serde_json(&json, "Fallback", 1280.0, 720.0).expect("import doc");
        assert_eq!(restored.pages().len(), 2);
        assert_eq!(restored.pages()[0].name, "Frontend");
        assert_eq!(restored.pages()[1].name, "Backend");
        assert_eq!(restored.active_page().name, "Backend");
        assert_eq!(restored.active_page().scene.nodes().len(), 1);

        // Single-scene preview helper also extracts active page cleanly
        let preview = import_scene_serde_json(&json).expect("preview scene from multi-page doc");
        assert_eq!(preview.nodes().len(), 1);

        // Legacy single-scene JSON still loads into Document
        let legacy_json = export_scene_serde_json(&restored.pages()[0].scene).unwrap();
        let legacy_doc = import_document_serde_json(&legacy_json, "Legacy", 1280.0, 720.0).unwrap();
        assert_eq!(legacy_doc.pages().len(), 1);
        assert_eq!(legacy_doc.active_page().scene.nodes().len(), 1);
    }

    #[test]
    fn mermaid_flowchart_import_and_export_round_trip() {
        let mmd = r#"
            flowchart LR
              subgraph AWS Cloud
                A[API Gateway] -->|HTTPS| B(Lambda)
                B -.->|Async| C[(DynamoDB)]
              end
              U((User)) ==> A
        "#;
        let scene = import_mermaid_flowchart(mmd).expect("parse mermaid");
        assert_eq!(scene.nodes().len(), 5); // 1 section + 4 nodes
        assert_eq!(scene.edges().len(), 3);
        let exported = export_mermaid_flowchart(&scene);
        assert!(exported.contains("flowchart LR"));
        assert!(exported.contains("subgraph"));
        assert!(exported.contains("API Gateway"));
        assert!(exported.contains("|HTTPS|"));
        assert!(exported.contains("-.->|Async|"));
    }

    #[test]
    fn compute_export_dimensions_handles_empty_downscale_and_bounds() {
        let empty = SceneGraph::new();
        assert_eq!(
            compute_export_dimensions(&empty, 2.0, 36.0, 200, 150, 500, 300),
            (500, 300)
        );
        // Guard inverted min/max without panicking
        let (w, h) = compute_export_dimensions(&empty, 0.0, -10.0, 900, 900, 400, 300);
        assert_eq!((w, h), (400, 300));

        let mut wide = SceneGraph::new();
        wide.insert_node(Node::new_react_flow_card(
            1,
            "Left",
            Rect::new(0.0, 0.0, 200.0, 80.0),
        ));
        wide.insert_node(Node::new_react_flow_card(
            2,
            "Right",
            Rect::new(2800.0, 0.0, 200.0, 80.0),
        ));
        let (pw, ph) = compute_export_dimensions(&wide, 2.0, 36.0, 640, 400, 3840, 2400);
        assert!(pw <= 3840 && ph <= 2400 && pw >= 640 && ph >= 400);
    }

    #[test]
    fn export_svg_drawio_png_and_gif_preserve_text_styling_and_dark_mode() {
        let mut scene = SceneGraph::new();
        let mut n1 = Node::new_react_flow_card(1, "Gateway", Rect::new(20.0, 20.0, 160.0, 80.0));
        n1.body = "Line 1\nLine 2".to_string();
        n1.text_style.color = ColorRgba::new(0.95, 0.96, 0.98, 1.0);
        n1.text_style.font_size = 18.0;
        scene.insert_node(n1);

        let n2 = Node::new_react_flow_card(2, "Worker", Rect::new(260.0, 40.0, 150.0, 70.0));
        scene.insert_node(n2);

        let mut e = Edge::new_bezier(10, 1, 2);
        e.label = "gRPC".to_string();
        e.label_style.show_bg = true;
        scene.insert_edge(e);

        let svg = export_animated_svg(&scene);
        assert!(svg.contains("clip-path=\"url(#node-clip-1)\""));
        assert!(svg.contains("font-size=\"18.0\""));
        assert!(svg.contains("Line 1"));
        assert!(svg.contains("gRPC"));

        let xml = export_drawio_xml(&scene, "Styled");
        assert!(xml.contains("fontColor="));
        assert!(xml.contains("fontSize=18"));

        let png_dark = export_png_bytes_with_bg(
            &scene,
            640,
            320,
            0.0,
            [20, 22, 30, 255],
            ExportBgStyle::Dots,
        )
        .expect("dark png");
        assert!(png_dark.starts_with(b"\x89PNG"));

        let gif_bytes = export_animated_gif_bytes_with_bg(
            &scene,
            400,
            240,
            3,
            10,
            [248, 250, 252, 255],
            ExportBgStyle::Dots,
        )
        .expect("gif");
        assert!(gif_bytes.starts_with(b"GIF8"));
    }

    #[test]
    fn parse_css_hex_rejects_multibyte_utf8_without_panicking() {
        // 6 bytes of multi-byte UTF-8 would panic on naive &clean[0..2] slicing
        assert_eq!(parse_css_hex("ééé"), None);
        assert_eq!(parse_css_hex("#🎉ab"), None);
        assert_eq!(parse_css_hex("中文"), None);
        let c = parse_css_hex("#1A2B3C").expect("valid ASCII hex");
        assert!((c.r - 0x1A as f32 / 255.0).abs() < 1e-4);
        assert!((c.g - 0x2B as f32 / 255.0).abs() < 1e-4);
        assert!((c.b - 0x3C as f32 / 255.0).abs() < 1e-4);
    }

    #[test]
    fn sanitize_imported_node_and_edge_clamp_nan_inf_and_extremes() {
        let mut node = Node::new_react_flow_card(
            u64::MAX,
            "Bad Node",
            Rect::new(f32::NAN, f32::INFINITY, f32::NEG_INFINITY, 1e9),
        );
        node.rotation_deg = f32::NAN;
        node.z_index = i32::MAX;
        node.style.fill = ColorRgba::new(f32::NAN, 2.5, -1.0, f32::INFINITY);
        node.style.stroke_width = f32::INFINITY;
        node.text_style.font_size = f32::NAN;
        node.ports.clear();

        sanitize_imported_node(&mut node);
        assert!(node.id <= MAX_SAFE_NODE_ID);
        assert!(node.bounds.x.is_finite() && node.bounds.y.is_finite());
        assert!((4.0..=50_000.0).contains(&node.bounds.width));
        assert!((4.0..=50_000.0).contains(&node.bounds.height));
        assert!(node.rotation_deg.is_finite());
        assert_eq!(node.z_index, 1_000_000);
        assert!((0.0..=1.0).contains(&node.style.fill.r));
        assert!((0.0..=1.0).contains(&node.style.fill.g));
        assert!((0.0..=1.0).contains(&node.style.fill.b));
        assert!((0.0..=1.0).contains(&node.style.fill.a));
        assert!((0.0..=64.0).contains(&node.style.stroke_width));
        assert!((6.0..=256.0).contains(&node.text_style.font_size));
        assert!(!node.ports.is_empty());

        let mut edge = Edge::new_bezier(u64::MAX, 1, 2);
        edge.stroke_width = f32::NAN;
        edge.animation = EdgeAnimation::PulseParticles {
            speed: f32::INFINITY,
            particle_count: 999_999,
            radius: f32::NAN,
            color: ColorRgba::new(f32::NAN, 5.0, -2.0, f32::NEG_INFINITY),
        };
        edge.waypoints.push(Point::new(f32::NAN, f32::INFINITY));

        sanitize_imported_edge(&mut edge);
        assert!(edge.id <= MAX_SAFE_NODE_ID);
        assert!((0.0..=64.0).contains(&edge.stroke_width));
        assert!(edge.waypoints[0].x.is_finite() && edge.waypoints[0].y.is_finite());
        match edge.animation {
            EdgeAnimation::PulseParticles {
                speed,
                particle_count,
                radius,
                color,
            } => {
                assert!((0.0..=1000.0).contains(&speed));
                assert_eq!(particle_count, 32);
                assert!((1.0..=32.0).contains(&radius));
                assert!((0.0..=1.0).contains(&color.r));
                assert!((0.0..=1.0).contains(&color.a));
            }
            _ => panic!("expected PulseParticles"),
        }
    }

    #[test]
    fn drawio_export_uses_html_zero_and_strips_illegal_xml_chars() {
        let mut scene = SceneGraph::new();
        let mut n1 = Node::new_react_flow_card(
            1,
            "<img src=x onerror=alert(1)>\x00\x0B",
            Rect::new(10.0, 20.0, 140.0, 60.0),
        );
        n1.rotation_deg = f32::NAN;
        scene.insert_node(n1);
        scene.insert_node(Node::new_react_flow_card(
            2,
            "Target",
            Rect::new(220.0, 20.0, 140.0, 60.0),
        ));
        let mut e = Edge::new_bezier(10, 1, 2);
        e.label = "<script>alert(1)</script>".into();
        scene.insert_edge(e);

        let xml = export_drawio_xml(&scene, "XSS Test\x00");
        assert!(xml.contains("html=0;"));
        assert!(!xml.contains("html=1;"));
        assert!(!xml.contains('\x00'));
        assert!(!xml.contains('\x0B'));
        assert!(!xml.contains("NaN"));
        assert!(xml.contains("&lt;img src=x onerror=alert(1)&gt;"));
        assert!(xml.contains("&lt;script&gt;alert(1)&lt;/script&gt;"));
    }

    #[test]
    fn mermaid_export_neutralizes_newline_click_injection_and_import_handles_utf8() {
        let mut scene = SceneGraph::new();
        let mut sec = Node::new_shape(
            1,
            "Prod\nclick N2 \"javascript:alert(1)\"",
            Rect::new(0.0, 0.0, 300.0, 200.0),
            ShapeKind::Section,
        );
        sec.is_section = true;
        scene.insert_node(sec);

        let mut n1 = Node::new_react_flow_card(
            2,
            "API\"]\nclick N2 \"javascript:alert(1)\"",
            Rect::new(20.0, 40.0, 140.0, 60.0),
        );
        n1.parent_id = Some(1);
        scene.insert_node(n1);

        let n2 = Node::new_react_flow_card(3, "DB", Rect::new(220.0, 40.0, 140.0, 60.0));
        scene.insert_node(n2);

        let mut e = Edge::new_bezier(10, 2, 3);
        e.label = "req|\nclick N3 \"javascript:alert(2)\"".into();
        scene.insert_edge(e);

        let mmd = export_mermaid_flowchart(&scene);
        for line in mmd.lines() {
            assert!(
                !line.trim_start().starts_with("click "),
                "injected click directive found on line: {line}"
            );
        }

        // Multi-byte UTF-8 case-folding (e.g. Turkish İ) must not panic in import_mermaid_flowchart
        let utf8_mmd = "flowchart LR\n  subgraph İİİ\n    A[Alpha] --> B[Beta]\n  end\n";
        let imported = import_mermaid_flowchart(utf8_mmd).expect("utf8 mermaid import");
        assert_eq!(imported.nodes().len(), 3);
        assert_eq!(imported.edges().len(), 1);
    }

    #[test]
    fn svg_export_emits_custom_layers_and_25d_shadows() {
        use rustflow_core::SymbolLayer;

        let mut scene = SceneGraph::new();
        let mut node = Node::new_react_flow_card(1, "Layered", Rect::new(10.0, 20.0, 120.0, 80.0));
        node.style.depth_25d = 10.0;
        node.custom_layers = vec![
            SymbolLayer {
                shape: ShapeKind::Hexagon,
                x: 0.0,
                y: 0.1,
                w: 0.8,
                h: 0.8,
                fill: ColorRgba::new(0.2, 0.4, 0.8, 1.0),
                stroke: ColorRgba::new(0.1, 0.2, 0.4, 1.0),
                z_offset: 6.0,
                depth: 12.0,
                stroke_width: 2.5,
            },
            SymbolLayer {
                shape: ShapeKind::Ellipse,
                x: 0.25,
                y: 0.25,
                w: 0.5,
                h: 0.5,
                fill: ColorRgba::new(0.9, 0.3, 0.2, 1.0),
                stroke: ColorRgba::new(0.4, 0.1, 0.1, 1.0),
                z_offset: 12.0,
                depth: 8.0,
                stroke_width: 3.0,
            },
        ];
        scene.insert_node(node);

        let svg = export_animated_svg(&scene);
        assert_eq!(svg.matches("class=\"rfd-layer\"").count(), 2);
        assert_eq!(svg.matches("class=\"rfd-layer-shadow\"").count(), 2);
        assert!(svg.contains("<polygon "));
        assert!(svg.contains("<ellipse "));
        assert!(svg.contains("stroke-width=\"2.50\""));
        assert!(svg.contains("stroke-width=\"3.00\""));
    }

    #[test]
    fn svg_export_embeds_only_verified_raster_image_mimes() {
        let mut scene = SceneGraph::new();

        let mut png_node = Node::new_react_flow_card(1, "PNG", Rect::new(0.0, 0.0, 80.0, 80.0));
        png_node.image_data = Some(vec![0x89, b'P', b'N', b'G', 0x0D, 0x0A, 0x1A, 0x0A, 0x00, 0x01]);
        scene.insert_node(png_node);

        let mut jpg_node = Node::new_react_flow_card(2, "JPG", Rect::new(100.0, 0.0, 80.0, 80.0));
        jpg_node.image_data = Some(vec![0xFF, 0xD8, 0xFF, 0xE0, 0x00, 0x10]);
        scene.insert_node(jpg_node);

        let mut webp_node = Node::new_react_flow_card(3, "WEBP", Rect::new(200.0, 0.0, 80.0, 80.0));
        webp_node.image_data = Some(b"RIFF\x12\x00\x00\x00WEBPextra".to_vec());
        scene.insert_node(webp_node);

        let mut svg_payload_node = Node::new_react_flow_card(4, "SVG", Rect::new(300.0, 0.0, 80.0, 80.0));
        svg_payload_node.image_data = Some(b"<svg xmlns=\"http://www.w3.org/2000/svg\"><script>alert(1)</script></svg>".to_vec());
        scene.insert_node(svg_payload_node);

        let svg = export_animated_svg(&scene);
        assert!(svg.contains("href=\"data:image/png;base64,"));
        assert!(svg.contains("href=\"data:image/jpeg;base64,"));
        assert!(svg.contains("href=\"data:image/webp;base64,"));
        assert_eq!(svg.matches("<image ").count(), 3);
        assert!(!svg.contains("svg+xml"));
        assert!(!svg.contains("<script>"));
    }

    #[test]
    fn serde_json_roundtrip_preserves_symbol_layer_z_offset_depth_and_stroke_width() {
        use rustflow_core::SymbolLayer;

        let mut scene = SceneGraph::new();
        let mut node = Node::new_react_flow_card(1, "Stack", Rect::new(0.0, 0.0, 120.0, 100.0));
        node.custom_layers = vec![SymbolLayer {
            shape: ShapeKind::Shield,
            x: 0.1,
            y: 0.2,
            w: 0.7,
            h: 0.6,
            fill: ColorRgba::new(0.15, 0.55, 0.85, 1.0),
            stroke: ColorRgba::new(0.05, 0.15, 0.35, 1.0),
            z_offset: 14.5,
            depth: 22.25,
            stroke_width: 3.75,
        }];
        scene.insert_node(node);

        let json = export_scene_serde_json(&scene).expect("export serde json");
        let restored = import_scene_serde_json(&json).expect("import serde json");
        let rnode = restored.get_node(1).expect("restored node 1");
        assert_eq!(rnode.custom_layers.len(), 1);
        let layer = &rnode.custom_layers[0];
        assert!((layer.z_offset - 14.5).abs() < 1e-4);
        assert!((layer.depth - 22.25).abs() < 1e-4);
        assert!((layer.stroke_width - 3.75).abs() < 1e-4);
    }
}
