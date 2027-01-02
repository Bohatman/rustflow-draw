use crate::{sample_polyline_at, tessellate_edge_path, HeadlessFramebuffer};
use ab_glyph::{Font, FontArc, GlyphId, PxScale, ScaleFont};
use rustflow_core::{
    BorderStyle, Camera3D, ColorRgba, EdgeAnimation, EdgeArrowStyle, Node, Point, Rect, SceneGraph,
    ShapeKind, Vec3, Viewport,
};
use std::sync::{OnceLock, RwLock};

/// Embedded static Thai + Latin TrueType fallback font (Sarabun Regular, OFL 1.1, ~89 KB)
/// so Thai and Vietnamese text renders immediately on frame 1 in both Web/WASM and native exports.
pub const EMBEDDED_THAI_FONT: &[u8] = include_bytes!("../assets/fonts/Sarabun-Regular.ttf");

/// Embedded static Bold TrueType font (Sarabun Bold, OFL 1.1, ~88 KB) for crisp Latin + Thai bold text.
pub const EMBEDDED_BOLD_FONT: &[u8] = include_bytes!("../assets/fonts/Sarabun-Bold.ttf");

static EXTRA_FALLBACK_FONTS: OnceLock<RwLock<Vec<FontArc>>> = OnceLock::new();

fn extra_fonts_lock() -> &'static RwLock<Vec<FontArc>> {
    EXTRA_FALLBACK_FONTS.get_or_init(|| RwLock::new(Vec::new()))
}

/// Registers a runtime-fetched UTF-8 fallback font (e.g. CJK, Arabic, Devanagari on Web/WASM)
/// so PNG/GIF raster exports use the exact same fallback fonts as the live canvas.
pub fn register_fallback_font_bytes(bytes: Vec<u8>) {
    if let Ok(font) = FontArc::try_from_vec(bytes) {
        if let Ok(mut guard) = extra_fonts_lock().write() {
            guard.push(font);
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum ExportBgStyle {
    #[default]
    Dots,
    Grid,
    Crosshair,
    Isometric,
    None,
}

#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct RasterExportConfig {
    pub bg_style: ExportBgStyle,
    pub camera_3d: Option<Camera3D>,
}

fn ui_fonts() -> &'static [FontArc] {
    static FONTS: OnceLock<Vec<FontArc>> = OnceLock::new();
    FONTS.get_or_init(|| {
        let mut list = Vec::new();
        if let Ok(primary) = FontArc::try_from_slice(epaint_default_fonts::UBUNTU_LIGHT) {
            list.push(primary);
        }
        if let Ok(thai) = FontArc::try_from_slice(EMBEDDED_THAI_FONT) {
            list.push(thai);
        }
        #[cfg(not(target_arch = "wasm32"))]
        {
            let system_paths = [
                "/usr/share/fonts/truetype/noto/NotoSansThai-Regular.ttf",
                "/usr/share/fonts/opentype/tlwg/Loma.otf",
                "/usr/share/fonts/truetype/tlwg/Garuda.ttf",
                "/usr/share/fonts/truetype/dejavu/DejaVuSans.ttf",
                "/usr/share/fonts/truetype/noto/NotoSans-Regular.ttf",
                "/usr/share/fonts/opentype/ipafont-gothic/ipagp.ttf",
                "/usr/share/fonts/opentype/unifont/unifont.otf",
                "/System/Library/Fonts/Supplemental/Arial Unicode.ttf",
                "C:\\Windows\\Fonts\\leelawui.ttf",
                "C:\\Windows\\Fonts\\seguisym.ttf",
            ];
            for path in system_paths {
                if let Ok(bytes) = std::fs::read(path) {
                    if let Ok(f) = FontArc::try_from_vec(bytes) {
                        list.push(f);
                    }
                }
            }
        }
        if let Ok(hack) = FontArc::try_from_slice(epaint_default_fonts::HACK_REGULAR) {
            list.push(hack);
        }
        if let Ok(emoji) = FontArc::try_from_slice(epaint_default_fonts::NOTO_EMOJI_REGULAR) {
            list.push(emoji);
        }
        list
    })
}

fn pick_font_for_char(ch: char) -> Option<(usize, FontArc, GlyphId)> {
    let fonts = ui_fonts();
    for (idx, f) in fonts.iter().enumerate() {
        let gid = f.glyph_id(ch);
        if gid.0 != 0 {
            return Some((idx, f.clone(), gid));
        }
    }
    if let Ok(extra) = extra_fonts_lock().read() {
        for (idx, f) in extra.iter().enumerate() {
            let gid = f.glyph_id(ch);
            if gid.0 != 0 {
                return Some((1000 + idx, f.clone(), gid));
            }
        }
    }
    fonts.first().map(|f| (0, f.clone(), f.glyph_id(ch)))
}

/// Convert a CSS/egui pixel font size into an `ab_glyph::PxScale` matching em-height
/// (rather than `ab_glyph`'s default `ascent - descent`, which renders ~12% smaller).
fn px_scale_for_em(font: &FontArc, font_px: f32) -> PxScale {
    if let Some(upem) = font.units_per_em() {
        let h_unscaled = font.height_unscaled();
        if upem > 0.0 && h_unscaled > 0.0 {
            return PxScale::from(font_px * (h_unscaled / upem));
        }
    }
    PxScale::from(font_px)
}

/// Apply gamma/stem-darkening boost to glyph coverage so thin strokes in Ubuntu-Light
/// remain crisp, dark, and legible in PNG/GIF exports at all sizes.
#[inline]
fn boost_glyph_coverage(cov: f32) -> f32 {
    let c = cov.clamp(0.0, 1.0);
    if c <= 0.0 {
        0.0
    } else {
        c.powf(0.55)
    }
}

#[inline]
fn srgb_luminance(c: [u8; 4]) -> f32 {
    (0.2126 * c[0] as f32 + 0.7152 * c[1] as f32 + 0.0722 * c[2] as f32) / 255.0
}

#[inline]
fn alpha_blend_over(fg: [u8; 4], bg: [u8; 4]) -> [u8; 4] {
    let a = fg[3] as f32 / 255.0;
    let inv = 1.0 - a;
    [
        (fg[0] as f32 * a + bg[0] as f32 * inv).round() as u8,
        (fg[1] as f32 * a + bg[1] as f32 * inv).round() as u8,
        (fg[2] as f32 * a + bg[2] as f32 * inv).round() as u8,
        255,
    ]
}

/// Ensure text drawn on a given background stays readable in both Light and Dark mode exports.
fn ensure_contrast_against(text: [u8; 4], bg: [u8; 4]) -> [u8; 4] {
    let bg_l = srgb_luminance(bg);
    let tx_l = srgb_luminance(text);
    if (bg_l - tx_l).abs() < 0.30 {
        if bg_l < 0.45 {
            [232, 238, 248, text[3]]
        } else {
            [15, 23, 42, text[3]]
        }
    } else {
        text
    }
}

fn rgba_u8(r: f32, g: f32, b: f32, a: f32) -> [u8; 4] {
    [
        (r.clamp(0.0, 1.0) * 255.0).round() as u8,
        (g.clamp(0.0, 1.0) * 255.0).round() as u8,
        (b.clamp(0.0, 1.0) * 255.0).round() as u8,
        (a.clamp(0.0, 1.0) * 255.0).round() as u8,
    ]
}

fn rounded_rect_polygon(x: f32, y: f32, w: f32, h: f32, radius: f32) -> Vec<Point> {
    let r = radius.clamp(0.0, (w * 0.5).min(h * 0.5));
    if r < 1.5 {
        return vec![
            Point::new(x, y),
            Point::new(x + w, y),
            Point::new(x + w, y + h),
            Point::new(x, y + h),
        ];
    }
    let segs = 6usize;
    let mut pts = Vec::with_capacity((segs + 1) * 4);
    let corners = [
        (x + w - r, y + r, -std::f32::consts::FRAC_PI_2, 0.0),
        (x + w - r, y + h - r, 0.0, std::f32::consts::FRAC_PI_2),
        (x + r, y + h - r, std::f32::consts::FRAC_PI_2, std::f32::consts::PI),
        (x + r, y + r, std::f32::consts::PI, std::f32::consts::PI * 1.5),
    ];
    for (cx, cy, a0, a1) in corners {
        for i in 0..=segs {
            let a = a0 + (a1 - a0) * (i as f32 / segs as f32);
            pts.push(Point::new(cx + a.cos() * r, cy + a.sin() * r));
        }
    }
    pts
}

/// Liang-Barsky segment clipping against `[min_x, max_x] × [min_y, max_y]`.
/// Returns `(clipped_a, clipped_b, t0)` where `t0 in 0.0..=1.0` is the start parameter along `(a, b)`.
fn clip_segment_to_rect(
    a: Point,
    b: Point,
    min_x: f32,
    min_y: f32,
    max_x: f32,
    max_y: f32,
) -> Option<(Point, Point, f32)> {
    if !a.x.is_finite() || !a.y.is_finite() || !b.x.is_finite() || !b.y.is_finite() {
        return None;
    }
    let x0 = a.x as f64;
    let y0 = a.y as f64;
    let dx = b.x as f64 - x0;
    let dy = b.y as f64 - y0;
    let mut t0 = 0.0_f64;
    let mut t1 = 1.0_f64;

    let edges = [
        (-dx, x0 - min_x as f64),
        (dx, max_x as f64 - x0),
        (-dy, y0 - min_y as f64),
        (dy, max_y as f64 - y0),
    ];
    for (p, q) in edges {
        if p.abs() < 1e-12 {
            if q < 0.0 {
                return None;
            }
        } else {
            let r = q / p;
            if p < 0.0 {
                if r > t1 {
                    return None;
                }
                if r > t0 {
                    t0 = r;
                }
            } else {
                if r < t0 {
                    return None;
                }
                if r < t1 {
                    t1 = r;
                }
            }
        }
    }
    let ca = Point::new((x0 + t0 * dx) as f32, (y0 + t0 * dy) as f32);
    let cb = Point::new((x0 + t1 * dx) as f32, (y0 + t1 * dy) as f32);
    Some((ca, cb, t0 as f32))
}

impl HeadlessFramebuffer {
    pub fn blend_pixel(&mut self, x: i32, y: i32, src: [u8; 4]) {
        if x < 0 || y < 0 || (x as u32) >= self.width || (y as u32) >= self.height || src[3] == 0 {
            return;
        }
        let idx = (y as usize) * (self.width as usize) + (x as usize);
        if idx >= self.pixels.len() {
            return;
        }
        if src[3] == 255 {
            self.pixels[idx] = src;
            return;
        }
        let dst = self.pixels[idx];
        let sa = src[3] as f32 / 255.0;
        let da = dst[3] as f32 / 255.0;
        let out_a = sa + da * (1.0 - sa);
        if out_a <= 1e-6 {
            self.pixels[idx] = [0, 0, 0, 0];
            return;
        }
        let da_term = da * (1.0 - sa);
        self.pixels[idx] = [
            ((src[0] as f32 * sa + dst[0] as f32 * da_term) / out_a)
                .round()
                .clamp(0.0, 255.0) as u8,
            ((src[1] as f32 * sa + dst[1] as f32 * da_term) / out_a)
                .round()
                .clamp(0.0, 255.0) as u8,
            ((src[2] as f32 * sa + dst[2] as f32 * da_term) / out_a)
                .round()
                .clamp(0.0, 255.0) as u8,
            (out_a * 255.0).round().clamp(0.0, 255.0) as u8,
        ];
    }

    pub fn render_scene_with_config(
        &mut self,
        scene: &SceneGraph,
        vp: &Viewport,
        time_seconds: f32,
        config: &RasterExportConfig,
    ) {
        self.render_scene_with_camera(scene, vp, time_seconds, config.bg_style, config.camera_3d);
    }

    pub fn render_scene_with_camera(
        &mut self,
        scene: &SceneGraph,
        vp: &Viewport,
        time_seconds: f32,
        bg_style: ExportBgStyle,
        camera_3d: Option<Camera3D>,
    ) {
        if let Some(cam) = camera_3d {
            if cam.is_active() {
                self.render_scene_3d(scene, vp, time_seconds, bg_style, cam);
                return;
            }
        }
        self.render_scene_with_bg(scene, vp, time_seconds, bg_style);
    }

    pub fn render_scene_with_bg(
        &mut self,
        scene: &SceneGraph,
        vp: &Viewport,
        time_seconds: f32,
        bg_style: ExportBgStyle,
    ) {
        let raw_bg = self.pixels.first().copied().unwrap_or([248, 250, 252, 255]);
        // Transparent export canvas ([0,0,0,0]) should keep authored text contrast (light assumption),
        // not treat alpha=0 as a black dark-mode background.
        let canvas_bg = if raw_bg[3] == 0 {
            [248, 250, 252, 255]
        } else {
            raw_bg
        };
        if !matches!(bg_style, ExportBgStyle::None) {
            self.render_background(vp, bg_style, canvas_bg);
        }

        let frustum = vp.visible_world_rect();
        let visible_nodes = scene.query_visible_nodes(&frustum);
        let visible_edges = scene.query_visible_edges(&frustum);

        let node_rank = |node: &Node| -> (u8, i32, u64) {
            let is_bg = node.is_section
                || matches!(node.shape, ShapeKind::Section | ShapeKind::IsoPlatform);
            let tier = if is_bg { 0 } else { 1 };
            (tier, node.z_index, node.id)
        };
        let edge_rank = |edge: &rustflow_core::Edge| -> (u8, i32, u64) {
            let a = scene
                .get_node(edge.source_node)
                .map(node_rank)
                .unwrap_or((0, i32::MIN, 0));
            let b = scene
                .get_node(edge.target_node)
                .map(node_rank)
                .unwrap_or((0, i32::MIN, 0));
            a.max(b)
        };

        #[derive(Clone, Copy)]
        enum RasterItem {
            Node(usize),
            Edge(usize),
        }
        let mut draw_items: Vec<((u8, i32, u64, u8, u64), RasterItem)> =
            Vec::with_capacity(visible_nodes.len() + visible_edges.len());
        for (i, node) in visible_nodes.iter().enumerate() {
            let (tier, z, id) = node_rank(node);
            draw_items.push(((tier, z, id, 0, id), RasterItem::Node(i)));
        }
        for (i, edge) in visible_edges.iter().enumerate() {
            let (tier, z, id) = edge_rank(edge);
            draw_items.push(((tier, z, id, 1, edge.id), RasterItem::Edge(i)));
        }
        draw_items.sort_by_key(|(k, _)| *k);

        let mut placed_labels: Vec<rustflow_core::Rect> = Vec::new();

        for (_, item) in draw_items {
            match item {
                RasterItem::Node(i) => {
                    self.render_node_aa(visible_nodes[i], vp, time_seconds, canvas_bg);
                }
                RasterItem::Edge(i) => {
                    let edge = visible_edges[i];
                    let pts = tessellate_edge_path(scene, edge);
                    if pts.len() < 2 {
                        continue;
                    }
                    let screen_pts: Vec<Point> = pts.iter().map(|&p| vp.world_to_screen(p)).collect();
                    let color = rgba_u8(edge.stroke.r, edge.stroke.g, edge.stroke.b, 1.0);
                    let thickness = ((edge.stroke_width * vp.zoom).round() as i32).clamp(1, 5);
                    let h = edge.id.wrapping_mul(0x9E37_79B9_7F4A_7C15);
                    let edge_phase = ((h >> 32) as u32 as f32) / (u32::MAX as f32);
                    let speed_factor = 0.86 + (((h & 0xFFFF) as u32 as f32) / 65535.0) * 0.28;

            match edge.animation {
                EdgeAnimation::MarchingAnts {
                    speed,
                    dash_length,
                    gap_length,
                    reverse,
                } => {
                    let dir = if reverse { 1.0 } else { -1.0 };
                    let dash = (dash_length * vp.zoom).max(4.0);
                    let gap = (gap_length * vp.zoom).max(3.0);
                    let offset = (time_seconds * speed * speed_factor * 0.9 + edge_phase * 24.0) * dir;
                    self.draw_dashed_polyline_aa(&screen_pts, color, thickness, dash, gap, offset);
                }
                EdgeAnimation::PulseParticles {
                    speed,
                    particle_count,
                    radius,
                    color: pcol,
                } => {
                    for seg in screen_pts.windows(2) {
                        self.draw_thick_line_aa(seg[0], seg[1], color, thickness);
                    }
                    let count = particle_count.clamp(1, 12);
                    let pr = ((radius * vp.zoom).round() as i32).clamp(2, 9);
                    let pc = rgba_u8(pcol.r, pcol.g, pcol.b, 1.0);
                    let path_len: f32 = pts
                        .windows(2)
                        .map(|w| w[0].distance_to(w[1]))
                        .sum::<f32>()
                        .max(48.0);
                    let vel_px = (if speed > 4.0 { speed * 1.65 } else { speed * 145.0 }) * speed_factor;
                    let rate = (vel_px / path_len).clamp(0.12, 1.35);
                    for idx in 0..count {
                        let t = (time_seconds * rate + edge_phase + idx as f32 / count as f32)
                            .rem_euclid(1.0);
                        if let Some(world_pt) = sample_polyline_at(&pts, t) {
                            let sp = vp.world_to_screen(world_pt);
                            self.fill_circle_aa(sp.x.round() as i32, sp.y.round() as i32, pr, pc);
                        }
                    }
                }
                EdgeAnimation::DataPackets {
                    speed,
                    packet_count,
                    color: pcol,
                } => {
                    for seg in screen_pts.windows(2) {
                        self.draw_thick_line_aa(seg[0], seg[1], color, thickness);
                    }
                    let count = packet_count.clamp(1, 10);
                    let pc = rgba_u8(pcol.r, pcol.g, pcol.b, 1.0);
                    let path_len: f32 = pts.windows(2).map(|w| w[0].distance_to(w[1])).sum::<f32>().max(48.0);
                    let vel_px = (if speed > 4.0 { speed * 1.5 } else { speed * 130.0 }) * speed_factor;
                    let rate = (vel_px / path_len).clamp(0.10, 1.25);
                    let pkt_len = (10.0 * vp.zoom).clamp(6.0, 18.0);
                    let pkt_w = (4.5 * vp.zoom).round().clamp(3.0, 8.0) as i32;
                    for idx in 0..count {
                        let t = (time_seconds * rate + edge_phase + idx as f32 / count as f32).rem_euclid(1.0);
                        let t0 = (t - (pkt_len / (path_len * vp.zoom.max(0.1))) * 0.5).clamp(0.0, 1.0);
                        let t1 = (t + (pkt_len / (path_len * vp.zoom.max(0.1))) * 0.5).clamp(0.0, 1.0);
                        if let (Some(w0), Some(w1)) = (sample_polyline_at(&pts, t0), sample_polyline_at(&pts, t1)) {
                            self.draw_thick_line_aa(vp.world_to_screen(w0), vp.world_to_screen(w1), pc, pkt_w);
                        }
                    }
                }
                EdgeAnimation::NeonBeam {
                    speed,
                    beam_length,
                    color: pcol,
                } => {
                    for seg in screen_pts.windows(2) {
                        self.draw_thick_line_aa(seg[0], seg[1], color, thickness);
                    }
                    let path_len: f32 = pts.windows(2).map(|w| w[0].distance_to(w[1])).sum::<f32>().max(48.0);
                    let vel_px = (if speed > 4.0 { speed * 2.0 } else { speed * 180.0 }) * speed_factor;
                    let rate = (vel_px / path_len).clamp(0.15, 1.6);
                    let head_t = (time_seconds * rate + edge_phase).rem_euclid(1.0);
                    let span = beam_length.clamp(0.08, 0.45);
                    let steps = 8usize;
                    for s in 0..steps {
                        let f0 = s as f32 / steps as f32;
                        let f1 = (s + 1) as f32 / steps as f32;
                        let t0 = (head_t - span * (1.0 - f0)).clamp(0.0, 1.0);
                        let t1 = (head_t - span * (1.0 - f1)).clamp(0.0, 1.0);
                        if t1 > t0 + 1e-4 {
                            if let (Some(w0), Some(w1)) = (sample_polyline_at(&pts, t0), sample_polyline_at(&pts, t1)) {
                                let bc = rgba_u8(pcol.r, pcol.g, pcol.b, (0.2 + 0.8 * f1).clamp(0.0, 1.0));
                                self.draw_thick_line_aa(vp.world_to_screen(w0), vp.world_to_screen(w1), bc, (thickness + 2).min(7));
                            }
                        }
                    }
                }
                EdgeAnimation::ErrorPacket { .. } => {
                    let err_col = [220, 38, 38, 255];
                    let dash = (7.0 * vp.zoom).max(4.0);
                    let gap = (5.0 * vp.zoom).max(3.0);
                    self.draw_dashed_polyline_aa(&screen_pts, err_col, thickness, dash, gap, 0.0);
                    let pr = ((6.5 * vp.zoom).round() as i32).clamp(4, 11);
                    if let Some(wp) = sample_polyline_at(&pts, 0.5) {
                        let sp = vp.world_to_screen(wp);
                        self.fill_circle_aa(sp.x.round() as i32, sp.y.round() as i32, pr, err_col);
                        let xr = (pr as f32) * 0.45;
                        self.draw_thick_line_aa(Point::new(sp.x - xr, sp.y - xr), Point::new(sp.x + xr, sp.y + xr), [255, 255, 255, 255], 2);
                        self.draw_thick_line_aa(Point::new(sp.x + xr, sp.y - xr), Point::new(sp.x - xr, sp.y + xr), [255, 255, 255, 255], 2);
                    }
                }
                EdgeAnimation::WarningIssue { speed, packet_count } => {
                    let warn_col = [217, 119, 6, 255];
                    let dash = (9.0 * vp.zoom).max(5.0);
                    let gap = (5.0 * vp.zoom).max(3.0);
                    let offset = -(time_seconds * speed * speed_factor * 0.55);
                    self.draw_dashed_polyline_aa(&screen_pts, warn_col, thickness, dash, gap, offset);
                    let count = packet_count.clamp(1, 8);
                    let path_len: f32 = pts.windows(2).map(|w| w[0].distance_to(w[1])).sum::<f32>().max(48.0);
                    let vel_px = (if speed > 4.0 { speed * 1.1 } else { speed * 105.0 }) * speed_factor;
                    let rate = (vel_px / path_len).clamp(0.10, 1.1);
                    let r = (5.6 * vp.zoom).clamp(4.0, 10.5);
                    let dark_border = [120, 53, 15, 255];
                    let dark_fg = [24, 24, 27, 255];
                    let ex_w = ((r * 0.20).round() as i32).clamp(1, 2);
                    for idx in 0..count {
                        let t = (time_seconds * rate + edge_phase + idx as f32 / count as f32).rem_euclid(1.0);
                        if let Some(wp) = sample_polyline_at(&pts, t) {
                            let sp = vp.world_to_screen(wp);
                            let tri = [
                                Point::new(sp.x, sp.y - r * 1.05),
                                Point::new(sp.x + r * 0.95, sp.y + r * 0.78),
                                Point::new(sp.x - r * 0.95, sp.y + r * 0.78),
                            ];
                            self.fill_polygon(&tri, [245, 158, 11, 255]);
                            self.draw_thick_line_aa(tri[0], tri[1], dark_border, 1);
                            self.draw_thick_line_aa(tri[1], tri[2], dark_border, 1);
                            self.draw_thick_line_aa(tri[2], tri[0], dark_border, 1);
                            self.draw_thick_line_aa(
                                Point::new(sp.x, sp.y - r * 0.38),
                                Point::new(sp.x, sp.y + r * 0.16),
                                dark_fg,
                                ex_w,
                            );
                            self.fill_circle_aa(
                                sp.x.round() as i32,
                                (sp.y + r * 0.42).round() as i32,
                                ((r * 0.14).round() as i32).max(1),
                                dark_fg,
                            );
                        }
                    }
                }
                EdgeAnimation::None => {
                    for seg in screen_pts.windows(2) {
                        self.draw_thick_line_aa(seg[0], seg[1], color, thickness);
                    }
                }
            }

            let arrow_color = match edge.animation {
                EdgeAnimation::ErrorPacket { .. } => [220, 38, 38, 255],
                EdgeAnimation::WarningIssue { .. } => [217, 119, 6, 255],
                EdgeAnimation::NeonBeam { color: pcol, .. }
                | EdgeAnimation::DataPackets { color: pcol, .. }
                | EdgeAnimation::PulseParticles { color: pcol, .. } => {
                    rgba_u8(pcol.r, pcol.g, pcol.b, 1.0)
                }
                _ => color,
            };
            if !matches!(edge.arrow, EdgeArrowStyle::None) {
                let tip = *screen_pts.last().unwrap();
                if let Some(&prev) = screen_pts
                    .iter()
                    .rev()
                    .skip(1)
                    .find(|p| tip.distance_to(**p) >= 1.5)
                {
                    self.draw_arrow_styled(
                        tip,
                        prev,
                        arrow_color,
                        edge.arrow,
                        (9.5 * vp.zoom).clamp(6.0, 15.0),
                    );
                }
                if matches!(edge.arrow, EdgeArrowStyle::TwoWay) {
                    let start_tip = screen_pts[0];
                    if let Some(&next) = screen_pts
                        .iter()
                        .skip(1)
                        .find(|p| start_tip.distance_to(**p) >= 1.5)
                    {
                        self.draw_arrow_styled(
                            start_tip,
                            next,
                            arrow_color,
                            EdgeArrowStyle::OneWay,
                            (9.5 * vp.zoom).clamp(6.0, 15.0),
                        );
                    }
                }
            }

            if !edge.label.is_empty() {
                let ls = &edge.label_style;
                let zoom = vp.zoom.max(0.1);
                let font_px = (ls.font_size * zoom).clamp(10.0, 64.0);
                let raw_tc = rgba_u8(ls.text_color.r, ls.text_color.g, ls.text_color.b, 1.0);
                let bg = rgba_u8(ls.bg_color.r, ls.bg_color.g, ls.bg_color.b, ls.bg_color.a);
                let tc = if ls.show_bg {
                    raw_tc
                } else {
                    ensure_contrast_against(raw_tc, canvas_bg)
                };
                if matches!(ls.placement, rustflow_core::EdgeLabelPlacement::AlongPath) {
                    self.draw_text_along_path_aa(
                        &screen_pts,
                        &edge.label,
                        font_px,
                        ls.position.clamp(0.08, 0.92),
                        ls.offset_y * zoom,
                        tc,
                        if ls.show_bg {
                            bg
                        } else {
                            [canvas_bg[0], canvas_bg[1], canvas_bg[2], 228]
                        },
                        true,
                    );
                } else {
                    let tw = self.measure_text_width(&edge.label, font_px) + 14.0;
                    let th = font_px + 8.0;
                    if let Some(pose) = crate::resolve_smart_edge_label_pose(
                        scene,
                        &pts,
                        ls.placement,
                        ls.position,
                        ls.offset_y,
                        tw / zoom,
                        th / zoom,
                        &mut placed_labels,
                    ) {
                        let mid = vp.world_to_screen(pose.world_center);
                        if ls.show_bg {
                            let bx0 = (mid.x - tw * 0.5).round() as i32;
                            let by0 = (mid.y - th * 0.5).round() as i32;
                            let bx1 = (mid.x + tw * 0.5).round() as i32;
                            let by1 = (mid.y + th * 0.5).round() as i32;
                            self.fill_rect_aa(bx0, by0, bx1, by1, bg);
                            self.stroke_rect_aa(bx0, by0, bx1, by1, color, 1);
                        } else {
                            let bx0 = (mid.x - tw * 0.5 + 2.0).round() as i32;
                            let by0 = (mid.y - th * 0.5 + 1.0).round() as i32;
                            let bx1 = (mid.x + tw * 0.5 - 2.0).round() as i32;
                            let by1 = (mid.y + th * 0.5 - 1.0).round() as i32;
                            self.fill_rect_aa(
                                bx0,
                                by0,
                                bx1,
                                by1,
                                [canvas_bg[0], canvas_bg[1], canvas_bg[2], 215],
                            );
                        }
                        self.draw_text_aa(mid.x, mid.y, &edge.label, font_px, tc, true);
                    }
                }
            }
                }
            }
        }

        // Draw persistent ErrorShake / WarningAlert corner badges from animated edges on their target nodes
        let pulse = (time_seconds * 5.2).sin().abs();
        let mut badged_targets: Vec<u64> = Vec::new();
        for edge in &visible_edges {
            if matches!(edge.animation, EdgeAnimation::None) {
                continue;
            }
            if !matches!(
                edge.hit_effect,
                rustflow_core::NodeHitEffect::ErrorShake | rustflow_core::NodeHitEffect::WarningAlert
            ) {
                continue;
            }
            if badged_targets.contains(&edge.target_node) {
                continue;
            }
            let Some(node) = scene.get_node(edge.target_node) else {
                continue;
            };
            if !node.visible || !matches!(node.style.status_effect, rustflow_core::NodeStatusEffect::None) {
                continue;
            }
            badged_targets.push(edge.target_node);
            let tl = vp.world_to_screen(Point::new(node.bounds.x, node.bounds.y));
            let br = vp.world_to_screen(Point::new(node.bounds.right(), node.bounds.bottom()));
            let w = (br.x - tl.x).max(1.0);
            let h = (br.y - tl.y).max(1.0);
            let cx = (tl.x + br.x) * 0.5;
            let br_r = (w.min(h) * 0.105).round().clamp(5.0, 10.0) as i32;
            let (bx, by) = if node.icon.is_some() {
                let has_body = !node.body.trim().is_empty();
                let icon_sz = (w.min(h * if has_body { 0.38 } else { 0.62 })).max(16.0);
                let iy = tl.y + (4.0 * vp.zoom).clamp(2.0, 16.0);
                ((cx + icon_sz * 0.44).round() as i32, (iy + icon_sz * 0.06).round() as i32)
            } else {
                ((br.x - 3.0).round() as i32, (tl.y + 3.0).round() as i32)
            };
            match edge.hit_effect {
                rustflow_core::NodeHitEffect::ErrorShake => {
                    self.fill_circle_aa(bx, by, ((br_r as f32) * (1.22 + 0.38 * pulse)).round() as i32, [220, 38, 38, (45.0 + 80.0 * pulse).round() as u8]);
                    self.fill_circle_aa(bx, by, br_r, [220, 38, 38, 255]);
                    let xr = br_r as f32 * 0.42;
                    self.draw_thick_line_aa(Point::new(bx as f32 - xr, by as f32 - xr), Point::new(bx as f32 + xr, by as f32 + xr), [255, 255, 255, 255], 2);
                    self.draw_thick_line_aa(Point::new(bx as f32 + xr, by as f32 - xr), Point::new(bx as f32 - xr, by as f32 + xr), [255, 255, 255, 255], 2);
                }
                rustflow_core::NodeHitEffect::WarningAlert => {
                    self.fill_circle_aa(bx, by, ((br_r as f32) * (1.22 + 0.38 * pulse)).round() as i32, [245, 158, 11, (42.0 + 78.0 * pulse).round() as u8]);
                    let r = br_r as f32 * 1.12;
                    let tri = [
                        Point::new(bx as f32, by as f32 - r),
                        Point::new(bx as f32 + r * 0.94, by as f32 + r * 0.72),
                        Point::new(bx as f32 - r * 0.94, by as f32 + r * 0.72),
                    ];
                    self.fill_polygon(&tri, [245, 158, 11, 255]);
                    self.draw_thick_line_aa(Point::new(bx as f32, by as f32 - r * 0.40), Point::new(bx as f32, by as f32 + r * 0.14), [24, 24, 27, 255], 2);
                    self.fill_circle_aa(bx, (by as f32 + r * 0.42).round() as i32, 1, [24, 24, 27, 255]);
                }
                _ => {}
            }
        }
    }

    fn render_background(&mut self, vp: &Viewport, bg_style: ExportBgStyle, canvas_bg: [u8; 4]) {
        let mut step = (vp.grid_size * vp.zoom).max(2.0);
        while step < 18.0 {
            step *= 2.0;
        }
        step = step.min(80.0);
        let ox = vp.pan.x.rem_euclid(step);
        let oy = vp.pan.y.rem_euclid(step);
        let is_dark = srgb_luminance(canvas_bg) < 0.45;
        let (dot_col, minor_col, major_col, iso_col) = if is_dark {
            (
                [150, 165, 195, 58],
                [120, 135, 165, 36],
                [150, 165, 200, 68],
                [120, 135, 165, 32],
            )
        } else {
            (
                [92, 104, 134, 68],
                [130, 142, 168, 52],
                [100, 114, 146, 86],
                [130, 142, 168, 44],
            )
        };
        let line_w = (step / 32.0).round().clamp(1.0, 2.0) as i32;

        match bg_style {
            ExportBgStyle::None => {}
            ExportBgStyle::Dots => {
                // Crisp subtle round dots (never chunky squares even when zoomed in on small diagrams)
                let dot_r = ((vp.zoom * 0.75).round() as i32).clamp(1, 2);
                let mut y = oy;
                while y < self.height as f32 {
                    let mut x = ox;
                    while x < self.width as f32 {
                        self.fill_circle_aa(x.round() as i32, y.round() as i32, dot_r, dot_col);
                        x += step;
                    }
                    y += step;
                }
            }
            ExportBgStyle::Grid => {
                let mut x = ox;
                while x < self.width as f32 {
                    self.draw_thick_line_aa(
                        Point::new(x, 0.0),
                        Point::new(x, self.height as f32),
                        minor_col,
                        line_w,
                    );
                    x += step;
                }
                let mut y = oy;
                while y < self.height as f32 {
                    self.draw_thick_line_aa(
                        Point::new(0.0, y),
                        Point::new(self.width as f32, y),
                        minor_col,
                        line_w,
                    );
                    y += step;
                }
                let mut y = oy;
                while y < self.height as f32 {
                    let mut x = ox;
                    while x < self.width as f32 {
                        let ix = x.round() as i32;
                        let iy = y.round() as i32;
                        self.fill_rect_aa(ix, iy, ix + line_w, iy + line_w, major_col);
                        x += step;
                    }
                    y += step;
                }
            }
            ExportBgStyle::Crosshair => {
                let arm = (step * 4.0 / 32.0).clamp(2.5, 10.0);
                let mut y = oy + step * 0.5;
                if y >= step {
                    y -= step;
                }
                while y < self.height as f32 {
                    let mut x = ox + step * 0.5;
                    if x >= step {
                        x -= step;
                    }
                    while x < self.width as f32 {
                        self.draw_thick_line_aa(
                            Point::new(x - arm, y),
                            Point::new(x + arm, y),
                            major_col,
                            line_w,
                        );
                        self.draw_thick_line_aa(
                            Point::new(x, y - arm),
                            Point::new(x, y + arm),
                            major_col,
                            line_w,
                        );
                        x += step;
                    }
                    y += step;
                }
            }
            ExportBgStyle::Isometric => {
                let iso_step = (step * 1.6).max(1.0);
                let h = self.height as f32;
                let w = self.width as f32;
                let mut d = -h * 1.8 + vp.pan.x.rem_euclid(iso_step);
                while d < w + h * 2.0 {
                    self.draw_thick_line_aa(
                        Point::new(d, 0.0),
                        Point::new(d + h * 1.732, h),
                        iso_col,
                        line_w,
                    );
                    self.draw_thick_line_aa(
                        Point::new(d, 0.0),
                        Point::new(d - h * 1.732, h),
                        iso_col,
                        line_w,
                    );
                    d += iso_step;
                }
            }
        }
    }

    fn render_node_aa(
        &mut self,
        node: &Node,
        vp: &Viewport,
        time_seconds: f32,
        canvas_bg: [u8; 4],
    ) {
        let mut bounds = node.bounds;
        if matches!(node.shape, ShapeKind::Collapsible) && node.collapsed {
            bounds.height = 34.0;
        }
        let tl = vp.world_to_screen(Point::new(bounds.x, bounds.y));
        let br = vp.world_to_screen(Point::new(bounds.right(), bounds.bottom()));
        let w = (br.x - tl.x).max(4.0);
        let h = (br.y - tl.y).max(4.0);
        let cx = tl.x + w * 0.5;
        let cy = tl.y + h * 0.5;
        let opacity = node.style.opacity.clamp(0.08, 1.0);
        let fill = rgba_u8(
            node.style.fill.r,
            node.style.fill.g,
            node.style.fill.b,
            node.style.fill.a * opacity,
        );
        let stroke = rgba_u8(node.style.stroke.r, node.style.stroke.g, node.style.stroke.b, 1.0);
        let text_col = rgba_u8(
            node.text_style.color.r,
            node.text_style.color.g,
            node.text_style.color.b,
            1.0,
        );
        let bw = ((node.style.stroke_width * vp.zoom).round() as i32).clamp(1, 5);
        let corner_r = match node.shape {
            ShapeKind::MobileScreen => 12.0 * vp.zoom,
            ShapeKind::Queue => (h * 0.35).min(24.0 * vp.zoom),
            ShapeKind::BrowserWindow | ShapeKind::Server => 4.0 * vp.zoom,
            ShapeKind::Rectangle | ShapeKind::Firewall | ShapeKind::Subprocess => 2.0,
            _ => (node.style.corner_radius * vp.zoom).clamp(0.0, 24.0),
        };
        let dash_offset = if node.style.border_anim {
            -time_seconds * 36.0
        } else {
            0.0
        };
        let bs = node.style.border_style;

        // Multi-instance stacked replica cards behind the main node
        if node.instance_count > 1 && !node.is_section && !matches!(node.shape, ShapeKind::Section | ShapeKind::TextBox) {
            let layers = (node.instance_count - 1).min(2) as i32;
            let step = (5.0 * vp.zoom).clamp(2.5, 9.0);
            for i in (1..=layers).rev() {
                let dx = step * i as f32;
                let dy = -step * i as f32;
                let shade = if i == 2 { 0.88 } else { 0.94 };
                let r_fill = [
                    (fill[0] as f32 * shade).round() as u8,
                    (fill[1] as f32 * shade).round() as u8,
                    (fill[2] as f32 * shade).round() as u8,
                    fill[3],
                ];
                let r_stroke = [stroke[0], stroke[1], stroke[2], ((stroke[3] as f32) * 0.72).round() as u8];
                self.render_shape_geometry(
                    &ShapeKind::RoundedRect,
                    tl.x + dx,
                    tl.y + dy,
                    w,
                    h,
                    r_fill,
                    r_stroke,
                    bw,
                    corner_r,
                    bs,
                    0.0,
                );
            }
        }

        if !node.custom_layers.is_empty() {
            let has_25d = node.style.depth_25d > 0.5;
            for layer in &node.custom_layers {
                let z_lift = if has_25d {
                    layer.z_offset * 0.35 * vp.zoom
                } else {
                    0.0
                };
                let lx = tl.x + layer.x * w;
                let ly = tl.y + layer.y * h - z_lift;
                let lw = (layer.w * w).max(4.0);
                let lh = (layer.h * h).max(4.0);
                let lf = rgba_u8(layer.fill.r, layer.fill.g, layer.fill.b, layer.fill.a * opacity);
                let ls = rgba_u8(
                    layer.stroke.r,
                    layer.stroke.g,
                    layer.stroke.b,
                    (layer.stroke.a * opacity).clamp(0.0, 1.0),
                );
                let sw_f = if layer.stroke_width > 0.1 {
                    layer.stroke_width
                } else {
                    1.6
                };
                let lbw = (sw_f * vp.zoom).round().clamp(1.0, 12.0) as i32;
                let lcr = if matches!(layer.shape, ShapeKind::RoundedRect) {
                    (6.0 * vp.zoom).min(lw.min(lh) * 0.35)
                } else {
                    1.5
                };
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
                    let d = (ext_depth * vp.zoom).clamp(2.0, 28.0);
                    let side_col = [
                        (lf[0] as f32 * 0.72).clamp(0.0, 255.0).round() as u8,
                        (lf[1] as f32 * 0.72).clamp(0.0, 255.0).round() as u8,
                        (lf[2] as f32 * 0.72).clamp(0.0, 255.0).round() as u8,
                        lf[3],
                    ];
                    let side_bw = ((sw_f * 0.7 * vp.zoom).round() as i32).clamp(1, 10);
                    self.render_shape_geometry(
                        &layer.shape,
                        lx + d * 0.75,
                        ly + d * 0.55,
                        lw,
                        lh,
                        side_col,
                        ls,
                        side_bw,
                        lcr,
                        BorderStyle::Solid,
                        0.0,
                    );
                }
                self.render_shape_geometry(
                    &layer.shape,
                    lx,
                    ly,
                    lw,
                    lh,
                    lf,
                    ls,
                    lbw,
                    lcr,
                    BorderStyle::Solid,
                    0.0,
                );
            }
        } else if node.icon.is_none() {
            let is_box = matches!(
                node.shape,
                ShapeKind::ReactFlowCard
                    | ShapeKind::Rectangle
                    | ShapeKind::RoundedRect
                    | ShapeKind::BrowserWindow
                    | ShapeKind::MobileScreen
                    | ShapeKind::Server
                    | ShapeKind::Firewall
                    | ShapeKind::Queue
                    | ShapeKind::FolderTree
                | ShapeKind::ErTable
                    | ShapeKind::Collapsible
                    | ShapeKind::ImageNode
                    | ShapeKind::SketchPad
                    | ShapeKind::Timeline
                    | ShapeKind::GanttChart
                    | ShapeKind::ChartGraph
            );
            if is_box {
                let shadow_poly = rounded_rect_polygon(tl.x + 3.0, tl.y + 4.0, w, h, corner_r);
                self.fill_polygon(&shadow_poly, [15, 23, 42, (28.0 * opacity) as u8]);
                if node.style.depth_25d > 0.5 {
                    let d = (node.style.depth_25d * vp.zoom).clamp(2.0, 48.0);
                    let dx = d * 0.72;
                    let dy = d * 0.56;
                    let shade_u8 = |c: [u8; 4], f: f32| -> [u8; 4] {
                        [
                            (c[0] as f32 * f).clamp(0.0, 255.0).round() as u8,
                            (c[1] as f32 * f).clamp(0.0, 255.0).round() as u8,
                            (c[2] as f32 * f).clamp(0.0, 255.0).round() as u8,
                            c[3],
                        ]
                    };
                    let bottom_face = [
                        Point::new(tl.x, br.y),
                        Point::new(br.x, br.y),
                        Point::new(br.x + dx, br.y + dy),
                        Point::new(tl.x + dx, br.y + dy),
                    ];
                    let right_face = [
                        Point::new(br.x, tl.y),
                        Point::new(br.x + dx, tl.y + dy),
                        Point::new(br.x + dx, br.y + dy),
                        Point::new(br.x, br.y),
                    ];
                    self.fill_polygon(&bottom_face, shade_u8(fill, 0.74));
                    self.fill_polygon(&right_face, shade_u8(fill, 0.84));
                    self.draw_polyline_aa(&[bottom_face[0], bottom_face[1], bottom_face[2], bottom_face[3], bottom_face[0]], stroke, bw);
                    self.draw_polyline_aa(&[right_face[0], right_face[1], right_face[2], right_face[3], right_face[0]], stroke, bw);
                }
            }

            self.render_shape_geometry(
                &node.shape,
                tl.x,
                tl.y,
                w,
                h,
                fill,
                stroke,
                bw,
                corner_r,
                bs,
                dash_offset,
            );

            match &node.shape {
                ShapeKind::BrowserWindow => {
                    let hh = (22.0 * vp.zoom).clamp(14.0, 28.0);
                    self.fill_rect_aa(
                        tl.x as i32 + bw,
                        tl.y as i32 + bw,
                        br.x as i32 - bw,
                        (tl.y + hh) as i32,
                        [212, 218, 232, 255],
                    );
                    self.draw_thick_line_aa(
                        Point::new(tl.x, tl.y + hh),
                        Point::new(br.x, tl.y + hh),
                        stroke,
                        bw,
                    );
                    for (i, c) in [
                        [239, 68, 68, 255],
                        [245, 158, 11, 255],
                        [34, 197, 94, 255],
                    ]
                    .iter()
                    .enumerate()
                    {
                        self.fill_circle_aa(
                            (tl.x + 10.0 + i as f32 * 10.0) as i32,
                            (tl.y + hh * 0.5) as i32,
                            3,
                            *c,
                        );
                    }
                }
                ShapeKind::Section => {
                    let hh = (24.0 * vp.zoom).clamp(16.0, 56.0);
                    let hdr_fill = [185, 198, 224, (150.0 * opacity) as u8];
                    self.fill_rect_aa(
                        tl.x as i32 + bw,
                        tl.y as i32 + bw,
                        br.x as i32 - bw,
                        (tl.y + hh) as i32,
                        hdr_fill,
                    );
                    let hdr_tc = ensure_contrast_against(text_col, alpha_blend_over(hdr_fill, canvas_bg));
                    let fpx = (12.5 * vp.zoom).clamp(10.0, 48.0);
                    let header_title = self.truncate_text_to_width(&node.title, fpx, (w - 20.0).max(24.0));
                    self.draw_text_aa(tl.x + 10.0, tl.y + hh * 0.5, &header_title, fpx, hdr_tc, false);
                }
                ShapeKind::ErTable => {
                    let hh = (28.0 * vp.zoom).clamp(18.0, 56.0);
                    let hdr_fill = [stroke[0], stroke[1], stroke[2], 235];
                    self.fill_rect_aa(
                        tl.x as i32 + bw,
                        tl.y as i32 + bw,
                        br.x as i32 - bw,
                        (tl.y + hh) as i32,
                        hdr_fill,
                    );
                    let hdr_tc = ensure_contrast_against([255, 255, 255, 255], hdr_fill);
                    let body_tc = ensure_contrast_against(text_col, alpha_blend_over(fill, canvas_bg));
                    let fpx = (12.5 * vp.zoom).clamp(10.0, 44.0);
                    let header_title = self.truncate_text_to_width(&node.title, fpx, (w - 16.0).max(24.0));
                    self.draw_text_aa(tl.x + 9.0, tl.y + hh * 0.5, &header_title, fpx, hdr_tc, false);
                    let rows = rustflow_core::parse_er_table_rows(&node.body);
                    let row_h = (21.0 * vp.zoom).clamp(14.0, 46.0);
                    let mut y = tl.y + hh + 3.0;
                    for row in rows {
                        if y + row_h * 0.7 > br.y - 2.0 {
                            break;
                        }
                        let prefix = if row.badge.is_empty() || row.badge == "-" {
                            "  ".to_string()
                        } else {
                            format!("[{}] ", row.badge)
                        };
                        let label = if row.col_type.is_empty() {
                            format!("{prefix}{}", row.name)
                        } else {
                            format!("{prefix}{} : {}", row.name, row.col_type)
                        };
                        let item_px = (10.5 * vp.zoom).clamp(9.0, 38.0);
                        let trimmed = self.truncate_text_to_width(&label, item_px, (w - 16.0).max(24.0));
                        self.draw_text_aa(tl.x + 8.0, y + row_h * 0.5, &trimmed, item_px, body_tc, false);
                        y += row_h;
                    }
                }
                ShapeKind::FolderTree => {
                    let hh = (24.0 * vp.zoom).clamp(16.0, 52.0);
                    let hdr_fill = [218, 224, 236, 255];
                    self.fill_rect_aa(
                        tl.x as i32 + bw,
                        tl.y as i32 + bw,
                        br.x as i32 - bw,
                        (tl.y + hh) as i32,
                        hdr_fill,
                    );
                    let hdr_tc = ensure_contrast_against(text_col, hdr_fill);
                    let body_tc = ensure_contrast_against(text_col, alpha_blend_over(fill, canvas_bg));
                    let fpx = (12.0 * vp.zoom).clamp(10.0, 44.0);
                    let header_title = self.truncate_text_to_width(&node.title, fpx, (w - 16.0).max(24.0));
                    self.draw_text_aa(tl.x + 8.0, tl.y + hh * 0.5, &header_title, fpx, hdr_tc, false);
                    let row_h = (20.0 * vp.zoom).clamp(14.0, 44.0);
                    let mut y = tl.y + hh + 4.0;
                    let mut hidden_depth: Option<u8> = None;
                    for item in &node.tree_items {
                        if let Some(hd) = hidden_depth {
                            if item.depth > hd {
                                continue;
                            } else {
                                hidden_depth = None;
                            }
                        }
                        if y + row_h > br.y - 2.0 {
                            break;
                        }
                        let indent = item.depth as f32 * 14.0 * vp.zoom;
                        let prefix = if item.is_folder {
                            if item.expanded { "v [D] " } else { "> [D] " }
                        } else {
                            "  [F] "
                        };
                        let item_px = (11.5 * vp.zoom).clamp(9.0, 40.0);
                        let item_text = self.truncate_text_to_width(
                            &format!("{prefix}{}", item.label),
                            item_px,
                            (w - 16.0 - indent).max(20.0),
                        );
                        self.draw_text_aa(
                            tl.x + 8.0 + indent,
                            y + row_h * 0.5,
                            &item_text,
                            item_px,
                            body_tc,
                            false,
                        );
                        if item.is_folder && !item.expanded {
                            hidden_depth = Some(item.depth);
                        }
                        y += row_h;
                    }
                }
                ShapeKind::Collapsible => {
                    let hh = (30.0 * vp.zoom).clamp(20.0, 64.0);
                    let hdr_fill = [220, 226, 238, 255];
                    self.fill_rect_aa(
                        tl.x as i32 + bw,
                        tl.y as i32 + bw,
                        br.x as i32 - bw,
                        (tl.y + hh) as i32,
                        hdr_fill,
                    );
                    let hdr_tc = ensure_contrast_against(text_col, hdr_fill);
                    let body_tc = ensure_contrast_against(text_col, alpha_blend_over(fill, canvas_bg));
                    let chev = if node.collapsed { ">" } else { "v" };
                    let fpx = (12.5 * vp.zoom).clamp(10.0, 44.0);
                    let header_title = self.truncate_text_to_width(
                        &format!("{chev} {}", node.title),
                        fpx,
                        (w - 20.0).max(24.0),
                    );
                    self.draw_text_aa(
                        tl.x + 10.0,
                        tl.y + hh * 0.5,
                        &header_title,
                        fpx,
                        hdr_tc,
                        false,
                    );
                    if !node.collapsed && !node.body.is_empty() {
                        let bpx = (11.0 * vp.zoom).clamp(9.0, 40.0);
                        let first_line = self.truncate_text_to_width(
                            node.body.lines().next().unwrap_or(""),
                            bpx,
                            (w - 20.0).max(24.0),
                        );
                        self.draw_text_aa(
                            tl.x + 10.0,
                            tl.y + hh + (14.0 * vp.zoom).clamp(10.0, 32.0),
                            &first_line,
                            bpx,
                            body_tc,
                            false,
                        );
                    }
                }
                ShapeKind::ImageNode => {
                    self.fill_rect_aa(
                        tl.x as i32 + 6,
                        tl.y as i32 + 6,
                        br.x as i32 - 6,
                        br.y as i32 - 6,
                        [230, 236, 245, 255],
                    );
                    let fpx = (12.0 * vp.zoom).clamp(10.0, 44.0);
                    let label = self.truncate_text_to_width(
                        &format!("[IMG] {}", node.title),
                        fpx,
                        (w - 18.0).max(24.0),
                    );
                    self.draw_text_aa(cx, cy, &label, fpx, [70, 82, 104, 255], true);
                }
                ShapeKind::SketchPad => {
                    let body_w = node.sketch_pad_body_rect();
                    let fit_w = node.sketch_fit_rect(body_w);
                    let btl = vp.world_to_screen(Point::new(body_w.x, body_w.y));
                    let ftl = vp.world_to_screen(Point::new(fit_w.x, fit_w.y));
                    let fbr = vp.world_to_screen(Point::new(fit_w.right(), fit_w.bottom()));
                    let fw = (fbr.x - ftl.x).max(1.0);
                    let fh = (fbr.y - ftl.y).max(1.0);
                    let hdr_bottom = (btl.y - (2.0 * vp.zoom).clamp(1.0, 6.0)).clamp(tl.y + 4.0, br.y);
                    self.fill_rect_aa(
                        tl.x.round() as i32 + 1,
                        tl.y.round() as i32 + 1,
                        br.x.round() as i32 - 1,
                        hdr_bottom.round() as i32,
                        [241, 245, 249, 230],
                    );
                    self.draw_thick_line_aa(
                        Point::new(tl.x, hdr_bottom),
                        Point::new(br.x, hdr_bottom),
                        [203, 213, 225, 255],
                        1,
                    );
                    let hdr_px = (11.5 * vp.zoom).clamp(9.0, 42.0);
                    let hdr_label = self.truncate_text_to_width(
                        &node.title,
                        hdr_px,
                        (w - 20.0).max(20.0),
                    );
                    self.draw_text_aa(
                        tl.x + (10.0 * vp.zoom).clamp(4.0, 18.0),
                        (tl.y + hdr_bottom) * 0.5,
                        &hdr_label,
                        hdr_px,
                        text_col,
                        false,
                    );
                    for sk in &node.sketch_strokes {
                        if sk.points.len() < 2 {
                            continue;
                        }
                        let base_col = rgba_u8(sk.color.r, sk.color.g, sk.color.b, sk.color.a);
                        let sw = (sk.width * vp.zoom).clamp(1.0, 48.0);
                        let has_p = sk.pressures.len() == sk.points.len();
                        let seg_p = |idx: usize| -> f32 {
                            if has_p {
                                ((sk.pressures[idx] + sk.pressures[idx + 1]) * 0.5).clamp(0.05, 1.0)
                            } else {
                                0.65
                            }
                        };
                        let p_mul = |p: f32| -> f32 { 0.25 + 1.15 * p };
                        let pts: Vec<Point> = sk
                            .points
                            .iter()
                            .map(|&[nx, ny]| Point::new(ftl.x + nx * fw, ftl.y + ny * fh))
                            .collect();
                        match sk.pen_style {
                            rustflow_core::PenStyle::Ballpoint => {
                                for (i, seg) in pts.windows(2).enumerate() {
                                    let pm = if has_p { p_mul(seg_p(i)) } else { 1.0 };
                                    let t = (sw * pm).round().max(1.0) as i32;
                                    self.draw_thick_line_aa(seg[0], seg[1], base_col, t);
                                }
                            }
                            rustflow_core::PenStyle::Marker => {
                                let col = [base_col[0], base_col[1], base_col[2], 232];
                                for (i, seg) in pts.windows(2).enumerate() {
                                    let pm = if has_p { p_mul(seg_p(i)) } else { 1.0 };
                                    let t = (sw * 2.1 * pm).round().max(2.0) as i32;
                                    self.draw_thick_line_aa(seg[0], seg[1], col, t);
                                }
                            }
                            rustflow_core::PenStyle::Highlighter => {
                                let col = [base_col[0], base_col[1], base_col[2], 84];
                                for (i, seg) in pts.windows(2).enumerate() {
                                    let pm = if has_p { 0.65 + 0.55 * seg_p(i) } else { 1.0 };
                                    let t = (sw * 3.6 * pm).round().max(3.0) as i32;
                                    self.draw_thick_line_aa(seg[0], seg[1], col, t);
                                }
                            }
                            rustflow_core::PenStyle::Calligraphy => {
                                for (i, seg) in pts.windows(2).enumerate() {
                                    let angle = (seg[1].y - seg[0].y).atan2(seg[1].x - seg[0].x);
                                    let nib = (angle - std::f32::consts::FRAC_PI_4).sin().abs();
                                    let pm = if has_p { p_mul(seg_p(i)) } else { 1.0 };
                                    let t = (sw * (0.38 + 1.45 * nib) * pm).round().max(1.0) as i32;
                                    self.draw_thick_line_aa(seg[0], seg[1], base_col, t);
                                }
                            }
                            rustflow_core::PenStyle::Dashed => {
                                let dash = (sw * 2.6).max(6.0);
                                let gap = (sw * 1.8).max(4.5);
                                let period = dash + gap;
                                let mut acc = 0.0_f32;
                                for (i, seg) in pts.windows(2).enumerate() {
                                    let dx = seg[1].x - seg[0].x;
                                    let dy = seg[1].y - seg[0].y;
                                    let d = dx.hypot(dy);
                                    if d < 0.01 {
                                        continue;
                                    }
                                    let pm = if has_p { p_mul(seg_p(i)) } else { 1.0 };
                                    let t = (sw * pm).round().max(1.0) as i32;
                                    let mut pos = 0.0_f32;
                                    while pos < d {
                                        let phase = acc % period;
                                        if phase < dash {
                                            let step = (dash - phase).min(d - pos);
                                            let p0 = Point::new(seg[0].x + dx * (pos / d), seg[0].y + dy * (pos / d));
                                            let p1 = Point::new(seg[0].x + dx * ((pos + step) / d), seg[0].y + dy * ((pos + step) / d));
                                            self.draw_thick_line_aa(p0, p1, base_col, t);
                                            pos += step;
                                            acc += step;
                                        } else {
                                            let step = (period - phase).min(d - pos);
                                            pos += step;
                                            acc += step;
                                        }
                                    }
                                }
                            }
                            rustflow_core::PenStyle::Dotted => {
                                let step = (sw * 2.1).max(4.5);
                                let mut acc = 0.0_f32;
                                let r0 = if has_p {
                                    (sw * 0.55 * p_mul(sk.pressures[0].clamp(0.05, 1.0))).round().max(1.0) as i32
                                } else {
                                    (sw * 0.55).round().max(1.0) as i32
                                };
                                self.fill_circle_aa(pts[0].x.round() as i32, pts[0].y.round() as i32, r0, base_col);
                                for (i, seg) in pts.windows(2).enumerate() {
                                    let dx = seg[1].x - seg[0].x;
                                    let dy = seg[1].y - seg[0].y;
                                    let d = dx.hypot(dy);
                                    if d < 0.01 {
                                        continue;
                                    }
                                    let pm = if has_p { p_mul(seg_p(i)) } else { 1.0 };
                                    let r = (sw * 0.55 * pm).round().max(1.0) as i32;
                                    let mut pos = step - acc;
                                    while pos <= d {
                                        let px = (seg[0].x + dx * (pos / d)).round() as i32;
                                        let py = (seg[0].y + dy * (pos / d)).round() as i32;
                                        self.fill_circle_aa(px, py, r, base_col);
                                        pos += step;
                                    }
                                    acc = d - (pos - step);
                                }
                            }
                            rustflow_core::PenStyle::Pencil => {
                                for (i, seg) in pts.windows(2).enumerate() {
                                    let p = seg_p(i);
                                    let a = if has_p {
                                        ((0.30 + 0.65 * p) * 210.0).clamp(38.0, 215.0) as u8
                                    } else {
                                        155
                                    };
                                    let pm = if has_p { p_mul(p) } else { 1.0 };
                                    let soft = [base_col[0], base_col[1], base_col[2], a];
                                    let t = (sw * 1.15 * pm).round().max(1.0) as i32;
                                    self.draw_thick_line_aa(seg[0], seg[1], soft, t);
                                }
                            }
                        }
                    }
                }
                ShapeKind::Timeline => {
                    let pad = (14.0 * vp.zoom).clamp(6.0, 28.0);
                    let hdr_h = (28.0 * vp.zoom).clamp(14.0, 48.0);
                    let title_px = (13.0 * vp.zoom).clamp(10.0, 26.0);
                    if !node.title.is_empty() {
                        self.draw_text_aa(tl.x + pad, tl.y + hdr_h * 0.56, &node.title, title_px, text_col, false);
                    }
                    let items = &node.timeline_items;
                    let n = items.len();
                    if n > 0 {
                        let track_y = tl.y + hdr_h + (h - hdr_h) * 0.44;
                        let x0 = tl.x + pad * 2.2;
                        let x1 = (br.x - pad * 2.2).max(x0 + 8.0);
                        self.draw_thick_line_aa(Point::new(x0, track_y), Point::new(x1, track_y), [203, 213, 225, 255], (3.0 * vp.zoom).round().max(2.0) as i32);
                        let nr = (8.0 * vp.zoom).round().clamp(4.0, 14.0) as i32;
                        for (i, item) in items.iter().enumerate() {
                            let frac = if n == 1 { 0.5 } else { i as f32 / (n - 1) as f32 };
                            let px = x0 + (x1 - x0) * frac;
                            let col = if item.progress >= 0.99 { [16, 185, 129, 255] } else if item.progress > 0.01 { [59, 130, 246, 255] } else { [148, 163, 184, 255] };
                            self.fill_circle_aa(px.round() as i32, track_y.round() as i32, nr, col);
                            if !item.date.is_empty() {
                                self.draw_text_aa(px, track_y - nr as f32 - 12.0 * vp.zoom, &item.date, (10.5 * vp.zoom).clamp(8.0, 18.0), [100, 116, 139, 255], true);
                            }
                            if !item.title.is_empty() {
                                self.draw_text_aa(px, track_y + nr as f32 + 12.0 * vp.zoom, &item.title, (11.5 * vp.zoom).clamp(9.0, 20.0), text_col, true);
                            }
                        }
                    }
                }
                ShapeKind::GanttChart => {
                    let pad = (12.0 * vp.zoom).clamp(6.0, 24.0);
                    let hdr_h = (28.0 * vp.zoom).clamp(14.0, 48.0);
                    if !node.title.is_empty() {
                        self.draw_text_aa(tl.x + pad, tl.y + hdr_h * 0.56, &node.title, (13.0 * vp.zoom).clamp(10.0, 26.0), text_col, false);
                    }
                    let label_w = (w * 0.28).clamp(40.0 * vp.zoom, 150.0 * vp.zoom);
                    let gx0 = tl.x + pad + label_w;
                    let gx1 = (br.x - pad).max(gx0 + 12.0);
                    let gy0 = tl.y + hdr_h + 4.0 * vp.zoom;
                    let gy1 = (br.y - pad).max(gy0 + 12.0);
                    let items = &node.timeline_items;
                    let n = items.len();
                    if n > 0 {
                        let row_h = (gy1 - gy0) / n as f32;
                        let bar_h = (row_h * 0.56).clamp(6.0, 28.0 * vp.zoom);
                        let pcols: [[u8; 4]; 5] = [[16, 185, 129, 255], [59, 130, 246, 255], [139, 92, 246, 255], [245, 158, 11, 255], [236, 72, 153, 255]];
                        for (i, item) in items.iter().enumerate() {
                            let rcy = gy0 + row_h * (i as f32 + 0.5);
                            self.draw_text_aa(tl.x + pad, rcy, &item.title, (11.0 * vp.zoom).clamp(8.0, 18.0), text_col, false);
                            let s0 = item.start.clamp(0.0, 0.95);
                            let sp = item.span.clamp(0.05, 1.0 - s0);
                            let bx0 = gx0 + (gx1 - gx0) * s0;
                            let bw_px = ((gx1 - gx0) * sp).max(6.0);
                            let bc = pcols[i % pcols.len()];
                            let bar_poly = rounded_rect_polygon(bx0, rcy - bar_h * 0.5, bw_px, bar_h, 4.0);
                            self.fill_polygon(&bar_poly, [bc[0], bc[1], bc[2], 70]);
                            let prog = item.progress.clamp(0.0, 1.0);
                            if prog > 0.01 {
                                let fill_poly = rounded_rect_polygon(bx0, rcy - bar_h * 0.5, bw_px * prog, bar_h, 4.0);
                                self.fill_polygon(&fill_poly, bc);
                            }
                        }
                    }
                }
                ShapeKind::ChartGraph => {
                    let pad = (12.0 * vp.zoom).clamp(6.0, 24.0);
                    let hdr_h = (28.0 * vp.zoom).clamp(14.0, 48.0);
                    if !node.title.is_empty() {
                        self.draw_text_aa(tl.x + pad, tl.y + hdr_h * 0.56, &node.title, (13.0 * vp.zoom).clamp(10.0, 26.0), text_col, false);
                    }
                    let pts = &node.chart_points;
                    let pcols: [[u8; 4]; 6] = [[59, 130, 246, 255], [16, 185, 129, 255], [139, 92, 246, 255], [245, 158, 11, 255], [236, 72, 153, 255], [14, 165, 233, 255]];
                    let px0 = tl.x + pad * 1.4;
                    let px1 = br.x - pad;
                    let py0 = tl.y + hdr_h + 6.0 * vp.zoom;
                    let py1 = br.y - pad * 2.0;
                    let pw = px1 - px0;
                    let ph = py1 - py0;
                    if !pts.is_empty() && pw > 16.0 && ph > 16.0 {
                        let max_v = pts.iter().map(|p| p.value.abs()).fold(1.0_f32, f32::max);
                        match node.chart_kind {
                            rustflow_core::ChartKind::Pie | rustflow_core::ChartKind::Donut => {
                                let total: f32 = pts.iter().map(|p| p.value.max(0.0)).sum::<f32>().max(0.001);
                                let rad = ((pw * 0.60).min(ph) * 0.46).max(8.0);
                                let pcx = px0 + pw * 0.30;
                                let pcy = py0 + ph * 0.5;
                                let mut ang = -std::f32::consts::FRAC_PI_2;
                                for (i, p) in pts.iter().enumerate() {
                                    let sweep = (p.value.max(0.0) / total) * std::f32::consts::TAU;
                                    if sweep > 0.01 {
                                        let segs = ((sweep * 14.0).ceil() as usize).clamp(3, 32);
                                        let mut poly = Vec::with_capacity(segs + 2);
                                        poly.push(Point::new(pcx, pcy));
                                        for s in 0..=segs {
                                            let a = ang + sweep * (s as f32 / segs as f32);
                                            poly.push(Point::new(pcx + rad * a.cos(), pcy + rad * a.sin()));
                                        }
                                        self.fill_polygon(&poly, pcols[i % pcols.len()]);
                                    }
                                    ang += sweep;
                                }
                                if matches!(node.chart_kind, rustflow_core::ChartKind::Donut) {
                                    self.fill_circle_aa(pcx.round() as i32, pcy.round() as i32, (rad * 0.54).round() as i32, fill);
                                }
                            }
                            rustflow_core::ChartKind::Bar => {
                                let slot = pw / pts.len() as f32;
                                let bw_px = (slot * 0.58).max(4.0);
                                for (i, p) in pts.iter().enumerate() {
                                    let bcx = px0 + slot * (i as f32 + 0.5);
                                    let bh = ((p.value.max(0.0) / max_v) * ph).max(2.0);
                                    let rpoly = rounded_rect_polygon(bcx - bw_px * 0.5, py1 - bh, bw_px, bh, 3.0);
                                    self.fill_polygon(&rpoly, pcols[i % pcols.len()]);
                                    self.draw_text_aa(bcx, py1 + 10.0 * vp.zoom, &p.label, (10.0 * vp.zoom).clamp(8.0, 16.0), text_col, true);
                                }
                            }
                            rustflow_core::ChartKind::Line | rustflow_core::ChartKind::Area => {
                                let n = pts.len();
                                let coords: Vec<Point> = pts.iter().enumerate().map(|(i, p)| {
                                    let fx = if n == 1 { 0.5 } else { i as f32 / (n - 1) as f32 };
                                    Point::new(px0 + pw * (0.06 + fx * 0.88), py1 - (p.value.max(0.0) / max_v) * ph)
                                }).collect();
                                if matches!(node.chart_kind, rustflow_core::ChartKind::Area) && coords.len() >= 2 {
                                    for w2 in coords.windows(2) {
                                        self.fill_polygon(&[w2[0], w2[1], Point::new(w2[1].x, py1), Point::new(w2[0].x, py1)], [59, 130, 246, 48]);
                                    }
                                }
                                if coords.len() >= 2 {
                                    self.draw_polyline_aa(&coords, pcols[0], 2);
                                }
                                for (pt, p) in coords.iter().zip(pts.iter()) {
                                    self.fill_circle_aa(pt.x.round() as i32, pt.y.round() as i32, 4, pcols[0]);
                                    self.draw_text_aa(pt.x, py1 + 10.0 * vp.zoom, &p.label, (10.0 * vp.zoom).clamp(8.0, 16.0), text_col, true);
                                }
                            }
                        }
                    }
                }
                _ => {}
            }
        }

        if !matches!(
            node.shape,
            ShapeKind::Section
                | ShapeKind::FolderTree
                | ShapeKind::ErTable
                | ShapeKind::Collapsible
                | ShapeKind::ImageNode
                | ShapeKind::SketchPad
                | ShapeKind::Timeline
                | ShapeKind::GanttChart
                | ShapeKind::ChartGraph
        ) {
            let font_px = (node.text_style.font_size * vp.zoom).clamp(10.0, 96.0);
            let max_text_w = (w - (14.0 * vp.zoom).clamp(8.0, 28.0)).max(24.0);
            if let Some(icon) = node.icon {
                let icon_text_col = ensure_contrast_against(text_col, canvas_bg);
                let has_body = !node.body.trim().is_empty();
                let icon_sz = (w.min(h * if has_body { 0.38 } else { 0.62 }))
                    .max(16.0);
                let iy = tl.y + (4.0 * vp.zoom).clamp(2.0, 16.0);
                let ix = cx - icon_sz * 0.5;
                let is_default_fill =
                    node.style.fill.r > 0.96 && node.style.fill.g > 0.96 && node.style.fill.b > 0.96;
                let badge_col = if is_default_fill {
                    let ac = raster_icon_accent(icon);
                    [ac[0], ac[1], ac[2], (ac[3] as f32 * node.style.opacity.clamp(0.08, 1.0)).round() as u8]
                } else {
                    [
                        (node.style.fill.r * 255.0).round() as u8,
                        (node.style.fill.g * 255.0).round() as u8,
                        (node.style.fill.b * 255.0).round() as u8,
                        (node.style.fill.a * node.style.opacity.clamp(0.08, 1.0) * 255.0).round() as u8,
                    ]
                };
                let icx = ix + icon_sz * 0.5;
                let icy = iy + icon_sz * 0.5;
                let badge_poly = match icon.canonical_shape() {
                    rustflow_core::SymbolShape::Cylinder | rustflow_core::SymbolShape::Circle => {
                        let r = icon_sz * 0.5;
                        (0..20)
                            .map(|i| {
                                let a = (i as f32) * std::f32::consts::TAU / 20.0;
                                Point::new(icx + r * a.cos(), icy + r * a.sin())
                            })
                            .collect()
                    }
                    rustflow_core::SymbolShape::Shield => {
                        let inset = icon_sz * 0.12;
                        vec![
                            Point::new(ix, iy + icon_sz * 0.14),
                            Point::new(icx, iy),
                            Point::new(ix + icon_sz, iy + icon_sz * 0.14),
                            Point::new(ix + icon_sz - inset * 0.5, iy + icon_sz * 0.68),
                            Point::new(icx, iy + icon_sz),
                            Point::new(ix + inset * 0.5, iy + icon_sz * 0.68),
                        ]
                    }
                    rustflow_core::SymbolShape::Hexagon => {
                        let inset = icon_sz * 0.23;
                        vec![
                            Point::new(ix + inset, iy),
                            Point::new(ix + icon_sz - inset, iy),
                            Point::new(ix + icon_sz, icy),
                            Point::new(ix + icon_sz - inset, iy + icon_sz),
                            Point::new(ix + inset, iy + icon_sz),
                            Point::new(ix, icy),
                        ]
                    }
                    rustflow_core::SymbolShape::Diamond => vec![
                        Point::new(icx, iy),
                        Point::new(ix + icon_sz, icy),
                        Point::new(icx, iy + icon_sz),
                        Point::new(ix, icy),
                    ],
                    rustflow_core::SymbolShape::Cloud => {
                        let rx = icon_sz * 0.5;
                        let ry = icon_sz * 0.38;
                        (0..16)
                            .map(|i| {
                                let a = (i as f32) * std::f32::consts::TAU / 16.0;
                                Point::new(icx + rx * a.cos(), icy + ry * a.sin())
                            })
                            .collect()
                    }
                    rustflow_core::SymbolShape::ServerSquare
                    | rustflow_core::SymbolShape::RoundedSquare => rounded_rect_polygon(
                        ix,
                        iy,
                        icon_sz,
                        icon_sz,
                        (icon_sz * 0.22).clamp(3.0, 48.0),
                    ),
                };
                if node.style.depth_25d > 0.5 {
                    let d = (node.style.depth_25d * vp.zoom).clamp(2.0, 48.0);
                    let steps = ((d * 0.45).round() as usize).clamp(3, 10);
                    let dx = d * 0.65;
                    let dy = d * 0.52;
                    for s in (1..=steps).rev() {
                        let t = s as f32 / steps as f32;
                        let f = 0.84 - 0.16 * t;
                        let scol = [
                            (badge_col[0] as f32 * f).clamp(0.0, 255.0).round() as u8,
                            (badge_col[1] as f32 * f).clamp(0.0, 255.0).round() as u8,
                            (badge_col[2] as f32 * f).clamp(0.0, 255.0).round() as u8,
                            badge_col[3],
                        ];
                        let shifted: Vec<Point> = badge_poly
                            .iter()
                            .map(|p| Point::new(p.x + dx * t, p.y + dy * t))
                            .collect();
                        self.fill_polygon(&shifted, scol);
                    }
                }
                self.fill_polygon(&badge_poly, badge_col);
                let mut badge_border = badge_poly;
                if let Some(&first) = badge_border.first() {
                    badge_border.push(first);
                }
                let is_default_stroke = (node.style.stroke.r - 0.82).abs() < 0.03
                    && (node.style.stroke.g - 0.85).abs() < 0.03
                    && (node.style.stroke.b - 0.90).abs() < 0.03
                    && (node.style.stroke_width - 1.5).abs() < 0.1;
                if !matches!(node.style.border_style, rustflow_core::BorderStyle::None) {
                    let (bcol, bwid) = if is_default_stroke {
                        ([0, 0, 0, (55.0 * node.style.opacity.clamp(0.08, 1.0)).round() as u8], 1)
                    } else {
                        (
                            [
                                (node.style.stroke.r * 255.0).round() as u8,
                                (node.style.stroke.g * 255.0).round() as u8,
                                (node.style.stroke.b * 255.0).round() as u8,
                                (node.style.stroke.a * node.style.opacity.clamp(0.08, 1.0) * 255.0).round() as u8,
                            ],
                            (node.style.stroke_width * vp.zoom).round().max(1.0) as i32,
                        )
                    };
                    self.draw_polyline_aa(&badge_border, bcol, bwid);
                }
                self.draw_symbol_icon_glyph(ix, iy, icon_sz, icon);
                let title_lines = self.wrap_text_lines(&node.title, font_px, max_text_w.max(icon_sz * 1.4), 2);
                let line_step = font_px * 1.2;
                let auto_ty = iy + icon_sz + font_px * 0.72 + (3.0 * vp.zoom).clamp(2.0, 8.0);
                let (mut title_x, mut title_y) = match node.text_style.position {
                    rustflow_core::NodeTextPosition::Auto => (cx, auto_ty),
                    rustflow_core::NodeTextPosition::Center => (cx, cy),
                    rustflow_core::NodeTextPosition::Top => (cx, tl.y + (10.0 * vp.zoom).clamp(6.0, 18.0) + font_px * 0.45),
                    rustflow_core::NodeTextPosition::Bottom => (cx, br.y - (10.0 * vp.zoom).clamp(6.0, 18.0) - font_px * 0.45),
                    rustflow_core::NodeTextPosition::Above => (cx, tl.y - font_px * 0.72 - 4.0),
                    rustflow_core::NodeTextPosition::Below => (cx, br.y + font_px * 0.72 + 4.0),
                    rustflow_core::NodeTextPosition::Left => (tl.x - (16.0 * vp.zoom).clamp(10.0, 28.0), cy),
                    rustflow_core::NodeTextPosition::Right => (br.x + (16.0 * vp.zoom).clamp(10.0, 28.0), cy),
                };
                title_x += node.text_style.offset_x * vp.zoom;
                title_y += node.text_style.offset_y * vp.zoom;
                for tline in &title_lines {
                    self.draw_text_aa(title_x, title_y, tline, font_px, icon_text_col, true);
                    title_y += line_step;
                }
                if has_body {
                    let body_px = (font_px * 0.80).clamp(9.0, 56.0);
                    let mut by = title_y + (3.0 * vp.zoom).clamp(2.0, 8.0);
                    for raw_line in node.body.lines() {
                        for line in self.wrap_text_lines(raw_line, body_px, max_text_w, 3) {
                            if by > br.y - 6.0 {
                                break;
                            }
                            self.draw_text_aa(cx, by, &line, body_px, icon_text_col, true);
                            by += body_px * 1.25;
                        }
                    }
                }
            } else if !node.body.trim().is_empty() {
                let effective_bg = if matches!(node.shape, ShapeKind::Actor | ShapeKind::Interface) {
                    canvas_bg
                } else {
                    alpha_blend_over(fill, canvas_bg)
                };
                let tc = ensure_contrast_against(text_col, effective_bg);
                let title_y = tl.y + (font_px * 0.85 + (6.0 * vp.zoom).clamp(4.0, 14.0));
                let title_line = self.truncate_text_to_width(&node.title, font_px, max_text_w);
                self.draw_text_aa(cx, title_y, &title_line, font_px, tc, true);
                let body_px = (font_px * 0.82).clamp(9.0, 64.0);
                let mut by = title_y + font_px * 0.65 + body_px * 0.65 + (4.0 * vp.zoom).clamp(3.0, 10.0);
                for raw_line in node.body.lines() {
                    for line in self.wrap_text_lines(raw_line, body_px, max_text_w, 4) {
                        if by > br.y - 6.0 {
                            break;
                        }
                        self.draw_text_aa(cx, by, &line, body_px, tc, true);
                        by += body_px * 1.28;
                    }
                }
            } else {
                let is_iso_caption = node.shape.is_isometric_25d() && !matches!(node.shape, ShapeKind::IsoPlatform);
                let effective_bg = if matches!(node.shape, ShapeKind::Actor | ShapeKind::Interface) || is_iso_caption {
                    canvas_bg
                } else {
                    alpha_blend_over(fill, canvas_bg)
                };
                let tc = ensure_contrast_against(text_col, effective_bg);
                let max_lines = if h >= font_px * 2.8 && !is_iso_caption { 2 } else { 1 };
                let lines = self.wrap_text_lines(&node.title, font_px, max_text_w, max_lines);
                let line_step = font_px * 1.22;
                let auto_y = if matches!(node.shape, ShapeKind::Actor) || is_iso_caption {
                    br.y - (8.0 * vp.zoom).clamp(6.0, 20.0)
                } else {
                    cy - (lines.len().saturating_sub(1) as f32) * line_step * 0.5
                };
                let (mut base_x, mut base_y) = match node.text_style.position {
                    rustflow_core::NodeTextPosition::Auto => (cx, auto_y),
                    rustflow_core::NodeTextPosition::Center => (cx, cy - (lines.len().saturating_sub(1) as f32) * line_step * 0.5),
                    rustflow_core::NodeTextPosition::Top => (cx, tl.y + (10.0 * vp.zoom).clamp(6.0, 18.0) + font_px * 0.45),
                    rustflow_core::NodeTextPosition::Bottom => (cx, br.y - (10.0 * vp.zoom).clamp(6.0, 18.0) - font_px * 0.45),
                    rustflow_core::NodeTextPosition::Above => (cx, tl.y - font_px * 0.72 - 4.0),
                    rustflow_core::NodeTextPosition::Below => (cx, br.y + font_px * 0.72 + 4.0),
                    rustflow_core::NodeTextPosition::Left => (tl.x - (16.0 * vp.zoom).clamp(10.0, 28.0), cy),
                    rustflow_core::NodeTextPosition::Right => (br.x + (16.0 * vp.zoom).clamp(10.0, 28.0), cy),
                };
                base_x += node.text_style.offset_x * vp.zoom;
                base_y += node.text_style.offset_y * vp.zoom;
                for (i, line) in lines.iter().enumerate() {
                    self.draw_text_aa(base_x, base_y + i as f32 * line_step, line, font_px, tc, true);
                }
            }
        }

        if !matches!(node.style.status_effect, rustflow_core::NodeStatusEffect::None) {
            use rustflow_core::NodeStatusEffect;
            let pulse = (time_seconds * 5.2).sin().abs();
            let br_r = (w.min(h) * 0.105).round().clamp(5.0, 9.0) as i32;
            let (bx, by) = if node.icon.is_some() {
                let has_body = !node.body.trim().is_empty();
                let icon_sz = (w.min(h * if has_body { 0.38 } else { 0.62 })).max(16.0);
                let iy = tl.y + (4.0 * vp.zoom).clamp(2.0, 16.0);
                ((cx + icon_sz * 0.44).round() as i32, (iy + icon_sz * 0.06).round() as i32)
            } else {
                ((br.x - 3.0).round() as i32, (tl.y + 3.0).round() as i32)
            };
            match node.style.status_effect {
                NodeStatusEffect::None => {}
                NodeStatusEffect::ErrorBlink => {
                    self.fill_circle_aa(bx, by, ((br_r as f32) * (1.22 + 0.38 * pulse)).round() as i32, [220, 38, 38, (45.0 + 80.0 * pulse).round() as u8]);
                    self.fill_circle_aa(bx, by, br_r, [220, 38, 38, 255]);
                    let xr = br_r as f32 * 0.42;
                    self.draw_thick_line_aa(Point::new(bx as f32 - xr, by as f32 - xr), Point::new(bx as f32 + xr, by as f32 + xr), [255, 255, 255, 255], 1);
                    self.draw_thick_line_aa(Point::new(bx as f32 + xr, by as f32 - xr), Point::new(bx as f32 - xr, by as f32 + xr), [255, 255, 255, 255], 1);
                }
                NodeStatusEffect::WarningBlink => {
                    self.fill_circle_aa(bx, by, ((br_r as f32) * (1.22 + 0.38 * pulse)).round() as i32, [245, 158, 11, (42.0 + 78.0 * pulse).round() as u8]);
                    let r = br_r as f32 * 1.12;
                    let tri = [
                        Point::new(bx as f32, by as f32 - r),
                        Point::new(bx as f32 + r * 0.94, by as f32 + r * 0.72),
                        Point::new(bx as f32 - r * 0.94, by as f32 + r * 0.72),
                    ];
                    self.fill_polygon(&tri, [245, 158, 11, 255]);
                    self.draw_thick_line_aa(Point::new(bx as f32, by as f32 - r * 0.40), Point::new(bx as f32, by as f32 + r * 0.14), [24, 24, 27, 255], 1);
                    self.fill_circle_aa(bx, (by as f32 + r * 0.42).round() as i32, 1, [24, 24, 27, 255]);
                }
            }
        }

        if node.instance_count > 1 && !node.is_section && !matches!(node.shape, ShapeKind::Section) {
            let badge_txt = format!("x{}", node.instance_count);
            let font_px = (9.5 * vp.zoom.sqrt()).clamp(8.5, 13.0);
            let tw = self.measure_text_width(&badge_txt, font_px);
            let pad_x = (5.0 * vp.zoom.sqrt()).clamp(4.0, 8.0);
            let pad_y = (2.5 * vp.zoom.sqrt()).clamp(2.0, 4.5);
            let pw = tw + pad_x * 2.0;
            let ph = font_px + pad_y * 2.0;
            let px = br.x - pw + (4.0 * vp.zoom).clamp(2.0, 6.0);
            let py = tl.y - ph * 0.45;
            self.render_shape_geometry(
                &ShapeKind::RoundedRect,
                px,
                py,
                pw,
                ph,
                [15, 118, 110, 240],
                [255, 255, 255, 220],
                1,
                (ph * 0.45).min(8.0),
                BorderStyle::Solid,
                0.0,
            );
            self.draw_text_aa(
                px + pw * 0.5,
                py + ph * 0.5,
                &badge_txt,
                font_px,
                [255, 255, 255, 255],
                true,
            );
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn render_shape_geometry(
        &mut self,
        shape: &ShapeKind,
        x: f32,
        y: f32,
        w: f32,
        h: f32,
        fill: [u8; 4],
        stroke: [u8; 4],
        bw: i32,
        corner_r: f32,
        bs: BorderStyle,
        dash_offset: f32,
    ) {
        let x2 = x + w;
        let y2 = y + h;
        let cx = x + w * 0.5;
        let cy = y + h * 0.5;
        match shape {
            ShapeKind::Diamond | ShapeKind::GatewayXor | ShapeKind::GatewayParallel => {
                let pts = vec![
                    Point::new(cx, y),
                    Point::new(x2, cy),
                    Point::new(cx, y2),
                    Point::new(x, cy),
                ];
                self.fill_polygon(&pts, fill);
                let mut closed = pts;
                closed.push(closed[0]);
                self.draw_styled_polyline(&closed, stroke, bw, bs, dash_offset);
                if matches!(shape, ShapeKind::GatewayXor) {
                    let d = w.min(h) * 0.16;
                    self.draw_thick_line_aa(Point::new(cx - d, cy - d), Point::new(cx + d, cy + d), stroke, bw);
                    self.draw_thick_line_aa(Point::new(cx + d, cy - d), Point::new(cx - d, cy + d), stroke, bw);
                } else if matches!(shape, ShapeKind::GatewayParallel) {
                    let d = w.min(h) * 0.18;
                    self.draw_thick_line_aa(Point::new(cx - d, cy), Point::new(cx + d, cy), stroke, bw);
                    self.draw_thick_line_aa(Point::new(cx, cy - d), Point::new(cx, cy + d), stroke, bw);
                }
            }
            ShapeKind::Ellipse | ShapeKind::TimerEvent => {
                let segs = 32;
                let rx = w * 0.5;
                let ry = h * 0.5;
                let mut pts = Vec::with_capacity(segs + 1);
                for i in 0..=segs {
                    let a = (i as f32 / segs as f32) * std::f32::consts::TAU;
                    pts.push(Point::new(cx + a.cos() * rx, cy + a.sin() * ry));
                }
                self.fill_polygon(&pts[..segs], fill);
                self.draw_styled_polyline(&pts, stroke, bw, bs, dash_offset);
                if matches!(shape, ShapeKind::TimerEvent) {
                    self.draw_thick_line_aa(Point::new(cx, cy), Point::new(cx, cy - ry * 0.55), stroke, bw);
                    self.draw_thick_line_aa(Point::new(cx, cy), Point::new(cx + rx * 0.4, cy), stroke, bw);
                }
            }
            ShapeKind::Hexagon => {
                let inset = w * 0.18;
                let pts = vec![
                    Point::new(x + inset, y),
                    Point::new(x2 - inset, y),
                    Point::new(x2, cy),
                    Point::new(x2 - inset, y2),
                    Point::new(x + inset, y2),
                    Point::new(x, cy),
                ];
                self.fill_polygon(&pts, fill);
                let mut closed = pts;
                closed.push(closed[0]);
                self.draw_styled_polyline(&closed, stroke, bw, bs, dash_offset);
            }
            ShapeKind::Parallelogram => {
                let sk = w * 0.16;
                let pts = vec![
                    Point::new(x + sk, y),
                    Point::new(x2, y),
                    Point::new(x2 - sk, y2),
                    Point::new(x, y2),
                ];
                self.fill_polygon(&pts, fill);
                let mut closed = pts;
                closed.push(closed[0]);
                self.draw_styled_polyline(&closed, stroke, bw, bs, dash_offset);
            }
            ShapeKind::ManualInput => {
                let slope = (h * 0.24).clamp(8.0, 22.0);
                let pts = vec![
                    Point::new(x, y + slope),
                    Point::new(x2, y),
                    Point::new(x2, y2),
                    Point::new(x, y2),
                ];
                self.fill_polygon(&pts, fill);
                let mut closed = pts;
                closed.push(closed[0]);
                self.draw_styled_polyline(&closed, stroke, bw, bs, dash_offset);
            }
            ShapeKind::OffPage => {
                let tip = (h * 0.28).clamp(10.0, 24.0);
                let pts = vec![
                    Point::new(x, y),
                    Point::new(x2, y),
                    Point::new(x2, y2 - tip),
                    Point::new(cx, y2),
                    Point::new(x, y2 - tip),
                ];
                self.fill_polygon(&pts, fill);
                let mut closed = pts;
                closed.push(closed[0]);
                self.draw_styled_polyline(&closed, stroke, bw, bs, dash_offset);
            }
            ShapeKind::Triangle => {
                let pts = vec![Point::new(cx, y), Point::new(x2, y2), Point::new(x, y2)];
                self.fill_polygon(&pts, fill);
                let mut closed = pts;
                closed.push(closed[0]);
                self.draw_styled_polyline(&closed, stroke, bw, bs, dash_offset);
            }
            ShapeKind::Delay => {
                let r = h * 0.5;
                let dcx = (x2 - r).max(x + 8.0);
                let mut pts = vec![Point::new(x, y), Point::new(dcx, y)];
                for i in 1..=16 {
                    let a = -std::f32::consts::FRAC_PI_2 + (i as f32 / 16.0) * std::f32::consts::PI;
                    pts.push(Point::new(dcx + a.cos() * r, cy + a.sin() * r));
                }
                pts.push(Point::new(x, y2));
                self.fill_polygon(&pts, fill);
                let mut closed = pts;
                closed.push(closed[0]);
                self.draw_styled_polyline(&closed, stroke, bw, bs, dash_offset);
            }
            ShapeKind::Shield => {
                let pts = vec![
                    Point::new(cx, y),
                    Point::new(x2, y + h * 0.18),
                    Point::new(x2 - w * 0.12, y2 - h * 0.24),
                    Point::new(cx, y2),
                    Point::new(x + w * 0.12, y2 - h * 0.24),
                    Point::new(x, y + h * 0.18),
                ];
                self.fill_polygon(&pts, fill);
                let mut closed = pts;
                closed.push(closed[0]);
                self.draw_styled_polyline(&closed, stroke, bw, bs, dash_offset);
            }
            ShapeKind::Document => {
                let wave = (h * 0.14).clamp(6.0, 18.0);
                let pts = vec![
                    Point::new(x, y),
                    Point::new(x2, y),
                    Point::new(x2, y2 - wave),
                    Point::new(x + w * 0.72, y2 - wave * 1.4),
                    Point::new(x + w * 0.3, y2),
                    Point::new(x, y2 - wave * 0.5),
                ];
                self.fill_polygon(&pts, fill);
                let mut closed = pts;
                closed.push(closed[0]);
                self.draw_styled_polyline(&closed, stroke, bw, bs, dash_offset);
            }
            ShapeKind::TextBox => {
                if fill[3] > 5 {
                    self.fill_rect_aa(x as i32, y as i32, x2 as i32, y2 as i32, fill);
                }
                if !matches!(bs, BorderStyle::None) {
                    let pts = vec![
                        Point::new(x, y),
                        Point::new(x2, y),
                        Point::new(x2, y2),
                        Point::new(x, y2),
                        Point::new(x, y),
                    ];
                    self.draw_styled_polyline(&pts, stroke, bw, bs, dash_offset);
                }
            }
            ShapeKind::Note => {
                let fold = (w.min(h) * 0.2).clamp(10.0, 22.0);
                let pts = vec![
                    Point::new(x, y),
                    Point::new(x2 - fold, y),
                    Point::new(x2, y + fold),
                    Point::new(x2, y2),
                    Point::new(x, y2),
                ];
                self.fill_polygon(&pts, fill);
                let mut closed = pts;
                closed.push(closed[0]);
                self.draw_styled_polyline(&closed, stroke, bw, bs, dash_offset);
                self.draw_thick_line_aa(Point::new(x2 - fold, y), Point::new(x2 - fold, y + fold), stroke, bw);
                self.draw_thick_line_aa(Point::new(x2 - fold, y + fold), Point::new(x2, y + fold), stroke, bw);
            }
            ShapeKind::Cylinder => {
                let cap_h = (h * 0.18).clamp(8.0, 22.0);
                self.fill_rect_aa(x as i32, (y + cap_h * 0.5) as i32, x2 as i32, (y2 - cap_h * 0.5) as i32, fill);
                let rx = w * 0.5;
                let ry = cap_h * 0.5;
                let mut top = Vec::with_capacity(25);
                let mut bot = Vec::with_capacity(13);
                for i in 0..=24 {
                    let a = (i as f32 / 24.0) * std::f32::consts::TAU;
                    top.push(Point::new(cx + a.cos() * rx, y + ry + a.sin() * ry));
                }
                for i in 0..=12 {
                    let a = (i as f32 / 12.0) * std::f32::consts::PI;
                    bot.push(Point::new(cx + a.cos() * rx, y2 - ry + a.sin() * ry));
                }
                self.fill_polygon(&top[..24], fill);
                self.fill_polygon(&bot, fill);
                self.draw_styled_polyline(&top, stroke, bw, bs, dash_offset);
                self.draw_styled_polyline(&bot, stroke, bw, bs, dash_offset);
                self.draw_thick_line_aa(Point::new(x, y + ry), Point::new(x, y2 - ry), stroke, bw);
                self.draw_thick_line_aa(Point::new(x2, y + ry), Point::new(x2, y2 - ry), stroke, bw);
            }
            ShapeKind::Cloud => {
                let r1 = (h * 0.34) as i32;
                let r2 = (h * 0.28) as i32;
                self.fill_circle_aa((cx - w * 0.22) as i32, (cy + 4.0) as i32, r2, fill);
                self.fill_circle_aa((cx + w * 0.22) as i32, (cy + 4.0) as i32, r2, fill);
                self.fill_circle_aa(cx as i32, (cy - 4.0) as i32, r1, fill);
                self.stroke_circle_aa((cx - w * 0.22) as i32, (cy + 4.0) as i32, r2, stroke, bw);
                self.stroke_circle_aa((cx + w * 0.22) as i32, (cy + 4.0) as i32, r2, stroke, bw);
                self.stroke_circle_aa(cx as i32, (cy - 4.0) as i32, r1, stroke, bw);
            }
            ShapeKind::Actor => {
                let top_pad = h * 0.055;
                let bottom_pad = h * 0.16;
                let hr = (h * 0.135).min(w * 0.28).max(1.5);
                let hc = Point::new(cx, y + top_pad + hr);
                let actor_stroke = if stroke[0] > 184 && stroke[1] > 184 && stroke[2] > 184 {
                    [30, 41, 59, stroke[3]]
                } else {
                    stroke
                };
                let actor_bw = bw.max(2);
                self.fill_circle_aa(hc.x as i32, hc.y as i32, hr as i32, fill);
                self.stroke_circle_aa(hc.x as i32, hc.y as i32, hr as i32, actor_stroke, actor_bw);
                let neck = hc.y + hr;
                let hip = y2 - h * 0.34;
                self.draw_thick_line_aa(Point::new(cx, neck), Point::new(cx, hip), actor_stroke, actor_bw);
                let arm_y = neck + (hip - neck) * 0.32;
                let arm_w = (w * 0.32).min(h * 0.28);
                self.draw_thick_line_aa(Point::new(cx - arm_w, arm_y), Point::new(cx + arm_w, arm_y), actor_stroke, actor_bw);
                let feet_y = y2 - bottom_pad;
                self.draw_thick_line_aa(Point::new(cx, hip), Point::new(cx - arm_w * 0.85, feet_y), actor_stroke, actor_bw);
                self.draw_thick_line_aa(Point::new(cx, hip), Point::new(cx + arm_w * 0.85, feet_y), actor_stroke, actor_bw);
            }
            ShapeKind::Subprocess => {
                self.fill_rect_aa(x as i32, y as i32, x2 as i32, y2 as i32, fill);
                let rect_pts = [
                    Point::new(x, y),
                    Point::new(x2, y),
                    Point::new(x2, y2),
                    Point::new(x, y2),
                    Point::new(x, y),
                ];
                self.draw_styled_polyline(&rect_pts, stroke, bw, bs, dash_offset);
                let bar = (w * 0.12).clamp(8.0, 20.0);
                self.draw_thick_line_aa(Point::new(x + bar, y), Point::new(x + bar, y2), stroke, bw);
                self.draw_thick_line_aa(Point::new(x2 - bar, y), Point::new(x2 - bar, y2), stroke, bw);
            }
            ShapeKind::Package => {
                let tab_h = (h * 0.22).clamp(12.0, 22.0);
                let tab_w = (w * 0.42).clamp(32.0, 120.0);
                self.fill_rect_aa(x as i32, y as i32, (x + tab_w) as i32, (y + tab_h) as i32, [214, 222, 240, 255]);
                self.stroke_rect_aa(x as i32, y as i32, (x + tab_w) as i32, (y + tab_h) as i32, stroke, bw);
                self.fill_rect_aa(x as i32, (y + tab_h) as i32, x2 as i32, y2 as i32, fill);
                self.stroke_rect_aa(x as i32, (y + tab_h) as i32, x2 as i32, y2 as i32, stroke, bw);
            }
            ShapeKind::Component => {
                let nw = 12.0;
                self.fill_rect_aa((x + nw * 0.5) as i32, y as i32, x2 as i32, y2 as i32, fill);
                self.stroke_rect_aa((x + nw * 0.5) as i32, y as i32, x2 as i32, y2 as i32, stroke, bw);
                for frac in [0.28, 0.68] {
                    let ny = y + h * frac - 5.0;
                    self.fill_rect_aa(x as i32, ny as i32, (x + nw) as i32, (ny + 10.0) as i32, fill);
                    self.stroke_rect_aa(x as i32, ny as i32, (x + nw) as i32, (ny + 10.0) as i32, stroke, bw);
                }
            }
            ShapeKind::IsoCube
            | ShapeKind::IsoServer
            | ShapeKind::IsoDatabase
            | ShapeKind::IsoPlatform
            | ShapeKind::IsoRouter
            | ShapeKind::IsoFirewall
            | ShapeKind::IsoLoadBalancer
            | ShapeKind::IsoDisk
            | ShapeKind::IsoLaptop
            | ShapeKind::IsoCloud => {
                let shade = |c: [u8; 4], f: f32| -> [u8; 4] {
                    [
                        (c[0] as f32 * f).clamp(0.0, 255.0).round() as u8,
                        (c[1] as f32 * f).clamp(0.0, 255.0).round() as u8,
                        (c[2] as f32 * f).clamp(0.0, 255.0).round() as u8,
                        c[3],
                    ]
                };
                let is_default_white = fill[0] > 245 && fill[1] > 245 && fill[2] > 245;
                let base = if !is_default_white {
                    fill
                } else {
                    let raw: [u8; 3] = match shape {
                        ShapeKind::IsoServer => [71, 85, 105],
                        ShapeKind::IsoDatabase => [59, 130, 246],
                        ShapeKind::IsoPlatform => [165, 180, 252],
                        ShapeKind::IsoRouter => [14, 165, 233],
                        ShapeKind::IsoLoadBalancer => [16, 185, 129],
                        ShapeKind::IsoFirewall => [239, 68, 68],
                        ShapeKind::IsoDisk => [100, 116, 139],
                        ShapeKind::IsoLaptop => [59, 130, 246],
                        ShapeKind::IsoCloud => [125, 211, 252],
                        _ => [99, 102, 241],
                    };
                    [raw[0], raw[1], raw[2], fill[3]]
                };
                let top_c = shade(base, 1.32);
                let left_c = shade(base, 0.96);
                let right_c = shade(base, 0.68);
                let rim_c = shade(base, 0.48);
                let white_detail = [255, 255, 255, 215];

                let model_h = if matches!(shape, ShapeKind::IsoPlatform) { h * 0.92 } else { h * 0.78 };
                let mcy = y + model_h * 0.5;
                let ellipse_pts = |ecx: f32, ecy: f32, rx: f32, ry: f32, segs: usize| -> Vec<Point> {
                    (0..segs)
                        .map(|i| {
                            let a = (i as f32) * std::f32::consts::TAU / (segs as f32);
                            Point::new(ecx + rx * a.cos(), ecy + ry * a.sin())
                        })
                        .collect()
                };

                match shape {
                    ShapeKind::IsoLoadBalancer => {
                        let rx = w * 0.44;
                        let ry = model_h * 0.25;
                        let ex = model_h * 0.26;
                        let top_cy = mcy - ex * 0.45;
                        let hex = |hy: f32| -> Vec<Point> {
                            (0..6)
                                .map(|i| {
                                    let a = (i as f32) * std::f32::consts::TAU / 6.0;
                                    Point::new(cx + rx * a.cos(), hy + ry * a.sin())
                                })
                                .collect()
                        };
                        let top_h = hex(top_cy);
                        let bot_h = hex(top_cy + ex);
                        let sh: Vec<Point> = bot_h.iter().map(|p| Point::new(p.x + 3.0, p.y + 6.0)).collect();
                        self.fill_polygon(&sh, [15, 23, 42, 34]);
                        for i in 0..3 {
                            let j = i + 1;
                            let col = if i == 0 { right_c } else if i == 1 { shade(base, 0.82) } else { left_c };
                            let quad = [top_h[i], top_h[j], bot_h[j], bot_h[i]];
                            self.fill_polygon(&quad, col);
                            self.draw_polyline_aa(&[quad[0], quad[1], quad[2], quad[3], quad[0]], rim_c, bw.min(2));
                        }
                        self.fill_polygon(&top_h, top_c);
                        let mut top_closed = top_h.clone();
                        top_closed.push(top_h[0]);
                        self.draw_polyline_aa(&top_closed, rim_c, bw.min(2));
                        self.draw_thick_line_aa(Point::new(cx - rx * 0.48, top_cy), Point::new(cx + rx * 0.48, top_cy), white_detail, 1);
                        self.draw_thick_line_aa(Point::new(cx, top_cy - ry * 0.52), Point::new(cx, top_cy + ry * 0.52), white_detail, 1);
                        self.fill_circle_aa(cx.round() as i32, top_cy.round() as i32, 3, [255, 255, 255, 255]);
                    }
                    ShapeKind::IsoDatabase | ShapeKind::IsoDisk | ShapeKind::IsoRouter => {
                        let rx = w * 0.42;
                        let ry = model_h * 0.19;
                        let body_h = if matches!(shape, ShapeKind::IsoDatabase) { model_h * 0.46 } else { model_h * 0.24 };
                        let top_cy = mcy - body_h * 0.45 + if matches!(shape, ShapeKind::IsoRouter) { model_h * 0.08 } else { 0.0 };
                        let bot_cy = top_cy + body_h;
                        let bot_ell = ellipse_pts(cx, bot_cy, rx, ry, 20);
                        let sh: Vec<Point> = bot_ell.iter().map(|p| Point::new(p.x + 3.0, p.y + 6.0)).collect();
                        self.fill_polygon(&sh, [15, 23, 42, 34]);
                        self.fill_polygon(&bot_ell, right_c);
                        self.fill_rect_aa((cx - rx) as i32, top_cy as i32, cx as i32, bot_cy as i32, left_c);
                        self.fill_rect_aa(cx as i32, top_cy as i32, (cx + rx) as i32, bot_cy as i32, right_c);
                        self.draw_thick_line_aa(Point::new(cx - rx, top_cy), Point::new(cx - rx, bot_cy), rim_c, bw.min(2));
                        self.draw_thick_line_aa(Point::new(cx + rx, top_cy), Point::new(cx + rx, bot_cy), rim_c, bw.min(2));
                        if matches!(shape, ShapeKind::IsoDatabase) {
                            for frac in [0.34_f32, 0.67] {
                                let ry_y = top_cy + body_h * frac;
                                self.draw_thick_line_aa(Point::new(cx - rx + 1.0, ry_y), Point::new(cx + rx - 1.0, ry_y), white_detail, 1);
                            }
                        }
                        let top_ell = ellipse_pts(cx, top_cy, rx, ry, 20);
                        self.fill_polygon(&top_ell, top_c);
                        let mut top_closed = top_ell.clone();
                        top_closed.push(top_ell[0]);
                        self.draw_polyline_aa(&top_closed, rim_c, bw.min(2));
                        if matches!(shape, ShapeKind::IsoDisk) {
                            self.stroke_circle_aa(cx.round() as i32, top_cy.round() as i32, (ry * 0.55).round() as i32, white_detail, 1);
                            self.fill_circle_aa(cx.round() as i32, top_cy.round() as i32, 3, [255, 255, 255, 255]);
                        } else if matches!(shape, ShapeKind::IsoRouter) {
                            let ar = rx * 0.48;
                            self.draw_thick_line_aa(Point::new(cx - ar, top_cy), Point::new(cx + ar, top_cy), white_detail, 1);
                            self.draw_thick_line_aa(Point::new(cx, top_cy - ry * 0.55), Point::new(cx, top_cy + ry * 0.55), white_detail, 1);
                            for ox in [-rx * 0.52, rx * 0.52] {
                                let a0 = Point::new(cx + ox, top_cy - ry * 0.30);
                                let a1 = Point::new(cx + ox, top_cy - ry * 0.30 - model_h * 0.30);
                                self.draw_thick_line_aa(a0, a1, rim_c, 2);
                                self.fill_circle_aa(a1.x.round() as i32, a1.y.round() as i32, 3, [56, 189, 248, 255]);
                            }
                        }
                    }
                    ShapeKind::IsoCloud => {
                        let base_y = mcy + model_h * 0.16;
                        let base_rx = w * 0.44;
                        let base_ry = model_h * 0.19;
                        self.fill_polygon(&ellipse_pts(cx + 3.0, base_y + 8.0, base_rx, base_ry, 18), [15, 23, 42, 34]);
                        self.fill_polygon(&ellipse_pts(cx, base_y + 4.0, base_rx, base_ry, 18), right_c);
                        self.fill_polygon(&ellipse_pts(cx, base_y, base_rx, base_ry, 18), left_c);
                        for (ox, oy, rad) in [(-w * 0.21, -model_h * 0.02, w * 0.22), (w * 0.21, 0.0, w * 0.20), (0.0, -model_h * 0.12, w * 0.26)] {
                            self.fill_circle_aa((cx + ox).round() as i32, (mcy + oy).round() as i32, rad.round() as i32, top_c);
                            self.stroke_circle_aa((cx + ox).round() as i32, (mcy + oy).round() as i32, rad.round() as i32, rim_c, 1);
                        }
                    }
                    ShapeKind::IsoLaptop => {
                        let ky = mcy + model_h * 0.20;
                        let kw = w * 0.44;
                        let kh = model_h * 0.18;
                        let base_pts = [
                            Point::new(cx - kw * 0.72, ky - kh),
                            Point::new(cx + kw * 0.72, ky - kh),
                            Point::new(cx + kw, ky + kh),
                            Point::new(cx - kw, ky + kh),
                        ];
                        self.fill_polygon(&base_pts, left_c);
                        self.draw_polyline_aa(&[base_pts[0], base_pts[1], base_pts[2], base_pts[3], base_pts[0]], rim_c, bw.min(2));
                        let scr_h = model_h * 0.48;
                        let scr = [
                            Point::new(cx - kw * 0.72, ky - kh),
                            Point::new(cx + kw * 0.72, ky - kh),
                            Point::new(cx + kw * 0.72, ky - kh - scr_h),
                            Point::new(cx - kw * 0.72, ky - kh - scr_h),
                        ];
                        self.fill_polygon(&scr, [30, 41, 59, 255]);
                        self.fill_rect_aa((cx - kw * 0.60) as i32, (ky - kh - scr_h * 0.88) as i32, (cx + kw * 0.60) as i32, (ky - kh - 3.0) as i32, [56, 189, 248, 255]);
                    }
                    _ => {
                        let w2 = w * 0.44;
                        let h_top = match shape {
                            ShapeKind::IsoPlatform => model_h * 0.36,
                            ShapeKind::IsoServer => model_h * 0.20,
                            ShapeKind::IsoFirewall => model_h * 0.18,
                            _ => model_h * 0.27,
                        };
                        let extrude = match shape {
                            ShapeKind::IsoPlatform => model_h * 0.14,
                            ShapeKind::IsoServer => model_h * 0.56,
                            ShapeKind::IsoFirewall => model_h * 0.46,
                            _ => model_h * 0.40,
                        };
                        let top_y = y + (model_h - (h_top * 2.0 + extrude)).max(4.0) * 0.5;
                        let p_top = Point::new(cx, top_y);
                        let p_right = Point::new(cx + w2, top_y + h_top);
                        let p_mid = Point::new(cx, top_y + h_top * 2.0);
                        let p_left = Point::new(cx - w2, top_y + h_top);
                        let b_right = Point::new(p_right.x, p_right.y + extrude);
                        let b_mid = Point::new(p_mid.x, p_mid.y + extrude);
                        let b_left = Point::new(p_left.x, p_left.y + extrude);

                        let sh = [
                            Point::new(p_top.x + 3.0, p_top.y + extrude + 6.0),
                            Point::new(b_right.x + 3.0, b_right.y + 6.0),
                            Point::new(b_mid.x + 3.0, b_mid.y + 6.0),
                            Point::new(b_left.x + 3.0, b_left.y + 6.0),
                        ];
                        self.fill_polygon(&sh, [15, 23, 42, 34]);
                        self.fill_polygon(&[p_left, p_mid, b_mid, b_left], left_c);
                        self.fill_polygon(&[p_mid, p_right, b_right, b_mid], right_c);
                        self.fill_polygon(&[p_top, p_right, p_mid, p_left], top_c);
                        self.draw_polyline_aa(&[p_left, p_mid, b_mid, b_left, p_left], rim_c, bw.min(2));
                        self.draw_polyline_aa(&[p_mid, p_right, b_right, b_mid, p_mid], rim_c, bw.min(2));
                        self.draw_polyline_aa(&[p_top, p_right, p_mid, p_left, p_top], rim_c, bw.min(2));

                        if matches!(shape, ShapeKind::IsoServer) {
                            for i in 1..=3 {
                                let f = i as f32 / 4.0;
                                let ly = p_left.y + extrude * f;
                                let my = p_mid.y + extrude * f;
                                self.draw_thick_line_aa(Point::new(p_left.x + 3.0, ly), Point::new(p_mid.x - 3.0, my), white_detail, 1);
                                let led = if i == 1 { [34, 197, 94, 255] } else { [56, 189, 248, 255] };
                                self.fill_circle_aa((p_left.x + (p_mid.x - p_left.x) * 0.22).round() as i32, (ly - 3.0).round() as i32, 2, led);
                            }
                        } else if matches!(shape, ShapeKind::IsoFirewall) {
                            for f in [0.33, 0.66] {
                                let ly = p_left.y + extrude * f;
                                let my = p_mid.y + extrude * f;
                                let ry = p_right.y + extrude * f;
                                self.draw_thick_line_aa(Point::new(p_left.x, ly), Point::new(p_mid.x, my), white_detail, 1);
                                self.draw_thick_line_aa(Point::new(p_mid.x, my), Point::new(p_right.x, ry), white_detail, 1);
                            }
                        }
                    }
                }
            }
            ShapeKind::Interface => {
                let r = (h * 0.28).clamp(10.0, 24.0);
                let icx = x + r + 8.0;
                self.fill_circle_aa(icx as i32, cy as i32, r as i32, fill);
                self.stroke_circle_aa(icx as i32, cy as i32, r as i32, stroke, bw);
                self.draw_thick_line_aa(Point::new(icx + r, cy), Point::new(x2 - 4.0, cy), stroke, bw);
            }
            ShapeKind::Server => {
                self.fill_rect_aa(x as i32, y as i32, x2 as i32, y2 as i32, fill);
                self.stroke_rect_aa(x as i32, y as i32, x2 as i32, y2 as i32, stroke, bw);
                for frac in [0.33, 0.66] {
                    self.draw_thick_line_aa(Point::new(x, y + h * frac), Point::new(x2, y + h * frac), stroke, bw);
                }
                for frac in [0.16, 0.5, 0.83] {
                    self.fill_circle_aa((x2 - 12.0) as i32, (y + h * frac) as i32, 3, [16, 185, 129, 255]);
                }
            }
            ShapeKind::Firewall => {
                self.fill_rect_aa(x as i32, y as i32, x2 as i32, y2 as i32, fill);
                self.stroke_rect_aa(x as i32, y as i32, x2 as i32, y2 as i32, stroke, bw);
                for r in 1..3 {
                    let ly = y + h * (r as f32 / 3.0);
                    self.draw_thick_line_aa(Point::new(x, ly), Point::new(x2, ly), stroke, bw);
                }
            }
            ShapeKind::Queue => {
                let pts = rounded_rect_polygon(x, y, w, h, corner_r);
                self.fill_polygon(&pts, fill);
                let mut closed = pts;
                closed.push(closed[0]);
                self.draw_styled_polyline(&closed, stroke, bw, bs, dash_offset);
                for frac in [0.28, 0.52, 0.76] {
                    self.draw_thick_line_aa(Point::new(x + w * frac, y + 2.0), Point::new(x + w * frac, y2 - 2.0), stroke, bw);
                }
            }
            _ => {
                let pts = rounded_rect_polygon(x, y, w, h, corner_r);
                self.fill_polygon(&pts, fill);
                let mut closed = pts;
                closed.push(closed[0]);
                self.draw_styled_polyline(&closed, stroke, bw, bs, dash_offset);
            }
        }
    }

    fn fill_polygon(&mut self, pts: &[Point], color: [u8; 4]) {
        if pts.len() < 3 || color[3] == 0 {
            return;
        }
        let min_y = pts.iter().map(|p| p.y).fold(f32::INFINITY, f32::min).floor() as i32;
        let max_y = pts.iter().map(|p| p.y).fold(f32::NEG_INFINITY, f32::max).ceil() as i32;
        let mut xs = Vec::with_capacity(pts.len());
        for y in min_y.max(0)..=max_y.min(self.height as i32 - 1) {
            let fy = y as f32 + 0.5;
            xs.clear();
            let n = pts.len();
            for i in 0..n {
                let a = pts[i];
                let b = pts[(i + 1) % n];
                if (a.y <= fy && b.y > fy) || (b.y <= fy && a.y > fy) {
                    let t = (fy - a.y) / (b.y - a.y);
                    xs.push(a.x + t * (b.x - a.x));
                }
            }
            xs.sort_by(|a, b| a.total_cmp(b));
            for pair in xs.chunks_exact(2) {
                let x0 = pair[0].floor().max(0.0) as i32;
                let x1 = pair[1].ceil().min(self.width as f32 - 1.0) as i32;
                for x in x0..=x1 {
                    self.blend_pixel(x, y, color);
                }
            }
        }
    }

    fn fill_rect_aa(&mut self, x0: i32, y0: i32, x1: i32, y1: i32, color: [u8; 4]) {
        for y in y0.max(0)..=y1.min(self.height as i32 - 1) {
            for x in x0.max(0)..=x1.min(self.width as i32 - 1) {
                self.blend_pixel(x, y, color);
            }
        }
    }

    fn stroke_rect_aa(&mut self, x0: i32, y0: i32, x1: i32, y1: i32, color: [u8; 4], bw: i32) {
        let pts = [
            Point::new(x0 as f32, y0 as f32),
            Point::new(x1 as f32, y0 as f32),
            Point::new(x1 as f32, y1 as f32),
            Point::new(x0 as f32, y1 as f32),
            Point::new(x0 as f32, y0 as f32),
        ];
        for seg in pts.windows(2) {
            self.draw_thick_line_aa(seg[0], seg[1], color, bw);
        }
    }

    fn fill_circle_aa(&mut self, cx: i32, cy: i32, r: i32, color: [u8; 4]) {
        if r < 0 || color[3] == 0 || self.width == 0 || self.height == 0 {
            return;
        }
        let r = (r as i64).min(crate::MAX_FRAMEBUFFER_DIM as i64);
        let cx = cx as i64;
        let cy = cy as i64;
        let r2 = r * r;
        let x0 = (cx - r).max(0);
        let x1 = (cx + r).min(self.width as i64 - 1);
        let y0 = (cy - r).max(0);
        let y1 = (cy + r).min(self.height as i64 - 1);
        if x0 > x1 || y0 > y1 {
            return;
        }
        for y in y0..=y1 {
            let dy = y - cy;
            let dy2 = dy * dy;
            for x in x0..=x1 {
                let dx = x - cx;
                if dx * dx + dy2 <= r2 {
                    self.blend_pixel(x as i32, y as i32, color);
                }
            }
        }
    }

    fn stroke_circle_aa(&mut self, cx: i32, cy: i32, r: i32, color: [u8; 4], bw: i32) {
        let segs = 28;
        let mut pts = Vec::with_capacity(segs + 1);
        for i in 0..=segs {
            let a = (i as f32 / segs as f32) * std::f32::consts::TAU;
            pts.push(Point::new(cx as f32 + a.cos() * r as f32, cy as f32 + a.sin() * r as f32));
        }
        for seg in pts.windows(2) {
            self.draw_thick_line_aa(seg[0], seg[1], color, bw);
        }
    }

    fn draw_thick_line_aa(&mut self, a: Point, b: Point, color: [u8; 4], thickness: i32) {
        if color[3] == 0 || self.width == 0 || self.height == 0 {
            return;
        }
        let thickness = thickness.clamp(1, 64);
        let half = (thickness - 1) / 2;
        let margin = half as f32 + 2.0;
        let Some((ca, cb, _)) = clip_segment_to_rect(
            a,
            b,
            -margin,
            -margin,
            self.width as f32 + margin,
            self.height as f32 + margin,
        ) else {
            return;
        };
        let mut x0 = ca.x.round() as i64;
        let mut y0 = ca.y.round() as i64;
        let x1 = cb.x.round() as i64;
        let y1 = cb.y.round() as i64;
        let dx = (x1 - x0).abs();
        let sx: i64 = if x0 < x1 { 1 } else { -1 };
        let dy = -(y1 - y0).abs();
        let sy: i64 = if y0 < y1 { 1 } else { -1 };
        let mut err = dx + dy;
        let half64 = half as i64;
        let max_x = self.width as i64;
        let max_y = self.height as i64;
        loop {
            for oy in -half64..=half64 {
                let py = y0 + oy;
                if py < 0 || py >= max_y {
                    continue;
                }
                for ox in -half64..=half64 {
                    let px = x0 + ox;
                    if px >= 0 && px < max_x {
                        self.blend_pixel(px as i32, py as i32, color);
                    }
                }
            }
            if x0 == x1 && y0 == y1 {
                break;
            }
            let e2 = 2 * err;
            if e2 >= dy {
                err += dy;
                x0 += sx;
            }
            if e2 <= dx {
                err += dx;
                y0 += sy;
            }
        }
    }

    fn draw_dashed_polyline_aa(
        &mut self,
        pts: &[Point],
        color: [u8; 4],
        thickness: i32,
        dash: f32,
        gap: f32,
        offset: f32,
    ) {
        if color[3] == 0 || self.width == 0 || self.height == 0 {
            return;
        }
        let dash = if dash.is_finite() {
            dash.clamp(0.5, 500.0)
        } else {
            8.0
        };
        let gap = if gap.is_finite() {
            gap.clamp(0.5, 500.0)
        } else {
            5.0
        };
        let period = (dash + gap).max(2.0);
        let safe_offset = if offset.is_finite() { offset } else { 0.0 };
        let mut acc = safe_offset.rem_euclid(period);
        let thickness = thickness.clamp(1, 64);
        let margin = ((thickness - 1) / 2) as f32 + 2.0;
        let min_x = -margin;
        let min_y = -margin;
        let max_x = self.width as f32 + margin;
        let max_y = self.height as f32 + margin;

        for seg in pts.windows(2) {
            let raw_a = seg[0];
            let raw_b = seg[1];
            if !raw_a.x.is_finite()
                || !raw_a.y.is_finite()
                || !raw_b.x.is_finite()
                || !raw_b.y.is_finite()
            {
                continue;
            }
            let full_len = (raw_b.x as f64 - raw_a.x as f64).hypot(raw_b.y as f64 - raw_a.y as f64);
            if !full_len.is_finite() || full_len < 0.1 {
                continue;
            }
            if let Some((a, b, t0)) = clip_segment_to_rect(raw_a, raw_b, min_x, min_y, max_x, max_y) {
                let len = a.distance_to(b);
                if len.is_finite() && len >= 0.1 {
                    let seg_acc = ((acc as f64 + (t0 as f64 * full_len))
                        .rem_euclid(period as f64)) as f32;
                    let ux = (b.x - a.x) / len;
                    let uy = (b.y - a.y) / len;
                    let mut pos = 0.0_f32;
                    while pos < len {
                        let phase = (seg_acc + pos).rem_euclid(period);
                        if phase < dash {
                            let step = (dash - phase).max(0.5);
                            let next_pos = (pos + step).min(len);
                            let p0 = Point::new(a.x + ux * pos, a.y + uy * pos);
                            let p1 = Point::new(a.x + ux * next_pos, a.y + uy * next_pos);
                            self.draw_thick_line_aa(p0, p1, color, thickness);
                            pos = next_pos;
                        } else {
                            let step = (period - phase).max(0.5);
                            pos = (pos + step).min(len);
                        }
                    }
                }
            }
            acc = ((acc as f64 + full_len).rem_euclid(period as f64)) as f32;
        }
    }

    fn draw_styled_polyline(
        &mut self,
        pts: &[Point],
        color: [u8; 4],
        bw: i32,
        style: BorderStyle,
        dash_offset: f32,
    ) {
        match style {
            BorderStyle::None => {}
            BorderStyle::Solid => {
                for seg in pts.windows(2) {
                    self.draw_thick_line_aa(seg[0], seg[1], color, bw);
                }
            }
            BorderStyle::Double => {
                for seg in pts.windows(2) {
                    self.draw_thick_line_aa(seg[0], seg[1], color, bw + 2);
                    self.draw_thick_line_aa(seg[0], seg[1], [255, 255, 255, 255], bw.max(1));
                }
            }
            BorderStyle::Dashed => self.draw_dashed_polyline_aa(pts, color, bw, 8.0, 5.0, dash_offset),
            BorderStyle::Dotted => self.draw_dashed_polyline_aa(pts, color, bw, 2.5, 4.0, dash_offset),
            BorderStyle::DashDot => self.draw_dashed_polyline_aa(pts, color, bw, 9.0, 4.0, dash_offset),
        }
    }

    fn draw_arrow_styled(
        &mut self,
        tip: Point,
        prev: Point,
        color: [u8; 4],
        style: EdgeArrowStyle,
        size: f32,
    ) {
        let len = tip.distance_to(prev);
        if len < 0.1 {
            return;
        }
        let dx = (tip.x - prev.x) / len;
        let dy = (tip.y - prev.y) / len;
        let px = -dy;
        let py = dx;
        match style {
            EdgeArrowStyle::None => {}
            EdgeArrowStyle::OneWay | EdgeArrowStyle::TwoWay => {
                let p1 = Point::new(tip.x - dx * size + px * size * 0.52, tip.y - dy * size + py * size * 0.52);
                let p2 = Point::new(tip.x - dx * size - px * size * 0.52, tip.y - dy * size - py * size * 0.52);
                self.fill_polygon(&[tip, p1, p2], color);
            }
            EdgeArrowStyle::Open => {
                let p1 = Point::new(tip.x - dx * size + px * size * 0.55, tip.y - dy * size + py * size * 0.55);
                let p2 = Point::new(tip.x - dx * size - px * size * 0.55, tip.y - dy * size - py * size * 0.55);
                self.draw_thick_line_aa(tip, p1, color, 2);
                self.draw_thick_line_aa(tip, p2, color, 2);
            }
            EdgeArrowStyle::Diamond => {
                let mid = Point::new(tip.x - dx * size * 0.6, tip.y - dy * size * 0.6);
                let back = Point::new(tip.x - dx * size * 1.2, tip.y - dy * size * 1.2);
                let p1 = Point::new(mid.x + px * size * 0.42, mid.y + py * size * 0.42);
                let p2 = Point::new(mid.x - px * size * 0.42, mid.y - py * size * 0.42);
                self.fill_polygon(&[tip, p1, back, p2], color);
            }
        }
    }

    fn measure_text_width(&self, text: &str, font_px: f32) -> f32 {
        if ui_fonts().is_empty() {
            return text.chars().count() as f32 * font_px * 0.55;
        }
        let mut w = 0.0_f32;
        let mut prev: Option<(usize, GlyphId)> = None;
        for ch in text.chars() {
            let Some((fidx, font, gid)) = pick_font_for_char(ch) else {
                continue;
            };
            let scaled = font.as_scaled(px_scale_for_em(&font, font_px));
            if let Some((pf, pg)) = prev {
                if pf == fidx {
                    w += scaled.kern(pg, gid);
                }
            }
            w += scaled.h_advance(gid);
            prev = Some((fidx, gid));
        }
        w
    }

    fn truncate_text_to_width(&self, text: &str, font_px: f32, max_width: f32) -> String {
        if text.is_empty() || self.measure_text_width(text, font_px) <= max_width {
            return text.to_string();
        }
        let ellipsis = "...";
        let ell_w = self.measure_text_width(ellipsis, font_px);
        let budget = (max_width - ell_w).max(0.0);
        let mut out = String::new();
        if ui_fonts().is_empty() {
            let char_w = (font_px * 0.55).max(1e-3);
            let mut w = 0.0_f32;
            for ch in text.chars() {
                if w + char_w > budget {
                    break;
                }
                out.push(ch);
                w += char_w;
            }
        } else {
            let mut w = 0.0_f32;
            let mut prev: Option<(usize, GlyphId)> = None;
            for ch in text.chars() {
                let Some((fidx, font, gid)) = pick_font_for_char(ch) else {
                    out.push(ch);
                    continue;
                };
                let scaled = font.as_scaled(px_scale_for_em(&font, font_px));
                let mut delta = scaled.h_advance(gid);
                if let Some((pf, pg)) = prev {
                    if pf == fidx {
                        delta += scaled.kern(pg, gid);
                    }
                }
                if w + delta > budget {
                    break;
                }
                w += delta;
                out.push(ch);
                prev = Some((fidx, gid));
            }
        }
        if out.is_empty() {
            text.chars().take(1).collect()
        } else {
            format!("{}{ellipsis}", out.trim_end())
        }
    }

    fn wrap_text_lines(
        &self,
        text: &str,
        font_px: f32,
        max_width: f32,
        max_lines: usize,
    ) -> Vec<String> {
        let max_lines = max_lines.max(1);
        let trimmed = text.trim();
        if trimmed.is_empty() {
            return Vec::new();
        }
        if max_lines == 1 || self.measure_text_width(trimmed, font_px) <= max_width {
            return vec![self.truncate_text_to_width(trimmed, font_px, max_width)];
        }
        let mut lines: Vec<String> = Vec::new();
        let mut current = String::new();
        let words: Vec<&str> = trimmed.split_whitespace().collect();
        let mut idx = 0;
        while idx < words.len() {
            if lines.len() + 1 == max_lines {
                let rest = if current.is_empty() {
                    words[idx..].join(" ")
                } else {
                    format!("{current} {}", words[idx..].join(" "))
                };
                lines.push(self.truncate_text_to_width(&rest, font_px, max_width));
                return lines;
            }
            let word = words[idx];
            let candidate = if current.is_empty() {
                word.to_string()
            } else {
                format!("{current} {word}")
            };
            if self.measure_text_width(&candidate, font_px) <= max_width {
                current = candidate;
                idx += 1;
            } else if current.is_empty() {
                lines.push(self.truncate_text_to_width(word, font_px, max_width));
                idx += 1;
            } else {
                lines.push(std::mem::take(&mut current));
            }
        }
        if !current.is_empty() && lines.len() < max_lines {
            lines.push(self.truncate_text_to_width(&current, font_px, max_width));
        }
        lines
    }

    fn draw_text_aa(
        &mut self,
        anchor_x: f32,
        anchor_y: f32,
        text: &str,
        font_px: f32,
        color: [u8; 4],
        centered: bool,
    ) {
        let Some(primary) = ui_fonts().first() else {
            return;
        };
        let primary_scaled = primary.as_scaled(px_scale_for_em(primary, font_px));
        let total_w = self.measure_text_width(text, font_px);
        let mut cursor_x = if centered {
            (anchor_x - total_w * 0.5).round()
        } else {
            anchor_x.round()
        };
        let baseline_y = (anchor_y + (primary_scaled.ascent() + primary_scaled.descent()) * 0.5).round();
        let mut prev: Option<(usize, GlyphId)> = None;
        for ch in text.chars() {
            let Some((fidx, font, gid)) = pick_font_for_char(ch) else {
                continue;
            };
            let scale = px_scale_for_em(&font, font_px);
            let scaled = font.as_scaled(scale);
            if let Some((pf, pg)) = prev {
                if pf == fidx {
                    cursor_x += scaled.kern(pg, gid);
                }
            }
            let glyph = gid.with_scale_and_position(scale, ab_glyph::point(cursor_x, baseline_y));
            if let Some(outlined) = font.outline_glyph(glyph) {
                let bb = outlined.px_bounds();
                let ox = bb.min.x.floor() as i32;
                let oy = bb.min.y.floor() as i32;
                outlined.draw(|gx, gy, cov| {
                    let alpha = (boost_glyph_coverage(cov) * color[3] as f32).round() as u8;
                    if alpha > 0 {
                        self.blend_pixel(
                            ox + gx as i32,
                            oy + gy as i32,
                            [color[0], color[1], color[2], alpha],
                        );
                    }
                });
            }
            cursor_x += scaled.h_advance(gid);
            prev = Some((fidx, gid));
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn draw_text_along_path_aa(
        &mut self,
        screen_pts: &[Point],
        text: &str,
        font_px: f32,
        t_pos: f32,
        offset_y: f32,
        color: [u8; 4],
        bg_color: [u8; 4],
        show_bg: bool,
    ) {
        let Some(primary) = ui_fonts().first() else {
            return;
        };
        if screen_pts.len() < 2 || text.is_empty() {
            return;
        }
        let mut path = screen_pts.to_vec();
        let first = path[0];
        let last = *path.last().unwrap();
        let reversed =
            last.x < first.x - 1.0 || ((last.x - first.x).abs() <= 1.0 && last.y > first.y);
        if reversed {
            path.reverse();
        }
        let eff_t = if reversed { 1.0 - t_pos } else { t_pos };
        let total_len: f32 = path.windows(2).map(|w| w[0].distance_to(w[1])).sum();
        if total_len < 12.0 {
            return;
        }
        let sample_at = |dist: f32| -> (Point, f32) {
            let mut acc = 0.0_f32;
            for w in path.windows(2) {
                let len = w[0].distance_to(w[1]);
                if len < 1e-4 {
                    continue;
                }
                if acc + len >= dist {
                    let frac = ((dist - acc) / len).clamp(0.0, 1.0);
                    let pos = w[0].lerp(w[1], frac);
                    let ang = (w[1].y - w[0].y).atan2(w[1].x - w[0].x);
                    return (pos, ang);
                }
                acc += len;
            }
            let p1 = *path.last().unwrap();
            let p0 = path[path.len().saturating_sub(2)];
            (p1, (p1.y - p0.y).atan2(p1.x - p0.x))
        };

        let primary_scaled = primary.as_scaled(px_scale_for_em(primary, font_px));
        let avail_len = (total_len - 12.0).max(0.0);
        if avail_len < font_px * 0.5 {
            return;
        }
        let fitted = self.truncate_text_to_width(text, font_px, avail_len);
        let total_w = self.measure_text_width(&fitted, font_px).min(avail_len);
        let max_start = (total_len - total_w - 6.0).max(0.0);
        let min_start = 6.0_f32.min(max_start);
        let start_dist = (eff_t * total_len - total_w * 0.5).clamp(min_start, max_start);
        let lift = font_px * 0.65 + 5.0 - offset_y;

        if show_bg {
            let steps = ((total_w / 6.0).ceil() as usize).clamp(4, 36);
            let mut rpts = Vec::with_capacity(steps + 1);
            for i in 0..=steps {
                let d = (start_dist - 5.0 + (total_w + 10.0) * (i as f32 / steps as f32))
                    .clamp(0.0, total_len);
                let (p, ang) = sample_at(d);
                rpts.push(Point::new(p.x + ang.sin() * lift, p.y - ang.cos() * lift));
            }
            let thick = (font_px + 6.0).round() as i32;
            for w in rpts.windows(2) {
                self.draw_thick_line_aa(w[0], w[1], bg_color, thick);
            }
        }

        let baseline_y = (primary_scaled.ascent() + primary_scaled.descent()) * 0.5;
        let mut cursor = 0.0_f32;
        let mut prev: Option<(usize, GlyphId)> = None;
        let mut mask: Vec<f32> = Vec::new();
        let fb_max_x = self.width as i32 - 1;
        let fb_max_y = self.height as i32 - 1;
        if fb_max_x < 0 || fb_max_y < 0 {
            return;
        }
        for ch in fitted.chars() {
            let Some((fidx, font, gid)) = pick_font_for_char(ch) else {
                continue;
            };
            let scale = px_scale_for_em(&font, font_px);
            let scaled = font.as_scaled(scale);
            if let Some((pf, pg)) = prev {
                if pf == fidx {
                    cursor += scaled.kern(pg, gid);
                }
            }
            let adv = scaled.h_advance(gid);
            let d = (start_dist + cursor + adv * 0.5).clamp(0.0, total_len);
            let (p, ang) = sample_at(d);
            let cx = p.x + ang.sin() * lift;
            let cy = p.y - ang.cos() * lift;
            let (sin_a, cos_a) = ang.sin_cos();
            let glyph = gid.with_scale_and_position(scale, ab_glyph::point(-adv * 0.5, baseline_y));
            if let Some(outlined) = font.outline_glyph(glyph) {
                let bb = outlined.px_bounds();
                let gw = (bb.width().ceil() as usize).max(1);
                let gh = (bb.height().ceil() as usize).max(1);
                mask.clear();
                mask.resize(gw * gh, 0.0_f32);
                outlined.draw(|gx, gy, cov| {
                    let idx = gy as usize * gw + gx as usize;
                    if idx < mask.len() {
                        mask[idx] = cov.clamp(0.0, 1.0);
                    }
                });

                // Compute tight destination bounding box of rotated glyph corners
                let corners = [
                    (bb.min.x, bb.min.y),
                    (bb.max.x, bb.min.y),
                    (bb.max.x, bb.max.y),
                    (bb.min.x, bb.max.y),
                ];
                let mut min_x = f32::INFINITY;
                let mut min_y = f32::INFINITY;
                let mut max_x = f32::NEG_INFINITY;
                let mut max_y = f32::NEG_INFINITY;
                for (lx, ly) in corners {
                    let rx = cx + lx * cos_a - ly * sin_a;
                    let ry = cy + lx * sin_a + ly * cos_a;
                    min_x = min_x.min(rx);
                    min_y = min_y.min(ry);
                    max_x = max_x.max(rx);
                    max_y = max_y.max(ry);
                }
                let ix0 = ((min_x.floor() as i32) - 1).clamp(0, fb_max_x);
                let iy0 = ((min_y.floor() as i32) - 1).clamp(0, fb_max_y);
                let ix1 = ((max_x.ceil() as i32) + 1).clamp(0, fb_max_x);
                let iy1 = ((max_y.ceil() as i32) + 1).clamp(0, fb_max_y);

                // Inverse-map each destination pixel into glyph local space with bilinear filtering
                for py in iy0..=iy1 {
                    for px in ix0..=ix1 {
                        let dx = px as f32 - cx;
                        let dy = py as f32 - cy;
                        let lx = dx * cos_a + dy * sin_a;
                        let ly = -dx * sin_a + dy * cos_a;
                        let sx = lx - bb.min.x;
                        let sy = ly - bb.min.y;
                        if sx < -0.5 || sy < -0.5 || sx > gw as f32 - 0.5 || sy > gh as f32 - 0.5 {
                            continue;
                        }
                        let x0 = sx.floor() as isize;
                        let y0 = sy.floor() as isize;
                        let fx = sx - x0 as f32;
                        let fy = sy - y0 as f32;
                        let sample = |xx: isize, yy: isize| -> f32 {
                            if xx < 0 || yy < 0 || xx >= gw as isize || yy >= gh as isize {
                                0.0
                            } else {
                                mask[yy as usize * gw + xx as usize]
                            }
                        };
                        let c00 = sample(x0, y0);
                        let c10 = sample(x0 + 1, y0);
                        let c01 = sample(x0, y0 + 1);
                        let c11 = sample(x0 + 1, y0 + 1);
                        let cov = (c00 * (1.0 - fx) + c10 * fx) * (1.0 - fy)
                            + (c01 * (1.0 - fx) + c11 * fx) * fy;
                        let alpha = (boost_glyph_coverage(cov) * color[3] as f32).round() as u8;
                        if alpha > 0 {
                            self.blend_pixel(px, py, [color[0], color[1], color[2], alpha]);
                        }
                    }
                }
            }
            cursor += adv;
            prev = Some((fidx, gid));
        }
    }

    fn draw_polyline_aa(&mut self, pts: &[Point], color: [u8; 4], width: i32) {
        for w in pts.windows(2) {
            self.draw_thick_line_aa(w[0], w[1], color, width);
        }
    }

    fn draw_symbol_icon_glyph(&mut self, ix: f32, iy: f32, side: f32, icon: rustflow_core::SymbolIcon) {
        use rustflow_core::SymbolIcon;
        let cx = ix + side * 0.5;
        let cy = iy + side * 0.5;
        let u = side * 0.30;
        let sw = (side * 0.075).round().clamp(1.0, 4.0) as i32;
        let thin = (sw - 1).max(1);
        let white = [255, 255, 255, 255];

        let stroke_rect = |fb: &mut Self, rx: f32, ry: f32, rw: f32, rh: f32, cr: f32, w: i32| {
            let mut poly = rounded_rect_polygon(rx, ry, rw, rh, cr);
            if let Some(&first) = poly.first() {
                poly.push(first);
            }
            fb.draw_polyline_aa(&poly, white, w);
        };
        let stroke_circle = |fb: &mut Self, ccx: f32, ccy: f32, rad: f32, w: i32| {
            let segs = 20usize;
            let mut pts = Vec::with_capacity(segs + 1);
            for i in 0..=segs {
                let a = (i as f32 / segs as f32) * std::f32::consts::TAU;
                pts.push(Point::new(ccx + a.cos() * rad, ccy + a.sin() * rad));
            }
            fb.draw_polyline_aa(&pts, white, w);
        };

        match icon {
            SymbolIcon::AwsLambda => {
                self.draw_thick_line_aa(Point::new(cx - u * 0.45, cy - u * 0.9), Point::new(cx + u * 0.75, cy + u * 0.9), white, sw);
                self.draw_thick_line_aa(Point::new(cx + u * 0.05, cy - u * 0.1), Point::new(cx - u * 0.75, cy + u * 0.9), white, sw);
                self.draw_thick_line_aa(Point::new(cx - u * 0.75, cy - u * 0.9), Point::new(cx - u * 0.35, cy - u * 0.9), white, sw);
            }
            SymbolIcon::AwsS3
            | SymbolIcon::AwsGlacier
            | SymbolIcon::AwsBackup
            | SymbolIcon::GcpCloudStorage
            | SymbolIcon::AzureBlob
            | SymbolIcon::AzureDataLake => {
                let pts = vec![
                    Point::new(cx - u * 0.78, cy - u * 0.55),
                    Point::new(cx + u * 0.78, cy - u * 0.55),
                    Point::new(cx + u * 0.56, cy + u * 0.78),
                    Point::new(cx - u * 0.56, cy + u * 0.78),
                    Point::new(cx - u * 0.78, cy - u * 0.55),
                ];
                self.draw_polyline_aa(&pts, white, sw);
                self.draw_thick_line_aa(Point::new(cx - u * 0.65, cy - u * 0.15), Point::new(cx + u * 0.65, cy - u * 0.15), white, thin);
                self.draw_thick_line_aa(Point::new(cx - u * 0.45, cy - u * 0.85), Point::new(cx + u * 0.45, cy - u * 0.85), white, thin);
            }
            SymbolIcon::AwsEbs | SymbolIcon::AwsEfs | SymbolIcon::AzureFiles | SymbolIcon::AzureDisk => {
                let rw = u * 1.6;
                let rh = u * 1.25;
                stroke_rect(self, cx - rw * 0.5, cy - rh * 0.5, rw, rh, 2.0, sw);
                self.draw_thick_line_aa(Point::new(cx - rw * 0.5, cy - u * 0.1), Point::new(cx + rw * 0.5, cy - u * 0.1), white, thin);
                self.draw_thick_line_aa(Point::new(cx - rw * 0.5, cy + u * 0.3), Point::new(cx + rw * 0.5, cy + u * 0.3), white, thin);
            }
            SymbolIcon::AwsEc2
            | SymbolIcon::AwsLightsail
            | SymbolIcon::AwsBatch
            | SymbolIcon::AwsOutposts
            | SymbolIcon::AzureVm
            | SymbolIcon::AzureAppService
            | SymbolIcon::AzureSpringApps => {
                let s = u * 1.25;
                let x0 = cx - s * 0.5;
                let y0 = cy - s * 0.5;
                stroke_rect(self, x0, y0, s, s, 2.0, sw);
                for t in [-0.35_f32, 0.35] {
                    self.draw_thick_line_aa(Point::new(cx + u * t, y0 - u * 0.35), Point::new(cx + u * t, y0), white, thin);
                    self.draw_thick_line_aa(Point::new(cx + u * t, y0 + s), Point::new(cx + u * t, y0 + s + u * 0.35), white, thin);
                    self.draw_thick_line_aa(Point::new(x0 - u * 0.35, cy + u * t), Point::new(x0, cy + u * t), white, thin);
                    self.draw_thick_line_aa(Point::new(x0 + s, cy + u * t), Point::new(x0 + s + u * 0.35, cy + u * t), white, thin);
                }
            }
            SymbolIcon::AwsEcs
            | SymbolIcon::AwsEcr
            | SymbolIcon::AwsFargate
            | SymbolIcon::AwsAppRunner
            | SymbolIcon::AwsElasticBeanstalk
            | SymbolIcon::AzureContainerApps
            | SymbolIcon::AzureContainerInstances => {
                let bs = u * 0.62;
                for (dx, dy) in [(-0.42_f32, -0.35), (0.42, -0.35), (-0.42, 0.35), (0.42, 0.35)] {
                    stroke_rect(self, cx + u * dx - bs * 0.5, cy + u * dy - bs * 0.5, bs, bs, 1.5, sw);
                }
            }
            SymbolIcon::AwsRds
            | SymbolIcon::AwsAurora
            | SymbolIcon::AwsRedshift
            | SymbolIcon::AwsDocumentDb
            | SymbolIcon::AwsNeptune
            | SymbolIcon::AwsTimestream
            | SymbolIcon::AwsKeyspaces
            | SymbolIcon::AwsLakeFormation
            | SymbolIcon::AzureSql
            | SymbolIcon::AzurePostgres
            | SymbolIcon::AzureSynapse
            | SymbolIcon::GcpCloudSql
            | SymbolIcon::Postgres => {
                let rw = u * 1.45;
                let rh = u * 1.55;
                stroke_rect(self, cx - rw * 0.5, cy - rh * 0.5, rw, rh, u * 0.35, sw);
                self.draw_thick_line_aa(Point::new(cx - rw * 0.45, cy - u * 0.25), Point::new(cx + rw * 0.45, cy - u * 0.25), white, thin);
                self.draw_thick_line_aa(Point::new(cx - rw * 0.45, cy + u * 0.25), Point::new(cx + rw * 0.45, cy + u * 0.25), white, thin);
            }
            SymbolIcon::AwsDynamoDb | SymbolIcon::AzureFunctions => {
                let bolt = vec![
                    Point::new(cx + u * 0.15, cy - u * 0.92),
                    Point::new(cx - u * 0.58, cy + u * 0.08),
                    Point::new(cx + u * 0.05, cy + u * 0.08),
                    Point::new(cx - u * 0.18, cy + u * 0.92),
                    Point::new(cx + u * 0.60, cy - u * 0.12),
                    Point::new(cx - u * 0.02, cy - u * 0.12),
                ];
                self.fill_polygon(&bolt, white);
            }
            SymbolIcon::AwsApiGateway
            | SymbolIcon::AwsAppSync
            | SymbolIcon::AwsAmplify
            | SymbolIcon::AzureApiManagement
            | SymbolIcon::Api => {
                self.draw_thick_line_aa(Point::new(cx - u * 0.85, cy - u * 0.45), Point::new(cx - u * 0.35, cy - u * 0.85), white, sw);
                self.draw_thick_line_aa(Point::new(cx - u * 0.85, cy - u * 0.45), Point::new(cx - u * 0.35, cy), white, sw);
                self.draw_thick_line_aa(Point::new(cx + u * 0.85, cy + u * 0.45), Point::new(cx + u * 0.35, cy), white, sw);
                self.draw_thick_line_aa(Point::new(cx + u * 0.85, cy + u * 0.45), Point::new(cx + u * 0.35, cy + u * 0.85), white, sw);
                self.draw_thick_line_aa(Point::new(cx - u * 0.2, cy + u * 0.7), Point::new(cx + u * 0.2, cy - u * 0.7), white, sw);
            }
            SymbolIcon::AwsSqs
            | SymbolIcon::AwsSns
            | SymbolIcon::AwsEventBridge
            | SymbolIcon::AwsSes
            | SymbolIcon::AwsMq
            | SymbolIcon::AwsMsk
            | SymbolIcon::AwsFlink
            | SymbolIcon::AwsKinesis
            | SymbolIcon::AwsDataFirehose
            | SymbolIcon::AwsGlue
            | SymbolIcon::AwsEmr
            | SymbolIcon::AzureServiceBus
            | SymbolIcon::AzureEventHubs
            | SymbolIcon::AzureEventGrid
            | SymbolIcon::GcpPubSub
            | SymbolIcon::Kafka => {
                let r_sm = (u * 0.24).round().max(2.0) as i32;
                let r_mid = (u * 0.30).round().max(2.0) as i32;
                for (dx, dy) in [(-0.55_f32, -0.55), (0.55, -0.55), (-0.55, 0.55), (0.55, 0.55)] {
                    let p = Point::new(cx + u * dx, cy + u * dy);
                    self.draw_thick_line_aa(Point::new(cx, cy), p, white, thin);
                    self.fill_circle_aa(p.x.round() as i32, p.y.round() as i32, r_sm, white);
                }
                self.fill_circle_aa(cx.round() as i32, cy.round() as i32, r_mid, white);
            }
            SymbolIcon::AwsStepFunctions
            | SymbolIcon::AwsCodePipeline
            | SymbolIcon::AwsCodeBuild
            | SymbolIcon::AwsCloudFormation
            | SymbolIcon::AwsSsm
            | SymbolIcon::AwsOrganizations
            | SymbolIcon::AzureLogicApps
            | SymbolIcon::AzureDevOps => {
                let bs = u * 0.55;
                let p0 = Point::new(cx - u * 0.52, cy - u * 0.45);
                let p1 = Point::new(cx + u * 0.52, cy);
                let p2 = Point::new(cx - u * 0.52, cy + u * 0.45);
                for p in [p0, p1, p2] {
                    stroke_rect(self, p.x - bs * 0.5, p.y - bs * 0.5, bs, bs, 1.5, sw);
                }
                self.draw_thick_line_aa(Point::new(p0.x + bs * 0.5, p0.y), Point::new(p1.x - bs * 0.5, p1.y), white, thin);
                self.draw_thick_line_aa(Point::new(p1.x - bs * 0.5, p1.y), Point::new(p2.x + bs * 0.5, p2.y), white, thin);
            }
            SymbolIcon::AwsCloudFront
            | SymbolIcon::AwsRoute53
            | SymbolIcon::AwsGlobalAccelerator
            | SymbolIcon::AzureFrontDoor
            | SymbolIcon::AzureDns
            | SymbolIcon::Cdn
            | SymbolIcon::Globe => {
                let rad = u * 0.88;
                stroke_circle(self, cx, cy, rad, sw);
                self.draw_thick_line_aa(Point::new(cx - rad, cy), Point::new(cx + rad, cy), white, thin);
                self.draw_thick_line_aa(Point::new(cx, cy - rad), Point::new(cx, cy + rad), white, thin);
                stroke_circle(self, cx, cy, rad * 0.48, thin);
            }
            SymbolIcon::AwsVpc
            | SymbolIcon::AwsDirectConnect
            | SymbolIcon::AwsTransitGateway
            | SymbolIcon::AwsPrivateLink
            | SymbolIcon::AwsNatGateway
            | SymbolIcon::AzureVnet => {
                let rw = u * 1.75;
                let rh = u * 1.35;
                stroke_rect(self, cx - rw * 0.5, cy - rh * 0.5, rw, rh, 2.5, sw);
                self.draw_thick_line_aa(Point::new(cx, cy - rh * 0.5), Point::new(cx, cy + rh * 0.5), white, thin);
                let r = (u * 0.18).round().max(2.0) as i32;
                self.fill_circle_aa((cx - u * 0.42).round() as i32, cy.round() as i32, r, white);
                self.fill_circle_aa((cx + u * 0.42).round() as i32, cy.round() as i32, r, white);
            }
            SymbolIcon::AwsWaf | SymbolIcon::AwsShield | SymbolIcon::AwsGuardDuty | SymbolIcon::AzureFirewall => {
                let sh = vec![
                    Point::new(cx, cy - u * 0.88),
                    Point::new(cx + u * 0.72, cy - u * 0.52),
                    Point::new(cx + u * 0.58, cy + u * 0.42),
                    Point::new(cx, cy + u * 0.88),
                    Point::new(cx - u * 0.58, cy + u * 0.42),
                    Point::new(cx - u * 0.72, cy - u * 0.52),
                    Point::new(cx, cy - u * 0.88),
                ];
                self.draw_polyline_aa(&sh, white, sw);
                self.draw_thick_line_aa(Point::new(cx - u * 0.35, cy), Point::new(cx + u * 0.35, cy), white, thin);
            }
            SymbolIcon::GcpCloudRun => {
                let pts = vec![
                    Point::new(cx - u * 0.55, cy - u * 0.78),
                    Point::new(cx + u * 0.75, cy),
                    Point::new(cx - u * 0.55, cy + u * 0.78),
                    Point::new(cx - u * 0.12, cy),
                ];
                self.fill_polygon(&pts, white);
            }
            SymbolIcon::AwsEks | SymbolIcon::GcpGke | SymbolIcon::AzureAks | SymbolIcon::Kubernetes => {
                let n = 7usize;
                let rad = u * 0.85;
                let mut pts = Vec::with_capacity(n + 1);
                for i in 0..n {
                    let a = (i as f32 / n as f32) * std::f32::consts::TAU - std::f32::consts::FRAC_PI_2;
                    let p = Point::new(cx + a.cos() * rad, cy + a.sin() * rad);
                    pts.push(p);
                    self.draw_thick_line_aa(Point::new(cx, cy), p, white, thin);
                }
                pts.push(pts[0]);
                self.draw_polyline_aa(&pts, white, sw);
                self.fill_circle_aa(cx.round() as i32, cy.round() as i32, (u * 0.22).round().max(2.0) as i32, white);
            }
            SymbolIcon::AwsCloudWatch
            | SymbolIcon::AwsCloudTrail
            | SymbolIcon::AwsConfig
            | SymbolIcon::AwsXRay
            | SymbolIcon::AwsAthena
            | SymbolIcon::AwsOpenSearch
            | SymbolIcon::AwsQuickSight
            | SymbolIcon::AzureMonitor
            | SymbolIcon::GcpBigQuery
            | SymbolIcon::Monitor => {
                for (i, bh) in [0.45_f32, 0.85, 0.62].iter().enumerate() {
                    let bx = cx - u * 0.55 + i as f32 * u * 0.55;
                    self.fill_rect_aa(
                        (bx - u * 0.18).round() as i32,
                        (cy + u * 0.65 - u * 1.3 * bh).round() as i32,
                        (bx + u * 0.18).round() as i32,
                        (cy + u * 0.65).round() as i32,
                        white,
                    );
                }
            }
            SymbolIcon::AzureCosmosDb => {
                self.fill_circle_aa(cx.round() as i32, cy.round() as i32, (u * 0.34).round().max(2.0) as i32, white);
                stroke_circle(self, cx, cy, u * 0.82, sw);
                self.draw_thick_line_aa(Point::new(cx - u * 0.85, cy - u * 0.35), Point::new(cx + u * 0.85, cy + u * 0.35), white, thin);
            }
            SymbolIcon::AwsKms | SymbolIcon::AwsSecretsManager | SymbolIcon::AzureKeyVault | SymbolIcon::Key => {
                let hx = cx - u * 0.35;
                stroke_circle(self, hx, cy, u * 0.42, sw);
                self.draw_thick_line_aa(Point::new(hx + u * 0.42, cy), Point::new(cx + u * 0.88, cy), white, sw);
                self.draw_thick_line_aa(Point::new(cx + u * 0.55, cy), Point::new(cx + u * 0.55, cy + u * 0.35), white, sw);
                self.draw_thick_line_aa(Point::new(cx + u * 0.82, cy), Point::new(cx + u * 0.82, cy + u * 0.35), white, sw);
            }
            SymbolIcon::Docker => {
                let bs = u * 0.21;
                for (gx, gy) in [(-0.55_f32, -0.25), (0.0, -0.25), (0.55, -0.25), (-0.28, -0.72), (0.28, -0.72)] {
                    self.fill_rect_aa(
                        (cx + u * gx - bs).round() as i32,
                        (cy + u * gy - bs).round() as i32,
                        (cx + u * gx + bs).round() as i32,
                        (cy + u * gy + bs).round() as i32,
                        white,
                    );
                }
                let hull = rounded_rect_polygon(cx - u * 0.88, cy + u * 0.1, u * 1.76, u * 0.58, u * 0.22);
                self.fill_polygon(&hull, white);
            }
            SymbolIcon::AwsElastiCache | SymbolIcon::AwsMemoryDb | SymbolIcon::AzureRedis | SymbolIcon::Redis => {
                for dy in [-0.45_f32, 0.0, 0.45] {
                    let pts = vec![
                        Point::new(cx, cy + u * (dy - 0.25)),
                        Point::new(cx + u * 0.82, cy + u * dy),
                        Point::new(cx, cy + u * (dy + 0.25)),
                        Point::new(cx - u * 0.82, cy + u * dy),
                        Point::new(cx, cy + u * (dy - 0.25)),
                    ];
                    self.draw_polyline_aa(&pts, white, sw);
                }
            }
            SymbolIcon::Nginx => {
                self.draw_thick_line_aa(Point::new(cx - u * 0.58, cy + u * 0.68), Point::new(cx - u * 0.58, cy - u * 0.68), white, sw);
                self.draw_thick_line_aa(Point::new(cx - u * 0.58, cy - u * 0.68), Point::new(cx + u * 0.58, cy + u * 0.68), white, sw);
                self.draw_thick_line_aa(Point::new(cx + u * 0.58, cy + u * 0.68), Point::new(cx + u * 0.58, cy - u * 0.68), white, sw);
            }
            SymbolIcon::AwsElb | SymbolIcon::AzureAppGateway | SymbolIcon::AzureLoadBalancer | SymbolIcon::LoadBalancer => {
                let left = Point::new(cx - u * 0.78, cy);
                self.fill_circle_aa(left.x.round() as i32, left.y.round() as i32, (u * 0.24).round().max(2.0) as i32, white);
                for dy in [-0.62_f32, 0.0, 0.62] {
                    let right = Point::new(cx + u * 0.72, cy + u * dy);
                    self.draw_thick_line_aa(left, right, white, thin);
                    self.fill_circle_aa(right.x.round() as i32, right.y.round() as i32, (u * 0.22).round().max(2.0) as i32, white);
                }
            }
            SymbolIcon::AwsCognito | SymbolIcon::AzureEntraId | SymbolIcon::User => {
                self.fill_circle_aa(cx.round() as i32, (cy - u * 0.38).round() as i32, (u * 0.36).round().max(2.0) as i32, white);
                let body = rounded_rect_polygon(cx - u * 0.65, cy + u * 0.12, u * 1.3, u * 0.70, u * 0.32);
                self.fill_polygon(&body, white);
            }
            SymbolIcon::Users => {
                for dx in [-0.36_f32, 0.36] {
                    let ux = cx + u * dx;
                    self.fill_circle_aa(ux.round() as i32, (cy - u * 0.32).round() as i32, (u * 0.24).round().max(2.0) as i32, white);
                    let body = rounded_rect_polygon(ux - u * 0.42, cy + u * 0.12, u * 0.84, u * 0.62, u * 0.22);
                    self.fill_polygon(&body, white);
                }
            }
            SymbolIcon::AwsIam | SymbolIcon::Lock => {
                let body = rounded_rect_polygon(cx - u * 0.62, cy - u * 0.08, u * 1.24, u * 0.86, 2.0);
                self.fill_polygon(&body, white);
                stroke_rect(self, cx - u * 0.38, cy - u * 0.72, u * 0.76, u * 0.72, u * 0.36, sw);
            }
            SymbolIcon::Webhook => {
                let p0 = Point::new(cx, cy - u * 0.62);
                let p1 = Point::new(cx - u * 0.58, cy + u * 0.48);
                let p2 = Point::new(cx + u * 0.58, cy + u * 0.48);
                self.draw_thick_line_aa(p0, p1, white, sw);
                self.draw_thick_line_aa(p1, p2, white, sw);
                self.draw_thick_line_aa(p2, p0, white, sw);
                let r = (u * 0.24).round().max(2.0) as i32;
                for p in [p0, p1, p2] {
                    self.fill_circle_aa(p.x.round() as i32, p.y.round() as i32, r, white);
                }
            }
            SymbolIcon::Terminal => {
                self.draw_thick_line_aa(Point::new(cx - u * 0.68, cy - u * 0.45), Point::new(cx - u * 0.12, cy), white, sw);
                self.draw_thick_line_aa(Point::new(cx - u * 0.12, cy), Point::new(cx - u * 0.68, cy + u * 0.45), white, sw);
                self.draw_thick_line_aa(Point::new(cx + u * 0.05, cy + u * 0.45), Point::new(cx + u * 0.72, cy + u * 0.45), white, sw);
            }
            SymbolIcon::Git => {
                let n_bot = Point::new(cx - u * 0.42, cy + u * 0.62);
                let n_top = Point::new(cx - u * 0.42, cy - u * 0.62);
                let n_br = Point::new(cx + u * 0.45, cy - u * 0.28);
                self.draw_thick_line_aa(n_bot, n_top, white, sw);
                self.draw_thick_line_aa(Point::new(cx - u * 0.42, cy + u * 0.15), n_br, white, sw);
                let r = (u * 0.24).round().max(2.0) as i32;
                for p in [n_bot, n_top, n_br] {
                    self.fill_circle_aa(p.x.round() as i32, p.y.round() as i32, r, white);
                }
            }
            SymbolIcon::CiCd => {
                self.draw_thick_line_aa(Point::new(cx - u * 0.66, cy), Point::new(cx + u * 0.66, cy), white, sw);
                let r = (u * 0.25).round().max(2.0) as i32;
                for dx in [-0.66, 0.0, 0.66] {
                    self.fill_circle_aa((cx + u * dx).round() as i32, cy.round() as i32, r, white);
                }
                self.draw_thick_line_aa(Point::new(cx - u * 0.18, cy - u * 0.48), Point::new(cx + u * 0.18, cy - u * 0.48), white, thin);
                self.draw_thick_line_aa(Point::new(cx + u * 0.18, cy + u * 0.48), Point::new(cx - u * 0.18, cy + u * 0.48), white, thin);
            }
            SymbolIcon::VirtualMachine => {
                stroke_rect(self, cx - u * 0.78, cy - u * 0.66, u * 1.56, u * 1.32, 2.5, sw);
                stroke_rect(self, cx - u * 0.43, cy - u * 0.33, u * 0.86, u * 0.66, 1.5, thin);
            }
            SymbolIcon::ServerNode => {
                for dy in [-0.42, 0.42] {
                    stroke_rect(self, cx - u * 0.81, cy + u * dy - u * 0.30, u * 1.62, u * 0.60, 2.0, sw);
                    self.fill_circle_aa((cx - u * 0.55).round() as i32, (cy + u * dy).round() as i32, (u * 0.11).round().max(1.0) as i32, white);
                }
            }
            SymbolIcon::Disk => {
                stroke_rect(self, cx - u * 0.72, cy - u * 0.83, u * 1.44, u * 1.66, 3.0, sw);
                stroke_circle(self, cx, cy - u * 0.16, u * 0.46, thin);
                self.fill_circle_aa(cx.round() as i32, (cy - u * 0.16).round() as i32, (u * 0.15).round().max(2.0) as i32, white);
            }
            SymbolIcon::Storage => {
                stroke_rect(self, cx - u * 0.72, cy - u * 0.78, u * 1.44, u * 0.44, (u * 0.22).max(2.0), sw);
                self.draw_thick_line_aa(Point::new(cx - u * 0.72, cy - u * 0.56), Point::new(cx - u * 0.72, cy + u * 0.62), white, sw);
                self.draw_thick_line_aa(Point::new(cx + u * 0.72, cy - u * 0.56), Point::new(cx + u * 0.72, cy + u * 0.62), white, sw);
                self.draw_thick_line_aa(Point::new(cx - u * 0.72, cy + u * 0.08), Point::new(cx + u * 0.72, cy + u * 0.08), white, thin);
                self.draw_thick_line_aa(Point::new(cx - u * 0.72, cy + u * 0.62), Point::new(cx + u * 0.72, cy + u * 0.62), white, sw);
            }
            SymbolIcon::Router => {
                stroke_circle(self, cx, cy, u * 0.84, sw);
                self.draw_thick_line_aa(Point::new(cx - u * 0.52, cy), Point::new(cx + u * 0.52, cy), white, thin);
                self.draw_thick_line_aa(Point::new(cx, cy - u * 0.52), Point::new(cx, cy + u * 0.52), white, thin);
                self.fill_circle_aa(cx.round() as i32, cy.round() as i32, (u * 0.16).round().max(2.0) as i32, white);
            }
            SymbolIcon::Switch => {
                stroke_rect(self, cx - u * 0.83, cy - u * 0.53, u * 1.66, u * 1.06, 2.5, sw);
                self.draw_thick_line_aa(Point::new(cx - u * 0.52, cy - u * 0.18), Point::new(cx + u * 0.52, cy - u * 0.18), white, thin);
                self.draw_thick_line_aa(Point::new(cx - u * 0.52, cy + u * 0.18), Point::new(cx + u * 0.52, cy + u * 0.18), white, thin);
            }
            SymbolIcon::Firewall => {
                stroke_rect(self, cx - u * 0.81, cy - u * 0.66, u * 1.62, u * 1.32, 2.0, sw);
                self.draw_thick_line_aa(Point::new(cx - u * 0.81, cy - u * 0.22), Point::new(cx + u * 0.81, cy - u * 0.22), white, thin);
                self.draw_thick_line_aa(Point::new(cx - u * 0.81, cy + u * 0.22), Point::new(cx + u * 0.81, cy + u * 0.22), white, thin);
                self.draw_thick_line_aa(Point::new(cx, cy - u * 0.66), Point::new(cx, cy - u * 0.22), white, thin);
                self.draw_thick_line_aa(Point::new(cx, cy + u * 0.22), Point::new(cx, cy + u * 0.66), white, thin);
            }
            SymbolIcon::Dns => {
                let root = Point::new(cx, cy - u * 0.56);
                let left = Point::new(cx - u * 0.54, cy + u * 0.48);
                let right = Point::new(cx + u * 0.54, cy + u * 0.48);
                self.draw_thick_line_aa(root, left, white, thin);
                self.draw_thick_line_aa(root, right, white, thin);
                self.draw_thick_line_aa(left, right, white, thin);
                let r = (u * 0.24).round().max(2.0) as i32;
                for p in [root, left, right] {
                    self.fill_circle_aa(p.x.round() as i32, p.y.round() as i32, r, white);
                }
            }
            SymbolIcon::Vpn => {
                let shield = vec![
                    Point::new(cx, cy - u * 0.86),
                    Point::new(cx + u * 0.72, cy - u * 0.46),
                    Point::new(cx + u * 0.56, cy + u * 0.36),
                    Point::new(cx, cy + u * 0.86),
                    Point::new(cx - u * 0.56, cy + u * 0.36),
                    Point::new(cx - u * 0.72, cy - u * 0.46),
                    Point::new(cx, cy - u * 0.86),
                ];
                self.draw_polyline_aa(&shield, white, sw);
                self.fill_circle_aa(cx.round() as i32, (cy - u * 0.06).round() as i32, (u * 0.18).round().max(2.0) as i32, white);
                self.draw_thick_line_aa(Point::new(cx, cy + u * 0.08), Point::new(cx, cy + u * 0.38), white, thin);
            }
            SymbolIcon::MessageQueue => {
                stroke_rect(self, cx - u * 0.83, cy - u * 0.48, u * 1.66, u * 0.96, 3.0, sw);
                for dx in [-0.36, 0.0, 0.36] {
                    self.draw_thick_line_aa(Point::new(cx + u * dx, cy - u * 0.30), Point::new(cx + u * dx, cy + u * 0.30), white, thin);
                }
            }
            SymbolIcon::Cache => {
                let bolt = vec![
                    Point::new(cx + u * 0.18, cy - u * 0.84),
                    Point::new(cx - u * 0.44, cy + u * 0.06),
                    Point::new(cx + u * 0.04, cy + u * 0.06),
                    Point::new(cx - u * 0.18, cy + u * 0.84),
                    Point::new(cx + u * 0.44, cy - u * 0.06),
                    Point::new(cx - u * 0.04, cy - u * 0.06),
                    Point::new(cx + u * 0.18, cy - u * 0.84),
                ];
                self.draw_polyline_aa(&bolt, white, sw);
            }
            SymbolIcon::Microservice => {
                let mut hex = Vec::with_capacity(7);
                for i in 0..=6 {
                    let a = (i as f32) * std::f32::consts::FRAC_PI_3 - std::f32::consts::FRAC_PI_6;
                    hex.push(Point::new(cx + a.cos() * u * 0.82, cy + a.sin() * u * 0.82));
                }
                self.draw_polyline_aa(&hex, white, sw);
                self.fill_circle_aa(cx.round() as i32, cy.round() as i32, (u * 0.24).round().max(2.0) as i32, white);
            }
            SymbolIcon::Browser => {
                stroke_rect(self, cx - u * 0.82, cy - u * 0.66, u * 1.64, u * 1.32, 2.5, sw);
                self.draw_thick_line_aa(Point::new(cx - u * 0.82, cy - u * 0.28), Point::new(cx + u * 0.82, cy - u * 0.28), white, thin);
            }
            SymbolIcon::MobileApp => {
                stroke_rect(self, cx - u * 0.51, cy - u * 0.83, u * 1.02, u * 1.66, 3.0, sw);
                self.draw_thick_line_aa(Point::new(cx - u * 0.22, cy + u * 0.61), Point::new(cx + u * 0.22, cy + u * 0.61), white, thin);
            }
            SymbolIcon::VsCode => {
                let rt = Point::new(cx + u * 0.56, cy - u * 0.78);
                let rb = Point::new(cx + u * 0.56, cy + u * 0.78);
                let lt = Point::new(cx - u * 0.66, cy - u * 0.36);
                let lb = Point::new(cx - u * 0.66, cy + u * 0.36);
                self.draw_thick_line_aa(rt, rb, white, sw);
                self.draw_thick_line_aa(rt, lb, white, sw);
                self.draw_thick_line_aa(rb, lt, white, sw);
            }
            SymbolIcon::Ide => {
                stroke_rect(self, cx - u * 0.82, cy - u * 0.66, u * 1.64, u * 1.32, 2.5, sw);
                self.draw_thick_line_aa(Point::new(cx - u * 0.28, cy - u * 0.28), Point::new(cx - u * 0.54, cy), white, thin);
                self.draw_thick_line_aa(Point::new(cx - u * 0.54, cy), Point::new(cx - u * 0.28, cy + u * 0.28), white, thin);
                self.draw_thick_line_aa(Point::new(cx + u * 0.28, cy - u * 0.28), Point::new(cx + u * 0.54, cy), white, thin);
                self.draw_thick_line_aa(Point::new(cx + u * 0.54, cy), Point::new(cx + u * 0.28, cy + u * 0.28), white, thin);
            }
            SymbolIcon::Postman => {
                stroke_circle(self, cx, cy, u * 0.80, sw);
                self.draw_thick_line_aa(Point::new(cx - u * 0.42, cy + u * 0.42), Point::new(cx + u * 0.44, cy - u * 0.44), white, sw);
                self.fill_circle_aa(cx.round() as i32, cy.round() as i32, (u * 0.16).round().max(2.0) as i32, white);
            }
            SymbolIcon::GitHub => {
                stroke_circle(self, cx, cy + u * 0.10, u * 0.62, sw);
                self.draw_thick_line_aa(Point::new(cx - u * 0.46, cy - u * 0.32), Point::new(cx - u * 0.56, cy - u * 0.74), white, sw);
                self.draw_thick_line_aa(Point::new(cx + u * 0.46, cy - u * 0.32), Point::new(cx + u * 0.56, cy - u * 0.74), white, sw);
            }
            SymbolIcon::GitLab => {
                let fox = vec![
                    Point::new(cx, cy + u * 0.78),
                    Point::new(cx - u * 0.78, cy + u * 0.10),
                    Point::new(cx - u * 0.52, cy - u * 0.74),
                    Point::new(cx - u * 0.22, cy - u * 0.12),
                    Point::new(cx + u * 0.22, cy - u * 0.12),
                    Point::new(cx + u * 0.52, cy - u * 0.74),
                    Point::new(cx + u * 0.78, cy + u * 0.10),
                    Point::new(cx, cy + u * 0.78),
                ];
                self.draw_polyline_aa(&fox, white, sw);
            }
            SymbolIcon::Jenkins => {
                stroke_circle(self, cx, cy, u * 0.78, sw);
                self.draw_thick_line_aa(Point::new(cx - u * 0.44, cy - u * 0.26), Point::new(cx + u * 0.44, cy + u * 0.26), white, thin);
                self.draw_thick_line_aa(Point::new(cx - u * 0.44, cy + u * 0.26), Point::new(cx + u * 0.44, cy - u * 0.26), white, thin);
            }
            SymbolIcon::Terraform => {
                let b1 = [
                    Point::new(cx - u * 0.68, cy - u * 0.66),
                    Point::new(cx - u * 0.12, cy - u * 0.34),
                    Point::new(cx - u * 0.12, cy + u * 0.22),
                    Point::new(cx - u * 0.68, cy - u * 0.10),
                    Point::new(cx - u * 0.68, cy - u * 0.66),
                ];
                let b2 = [
                    Point::new(cx + u * 0.04, cy - u * 0.30),
                    Point::new(cx + u * 0.64, cy - u * 0.62),
                    Point::new(cx + u * 0.64, cy - u * 0.06),
                    Point::new(cx + u * 0.04, cy + u * 0.26),
                    Point::new(cx + u * 0.04, cy - u * 0.30),
                ];
                self.draw_polyline_aa(&b1, white, thin);
                self.draw_polyline_aa(&b2, white, thin);
            }
            SymbolIcon::Ansible => {
                stroke_circle(self, cx, cy, u * 0.82, sw);
                self.draw_thick_line_aa(Point::new(cx - u * 0.38, cy + u * 0.48), Point::new(cx + u * 0.02, cy - u * 0.52), white, sw);
                self.draw_thick_line_aa(Point::new(cx + u * 0.02, cy - u * 0.52), Point::new(cx + u * 0.40, cy + u * 0.48), white, sw);
            }
            SymbolIcon::Grafana => {
                stroke_circle(self, cx, cy, u * 0.78, sw);
                self.draw_thick_line_aa(Point::new(cx - u * 0.36, cy + u * 0.34), Point::new(cx - u * 0.36, cy + u * 0.02), white, sw);
                self.draw_thick_line_aa(Point::new(cx, cy + u * 0.34), Point::new(cx, cy - u * 0.28), white, sw);
                self.draw_thick_line_aa(Point::new(cx + u * 0.36, cy + u * 0.34), Point::new(cx + u * 0.36, cy - u * 0.12), white, sw);
            }
            SymbolIcon::Prometheus => {
                let flame = [
                    Point::new(cx, cy - u * 0.80),
                    Point::new(cx + u * 0.44, cy - u * 0.10),
                    Point::new(cx + u * 0.32, cy + u * 0.28),
                    Point::new(cx - u * 0.32, cy + u * 0.28),
                    Point::new(cx - u * 0.44, cy - u * 0.10),
                    Point::new(cx, cy - u * 0.80),
                ];
                self.draw_polyline_aa(&flame, white, sw);
                self.draw_thick_line_aa(Point::new(cx - u * 0.52, cy + u * 0.52), Point::new(cx + u * 0.52, cy + u * 0.52), white, sw);
            }
            SymbolIcon::Elasticsearch => {
                stroke_circle(self, cx, cy, u * 0.82, sw);
                for dy in [-0.32, 0.0, 0.32] {
                    self.draw_thick_line_aa(Point::new(cx - u * 0.54, cy + u * dy), Point::new(cx + u * 0.54, cy + u * dy), white, sw);
                }
            }
            SymbolIcon::RabbitMq => {
                stroke_rect(self, cx - u * 0.70, cy - u * 0.20, u * 1.40, u * 0.96, 2.0, sw);
                self.draw_thick_line_aa(Point::new(cx - u * 0.50, cy - u * 0.20), Point::new(cx - u * 0.50, cy - u * 0.74), white, sw);
                self.draw_thick_line_aa(Point::new(cx - u * 0.14, cy - u * 0.20), Point::new(cx - u * 0.14, cy - u * 0.74), white, sw);
            }
            SymbolIcon::ZooKeeper => {
                let pts = [
                    Point::new(cx, cy - u * 0.68),
                    Point::new(cx - u * 0.66, cy + u * 0.50),
                    Point::new(cx + u * 0.66, cy + u * 0.50),
                    Point::new(cx, cy - u * 0.68),
                ];
                self.draw_polyline_aa(&pts, white, thin);
                for p in &pts[..3] {
                    self.fill_circle_aa(p.x.round() as i32, p.y.round() as i32, (u * 0.22).round().max(2.0) as i32, white);
                }
            }
            SymbolIcon::Confluent => {
                stroke_circle(self, cx, cy, u * 0.66, sw);
                stroke_circle(self, cx, cy, u * 0.30, thin);
            }
            SymbolIcon::OpenShift => {
                stroke_circle(self, cx, cy, u * 0.74, sw);
                stroke_circle(self, cx, cy, u * 0.38, thin);
                self.draw_thick_line_aa(Point::new(cx - u * 0.78, cy - u * 0.24), Point::new(cx + u * 0.78, cy + u * 0.24), white, sw);
            }
            SymbolIcon::OpenTelemetry => {
                self.draw_thick_line_aa(Point::new(cx - u * 0.62, cy + u * 0.44), Point::new(cx + u * 0.52, cy - u * 0.56), white, sw);
                stroke_circle(self, cx - u * 0.48, cy + u * 0.36, u * 0.28, sw);
                self.draw_thick_line_aa(Point::new(cx + u * 0.12, cy + u * 0.54), Point::new(cx + u * 0.66, cy + u * 0.54), white, thin);
            }
            SymbolIcon::Logstash => {
                stroke_rect(self, cx - u * 0.54, cy - u * 0.72, u * 0.46, u * 1.40, 1.5, sw);
                stroke_rect(self, cx + u * 0.06, cy + u * 0.12, u * 0.62, u * 0.56, 1.5, sw);
            }
            SymbolIcon::Kibana => {
                self.draw_thick_line_aa(Point::new(cx - u * 0.46, cy - u * 0.72), Point::new(cx - u * 0.46, cy + u * 0.72), white, sw);
                self.draw_thick_line_aa(Point::new(cx + u * 0.56, cy - u * 0.72), Point::new(cx - u * 0.46, cy + u * 0.20), white, sw);
                self.draw_thick_line_aa(Point::new(cx - u * 0.08, cy - u * 0.08), Point::new(cx + u * 0.56, cy + u * 0.72), white, sw);
            }
            SymbolIcon::Debezium => {
                stroke_circle(self, cx - u * 0.24, cy, u * 0.52, sw);
                self.draw_thick_line_aa(Point::new(cx + u * 0.16, cy), Point::new(cx + u * 0.74, cy), white, sw);
                self.draw_thick_line_aa(Point::new(cx + u * 0.48, cy - u * 0.28), Point::new(cx + u * 0.74, cy), white, sw);
                self.draw_thick_line_aa(Point::new(cx + u * 0.48, cy + u * 0.28), Point::new(cx + u * 0.74, cy), white, sw);
            }
            SymbolIcon::ApacheSpark => {
                let mut pts = Vec::with_capacity(11);
                for i in 0..=10 {
                    let ang = -std::f32::consts::FRAC_PI_2 + (i % 10) as f32 * std::f32::consts::TAU / 10.0;
                    let r = if i % 2 == 0 { u * 0.80 } else { u * 0.34 };
                    pts.push(Point::new(cx + ang.cos() * r, cy + ang.sin() * r));
                }
                self.draw_polyline_aa(&pts, white, sw);
            }
            SymbolIcon::Snowflake => {
                for i in 0..3 {
                    let a = i as f32 * std::f32::consts::FRAC_PI_3;
                    let dx = a.cos() * u * 0.78;
                    let dy = a.sin() * u * 0.78;
                    self.draw_thick_line_aa(Point::new(cx - dx, cy - dy), Point::new(cx + dx, cy + dy), white, sw);
                }
                stroke_circle(self, cx, cy, u * 0.28, thin);
            }
            SymbolIcon::Airflow => {
                for i in 0..4 {
                    let a = i as f32 * std::f32::consts::FRAC_PI_2;
                    let tip = Point::new(cx + a.cos() * u * 0.76, cy + a.sin() * u * 0.76);
                    let wing = Point::new(cx + (a + 0.55).cos() * u * 0.46, cy + (a + 0.55).sin() * u * 0.46);
                    self.draw_polyline_aa(&[Point::new(cx, cy), tip, wing, Point::new(cx, cy)], white, thin);
                }
            }
            SymbolIcon::Dbt => {
                let pts = [
                    Point::new(cx - u * 0.64, cy - u * 0.56),
                    Point::new(cx + u * 0.64, cy + u * 0.56),
                    Point::new(cx + u * 0.64, cy - u * 0.56),
                    Point::new(cx - u * 0.64, cy + u * 0.56),
                    Point::new(cx - u * 0.64, cy - u * 0.56),
                ];
                self.draw_polyline_aa(&pts, white, sw);
            }
            SymbolIcon::Istio => {
                let s1 = [
                    Point::new(cx - u * 0.10, cy - u * 0.76),
                    Point::new(cx - u * 0.10, cy + u * 0.36),
                    Point::new(cx - u * 0.64, cy + u * 0.36),
                    Point::new(cx - u * 0.10, cy - u * 0.76),
                ];
                let s2 = [
                    Point::new(cx + u * 0.08, cy - u * 0.52),
                    Point::new(cx + u * 0.64, cy + u * 0.36),
                    Point::new(cx + u * 0.08, cy + u * 0.36),
                    Point::new(cx + u * 0.08, cy - u * 0.52),
                ];
                self.draw_polyline_aa(&s1, white, thin);
                self.draw_polyline_aa(&s2, white, thin);
                self.draw_thick_line_aa(Point::new(cx - u * 0.68, cy + u * 0.60), Point::new(cx + u * 0.68, cy + u * 0.60), white, sw);
            }
            SymbolIcon::GraphQl => {
                let mut hex = Vec::with_capacity(7);
                for i in 0..=6 {
                    let a = -std::f32::consts::FRAC_PI_2 + (i % 6) as f32 * std::f32::consts::FRAC_PI_3;
                    hex.push(Point::new(cx + a.cos() * u * 0.72, cy + a.sin() * u * 0.72));
                }
                self.draw_polyline_aa(&hex, white, thin);
                self.draw_polyline_aa(&[hex[0], hex[2], hex[4], hex[0]], white, thin);
            }
            SymbolIcon::Keycloak => {
                let sh = [
                    Point::new(cx, cy - u * 0.76),
                    Point::new(cx + u * 0.64, cy - u * 0.38),
                    Point::new(cx + u * 0.52, cy + u * 0.34),
                    Point::new(cx, cy + u * 0.76),
                    Point::new(cx - u * 0.52, cy + u * 0.34),
                    Point::new(cx - u * 0.64, cy - u * 0.38),
                    Point::new(cx, cy - u * 0.76),
                ];
                self.draw_polyline_aa(&sh, white, sw);
                self.fill_circle_aa(cx.round() as i32, (cy - u * 0.10).round() as i32, (u * 0.18).round().max(2.0) as i32, white);
            }
            SymbolIcon::Jira => {
                for off in [-0.22, 0.22] {
                    let p0 = Point::new(cx - u * 0.42 + u * off, cy - u * 0.12 - u * off);
                    let p1 = Point::new(cx + u * 0.26 + u * off, cy - u * 0.12 - u * off);
                    let p2 = Point::new(cx + u * 0.26 + u * off, cy + u * 0.56 - u * off);
                    self.draw_thick_line_aa(p0, p1, white, sw);
                    self.draw_thick_line_aa(p1, p2, white, sw);
                }
            }
            SymbolIcon::Slack => {
                for off in [-0.30, 0.30] {
                    self.draw_thick_line_aa(Point::new(cx + u * off, cy - u * 0.70), Point::new(cx + u * off, cy + u * 0.70), white, sw);
                    self.draw_thick_line_aa(Point::new(cx - u * 0.70, cy + u * off), Point::new(cx + u * 0.70, cy + u * off), white, sw);
                }
            }
            SymbolIcon::Figma => {
                let r = (u * 0.28).max(2.2);
                for (dx, dy) in [(-0.28, -0.56), (0.28, -0.56), (-0.28, 0.0), (0.28, 0.0), (-0.28, 0.56)] {
                    stroke_circle(self, cx + u * dx, cy + u * dy, r, thin);
                }
            }
            SymbolIcon::Swagger => {
                self.draw_thick_line_aa(Point::new(cx - u * 0.40, cy - u * 0.64), Point::new(cx - u * 0.64, cy), white, sw);
                self.draw_thick_line_aa(Point::new(cx - u * 0.64, cy), Point::new(cx - u * 0.40, cy + u * 0.64), white, sw);
                self.draw_thick_line_aa(Point::new(cx + u * 0.40, cy - u * 0.64), Point::new(cx + u * 0.64, cy), white, sw);
                self.draw_thick_line_aa(Point::new(cx + u * 0.64, cy), Point::new(cx + u * 0.40, cy + u * 0.64), white, sw);
                for dx in [-0.24, 0.0, 0.24] {
                    self.fill_circle_aa((cx + u * dx).round() as i32, cy.round() as i32, 2, white);
                }
            }
            SymbolIcon::AwsBedrock
            | SymbolIcon::AwsSageMaker
            | SymbolIcon::AwsRekognition
            | SymbolIcon::AwsTextract
            | SymbolIcon::AwsPolly
            | SymbolIcon::AwsQ
            | SymbolIcon::AzureOpenAi
            | SymbolIcon::AzureAiSearch
            | SymbolIcon::AiModel => {
                let star = vec![
                    Point::new(cx, cy - u * 0.88),
                    Point::new(cx + u * 0.26, cy - u * 0.26),
                    Point::new(cx + u * 0.88, cy),
                    Point::new(cx + u * 0.26, cy + u * 0.26),
                    Point::new(cx, cy + u * 0.88),
                    Point::new(cx - u * 0.26, cy + u * 0.26),
                    Point::new(cx - u * 0.88, cy),
                    Point::new(cx - u * 0.26, cy - u * 0.26),
                    Point::new(cx, cy - u * 0.88),
                ];
                self.draw_polyline_aa(&star, white, sw);
                self.fill_circle_aa(cx.round() as i32, cy.round() as i32, (u * 0.24).round().max(2.0) as i32, white);
            }
            SymbolIcon::MsTeams => {
                stroke_rect(self, cx - u * 0.82, cy - u * 0.44, u * 0.96, u * 0.96, 2.0, sw);
                let tx = cx - u * 0.34;
                let ty = cy + u * 0.04;
                self.draw_thick_line_aa(Point::new(tx - u * 0.28, ty - u * 0.24), Point::new(tx + u * 0.28, ty - u * 0.24), white, sw);
                self.draw_thick_line_aa(Point::new(tx, ty - u * 0.24), Point::new(tx, ty + u * 0.30), white, sw);
                self.fill_circle_aa((cx + u * 0.38).round() as i32, (cy - u * 0.44).round() as i32, (u * 0.23).round().max(2.0) as i32, white);
                stroke_rect(self, cx + u * 0.14, cy - u * 0.12, u * 0.58, u * 0.68, 2.0, thin);
                stroke_circle(self, cx + u * 0.74, cy - u * 0.28, (u * 0.15).max(1.6), thin);
            }
            SymbolIcon::MsOutlook => {
                let x0 = cx - u * 0.78;
                let y0 = cy - u * 0.50;
                stroke_rect(self, x0, y0, u * 1.56, u * 1.12, 2.0, sw);
                self.draw_thick_line_aa(Point::new(x0, y0), Point::new(cx, cy + u * 0.12), white, sw);
                self.draw_thick_line_aa(Point::new(x0 + u * 1.56, y0), Point::new(cx, cy + u * 0.12), white, sw);
            }
            SymbolIcon::MsSharePoint => {
                stroke_circle(self, cx - u * 0.22, cy - u * 0.28, u * 0.42, sw);
                stroke_circle(self, cx + u * 0.36, cy + u * 0.04, u * 0.34, sw);
                stroke_circle(self, cx - u * 0.14, cy + u * 0.40, u * 0.28, thin);
                self.fill_circle_aa((cx - u * 0.22).round() as i32, (cy - u * 0.28).round() as i32, (u * 0.13).round().max(1.5) as i32, white);
            }
            SymbolIcon::MsOneDrive => {
                stroke_rect(self, cx - u * 0.78, cy - u * 0.09, u * 1.56, u * 0.62, u * 0.28, sw);
                stroke_circle(self, cx - u * 0.24, cy - u * 0.10, u * 0.38, sw);
                stroke_circle(self, cx + u * 0.28, cy - u * 0.02, u * 0.30, thin);
            }
            SymbolIcon::MsExcel => {
                self.draw_thick_line_aa(Point::new(cx - u * 0.74, cy - u * 0.56), Point::new(cx - u * 0.08, cy + u * 0.56), white, sw);
                self.draw_thick_line_aa(Point::new(cx - u * 0.08, cy - u * 0.56), Point::new(cx - u * 0.74, cy + u * 0.56), white, sw);
                stroke_rect(self, cx + u * 0.10, cy - u * 0.56, u * 0.68, u * 1.12, 1.5, thin);
                self.draw_thick_line_aa(Point::new(cx + u * 0.10, cy - u * 0.18), Point::new(cx + u * 0.78, cy - u * 0.18), white, thin);
                self.draw_thick_line_aa(Point::new(cx + u * 0.10, cy + u * 0.18), Point::new(cx + u * 0.78, cy + u * 0.18), white, thin);
            }
            SymbolIcon::MsWord => {
                let w_pts = vec![
                    Point::new(cx - u * 0.78, cy - u * 0.54),
                    Point::new(cx - u * 0.58, cy + u * 0.54),
                    Point::new(cx - u * 0.36, cy - u * 0.08),
                    Point::new(cx - u * 0.14, cy + u * 0.54),
                    Point::new(cx + u * 0.04, cy - u * 0.54),
                ];
                self.draw_polyline_aa(&w_pts, white, sw);
                for dy in [-0.42_f32, -0.14, 0.14, 0.42] {
                    self.draw_thick_line_aa(Point::new(cx + u * 0.22, cy + u * dy), Point::new(cx + u * 0.78, cy + u * dy), white, thin);
                }
            }
            SymbolIcon::MsPowerPoint => {
                stroke_circle(self, cx, cy, u * 0.74, sw);
                self.draw_thick_line_aa(Point::new(cx, cy), Point::new(cx, cy - u * 0.74), white, sw);
                self.draw_thick_line_aa(Point::new(cx, cy), Point::new(cx + u * 0.74, cy), white, sw);
                self.fill_circle_aa((cx + u * 0.28).round() as i32, (cy - u * 0.28).round() as i32, (u * 0.16).round().max(1.8) as i32, white);
            }
            SymbolIcon::MsPowerBi => {
                for (dx, h) in [(-0.46_f32, 0.56_f32), (0.0, 0.96), (0.46, 1.38)] {
                    self.fill_rect_aa(
                        (cx + u * (dx - 0.16)).round() as i32,
                        (cy + u * 0.68 - u * h).round() as i32,
                        (cx + u * (dx + 0.16)).round() as i32,
                        (cy + u * 0.68).round() as i32,
                        white,
                    );
                }
            }
            SymbolIcon::MsPowerAutomate => {
                for off in [-0.34_f32, 0.20] {
                    let top = Point::new(cx + u * (off - 0.30), cy - u * 0.62);
                    let tip = Point::new(cx + u * (off + 0.36), cy);
                    let bot = Point::new(cx + u * (off - 0.30), cy + u * 0.62);
                    self.draw_thick_line_aa(top, tip, white, sw);
                    self.draw_thick_line_aa(tip, bot, white, sw);
                }
            }
            SymbolIcon::MsDefender => {
                let sh = vec![
                    Point::new(cx, cy - u * 0.84),
                    Point::new(cx + u * 0.68, cy - u * 0.50),
                    Point::new(cx + u * 0.56, cy + u * 0.30),
                    Point::new(cx, cy + u * 0.84),
                    Point::new(cx - u * 0.56, cy + u * 0.30),
                    Point::new(cx - u * 0.68, cy - u * 0.50),
                    Point::new(cx, cy - u * 0.84),
                ];
                self.draw_polyline_aa(&sh, white, sw);
                self.draw_thick_line_aa(Point::new(cx - u * 0.30, cy + u * 0.04), Point::new(cx - u * 0.06, cy + u * 0.30), white, sw);
                self.draw_thick_line_aa(Point::new(cx - u * 0.06, cy + u * 0.30), Point::new(cx + u * 0.36, cy - u * 0.26), white, sw);
            }
            SymbolIcon::MsCopilot => {
                stroke_rect(self, cx - u * 0.72, cy - u * 0.46, u * 0.72, u * 0.92, u * 0.28, sw);
                stroke_rect(self, cx, cy - u * 0.46, u * 0.72, u * 0.92, u * 0.28, sw);
                self.fill_circle_aa(cx.round() as i32, cy.round() as i32, (u * 0.18).round().max(2.0) as i32, white);
            }
            SymbolIcon::MsSqlServer => {
                stroke_rect(self, cx - u * 0.66, cy - u * 0.67, u * 1.32, u * 0.42, u * 0.18, sw);
                self.draw_thick_line_aa(Point::new(cx - u * 0.66, cy - u * 0.46), Point::new(cx - u * 0.66, cy + u * 0.56), white, sw);
                self.draw_thick_line_aa(Point::new(cx + u * 0.66, cy - u * 0.46), Point::new(cx + u * 0.66, cy + u * 0.56), white, sw);
                self.draw_thick_line_aa(Point::new(cx - u * 0.66, cy + u * 0.06), Point::new(cx + u * 0.66, cy + u * 0.06), white, thin);
                self.draw_thick_line_aa(Point::new(cx - u * 0.66, cy + u * 0.56), Point::new(cx + u * 0.66, cy + u * 0.56), white, sw);
            }
            SymbolIcon::HumanLead => {
                let crown = [
                    Point::new(cx - u * 0.42, cy - u * 0.50),
                    Point::new(cx - u * 0.34, cy - u * 0.80),
                    Point::new(cx - u * 0.14, cy - u * 0.62),
                    Point::new(cx, cy - u * 0.86),
                    Point::new(cx + u * 0.14, cy - u * 0.62),
                    Point::new(cx + u * 0.34, cy - u * 0.80),
                    Point::new(cx + u * 0.42, cy - u * 0.50),
                ];
                self.draw_polyline_aa(&crown, white, thin);
                self.fill_circle_aa(cx.round() as i32, (cy - u * 0.16).round() as i32, (u * 0.30).round().max(2.0) as i32, white);
                let body = rounded_rect_polygon(cx - u * 0.58, cy + u * 0.24, u * 1.16, u * 0.58, u * 0.26);
                self.fill_polygon(&body, white);
            }
            SymbolIcon::Developer => {
                self.draw_thick_line_aa(Point::new(cx - u * 0.34, cy - u * 0.42), Point::new(cx - u * 0.72, cy), white, sw);
                self.draw_thick_line_aa(Point::new(cx - u * 0.72, cy), Point::new(cx - u * 0.34, cy + u * 0.42), white, sw);
                self.draw_thick_line_aa(Point::new(cx + u * 0.34, cy - u * 0.42), Point::new(cx + u * 0.72, cy), white, sw);
                self.draw_thick_line_aa(Point::new(cx + u * 0.72, cy), Point::new(cx + u * 0.34, cy + u * 0.42), white, sw);
                self.draw_thick_line_aa(Point::new(cx + u * 0.14, cy - u * 0.52), Point::new(cx - u * 0.14, cy + u * 0.52), white, sw);
            }
            SymbolIcon::ProductOwner => {
                self.stroke_circle_aa(cx.round() as i32, cy.round() as i32, (u * 0.72).round().max(2.0) as i32, white, sw);
                self.stroke_circle_aa(cx.round() as i32, cy.round() as i32, (u * 0.40).round().max(2.0) as i32, white, thin);
                self.fill_circle_aa(cx.round() as i32, cy.round() as i32, (u * 0.18).round().max(2.0) as i32, white);
            }
            SymbolIcon::Stakeholder => {
                stroke_rect(self, cx - u * 0.28, cy - u * 0.68, u * 0.56, u * 0.34, u * 0.10, sw);
                stroke_rect(self, cx - u * 0.72, cy - u * 0.36, u * 1.44, u * 1.00, u * 0.14, sw);
                self.draw_thick_line_aa(Point::new(cx - u * 0.72, cy + u * 0.08), Point::new(cx + u * 0.72, cy + u * 0.08), white, thin);
            }
            SymbolIcon::Squad => {
                for (dx, dy, r, bw) in [(-0.48_f32, 0.06_f32, 0.20_f32, 0.28_f32), (0.48, 0.06, 0.20, 0.28), (0.0, -0.10, 0.26, 0.38)] {
                    let px = cx + u * dx;
                    let py = cy + u * dy;
                    self.fill_circle_aa(px.round() as i32, (py - u * 0.32).round() as i32, (u * r).round().max(2.0) as i32, white);
                    let body = rounded_rect_polygon(px - u * bw, py + u * 0.04, u * bw * 2.0, u * 0.60, u * 0.18);
                    self.fill_polygon(&body, white);
                }
            }
            SymbolIcon::HumanInLoop => {
                self.stroke_circle_aa(cx.round() as i32, cy.round() as i32, (u * 0.76).round().max(2.0) as i32, white, thin);
                self.fill_circle_aa(cx.round() as i32, (cy - u * 0.24).round() as i32, (u * 0.24).round().max(2.0) as i32, white);
                let body = rounded_rect_polygon(cx - u * 0.42, cy + u * 0.10, u * 0.84, u * 0.42, u * 0.18);
                self.fill_polygon(&body, white);
            }
            SymbolIcon::Sprint => {
                let pts: Vec<Point> = (0..=14)
                    .map(|i| {
                        let a = -std::f32::consts::FRAC_PI_2 + (i as f32 / 14.0) * std::f32::consts::PI * 1.55;
                        Point::new(cx + a.cos() * u * 0.56, cy - u * 0.08 + a.sin() * u * 0.56)
                    })
                    .collect();
                self.draw_polyline_aa(&pts, white, sw);
                self.draw_thick_line_aa(Point::new(cx - u * 0.58, cy + u * 0.64), Point::new(cx + u * 0.66, cy + u * 0.64), white, sw);
                self.draw_thick_line_aa(Point::new(cx + u * 0.44, cy + u * 0.46), Point::new(cx + u * 0.66, cy + u * 0.64), white, sw);
                self.draw_thick_line_aa(Point::new(cx + u * 0.44, cy + u * 0.82), Point::new(cx + u * 0.66, cy + u * 0.64), white, sw);
            }
            SymbolIcon::KanbanBoard => {
                stroke_rect(self, cx - u * 0.74, cy - u * 0.62, u * 1.48, u * 1.24, u * 0.12, sw);
                for (dx, ch) in [(-0.42_f32, 0.76_f32), (0.0, 0.50), (0.42, 0.64)] {
                    let col = rounded_rect_polygon(cx + u * (dx - 0.14), cy - u * 0.42, u * 0.28, u * ch, 1.5);
                    self.fill_polygon(&col, white);
                }
            }
            SymbolIcon::Backlog => {
                for dy in [-0.46_f32, 0.0, 0.46] {
                    let row = rounded_rect_polygon(cx - u * 0.34, cy + u * (dy - 0.12), u * 1.04, u * 0.24, 1.5);
                    self.fill_polygon(&row, white);
                    self.fill_circle_aa((cx - u * 0.56).round() as i32, (cy + u * dy).round() as i32, (u * 0.14).round().max(2.0) as i32, white);
                }
            }
            SymbolIcon::UserStory => {
                stroke_rect(self, cx - u * 0.64, cy - u * 0.72, u * 1.28, u * 1.44, u * 0.14, sw);
                self.draw_thick_line_aa(Point::new(cx - u * 0.64, cy - u * 0.30), Point::new(cx + u * 0.64, cy - u * 0.30), white, thin);
                self.draw_thick_line_aa(Point::new(cx - u * 0.40, cy + u * 0.04), Point::new(cx + u * 0.42, cy + u * 0.04), white, thin);
                self.draw_thick_line_aa(Point::new(cx - u * 0.40, cy + u * 0.36), Point::new(cx + u * 0.24, cy + u * 0.36), white, thin);
            }
            SymbolIcon::Standup => {
                stroke_rect(self, cx - u * 0.72, cy - u * 0.62, u * 1.44, u * 0.94, u * 0.20, sw);
                self.draw_thick_line_aa(Point::new(cx - u * 0.28, cy + u * 0.32), Point::new(cx - u * 0.44, cy + u * 0.70), white, sw);
                self.draw_thick_line_aa(Point::new(cx - u * 0.44, cy + u * 0.70), Point::new(cx + u * 0.04, cy + u * 0.32), white, sw);
                for dx in [-0.34_f32, 0.0, 0.34] {
                    self.fill_circle_aa((cx + u * dx).round() as i32, (cy - u * 0.15).round() as i32, (u * 0.12).round().max(2.0) as i32, white);
                }
            }
            SymbolIcon::Retrospective => {
                stroke_rect(self, cx - u * 0.72, cy - u * 0.59, u * 1.44, u * 1.18, u * 0.14, sw);
                self.draw_thick_line_aa(Point::new(cx, cy - u * 0.59), Point::new(cx, cy + u * 0.59), white, thin);
                self.draw_thick_line_aa(Point::new(cx - u * 0.52, cy), Point::new(cx - u * 0.18, cy), white, sw);
                self.draw_thick_line_aa(Point::new(cx - u * 0.35, cy - u * 0.18), Point::new(cx - u * 0.35, cy + u * 0.18), white, sw);
                let tri = [
                    Point::new(cx + u * 0.35, cy - u * 0.20),
                    Point::new(cx + u * 0.54, cy + u * 0.18),
                    Point::new(cx + u * 0.16, cy + u * 0.18),
                    Point::new(cx + u * 0.35, cy - u * 0.20),
                ];
                self.draw_polyline_aa(&tri, white, thin);
            }
            SymbolIcon::AiAgent => {
                self.draw_thick_line_aa(Point::new(cx, cy - u * 0.76), Point::new(cx, cy - u * 0.42), white, sw);
                self.fill_circle_aa(cx.round() as i32, (cy - u * 0.80).round() as i32, (u * 0.14).round().max(2.0) as i32, white);
                stroke_rect(self, cx - u * 0.66, cy - u * 0.42, u * 1.32, u * 1.04, u * 0.22, sw);
                self.fill_circle_aa((cx - u * 0.26).round() as i32, (cy + u * 0.02).round() as i32, (u * 0.15).round().max(2.0) as i32, white);
                self.fill_circle_aa((cx + u * 0.26).round() as i32, (cy + u * 0.02).round() as i32, (u * 0.15).round().max(2.0) as i32, white);
                self.draw_thick_line_aa(Point::new(cx - u * 0.24, cy + u * 0.36), Point::new(cx + u * 0.24, cy + u * 0.36), white, thin);
            }
            SymbolIcon::MultiAgent => {
                let p0 = Point::new(cx, cy - u * 0.56);
                let p1 = Point::new(cx - u * 0.56, cy + u * 0.44);
                let p2 = Point::new(cx + u * 0.56, cy + u * 0.44);
                self.draw_thick_line_aa(p0, p1, white, thin);
                self.draw_thick_line_aa(p1, p2, white, thin);
                self.draw_thick_line_aa(p2, p0, white, thin);
                let r = (u * 0.24).round().max(2.0) as i32;
                for p in [p0, p1, p2] {
                    self.fill_circle_aa(p.x.round() as i32, p.y.round() as i32, r, white);
                }
            }
            SymbolIcon::Orchestrator => {
                let hub = [
                    Point::new(cx, cy - u * 0.30),
                    Point::new(cx + u * 0.30, cy),
                    Point::new(cx, cy + u * 0.30),
                    Point::new(cx - u * 0.30, cy),
                ];
                for (dx, dy) in [(-0.62_f32, -0.52_f32), (0.62, -0.52), (-0.62, 0.52), (0.62, 0.52)] {
                    let p = Point::new(cx + u * dx, cy + u * dy);
                    self.draw_thick_line_aa(Point::new(cx, cy), p, white, thin);
                    self.fill_circle_aa(p.x.round() as i32, p.y.round() as i32, (u * 0.18).round().max(2.0) as i32, white);
                }
                self.fill_polygon(&hub, white);
            }
            SymbolIcon::AgentTool => {
                let plug = rounded_rect_polygon(cx - u * 0.34, cy - u * 0.24, u * 0.68, u * 0.58, u * 0.14);
                self.fill_polygon(&plug, white);
                self.draw_thick_line_aa(Point::new(cx - u * 0.18, cy - u * 0.68), Point::new(cx - u * 0.18, cy - u * 0.24), white, sw);
                self.draw_thick_line_aa(Point::new(cx + u * 0.18, cy - u * 0.68), Point::new(cx + u * 0.18, cy - u * 0.24), white, sw);
                self.draw_thick_line_aa(Point::new(cx, cy + u * 0.34), Point::new(cx, cy + u * 0.74), white, sw);
            }
            SymbolIcon::AgentMemory => {
                self.stroke_circle_aa(cx.round() as i32, cy.round() as i32, (u * 0.68).round().max(2.0) as i32, white, sw);
                self.stroke_circle_aa(cx.round() as i32, cy.round() as i32, (u * 0.38).round().max(2.0) as i32, white, thin);
                self.fill_circle_aa(cx.round() as i32, cy.round() as i32, (u * 0.16).round().max(2.0) as i32, white);
            }
            SymbolIcon::RagPipeline => {
                stroke_rect(self, cx - u * 0.64, cy - u * 0.68, u * 0.80, u * 1.24, u * 0.10, thin);
                self.stroke_circle_aa((cx + u * 0.24).round() as i32, (cy + u * 0.18).round() as i32, (u * 0.32).round().max(2.0) as i32, white, sw);
                self.draw_thick_line_aa(Point::new(cx + u * 0.46, cy + u * 0.40), Point::new(cx + u * 0.72, cy + u * 0.68), white, sw);
            }
            SymbolIcon::PromptTemplate => {
                let sp = Point::new(cx - u * 0.34, cy - u * 0.30);
                self.draw_thick_line_aa(Point::new(sp.x, sp.y - u * 0.38), Point::new(sp.x, sp.y + u * 0.38), white, sw);
                self.draw_thick_line_aa(Point::new(sp.x - u * 0.38, sp.y), Point::new(sp.x + u * 0.38, sp.y), white, sw);
                self.draw_thick_line_aa(Point::new(cx + u * 0.14, cy - u * 0.22), Point::new(cx + u * 0.68, cy - u * 0.22), white, sw);
                self.draw_thick_line_aa(Point::new(cx - u * 0.48, cy + u * 0.26), Point::new(cx + u * 0.68, cy + u * 0.26), white, thin);
                self.draw_thick_line_aa(Point::new(cx - u * 0.48, cy + u * 0.56), Point::new(cx + u * 0.38, cy + u * 0.56), white, thin);
            }
            SymbolIcon::Guardrail => {
                let sh = [
                    Point::new(cx, cy - u * 0.84),
                    Point::new(cx + u * 0.68, cy - u * 0.50),
                    Point::new(cx + u * 0.56, cy + u * 0.30),
                    Point::new(cx, cy + u * 0.84),
                    Point::new(cx - u * 0.56, cy + u * 0.30),
                    Point::new(cx - u * 0.68, cy - u * 0.50),
                    Point::new(cx, cy - u * 0.84),
                ];
                self.draw_polyline_aa(&sh, white, sw);
                self.draw_thick_line_aa(Point::new(cx - u * 0.30, cy + u * 0.04), Point::new(cx - u * 0.06, cy + u * 0.30), white, sw);
                self.draw_thick_line_aa(Point::new(cx - u * 0.06, cy + u * 0.30), Point::new(cx + u * 0.36, cy - u * 0.26), white, sw);
            }
        }
    }
}

fn raster_icon_accent(icon: rustflow_core::SymbolIcon) -> [u8; 4] {
    use rustflow_core::SymbolIcon;
    match icon {
        SymbolIcon::AwsEc2
        | SymbolIcon::AwsLambda
        | SymbolIcon::AwsEcs
        | SymbolIcon::AwsEks
        | SymbolIcon::AwsEcr
        | SymbolIcon::AwsFargate
        | SymbolIcon::AwsAppRunner
        | SymbolIcon::AwsElasticBeanstalk
        | SymbolIcon::AwsLightsail
        | SymbolIcon::AwsBatch
        | SymbolIcon::AwsOutposts => [237, 113, 0, 255],
        SymbolIcon::AwsS3
        | SymbolIcon::AwsEbs
        | SymbolIcon::AwsEfs
        | SymbolIcon::AwsGlacier
        | SymbolIcon::AwsBackup => [63, 134, 36, 255],
        SymbolIcon::AwsRds
        | SymbolIcon::AwsDynamoDb
        | SymbolIcon::AwsAurora
        | SymbolIcon::AwsElastiCache
        | SymbolIcon::AwsRedshift
        | SymbolIcon::AwsDocumentDb
        | SymbolIcon::AwsNeptune
        | SymbolIcon::AwsTimestream
        | SymbolIcon::AwsMemoryDb
        | SymbolIcon::AwsKeyspaces => [59, 72, 204, 255],
        SymbolIcon::AwsVpc
        | SymbolIcon::AwsApiGateway
        | SymbolIcon::AwsCloudFront
        | SymbolIcon::AwsRoute53
        | SymbolIcon::AwsElb
        | SymbolIcon::AwsDirectConnect
        | SymbolIcon::AwsTransitGateway
        | SymbolIcon::AwsPrivateLink
        | SymbolIcon::AwsGlobalAccelerator
        | SymbolIcon::AwsNatGateway
        | SymbolIcon::AwsMsk
        | SymbolIcon::AwsFlink
        | SymbolIcon::AwsKinesis
        | SymbolIcon::AwsDataFirehose
        | SymbolIcon::AwsAthena
        | SymbolIcon::AwsGlue
        | SymbolIcon::AwsEmr
        | SymbolIcon::AwsOpenSearch
        | SymbolIcon::AwsQuickSight
        | SymbolIcon::AwsLakeFormation => [140, 79, 255, 255],
        SymbolIcon::AwsSqs
        | SymbolIcon::AwsSns
        | SymbolIcon::AwsEventBridge
        | SymbolIcon::AwsStepFunctions
        | SymbolIcon::AwsAppSync
        | SymbolIcon::AwsSes
        | SymbolIcon::AwsMq
        | SymbolIcon::AwsAmplify
        | SymbolIcon::AwsCloudWatch
        | SymbolIcon::AwsCloudTrail
        | SymbolIcon::AwsConfig
        | SymbolIcon::AwsOrganizations
        | SymbolIcon::AwsCodePipeline
        | SymbolIcon::AwsCodeBuild
        | SymbolIcon::AwsXRay
        | SymbolIcon::AwsSsm
        | SymbolIcon::AwsCloudFormation => [231, 21, 123, 255],
        SymbolIcon::AwsIam
        | SymbolIcon::AwsCognito
        | SymbolIcon::AwsKms
        | SymbolIcon::AwsWaf
        | SymbolIcon::AwsShield
        | SymbolIcon::AwsGuardDuty
        | SymbolIcon::AwsSecretsManager => [221, 52, 76, 255],
        SymbolIcon::AwsBedrock
        | SymbolIcon::AwsSageMaker
        | SymbolIcon::AwsRekognition
        | SymbolIcon::AwsTextract
        | SymbolIcon::AwsPolly
        | SymbolIcon::AwsQ => [1, 168, 141, 255],
        SymbolIcon::AzureVm
        | SymbolIcon::AzureAks
        | SymbolIcon::AzureFunctions
        | SymbolIcon::AzureAppService
        | SymbolIcon::AzureContainerApps
        | SymbolIcon::AzureContainerInstances
        | SymbolIcon::AzureSpringApps
        | SymbolIcon::AzureBlob
        | SymbolIcon::AzureFiles
        | SymbolIcon::AzureDisk
        | SymbolIcon::AzureDataLake
        | SymbolIcon::AzureSql
        | SymbolIcon::AzureCosmosDb
        | SymbolIcon::AzurePostgres
        | SymbolIcon::AzureRedis
        | SymbolIcon::AzureSynapse
        | SymbolIcon::AzureVnet
        | SymbolIcon::AzureFrontDoor
        | SymbolIcon::AzureAppGateway
        | SymbolIcon::AzureLoadBalancer
        | SymbolIcon::AzureDns
        | SymbolIcon::AzureFirewall
        | SymbolIcon::AzureApiManagement
        | SymbolIcon::AzureServiceBus
        | SymbolIcon::AzureEventHubs
        | SymbolIcon::AzureEventGrid
        | SymbolIcon::AzureLogicApps
        | SymbolIcon::AzureEntraId
        | SymbolIcon::AzureKeyVault
        | SymbolIcon::AzureMonitor
        | SymbolIcon::AzureDevOps
        | SymbolIcon::AzureOpenAi
        | SymbolIcon::AzureAiSearch => [0, 120, 212, 255],
        SymbolIcon::GcpCloudRun
        | SymbolIcon::GcpGke
        | SymbolIcon::GcpBigQuery
        | SymbolIcon::GcpPubSub
        | SymbolIcon::GcpCloudStorage
        | SymbolIcon::GcpCloudSql => [66, 133, 244, 255],
        SymbolIcon::Kubernetes => [50, 108, 229, 255],
        SymbolIcon::Docker => [36, 150, 237, 255],
        SymbolIcon::Postgres => [51, 103, 145, 255],
        SymbolIcon::Redis => [216, 44, 32, 255],
        SymbolIcon::Kafka => [35, 31, 32, 255],
        SymbolIcon::Nginx => [0, 150, 57, 255],
        SymbolIcon::LoadBalancer | SymbolIcon::Cdn => [79, 70, 229, 255],
        SymbolIcon::Git => [240, 80, 50, 255],
        SymbolIcon::CiCd => [13, 148, 136, 255],
        SymbolIcon::VirtualMachine => [67, 56, 202, 255],
        SymbolIcon::ServerNode => [30, 41, 59, 255],
        SymbolIcon::Disk => [71, 85, 105, 255],
        SymbolIcon::Storage => [37, 99, 235, 255],
        SymbolIcon::Router => [2, 132, 199, 255],
        SymbolIcon::Switch => [3, 105, 161, 255],
        SymbolIcon::Firewall => [220, 38, 38, 255],
        SymbolIcon::Dns => [109, 40, 217, 255],
        SymbolIcon::Vpn => [5, 150, 105, 255],
        SymbolIcon::MessageQueue => [217, 119, 6, 255],
        SymbolIcon::Cache => [225, 29, 72, 255],
        SymbolIcon::Microservice => [124, 58, 237, 255],
        SymbolIcon::User | SymbolIcon::Users => [30, 64, 175, 255],
        SymbolIcon::Browser => [29, 78, 216, 255],
        SymbolIcon::MobileApp => [51, 65, 85, 255],
        SymbolIcon::VsCode => [0, 122, 204, 255],
        SymbolIcon::Ide => [124, 58, 237, 255],
        SymbolIcon::Postman => [255, 108, 55, 255],
        SymbolIcon::GitHub => [36, 41, 47, 255],
        SymbolIcon::GitLab => [252, 109, 38, 255],
        SymbolIcon::Jenkins => [210, 73, 57, 255],
        SymbolIcon::Terraform => [123, 66, 188, 255],
        SymbolIcon::Ansible => [26, 25, 24, 255],
        SymbolIcon::Grafana => [244, 104, 0, 255],
        SymbolIcon::Prometheus => [230, 82, 44, 255],
        SymbolIcon::Elasticsearch => [0, 191, 179, 255],
        SymbolIcon::RabbitMq => [255, 102, 0, 255],
        SymbolIcon::ZooKeeper => [180, 83, 9, 255],
        SymbolIcon::Confluent => [23, 51, 97, 255],
        SymbolIcon::OpenShift => [204, 0, 0, 255],
        SymbolIcon::OpenTelemetry => [66, 92, 199, 255],
        SymbolIcon::Logstash => [0, 191, 179, 255],
        SymbolIcon::Kibana => [240, 78, 152, 255],
        SymbolIcon::Debezium => [76, 175, 80, 255],
        SymbolIcon::ApacheSpark => [226, 90, 28, 255],
        SymbolIcon::Snowflake => [41, 181, 232, 255],
        SymbolIcon::Airflow => [1, 124, 238, 255],
        SymbolIcon::Dbt => [255, 105, 75, 255],
        SymbolIcon::Istio => [70, 107, 176, 255],
        SymbolIcon::GraphQl => [225, 0, 152, 255],
        SymbolIcon::Keycloak => [0, 138, 170, 255],
        SymbolIcon::Jira => [0, 82, 204, 255],
        SymbolIcon::Slack => [74, 21, 75, 255],
        SymbolIcon::Figma => [162, 89, 255, 255],
        SymbolIcon::Swagger => [73, 156, 36, 255],
        SymbolIcon::Globe => [14, 116, 144, 255],
        SymbolIcon::Lock | SymbolIcon::Key => [180, 83, 9, 255],
        SymbolIcon::Api | SymbolIcon::Webhook => [15, 118, 110, 255],
        SymbolIcon::Monitor | SymbolIcon::Terminal => [51, 65, 85, 255],
        SymbolIcon::AiModel => [124, 58, 237, 255],
        SymbolIcon::MsTeams => [98, 100, 167, 255],
        SymbolIcon::MsOutlook => [0, 120, 212, 255],
        SymbolIcon::MsSharePoint => [3, 131, 135, 255],
        SymbolIcon::MsOneDrive => [0, 120, 212, 255],
        SymbolIcon::MsExcel => [33, 115, 70, 255],
        SymbolIcon::MsWord => [43, 87, 154, 255],
        SymbolIcon::MsPowerPoint => [210, 71, 38, 255],
        SymbolIcon::MsPowerBi => [230, 168, 0, 255],
        SymbolIcon::MsPowerAutomate => [0, 102, 255, 255],
        SymbolIcon::MsDefender => [15, 108, 189, 255],
        SymbolIcon::MsCopilot => [124, 58, 237, 255],
        SymbolIcon::MsSqlServer => [204, 41, 39, 255],
        SymbolIcon::HumanLead => [67, 56, 202, 255],
        SymbolIcon::Developer => [37, 99, 235, 255],
        SymbolIcon::ProductOwner => [13, 148, 136, 255],
        SymbolIcon::Stakeholder => [51, 65, 85, 255],
        SymbolIcon::Squad => [2, 132, 199, 255],
        SymbolIcon::HumanInLoop => [5, 150, 105, 255],
        SymbolIcon::Sprint => [124, 58, 237, 255],
        SymbolIcon::KanbanBoard => [2, 132, 199, 255],
        SymbolIcon::Backlog => [217, 119, 6, 255],
        SymbolIcon::UserStory => [234, 88, 12, 255],
        SymbolIcon::Standup => [8, 145, 178, 255],
        SymbolIcon::Retrospective => [225, 29, 72, 255],
        SymbolIcon::AiAgent => [124, 58, 237, 255],
        SymbolIcon::MultiAgent => [192, 38, 211, 255],
        SymbolIcon::Orchestrator => [79, 70, 229, 255],
        SymbolIcon::AgentTool => [15, 118, 110, 255],
        SymbolIcon::AgentMemory => [14, 116, 144, 255],
        SymbolIcon::RagPipeline => [29, 78, 216, 255],
        SymbolIcon::PromptTemplate => [180, 83, 9, 255],
        SymbolIcon::Guardrail => [4, 120, 87, 255],
    }
}

fn node_3d_height(node: &Node) -> f32 {
    if node.style.height_3d > 0.0 {
        return node.style.height_3d;
    }
    if node.style.depth_25d > 0.0 {
        return node.style.depth_25d;
    }
    if node.is_section || matches!(node.shape, ShapeKind::Section) {
        return 4.0;
    }
    match node.shape {
        ShapeKind::Cylinder | ShapeKind::IsoDatabase => 42.0,
        ShapeKind::IsoServer | ShapeKind::IsoCube | ShapeKind::Server => 36.0,
        ShapeKind::Ellipse | ShapeKind::Diamond => 28.0,
        ShapeKind::TextBox => 2.0,
        ShapeKind::Note | ShapeKind::Callout | ShapeKind::IsoPlatform => 10.0,
        _ => 24.0,
    }
}

fn shape_3d_footprint(shape: &ShapeKind, b: Rect) -> Vec<Point> {
    let cx = b.x + b.width * 0.5;
    let cy = b.y + b.height * 0.5;
    let rx = (b.width * 0.5).max(1.0);
    let ry = (b.height * 0.5).max(1.0);
    match shape {
        ShapeKind::Cylinder
        | ShapeKind::IsoDatabase
        | ShapeKind::Ellipse
        | ShapeKind::Cloud
        | ShapeKind::IsoCloud => {
            let segs = 16usize;
            (0..segs)
                .map(|i| {
                    let a = (i as f32 / segs as f32) * std::f32::consts::TAU;
                    Point::new(cx + a.cos() * rx, cy + a.sin() * ry)
                })
                .collect()
        }
        ShapeKind::Diamond | ShapeKind::GatewayXor | ShapeKind::GatewayParallel => vec![
            Point::new(cx, b.y),
            Point::new(b.right(), cy),
            Point::new(cx, b.bottom()),
            Point::new(b.x, cy),
        ],
        ShapeKind::Hexagon => {
            let dx = b.width * 0.22;
            vec![
                Point::new(b.x + dx, b.y),
                Point::new(b.right() - dx, b.y),
                Point::new(b.right(), cy),
                Point::new(b.right() - dx, b.bottom()),
                Point::new(b.x + dx, b.bottom()),
                Point::new(b.x, cy),
            ]
        }
        ShapeKind::Triangle => vec![
            Point::new(cx, b.y),
            Point::new(b.right(), b.bottom()),
            Point::new(b.x, b.bottom()),
        ],
        ShapeKind::Parallelogram => {
            let sk = b.width * 0.16;
            vec![
                Point::new(b.x + sk, b.y),
                Point::new(b.right(), b.y),
                Point::new(b.right() - sk, b.bottom()),
                Point::new(b.x, b.bottom()),
            ]
        }
        ShapeKind::Shield => vec![
            Point::new(cx, b.y),
            Point::new(b.right(), b.y + b.height * 0.18),
            Point::new(b.right() - b.width * 0.12, b.bottom() - b.height * 0.24),
            Point::new(cx, b.bottom()),
            Point::new(b.x + b.width * 0.12, b.bottom() - b.height * 0.24),
            Point::new(b.x, b.y + b.height * 0.18),
        ],
        ShapeKind::Document => {
            let wave = (b.height * 0.14).clamp(4.0, 18.0);
            vec![
                Point::new(b.x, b.y),
                Point::new(b.right(), b.y),
                Point::new(b.right(), b.bottom() - wave),
                Point::new(b.x + b.width * 0.72, b.bottom() - wave * 1.4),
                Point::new(b.x + b.width * 0.3, b.bottom()),
                Point::new(b.x, b.bottom() - wave * 0.5),
            ]
        }
        _ => vec![
            Point::new(b.x, b.y),
            Point::new(b.right(), b.y),
            Point::new(b.right(), b.bottom()),
            Point::new(b.x, b.bottom()),
        ],
    }
}

fn node_3d_footprint(node: &Node) -> Vec<Point> {
    shape_3d_footprint(&node.shape, node.bounds)
}

fn sample_polyline_3d_at(pts: &[Vec3], t: f32) -> Option<Vec3> {
    if pts.is_empty() {
        return None;
    }
    if pts.len() == 1 {
        return Some(pts[0]);
    }
    let total: f32 = pts.windows(2).map(|w| (w[1] - w[0]).length()).sum();
    if total <= 1e-5 {
        return Some(pts[0]);
    }
    let target = t.clamp(0.0, 1.0) * total;
    let mut acc = 0.0f32;
    for w in pts.windows(2) {
        let seg = (w[1] - w[0]).length();
        if acc + seg >= target && seg > 1e-5 {
            let local_t = ((target - acc) / seg).clamp(0.0, 1.0);
            return Some(w[0].lerp(w[1], local_t));
        }
        acc += seg;
    }
    pts.last().copied()
}

impl HeadlessFramebuffer {
    fn render_scene_3d(
        &mut self,
        scene: &SceneGraph,
        vp: &Viewport,
        time_seconds: f32,
        bg_style: ExportBgStyle,
        cam: Camera3D,
    ) {
        let canvas_bg = self.pixels.first().copied().unwrap_or([248, 250, 252, 255]);
        let center = Point::new(self.width as f32 * 0.5, self.height as f32 * 0.5);

        self.render_background_3d(scene, vp, bg_style, cam, center, canvas_bg);

        // Pass 1: Section / container ground plates.
        let mut sections: Vec<(&Node, f32)> = scene
            .nodes()
            .iter()
            .filter(|n| n.is_section || matches!(n.shape, ShapeKind::Section))
            .filter_map(|n| {
                let c = n.bounds.center();
                let z = n.style.elevation_z + node_3d_height(n) * 0.5;
                cam.project(Vec3::new(c.x, c.y, z), vp, center)
                    .map(|(_, d, _)| (n, d))
            })
            .collect();
        sections.sort_by(|a, b| a.1.total_cmp(&b.1));
        for (node, _) in sections {
            self.render_node_3d(node, vp, cam, center, canvas_bg);
        }

        // Pass 2: Soft ground shadows for non-section nodes.
        let shadow_col = if srgb_luminance(canvas_bg) < 0.45 {
            [0, 0, 0, 64]
        } else {
            [15, 23, 42, 34]
        };
        for node in scene.nodes() {
            if node.is_section || matches!(node.shape, ShapeKind::Section) {
                continue;
            }
            let fp = node_3d_footprint(node);
            let off = 6.0 + node.style.elevation_z.max(0.0) * 0.16;
            let mut shadow_pts = Vec::with_capacity(fp.len());
            let mut ok = true;
            for p in &fp {
                if let Some((sp, _, _)) = cam.project(Vec3::new(p.x + off, p.y + off, 0.0), vp, center) {
                    shadow_pts.push(sp);
                } else {
                    ok = false;
                    break;
                }
            }
            if ok && shadow_pts.len() >= 3 {
                self.fill_polygon(&shadow_pts, shadow_col);
            }
        }

        // Pass 3: 3D arched edges with ground shadows and animations.
        for edge in scene.edges() {
            self.render_edge_3d(scene, edge, vp, time_seconds, cam, center, canvas_bg);
        }

        // Pass 4: Non-section 3D extruded nodes sorted back-to-front (painter's algorithm).
        let mut sorted_nodes: Vec<(&Node, f32)> = scene
            .nodes()
            .iter()
            .filter(|n| !(n.is_section || matches!(n.shape, ShapeKind::Section)))
            .filter_map(|n| {
                let c = n.bounds.center();
                let z = n.style.elevation_z + node_3d_height(n) * 0.5;
                cam.project(Vec3::new(c.x, c.y, z), vp, center)
                    .map(|(_, d, _)| (n, d))
            })
            .collect();
        sorted_nodes.sort_by(|a, b| a.1.total_cmp(&b.1));
        for (node, _) in sorted_nodes {
            self.render_node_3d(node, vp, cam, center, canvas_bg);
        }
    }

    fn render_background_3d(
        &mut self,
        scene: &SceneGraph,
        vp: &Viewport,
        bg_style: ExportBgStyle,
        cam: Camera3D,
        center: Point,
        canvas_bg: [u8; 4],
    ) {
        if matches!(bg_style, ExportBgStyle::None) {
            return;
        }
        let is_dark = srgb_luminance(canvas_bg) < 0.45;
        let line_col = if is_dark {
            [148, 163, 184, 34]
        } else {
            [148, 163, 184, 52]
        };

        let bounds = scene
            .nodes()
            .iter()
            .map(|n| n.bounds)
            .reduce(|a, b| a.union(&b))
            .unwrap_or_else(|| vp.visible_world_rect())
            .expand(240.0);

        let step = (vp.grid_size.max(20.0) * 2.0).clamp(40.0, 120.0);
        let min_x = (bounds.x / step).floor() * step;
        let max_x = (bounds.right() / step).ceil() * step;
        let min_y = (bounds.y / step).floor() * step;
        let max_y = (bounds.bottom() / step).ceil() * step;

        let mut x = min_x;
        let mut count_x = 0usize;
        while x <= max_x && count_x < 64 {
            if let (Some((p0, _, _)), Some((p1, _, _))) = (
                cam.project(Vec3::new(x, min_y, 0.0), vp, center),
                cam.project(Vec3::new(x, max_y, 0.0), vp, center),
            ) {
                self.draw_thick_line_aa(p0, p1, line_col, 1);
            }
            x += step;
            count_x += 1;
        }

        let mut y = min_y;
        let mut count_y = 0usize;
        while y <= max_y && count_y < 64 {
            if let (Some((p0, _, _)), Some((p1, _, _))) = (
                cam.project(Vec3::new(min_x, y, 0.0), vp, center),
                cam.project(Vec3::new(max_x, y, 0.0), vp, center),
            ) {
                self.draw_thick_line_aa(p0, p1, line_col, 1);
            }
            y += step;
            count_y += 1;
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn render_extruded_prism_3d(
        &mut self,
        fp: &[Point],
        z0: f32,
        z1: f32,
        base_fill: ColorRgba,
        stroke_color: ColorRgba,
        opacity: f32,
        stroke_width: f32,
        draw_border: bool,
        vp: &Viewport,
        cam: Camera3D,
        center: Point,
    ) -> Option<[u8; 4]> {
        if fp.len() < 3 {
            return None;
        }
        let mut bot_proj = Vec::with_capacity(fp.len());
        let mut top_proj = Vec::with_capacity(fp.len());
        for p in fp {
            let bp = cam.project(Vec3::new(p.x, p.y, z0), vp, center)?;
            let tp = cam.project(Vec3::new(p.x, p.y, z1), vp, center)?;
            bot_proj.push(bp);
            top_proj.push(tp);
        }

        // Compute footprint centroid so every side normal points outward.
        let cx = fp.iter().map(|p| p.x).sum::<f32>() / fp.len() as f32;
        let cy = fp.iter().map(|p| p.y).sum::<f32>() / fp.len() as f32;

        struct SideQuad {
            pts: [Point; 4],
            depth: f32,
            color: [u8; 4],
        }
        let mut sides = Vec::with_capacity(fp.len());
        for i in 0..fp.len() {
            let j = (i + 1) % fp.len();
            let p0 = fp[i];
            let p1 = fp[j];
            let dx = p1.x - p0.x;
            let dy = p1.y - p0.y;
            let mut nx = dy;
            let mut ny = -dx;
            let mid_x = (p0.x + p1.x) * 0.5 - cx;
            let mid_y = (p0.y + p1.y) * 0.5 - cy;
            if nx * mid_x + ny * mid_y < 0.0 {
                nx = -nx;
                ny = -ny;
            }
            let shaded = Camera3D::shade_face(base_fill, Vec3::new(nx, ny, 0.0));
            let avg_depth =
                (bot_proj[i].1 + bot_proj[j].1 + top_proj[j].1 + top_proj[i].1) * 0.25;
            sides.push(SideQuad {
                pts: [bot_proj[i].0, bot_proj[j].0, top_proj[j].0, top_proj[i].0],
                depth: avg_depth,
                color: rgba_u8(shaded.r, shaded.g, shaded.b, shaded.a),
            });
        }
        sides.sort_by(|a, b| a.depth.total_cmp(&b.depth));

        let stroke_u8 = rgba_u8(
            stroke_color.r,
            stroke_color.g,
            stroke_color.b,
            (stroke_color.a * opacity).clamp(0.0, 1.0),
        );
        let side_edge_col = rgba_u8(
            stroke_color.r * 0.82,
            stroke_color.g * 0.82,
            stroke_color.b * 0.82,
            (stroke_color.a * opacity * 0.65).clamp(0.0, 1.0),
        );
        for side in &sides {
            self.fill_polygon(&side.pts, side.color);
            if draw_border {
                self.draw_thick_line_aa(side.pts[0], side.pts[1], side_edge_col, 1);
                self.draw_thick_line_aa(side.pts[1], side.pts[2], side_edge_col, 1);
            }
        }

        // Top cap face.
        let top_pts: Vec<Point> = top_proj.iter().map(|(p, _, _)| *p).collect();
        let top_shaded = Camera3D::shade_face(base_fill, Vec3::new(0.0, 0.0, 1.0));
        let top_u8 = rgba_u8(top_shaded.r, top_shaded.g, top_shaded.b, top_shaded.a);
        self.fill_polygon(&top_pts, top_u8);

        if draw_border {
            let sw = ((stroke_width * vp.zoom).round() as i32).clamp(1, 5);
            let mut closed = top_pts;
            closed.push(closed[0]);
            self.draw_polyline_aa(&closed, stroke_u8, sw);
        }
        Some(top_u8)
    }

    fn render_node_3d(
        &mut self,
        node: &Node,
        vp: &Viewport,
        cam: Camera3D,
        center: Point,
        canvas_bg: [u8; 4],
    ) {
        let fp = node_3d_footprint(node);
        if fp.len() < 3 {
            return;
        }
        let z0 = node.style.elevation_z.max(0.0);
        let h = node_3d_height(node);
        let z1 = z0 + h;
        let opacity = node.style.opacity.clamp(0.0, 1.0);
        let base_fill = ColorRgba::new(
            node.style.fill.r,
            node.style.fill.g,
            node.style.fill.b,
            node.style.fill.a * opacity,
        );
        let draw_border = !matches!(node.style.border_style, BorderStyle::None);
        let hide_outer_shell = !node.custom_layers.is_empty() && node.image_data.is_none();

        let mut top_u8 = rgba_u8(base_fill.r, base_fill.g, base_fill.b, base_fill.a);
        if !hide_outer_shell {
            let Some(u8_col) = self.render_extruded_prism_3d(
                &fp,
                z0,
                z1,
                base_fill,
                node.style.stroke,
                opacity,
                node.style.stroke_width,
                draw_border,
                vp,
                cam,
                center,
            ) else {
                return;
            };
            top_u8 = u8_col;
        }

        // Extrude custom multi-layer symbols as stacked 3D prisms (matching render3d.rs).
        let mut label_z = z1;
        if !node.custom_layers.is_empty() {
            let b = node.bounds;
            for layer in &node.custom_layers {
                let lr = Rect::new(
                    b.x + layer.x * b.width,
                    b.y + layer.y * b.height,
                    (layer.w * b.width).max(4.0),
                    (layer.h * b.height).max(4.0),
                );
                let lz0 = z0 + layer.z_offset;
                let lh = if layer.depth > 0.5 {
                    layer.depth
                } else {
                    (h * 0.5).max(10.0)
                };
                let lz1 = lz0 + lh;
                label_z = label_z.max(lz1);
                let l_fp = shape_3d_footprint(&layer.shape, lr);
                let l_fill = ColorRgba::new(
                    layer.fill.r,
                    layer.fill.g,
                    layer.fill.b,
                    layer.fill.a * opacity,
                );
                let l_sw = if layer.stroke_width > 0.1 {
                    layer.stroke_width
                } else {
                    1.4
                };
                if let Some(layer_top_col) = self.render_extruded_prism_3d(
                    &l_fp,
                    lz0,
                    lz1,
                    l_fill,
                    layer.stroke,
                    opacity,
                    l_sw,
                    true,
                    vp,
                    cam,
                    center,
                ) {
                    top_u8 = layer_top_col;
                }
            }
        }

        let cx = fp.iter().map(|p| p.x).sum::<f32>() / fp.len() as f32;
        let cy = fp.iter().map(|p| p.y).sum::<f32>() / fp.len() as f32;

        // Node title centered on projected top face.
        if !node.title.trim().is_empty() {
            if let Some((label_pos, _, scale)) =
                cam.project(Vec3::new(cx, cy, label_z + 0.5), vp, center)
            {
                let font_px = (node.text_style.font_size * scale * 0.88).clamp(8.0, 26.0);
                let top_bg = alpha_blend_over(top_u8, canvas_bg);
                let raw_txt = rgba_u8(
                    node.text_style.color.r,
                    node.text_style.color.g,
                    node.text_style.color.b,
                    opacity,
                );
                let txt_col = ensure_contrast_against(raw_txt, top_bg);
                let max_w = (node.bounds.width * scale * 0.92).max(24.0);
                let clipped = self.truncate_text_to_width(node.title.trim(), font_px, max_w);
                self.draw_text_aa(label_pos.x, label_pos.y, &clipped, font_px, txt_col, true);
            }
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn render_edge_3d(
        &mut self,
        scene: &SceneGraph,
        edge: &rustflow_core::Edge,
        vp: &Viewport,
        time_seconds: f32,
        cam: Camera3D,
        center: Point,
        canvas_bg: [u8; 4],
    ) {
        let pts_2d = tessellate_edge_path(scene, edge);
        if pts_2d.len() < 2 {
            return;
        }
        let src_base = scene
            .get_node(edge.source_node)
            .map(|n| n.style.elevation_z.max(0.0))
            .unwrap_or(0.0);
        let dst_base = scene
            .get_node(edge.target_node)
            .map(|n| n.style.elevation_z.max(0.0))
            .unwrap_or(0.0);
        let src_z = scene
            .get_node(edge.source_node)
            .map(|n| n.style.elevation_z.max(0.0) + node_3d_height(n) * 0.36)
            .unwrap_or(8.0);
        let dst_z = scene
            .get_node(edge.target_node)
            .map(|n| n.style.elevation_z.max(0.0) + node_3d_height(n) * 0.36)
            .unwrap_or(8.0);
        let z_floor = src_base.min(dst_base) + 2.2;

        let mut total_len = 0.0f32;
        for w in pts_2d.windows(2) {
            total_len += w[0].distance_to(w[1]);
        }
        let dense_2d: Vec<Point> = if total_len > 1e-3 && pts_2d.len() < 20 {
            (0..=24)
                .filter_map(|s| sample_polyline_at(&pts_2d, s as f32 / 24.0))
                .collect()
        } else {
            pts_2d
        };
        let mut cum_len = Vec::with_capacity(dense_2d.len());
        let mut acc_len = 0.0f32;
        cum_len.push(0.0f32);
        for w in dense_2d.windows(2) {
            acc_len += w[0].distance_to(w[1]);
            cum_len.push(acc_len);
        }
        let total_safe = acc_len.max(1.0);
        let ramp = if acc_len > 56.0 { 0.14_f32 } else { 0.32_f32 };

        let mut pts_3d = Vec::with_capacity(dense_2d.len());
        let mut screen_pts = Vec::with_capacity(dense_2d.len());
        let mut shadow_pts = Vec::with_capacity(dense_2d.len());
        for (i, &p) in dense_2d.iter().enumerate() {
            let t = (cum_len[i] / total_safe).clamp(0.0, 1.0);
            let z = if acc_len <= 36.0 {
                (src_z + (dst_z - src_z) * t - 3.5 * 4.0 * t * (1.0 - t)).max(z_floor)
            } else if t < ramp {
                let u = t / ramp;
                let s = 0.5 - 0.5 * (u * std::f32::consts::PI).cos();
                src_z + (z_floor - src_z) * s
            } else if t > 1.0 - ramp {
                let u = (t - (1.0 - ramp)) / ramp;
                let s = 0.5 - 0.5 * (u * std::f32::consts::PI).cos();
                z_floor + (dst_z - z_floor) * s
            } else {
                z_floor
            };
            let w3 = Vec3::new(p.x, p.y, z);
            pts_3d.push(w3);
            if let Some((sp, _, _)) = cam.project(w3, vp, center) {
                screen_pts.push(sp);
            }
            if let Some((gp, _, _)) = cam.project(Vec3::new(p.x, p.y, 0.0), vp, center) {
                shadow_pts.push(gp);
            }
        }
        if screen_pts.len() < 2 {
            return;
        }

        // Ground contact shadow directly under the physical wire.
        if shadow_pts.len() >= 2 {
            let edge_shadow = if srgb_luminance(canvas_bg) < 0.45 {
                [0, 0, 0, 52]
            } else {
                [15, 23, 42, 34]
            };
            self.draw_polyline_aa(&shadow_pts, edge_shadow, 2);
        }

        let color = rgba_u8(edge.stroke.r, edge.stroke.g, edge.stroke.b, 1.0);
        let thickness = ((edge.stroke_width * vp.zoom).round() as i32).clamp(1, 5);
        let h = edge.id.wrapping_mul(0x9E37_79B9_7F4A_7C15);
        let edge_phase = ((h >> 32) as u32 as f32) / (u32::MAX as f32);
        let speed_factor = 0.86 + (((h & 0xFFFF) as u32 as f32) / 65535.0) * 0.28;

        match edge.animation {
            EdgeAnimation::MarchingAnts {
                speed,
                dash_length,
                gap_length,
                reverse,
            } => {
                let dir = if reverse { 1.0 } else { -1.0 };
                let dash = (dash_length * vp.zoom).max(4.0);
                let gap = (gap_length * vp.zoom).max(3.0);
                let offset = (time_seconds * speed * speed_factor * 0.9 + edge_phase * 24.0) * dir;
                self.draw_dashed_polyline_aa(&screen_pts, color, thickness, dash, gap, offset);
            }
            EdgeAnimation::PulseParticles {
                speed,
                particle_count,
                radius,
                color: pcol,
            } => {
                self.draw_polyline_aa(&screen_pts, color, thickness);
                let count = particle_count.clamp(1, 12);
                let pr = ((radius * vp.zoom).round() as i32).clamp(2, 9);
                let pc = rgba_u8(pcol.r, pcol.g, pcol.b, 1.0);
                let vel_px = (if speed > 4.0 { speed * 1.65 } else { speed * 145.0 }) * speed_factor;
                let rate = (vel_px / total_safe.max(48.0)).clamp(0.12, 1.35);
                for idx in 0..count {
                    let t = (time_seconds * rate + edge_phase + idx as f32 / count as f32)
                        .rem_euclid(1.0);
                    if let Some(w3) = sample_polyline_3d_at(&pts_3d, t) {
                        if let Some((sp, _, _)) = cam.project(w3, vp, center) {
                            self.fill_circle_aa(sp.x.round() as i32, sp.y.round() as i32, pr, pc);
                        }
                    }
                }
            }
            EdgeAnimation::DataPackets {
                speed,
                packet_count,
                color: pcol,
            } => {
                self.draw_polyline_aa(&screen_pts, color, thickness);
                let count = packet_count.clamp(1, 10);
                let pc = rgba_u8(pcol.r, pcol.g, pcol.b, 1.0);
                let vel_px = (if speed > 4.0 { speed * 1.5 } else { speed * 130.0 }) * speed_factor;
                let rate = (vel_px / total_safe.max(48.0)).clamp(0.10, 1.25);
                let pkt_w = (4.5 * vp.zoom).round().clamp(3.0, 8.0) as i32;
                let dt = (10.0 / total_safe.max(48.0)).clamp(0.02, 0.12);
                for idx in 0..count {
                    let t = (time_seconds * rate + edge_phase + idx as f32 / count as f32)
                        .rem_euclid(1.0);
                    if let (Some(w0), Some(w1)) = (
                        sample_polyline_3d_at(&pts_3d, (t - dt * 0.5).clamp(0.0, 1.0)),
                        sample_polyline_3d_at(&pts_3d, (t + dt * 0.5).clamp(0.0, 1.0)),
                    ) {
                        if let (Some((p0, _, _)), Some((p1, _, _))) =
                            (cam.project(w0, vp, center), cam.project(w1, vp, center))
                        {
                            self.draw_thick_line_aa(p0, p1, pc, pkt_w);
                        }
                    }
                }
            }
            EdgeAnimation::NeonBeam {
                speed,
                beam_length,
                color: pcol,
            } => {
                self.draw_polyline_aa(&screen_pts, color, thickness);
                let vel_px = (if speed > 4.0 { speed * 2.0 } else { speed * 180.0 }) * speed_factor;
                let rate = (vel_px / total_safe.max(48.0)).clamp(0.15, 1.6);
                let head_t = (time_seconds * rate + edge_phase).rem_euclid(1.0);
                let span = beam_length.clamp(0.08, 0.45);
                let steps = 8usize;
                for s in 0..steps {
                    let f0 = s as f32 / steps as f32;
                    let f1 = (s + 1) as f32 / steps as f32;
                    let t0 = (head_t - span * (1.0 - f0)).clamp(0.0, 1.0);
                    let t1 = (head_t - span * (1.0 - f1)).clamp(0.0, 1.0);
                    if t1 > t0 + 1e-4 {
                        if let (Some(w0), Some(w1)) = (
                            sample_polyline_3d_at(&pts_3d, t0),
                            sample_polyline_3d_at(&pts_3d, t1),
                        ) {
                            if let (Some((p0, _, _)), Some((p1, _, _))) =
                                (cam.project(w0, vp, center), cam.project(w1, vp, center))
                            {
                                let bc = rgba_u8(
                                    pcol.r,
                                    pcol.g,
                                    pcol.b,
                                    (0.2 + 0.8 * f1).clamp(0.0, 1.0),
                                );
                                self.draw_thick_line_aa(p0, p1, bc, (thickness + 2).min(7));
                            }
                        }
                    }
                }
            }
            EdgeAnimation::ErrorPacket { .. } => {
                let err_col = [220, 38, 38, 255];
                let dash = (7.0 * vp.zoom).max(4.0);
                let gap = (5.0 * vp.zoom).max(3.0);
                self.draw_dashed_polyline_aa(&screen_pts, err_col, thickness, dash, gap, 0.0);
            }
            EdgeAnimation::WarningIssue { speed, .. } => {
                let warn_col = [217, 119, 6, 255];
                let dash = (9.0 * vp.zoom).max(5.0);
                let gap = (5.0 * vp.zoom).max(3.0);
                let offset = -(time_seconds * speed * speed_factor * 0.55);
                self.draw_dashed_polyline_aa(&screen_pts, warn_col, thickness, dash, gap, offset);
            }
            EdgeAnimation::None => {
                self.draw_polyline_aa(&screen_pts, color, thickness);
            }
        }

        if !matches!(edge.arrow, EdgeArrowStyle::None) {
            let tip = *screen_pts.last().unwrap();
            if let Some(&prev) = screen_pts
                .iter()
                .rev()
                .skip(1)
                .find(|p| p.distance_to(tip) > 1.5)
            {
                let arrow_size = (9.0 * vp.zoom).clamp(5.0, 14.0);
                self.draw_arrow_styled(tip, prev, color, edge.arrow, arrow_size);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn wrap_text_lines_respects_max_lines_even_with_long_words() {
        let fb = HeadlessFramebuffer::new(200, 100, [255, 255, 255, 255]);
        let lines = fb.wrap_text_lines(
            "SuperLongUnbrokenIdentifierName alpha beta gamma delta epsilon",
            14.0,
            80.0,
            2,
        );
        assert!(lines.len() <= 2, "got {} lines: {lines:?}", lines.len());
        assert!(lines.last().unwrap().ends_with("..."));
    }

    #[test]
    fn truncate_text_handles_multibyte_utf8_and_narrow_width() {
        let fb = HeadlessFramebuffer::new(100, 100, [255, 255, 255, 255]);
        let out = fb.truncate_text_to_width("Hello — Café 世界", 14.0, 45.0);
        assert!(!out.is_empty());
        assert!(fb.truncate_text_to_width("X", 14.0, 2.0) == "X");
    }

    #[test]
    fn draw_text_along_path_does_not_panic_on_short_edge_with_long_label() {
        let mut fb = HeadlessFramebuffer::new(200, 100, [248, 250, 252, 255]);
        // Path length is 20px, far shorter than the label width (~250px)
        let pts = [Point::new(40.0, 50.0), Point::new(60.0, 50.0)];
        fb.draw_text_along_path_aa(
            &pts,
            "VeryLongEdgeLabelThatExceedsPathLength",
            16.0,
            0.5,
            0.0,
            [15, 23, 42, 255],
            [255, 255, 255, 220],
            true,
        );
    }

    #[test]
    fn ensure_contrast_flips_dark_text_on_dark_canvas() {
        let dark_canvas = [20, 22, 30, 255];
        let dark_text = [15, 23, 42, 255];
        let adjusted = ensure_contrast_against(dark_text, dark_canvas);
        assert!(srgb_luminance(adjusted) > 0.7);
    }

    #[test]
    fn render_scene_3d_produces_distinct_output_and_preserves_2d() {
        let mut scene = SceneGraph::new();
        let mut n1 = Node::new_react_flow_card(
            1,
            "API Gateway",
            rustflow_core::Rect::new(80.0, 100.0, 140.0, 70.0),
        );
        n1.style.elevation_z = 12.0;
        n1.style.height_3d = 32.0;
        let mut n2 = Node::new_react_flow_card(
            2,
            "Database",
            rustflow_core::Rect::new(340.0, 160.0, 120.0, 70.0),
        );
        n2.shape = ShapeKind::Cylinder;
        scene.insert_node(n1);
        scene.insert_node(n2);
        let mut edge = rustflow_core::Edge::new_bezier(10, 1, 2);
        edge.animation = EdgeAnimation::PulseParticles {
            speed: 1.0,
            particle_count: 3,
            radius: 4.0,
            color: ColorRgba::INDIGO_500,
        };
        scene.insert_edge(edge);

        let vp = Viewport::new(640.0, 360.0);
        let bg = [248, 250, 252, 255];

        let mut fb_2d_ref = HeadlessFramebuffer::new(640, 360, bg);
        fb_2d_ref.render_scene_with_bg(&scene, &vp, 0.25, ExportBgStyle::Dots);

        let mut fb_2d_cfg = HeadlessFramebuffer::new(640, 360, bg);
        fb_2d_cfg.render_scene_with_config(&scene, &vp, 0.25, &RasterExportConfig::default());
        assert_eq!(
            fb_2d_ref.checksum(),
            fb_2d_cfg.checksum(),
            "camera_3d=None must match 2D export bit-for-bit"
        );

        let mut cam = Camera3D::default();
        cam.reset_perspective();
        cam.blend = 1.0;
        let mut fb_3d = HeadlessFramebuffer::new(640, 360, bg);
        fb_3d.render_scene_with_config(
            &scene,
            &vp,
            0.25,
            &RasterExportConfig {
                bg_style: ExportBgStyle::Dots,
                camera_3d: Some(cam),
            },
        );
        assert!(
            fb_3d.pixel_diff_ratio(&fb_2d_ref) > 0.02,
            "3D render should differ visually from flat 2D render"
        );
    }

    #[test]
    fn custom_layers_raster_differs_from_plain_node_in_2d_25d_and_3d() {
        use rustflow_core::SymbolLayer;

        let vp = Viewport::new(320.0, 240.0);
        let bg = [248, 250, 252, 255];

        let mut plain_scene = SceneGraph::new();
        let plain = Node::new_react_flow_card(1, "Node", Rect::new(60.0, 50.0, 140.0, 100.0));
        plain_scene.insert_node(plain);

        let mut layered_scene = SceneGraph::new();
        let mut layered = Node::new_react_flow_card(1, "Node", Rect::new(60.0, 50.0, 140.0, 100.0));
        layered.custom_layers = vec![
            SymbolLayer {
                shape: ShapeKind::Hexagon,
                x: 0.05,
                y: 0.10,
                w: 0.90,
                h: 0.80,
                fill: ColorRgba::new(0.20, 0.50, 0.95, 1.0),
                stroke: ColorRgba::new(0.05, 0.15, 0.45, 1.0),
                z_offset: 0.0,
                depth: 14.0,
                stroke_width: 2.5,
            },
            SymbolLayer {
                shape: ShapeKind::Shield,
                x: 0.25,
                y: 0.20,
                w: 0.50,
                h: 0.60,
                fill: ColorRgba::new(0.95, 0.35, 0.25, 1.0),
                stroke: ColorRgba::new(0.40, 0.05, 0.05, 1.0),
                z_offset: 18.0,
                depth: 16.0,
                stroke_width: 3.0,
            },
        ];
        layered_scene.insert_node(layered.clone());

        // 2D parity check
        let mut fb_plain_2d = HeadlessFramebuffer::new(320, 240, bg);
        fb_plain_2d.render_scene_with_bg(&plain_scene, &vp, 0.0, ExportBgStyle::None);
        let mut fb_layer_2d = HeadlessFramebuffer::new(320, 240, bg);
        fb_layer_2d.render_scene_with_bg(&layered_scene, &vp, 0.0, ExportBgStyle::None);
        assert!(
            fb_layer_2d.pixel_diff_ratio(&fb_plain_2d) > 0.01,
            "layered 2D raster should differ from no-layer node"
        );

        // 2.5D extrusion + z_offset lift check
        let mut layered_25d_scene = SceneGraph::new();
        let mut layered_25d = layered.clone();
        layered_25d.style.depth_25d = 12.0;
        layered_25d_scene.insert_node(layered_25d);
        let mut fb_layer_25d = HeadlessFramebuffer::new(320, 240, bg);
        fb_layer_25d.render_scene_with_bg(&layered_25d_scene, &vp, 0.0, ExportBgStyle::None);
        assert!(
            fb_layer_25d.pixel_diff_ratio(&fb_layer_2d) > 0.005,
            "2.5D depth + z_offset lift should change layered raster output"
        );

        // 3D extrusion check
        let mut cam = Camera3D::default();
        cam.reset_perspective();
        cam.blend = 1.0;
        let cfg_3d = RasterExportConfig {
            bg_style: ExportBgStyle::None,
            camera_3d: Some(cam),
        };
        let mut fb_plain_3d = HeadlessFramebuffer::new(320, 240, bg);
        fb_plain_3d.render_scene_with_config(&plain_scene, &vp, 0.0, &cfg_3d);
        let mut fb_layer_3d = HeadlessFramebuffer::new(320, 240, bg);
        fb_layer_3d.render_scene_with_config(&layered_scene, &vp, 0.0, &cfg_3d);
        assert!(
            fb_layer_3d.pixel_diff_ratio(&fb_plain_3d) > 0.01,
            "layered 3D raster should differ from no-layer node"
        );
    }
}
