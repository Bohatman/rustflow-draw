//! Immediate-mode 2D vector painter & flat binary draw-command encoder (`rustflow-sui`).

use crate::types::{CornerRadius, LayerId, Shadow, StrokeKind};
use std::sync::Arc;

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Vec2 {
    pub x: f32,
    pub y: f32,
}

impl Vec2 {
    pub const ZERO: Self = Self { x: 0.0, y: 0.0 };
    pub const INFINITY: Self = Self {
        x: f32::INFINITY,
        y: f32::INFINITY,
    };
    pub const X: Self = Self { x: 1.0, y: 0.0 };
    pub const Y: Self = Self { x: 0.0, y: 1.0 };

    pub const fn new(x: f32, y: f32) -> Self {
        Self { x, y }
    }
    pub const fn splat(v: f32) -> Self {
        Self { x: v, y: v }
    }
    pub fn length(self) -> f32 {
        (self.x * self.x + self.y * self.y).sqrt()
    }
    pub fn length_sq(self) -> f32 {
        self.x * self.x + self.y * self.y
    }
    pub fn normalized(self) -> Self {
        let len = self.length();
        if len > 0.0 {
            self / len
        } else {
            Self::ZERO
        }
    }
    pub fn max(self, other: Self) -> Self {
        Self {
            x: self.x.max(other.x),
            y: self.y.max(other.y),
        }
    }
    pub fn min(self, other: Self) -> Self {
        Self {
            x: self.x.min(other.x),
            y: self.y.min(other.y),
        }
    }
}

pub const fn vec2(x: f32, y: f32) -> Vec2 {
    Vec2::new(x, y)
}

impl From<[f32; 2]> for Vec2 {
    fn from(a: [f32; 2]) -> Self {
        Self::new(a[0], a[1])
    }
}
impl From<(f32, f32)> for Vec2 {
    fn from(t: (f32, f32)) -> Self {
        Self::new(t.0, t.1)
    }
}
impl std::ops::Add for Vec2 {
    type Output = Self;
    fn add(self, rhs: Self) -> Self {
        Self {
            x: self.x + rhs.x,
            y: self.y + rhs.y,
        }
    }
}
impl std::ops::AddAssign for Vec2 {
    fn add_assign(&mut self, rhs: Self) {
        self.x += rhs.x;
        self.y += rhs.y;
    }
}
impl std::ops::Sub for Vec2 {
    type Output = Self;
    fn sub(self, rhs: Self) -> Self {
        Self {
            x: self.x - rhs.x,
            y: self.y - rhs.y,
        }
    }
}
impl std::ops::SubAssign for Vec2 {
    fn sub_assign(&mut self, rhs: Self) {
        self.x -= rhs.x;
        self.y -= rhs.y;
    }
}
impl std::ops::Mul<f32> for Vec2 {
    type Output = Self;
    fn mul(self, rhs: f32) -> Self {
        Self {
            x: self.x * rhs,
            y: self.y * rhs,
        }
    }
}
impl std::ops::Div<f32> for Vec2 {
    type Output = Self;
    fn div(self, rhs: f32) -> Self {
        Self {
            x: self.x / rhs,
            y: self.y / rhs,
        }
    }
}
impl std::ops::Neg for Vec2 {
    type Output = Self;
    fn neg(self) -> Self {
        Self {
            x: -self.x,
            y: -self.y,
        }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Pos2 {
    pub x: f32,
    pub y: f32,
}

impl Pos2 {
    pub const ZERO: Self = Self { x: 0.0, y: 0.0 };

    pub const fn new(x: f32, y: f32) -> Self {
        Self { x, y }
    }
    pub fn to_vec2(self) -> Vec2 {
        Vec2::new(self.x, self.y)
    }
    pub fn distance(self, other: Self) -> f32 {
        (self - other).length()
    }
    pub fn distance_sq(self, other: Self) -> f32 {
        (self - other).length_sq()
    }
    pub fn clamp(self, min: Self, max: Self) -> Self {
        Self {
            x: self.x.clamp(min.x, max.x.max(min.x)),
            y: self.y.clamp(min.y, max.y.max(min.y)),
        }
    }
}

impl From<[f32; 2]> for Pos2 {
    fn from(a: [f32; 2]) -> Self {
        Self::new(a[0], a[1])
    }
}
impl std::ops::Add<Vec2> for Pos2 {
    type Output = Self;
    fn add(self, rhs: Vec2) -> Self {
        Self {
            x: self.x + rhs.x,
            y: self.y + rhs.y,
        }
    }
}
impl std::ops::AddAssign<Vec2> for Pos2 {
    fn add_assign(&mut self, rhs: Vec2) {
        self.x += rhs.x;
        self.y += rhs.y;
    }
}
impl std::ops::Sub for Pos2 {
    type Output = Vec2;
    fn sub(self, rhs: Self) -> Vec2 {
        Vec2 {
            x: self.x - rhs.x,
            y: self.y - rhs.y,
        }
    }
}
impl std::ops::Sub<Vec2> for Pos2 {
    type Output = Self;
    fn sub(self, rhs: Vec2) -> Self {
        Self {
            x: self.x - rhs.x,
            y: self.y - rhs.y,
        }
    }
}
impl std::ops::SubAssign<Vec2> for Pos2 {
    fn sub_assign(&mut self, rhs: Vec2) {
        self.x -= rhs.x;
        self.y -= rhs.y;
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Rect {
    pub min: Pos2,
    pub max: Pos2,
}

impl Rect {
    pub const NOTHING: Self = Self {
        min: Pos2 {
            x: f32::INFINITY,
            y: f32::INFINITY,
        },
        max: Pos2 {
            x: f32::NEG_INFINITY,
            y: f32::NEG_INFINITY,
        },
    };
    pub const ZERO: Self = Self {
        min: Pos2::ZERO,
        max: Pos2::ZERO,
    };

    pub const fn from_min_max(min: Pos2, max: Pos2) -> Self {
        Self { min, max }
    }
    pub fn from_min_size(min: Pos2, size: Vec2) -> Self {
        Self {
            min,
            max: min + size,
        }
    }
    pub fn from_center_size(center: Pos2, size: Vec2) -> Self {
        let half = size * 0.5;
        Self {
            min: center - half,
            max: center + half,
        }
    }
    pub fn from_two_pos(a: Pos2, b: Pos2) -> Self {
        Self {
            min: Pos2::new(a.x.min(b.x), a.y.min(b.y)),
            max: Pos2::new(a.x.max(b.x), a.y.max(b.y)),
        }
    }

    pub fn center(&self) -> Pos2 {
        Pos2::new(
            (self.min.x + self.max.x) * 0.5,
            (self.min.y + self.max.y) * 0.5,
        )
    }
    pub fn size(&self) -> Vec2 {
        self.max - self.min
    }
    pub fn width(&self) -> f32 {
        (self.max.x - self.min.x).max(0.0)
    }
    pub fn height(&self) -> f32 {
        (self.max.y - self.min.y).max(0.0)
    }
    pub fn left(&self) -> f32 {
        self.min.x
    }
    pub fn right(&self) -> f32 {
        self.max.x
    }
    pub fn top(&self) -> f32 {
        self.min.y
    }
    pub fn bottom(&self) -> f32 {
        self.max.y
    }
    pub fn left_top(&self) -> Pos2 {
        self.min
    }
    pub fn right_top(&self) -> Pos2 {
        Pos2::new(self.max.x, self.min.y)
    }
    pub fn left_bottom(&self) -> Pos2 {
        Pos2::new(self.min.x, self.max.y)
    }
    pub fn right_bottom(&self) -> Pos2 {
        self.max
    }
    pub fn center_top(&self) -> Pos2 {
        Pos2::new((self.min.x + self.max.x) * 0.5, self.min.y)
    }
    pub fn center_bottom(&self) -> Pos2 {
        Pos2::new((self.min.x + self.max.x) * 0.5, self.max.y)
    }
    pub fn left_center(&self) -> Pos2 {
        Pos2::new(self.min.x, (self.min.y + self.max.y) * 0.5)
    }
    pub fn right_center(&self) -> Pos2 {
        Pos2::new(self.max.x, (self.min.y + self.max.y) * 0.5)
    }
    pub fn contains(&self, p: Pos2) -> bool {
        p.x >= self.min.x && p.x <= self.max.x && p.y >= self.min.y && p.y <= self.max.y
    }
    pub fn intersects(&self, other: Self) -> bool {
        self.min.x <= other.max.x
            && self.max.x >= other.min.x
            && self.min.y <= other.max.y
            && self.max.y >= other.min.y
    }
    pub fn intersect(self, other: Self) -> Self {
        Self {
            min: Pos2::new(self.min.x.max(other.min.x), self.min.y.max(other.min.y)),
            max: Pos2::new(self.max.x.min(other.max.x), self.max.y.min(other.max.y)),
        }
    }
    pub fn union(self, other: Self) -> Self {
        if self.min.x > self.max.x || self.min.y > self.max.y {
            return other;
        }
        if other.min.x > other.max.x || other.min.y > other.max.y {
            return self;
        }
        Self {
            min: Pos2::new(self.min.x.min(other.min.x), self.min.y.min(other.min.y)),
            max: Pos2::new(self.max.x.max(other.max.x), self.max.y.max(other.max.y)),
        }
    }
    pub fn expand(self, amount: f32) -> Self {
        Self {
            min: self.min - Vec2::splat(amount),
            max: self.max + Vec2::splat(amount),
        }
    }
    pub fn expand2(self, amount: Vec2) -> Self {
        Self {
            min: self.min - amount,
            max: self.max + amount,
        }
    }
    pub fn shrink(self, amount: f32) -> Self {
        self.expand(-amount)
    }
    pub fn shrink2(self, amount: Vec2) -> Self {
        self.expand2(-amount)
    }
    pub fn translate(self, d: Vec2) -> Self {
        Self {
            min: self.min + d,
            max: self.max + d,
        }
    }
    pub fn clamp(&self, p: Pos2) -> Pos2 {
        p.clamp(self.min, self.max)
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub struct Color32 {
    pub r: u8,
    pub g: u8,
    pub b: u8,
    pub a: u8,
}

impl Color32 {
    pub const TRANSPARENT: Self = Self {
        r: 0,
        g: 0,
        b: 0,
        a: 0,
    };
    pub const BLACK: Self = Self {
        r: 0,
        g: 0,
        b: 0,
        a: 255,
    };
    pub const WHITE: Self = Self {
        r: 255,
        g: 255,
        b: 255,
        a: 255,
    };
    pub const RED: Self = Self {
        r: 220,
        g: 38,
        b: 38,
        a: 255,
    };
    pub const GREEN: Self = Self {
        r: 22,
        g: 163,
        b: 74,
        a: 255,
    };
    pub const BLUE: Self = Self {
        r: 37,
        g: 99,
        b: 235,
        a: 255,
    };
    pub const GRAY: Self = Self {
        r: 128,
        g: 128,
        b: 128,
        a: 255,
    };
    pub const LIGHT_GRAY: Self = Self {
        r: 210,
        g: 210,
        b: 214,
        a: 255,
    };
    pub const DARK_GRAY: Self = Self {
        r: 64,
        g: 64,
        b: 72,
        a: 255,
    };

    pub const fn from_rgb(r: u8, g: u8, b: u8) -> Self {
        Self { r, g, b, a: 255 }
    }
    pub const fn from_rgba_unmultiplied(r: u8, g: u8, b: u8, a: u8) -> Self {
        Self { r, g, b, a }
    }
    pub const fn from_rgba_premultiplied(r: u8, g: u8, b: u8, a: u8) -> Self {
        Self { r, g, b, a }
    }
    pub const fn from_black_alpha(a: u8) -> Self {
        Self { r: 0, g: 0, b: 0, a }
    }
    pub const fn from_white_alpha(a: u8) -> Self {
        Self {
            r: 255,
            g: 255,
            b: 255,
            a,
        }
    }
    pub const fn from_gray(l: u8) -> Self {
        Self {
            r: l,
            g: l,
            b: l,
            a: 255,
        }
    }
    pub const fn r(&self) -> u8 {
        self.r
    }
    pub const fn g(&self) -> u8 {
        self.g
    }
    pub const fn b(&self) -> u8 {
        self.b
    }
    pub const fn a(&self) -> u8 {
        self.a
    }
    pub const fn to_array(&self) -> [u8; 4] {
        [self.r, self.g, self.b, self.a]
    }
    pub const fn to_srgba_unmultiplied(&self) -> [u8; 4] {
        [self.r, self.g, self.b, self.a]
    }
    pub fn gamma_multiply(self, factor: f32) -> Self {
        let f = factor.clamp(0.0, 1.0);
        Self {
            r: self.r,
            g: self.g,
            b: self.b,
            a: (self.a as f32 * f).round() as u8,
        }
    }
    pub fn to_normalized_gamma_f32(&self) -> [f32; 4] {
        [
            self.r as f32 / 255.0,
            self.g as f32 / 255.0,
            self.b as f32 / 255.0,
            self.a as f32 / 255.0,
        ]
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Stroke {
    pub width: f32,
    pub color: Color32,
}

impl Stroke {
    pub const NONE: Self = Self {
        width: 0.0,
        color: Color32::TRANSPARENT,
    };

    pub const fn new(width: f32, color: Color32) -> Self {
        Self { width, color }
    }
}

impl From<(f32, Color32)> for Stroke {
    fn from(t: (f32, Color32)) -> Self {
        Self::new(t.0, t.1)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Align {
    Min,
    Center,
    Max,
}

impl Align {
    pub const LEFT: Self = Self::Min;
    pub const RIGHT: Self = Self::Max;
    pub const TOP: Self = Self::Min;
    pub const BOTTOM: Self = Self::Max;
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Align2 {
    pub horiz: Align,
    pub vert: Align,
}

impl Align2 {
    pub const LEFT_TOP: Self = Self {
        horiz: Align::Min,
        vert: Align::Min,
    };
    pub const LEFT_CENTER: Self = Self {
        horiz: Align::Min,
        vert: Align::Center,
    };
    pub const LEFT_BOTTOM: Self = Self {
        horiz: Align::Min,
        vert: Align::Max,
    };
    pub const CENTER_TOP: Self = Self {
        horiz: Align::Center,
        vert: Align::Min,
    };
    pub const CENTER_CENTER: Self = Self {
        horiz: Align::Center,
        vert: Align::Center,
    };
    pub const CENTER_BOTTOM: Self = Self {
        horiz: Align::Center,
        vert: Align::Max,
    };
    pub const RIGHT_TOP: Self = Self {
        horiz: Align::Max,
        vert: Align::Min,
    };
    pub const RIGHT_CENTER: Self = Self {
        horiz: Align::Max,
        vert: Align::Center,
    };
    pub const RIGHT_BOTTOM: Self = Self {
        horiz: Align::Max,
        vert: Align::Max,
    };

    pub const fn x(&self) -> Align {
        self.horiz
    }
    pub const fn y(&self) -> Align {
        self.vert
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Order {
    Background,
    PanelResizeLine,
    Middle,
    Foreground,
    Tooltip,
    Debug,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CursorIcon {
    Default,
    None,
    PointingHand,
    Grab,
    Grabbing,
    Crosshair,
    Text,
    ResizeHorizontal,
    ResizeVertical,
    ResizeNwSe,
    ResizeNeSw,
    Move,
    NotAllowed,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum FontFamily {
    Proportional,
    Monospace,
}

#[derive(Clone, Debug, PartialEq)]
pub struct FontId {
    pub size: f32,
    pub family: FontFamily,
}

impl FontId {
    pub const fn new(size: f32, family: FontFamily) -> Self {
        Self { size, family }
    }
    pub const fn proportional(size: f32) -> Self {
        Self {
            size,
            family: FontFamily::Proportional,
        }
    }
    pub const fn monospace(size: f32) -> Self {
        Self {
            size,
            family: FontFamily::Monospace,
        }
    }
}

impl From<f32> for FontId {
    fn from(size: f32) -> Self {
        Self::proportional(size)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum TextStyle {
    Small,
    Body,
    Button,
    Heading,
    Monospace,
}

#[derive(Clone, Debug, PartialEq)]
pub struct RichText {
    pub text: String,
    pub size: Option<f32>,
    pub color: Option<Color32>,
    pub strong: bool,
    pub weak: bool,
    pub monospace: bool,
    pub italics: bool,
}

impl RichText {
    pub fn new(text: impl Into<String>) -> Self {
        Self {
            text: text.into(),
            size: None,
            color: None,
            strong: false,
            weak: false,
            monospace: false,
            italics: false,
        }
    }
    pub fn color(mut self, color: Color32) -> Self {
        self.color = Some(color);
        self
    }
    pub fn size(mut self, size: f32) -> Self {
        self.size = Some(size);
        self
    }
    pub fn strong(mut self) -> Self {
        self.strong = true;
        self
    }
    pub fn weak(mut self) -> Self {
        self.weak = true;
        self
    }
    pub fn small(mut self) -> Self {
        self.size = Some(10.5);
        self
    }
    pub fn heading(mut self) -> Self {
        self.size = Some(16.0);
        self.strong = true;
        self
    }
    pub fn monospace(mut self) -> Self {
        self.monospace = true;
        self
    }
    pub fn italics(mut self) -> Self {
        self.italics = true;
        self
    }
}

impl From<&str> for RichText {
    fn from(s: &str) -> Self {
        Self::new(s)
    }
}
impl From<String> for RichText {
    fn from(s: String) -> Self {
        Self::new(s)
    }
}
impl From<&String> for RichText {
    fn from(s: &String) -> Self {
        Self::new(s.clone())
    }
}
impl From<RichText> for String {
    fn from(rt: RichText) -> Self {
        rt.text
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct Sense {
    pub click: bool,
    pub drag: bool,
    pub focusable: bool,
}

impl Sense {
    pub const fn click() -> Self {
        Self {
            click: true,
            drag: false,
            focusable: false,
        }
    }
    pub const fn drag() -> Self {
        Self {
            click: false,
            drag: true,
            focusable: false,
        }
    }
    pub const fn click_and_drag() -> Self {
        Self {
            click: true,
            drag: true,
            focusable: false,
        }
    }
    pub const fn hover() -> Self {
        Self {
            click: false,
            drag: false,
            focusable: false,
        }
    }
    pub const fn union(self, other: Self) -> Self {
        Self {
            click: self.click || other.click,
            drag: self.drag || other.drag,
            focusable: self.focusable || other.focusable,
        }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub struct TextureId(pub u64);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TextureFilter {
    Nearest,
    Linear,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TextureWrapMode {
    ClampToEdge,
    Repeat,
    MirroredRepeat,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct TextureOptions {
    pub magnification: TextureFilter,
    pub minification: TextureFilter,
    pub wrap_mode: TextureWrapMode,
    pub mipmap_mode: Option<TextureFilter>,
}

impl TextureOptions {
    pub const LINEAR: Self = Self {
        magnification: TextureFilter::Linear,
        minification: TextureFilter::Linear,
        wrap_mode: TextureWrapMode::ClampToEdge,
        mipmap_mode: None,
    };
    pub const NEAREST: Self = Self {
        magnification: TextureFilter::Nearest,
        minification: TextureFilter::Nearest,
        wrap_mode: TextureWrapMode::ClampToEdge,
        mipmap_mode: None,
    };
}

impl Default for TextureOptions {
    fn default() -> Self {
        Self::LINEAR
    }
}

#[derive(Clone, Debug)]
pub struct ColorImage {
    pub size: [usize; 2],
    pub pixels: Vec<Color32>,
}

impl ColorImage {
    pub fn from_rgba_unmultiplied(size: [usize; 2], rgba: &[u8]) -> Self {
        let count = size[0].saturating_mul(size[1]);
        let mut pixels = Vec::with_capacity(count);
        for chunk in rgba.chunks_exact(4).take(count) {
            pixels.push(Color32::from_rgba_unmultiplied(
                chunk[0], chunk[1], chunk[2], chunk[3],
            ));
        }
        pixels.resize(count, Color32::TRANSPARENT);
        Self { size, pixels }
    }

    pub fn to_rgba_bytes(&self) -> Vec<u8> {
        let mut out = Vec::with_capacity(self.pixels.len() * 4);
        for c in &self.pixels {
            out.extend_from_slice(&[c.r, c.g, c.b, c.a]);
        }
        out
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct TextureHandle {
    pub id: u64,
    pub size: [usize; 2],
}

impl TextureHandle {
    pub fn id(&self) -> TextureId {
        TextureId(self.id)
    }
    pub fn size_vec2(&self) -> Vec2 {
        Vec2::new(self.size[0] as f32, self.size[1] as f32)
    }
}

impl From<&TextureHandle> for TextureId {
    fn from(h: &TextureHandle) -> Self {
        TextureId(h.id)
    }
}

pub fn measure_text_advance(text: &str, font_id: &FontId, strong: bool) -> Vec2 {
    let mono = matches!(font_id.family, FontFamily::Monospace);
    let weight_scale = if strong { 1.05 } else { 1.0 };
    let mut w = 0.0_f32;
    let mut max_w = 0.0_f32;
    let mut lines = 1usize;
    for ch in text.chars() {
        if ch == '\n' {
            max_w = max_w.max(w);
            w = 0.0;
            lines += 1;
            continue;
        }
        let factor = if mono {
            0.60
        } else {
            match ch {
                'i' | 'l' | '!' | '|' | '.' | ',' | ':' | ';' | '\'' => 0.30,
                'I' | 'j' | 't' | 'f' | 'r' | '(' | ')' | '[' | ']' | '-' => 0.38,
                ' ' => 0.31,
                'm' | 'w' => 0.84,
                'M' | 'W' => 0.90,
                'A'..='Z' => 0.66,
                '0'..='9' => 0.56,
                _ if !ch.is_ascii() => 0.88,
                _ => 0.54,
            }
        };
        w += font_id.size * factor * weight_scale;
    }
    max_w = max_w.max(w);
    Vec2::new(max_w, font_id.size * 1.24 * lines as f32)
}

#[derive(Clone, Debug)]
pub struct Galley {
    pub text: String,
    pub font_id: FontId,
    pub color: Color32,
    pub rect: Rect,
}

impl Galley {
    pub fn size(&self) -> Vec2 {
        self.rect.size()
    }
}

pub mod epaint {
    use super::{Align2, Color32, FontId, Galley, Pos2, Shadow as TopShadow};
    use std::sync::Arc;

    #[derive(Clone, Copy, Debug, Default, PartialEq)]
    pub struct Vertex {
        pub pos: Pos2,
        pub uv: Pos2,
        pub color: Color32,
    }

    pub const WHITE_UV: Pos2 = Pos2 { x: 0.0, y: 0.0 };
    pub type Shadow = TopShadow;

    #[derive(Clone, Debug)]
    pub struct TextShape {
        pub pos: Pos2,
        pub text: String,
        pub font_id: FontId,
        pub color: Color32,
        pub align: Align2,
        pub strong: bool,
        pub angle: f32,
    }

    impl TextShape {
        pub fn new(pos: Pos2, galley: Arc<Galley>, fallback_color: Color32) -> Self {
            let col = if galley.color.a > 0 {
                galley.color
            } else {
                fallback_color
            };
            Self {
                pos,
                text: galley.text.clone(),
                font_id: galley.font_id.clone(),
                color: col,
                align: Align2::LEFT_TOP,
                strong: false,
                angle: 0.0,
            }
        }

        pub fn with_angle(mut self, angle: f32) -> Self {
            self.angle = angle;
            self
        }
    }
}

#[derive(Clone, Debug, Default)]
pub struct Mesh {
    pub vertices: Vec<epaint::Vertex>,
    pub indices: Vec<u32>,
    pub texture_id: TextureId,
}

#[derive(Clone, Debug)]
pub enum Shape {
    Noop,
    Vec(Vec<Shape>),
    RectFilled {
        rect: Rect,
        corner_radius: f32,
        fill: Color32,
    },
    RectStroke {
        rect: Rect,
        corner_radius: f32,
        stroke: Stroke,
    },
    CircleFilled {
        center: Pos2,
        radius: f32,
        fill: Color32,
    },
    CircleStroke {
        center: Pos2,
        radius: f32,
        stroke: Stroke,
    },
    LineSegment {
        points: [Pos2; 2],
        stroke: Stroke,
    },
    Path {
        points: Vec<Pos2>,
        closed: bool,
        fill: Color32,
        stroke: Stroke,
    },
    Mesh(Mesh),
    Text(epaint::TextShape),
    Image {
        texture_id: u64,
        rect: Rect,
        uv: Rect,
        tint: Color32,
    },
}

impl Shape {
    pub fn line(points: Vec<Pos2>, stroke: impl Into<Stroke>) -> Self {
        Self::Path {
            points,
            closed: false,
            fill: Color32::TRANSPARENT,
            stroke: stroke.into(),
        }
    }

    pub fn closed_line(points: Vec<Pos2>, stroke: impl Into<Stroke>) -> Self {
        Self::Path {
            points,
            closed: true,
            fill: Color32::TRANSPARENT,
            stroke: stroke.into(),
        }
    }

    pub fn convex_polygon(
        points: Vec<Pos2>,
        fill: Color32,
        stroke: impl Into<Stroke>,
    ) -> Self {
        Self::Path {
            points,
            closed: true,
            fill,
            stroke: stroke.into(),
        }
    }

    pub fn mesh(mesh: impl Into<Mesh>) -> Self {
        Self::Mesh(mesh.into())
    }
}

impl From<epaint::TextShape> for Shape {
    fn from(t: epaint::TextShape) -> Self {
        Self::Text(t)
    }
}

#[derive(Clone, Debug)]
pub struct DrawCmd {
    pub order: Order,
    pub clip_rect: Rect,
    pub shape: Shape,
}

#[derive(Clone, Debug, Default)]
pub struct DrawList {
    pub commands: Vec<DrawCmd>,
}

impl DrawList {
    pub fn clear(&mut self) {
        self.commands.clear();
    }

    pub fn push(&mut self, order: Order, clip_rect: Rect, shape: Shape) {
        self.commands.push(DrawCmd {
            order,
            clip_rect,
            shape,
        });
    }

    pub fn reserve_slot(&mut self, order: Order, clip_rect: Rect) -> usize {
        let idx = self.commands.len();
        self.commands.push(DrawCmd {
            order,
            clip_rect,
            shape: Shape::Noop,
        });
        idx
    }

    pub fn set_slot(&mut self, idx: usize, shape: Shape) {
        if let Some(cmd) = self.commands.get_mut(idx) {
            cmd.shape = shape;
        }
    }
}

#[derive(Clone, Debug)]
pub struct Painter {
    pub ctx: crate::ui::Context,
    pub layer_id: LayerId,
    pub clip_rect: Rect,
}

impl Painter {
    pub fn new(ctx: crate::ui::Context, layer_id: LayerId) -> Self {
        let clip_rect = ctx.screen_rect();
        Self {
            ctx,
            layer_id,
            clip_rect,
        }
    }

    pub fn clip_rect(&self) -> Rect {
        self.clip_rect
    }

    pub fn set_clip_rect(&mut self, clip_rect: Rect) {
        self.clip_rect = clip_rect;
    }

    pub fn with_clip_rect(&self, rect: Rect) -> Self {
        Self {
            ctx: self.ctx.clone(),
            layer_id: self.layer_id,
            clip_rect: self.clip_rect.intersect(rect),
        }
    }

    pub fn reserve_slot(&self) -> usize {
        self.ctx
            .inner
            .borrow_mut()
            .draw_list
            .reserve_slot(self.layer_id.order, self.clip_rect)
    }

    pub fn set_slot(&self, idx: usize, shape: Shape) {
        self.ctx.inner.borrow_mut().draw_list.set_slot(idx, shape);
    }

    pub fn add(&self, shape: impl Into<Shape>) {
        let s = shape.into();
        if let Shape::Vec(list) = s {
            let mut inner = self.ctx.inner.borrow_mut();
            for item in list {
                inner
                    .draw_list
                    .push(self.layer_id.order, self.clip_rect, item);
            }
        } else {
            self.ctx
                .inner
                .borrow_mut()
                .draw_list
                .push(self.layer_id.order, self.clip_rect, s);
        }
    }

    pub fn rect_filled(
        &self,
        rect: Rect,
        corner_radius: impl Into<CornerRadius>,
        fill_color: Color32,
    ) {
        if fill_color.a == 0 {
            return;
        }
        let cr = corner_radius.into().max_f32();
        self.add(Shape::RectFilled {
            rect,
            corner_radius: cr,
            fill: fill_color,
        });
    }

    pub fn rect_stroke(
        &self,
        rect: Rect,
        corner_radius: impl Into<CornerRadius>,
        stroke: impl Into<Stroke>,
        kind: StrokeKind,
    ) {
        let s = stroke.into();
        if s.width <= 0.0 || s.color.a == 0 {
            return;
        }
        let adj = match kind {
            StrokeKind::Inside => rect.shrink(s.width * 0.5),
            StrokeKind::Outside => rect.expand(s.width * 0.5),
            StrokeKind::Middle => rect,
        };
        let cr = corner_radius.into().max_f32();
        self.add(Shape::RectStroke {
            rect: adj,
            corner_radius: cr,
            stroke: s,
        });
    }

    pub fn rect(
        &self,
        rect: Rect,
        corner_radius: impl Into<CornerRadius>,
        fill_color: Color32,
        stroke: impl Into<Stroke>,
        kind: StrokeKind,
    ) {
        let cr = corner_radius.into();
        self.rect_filled(rect, cr, fill_color);
        self.rect_stroke(rect, cr, stroke, kind);
    }

    pub fn circle_filled(&self, center: Pos2, radius: f32, fill_color: Color32) {
        if fill_color.a > 0 && radius > 0.0 {
            self.add(Shape::CircleFilled {
                center,
                radius,
                fill: fill_color,
            });
        }
    }

    pub fn circle_stroke(&self, center: Pos2, radius: f32, stroke: impl Into<Stroke>) {
        let s = stroke.into();
        if s.width > 0.0 && s.color.a > 0 && radius > 0.0 {
            self.add(Shape::CircleStroke {
                center,
                radius,
                stroke: s,
            });
        }
    }

    pub fn line_segment(&self, points: [Pos2; 2], stroke: impl Into<Stroke>) {
        let s = stroke.into();
        if s.width > 0.0 && s.color.a > 0 {
            self.add(Shape::LineSegment { points, stroke: s });
        }
    }

    pub fn text(
        &self,
        pos: Pos2,
        align: Align2,
        text: impl ToString,
        font_id: impl Into<FontId>,
        color: Color32,
    ) -> Rect {
        self.text_styled(pos, align, text.to_string(), font_id.into(), color, false)
    }

    pub fn text_styled(
        &self,
        pos: Pos2,
        align: Align2,
        text: String,
        font_id: FontId,
        color: Color32,
        strong: bool,
    ) -> Rect {
        let sz = measure_text_advance(&text, &font_id, strong);
        let x = match align.horiz {
            Align::Min => pos.x,
            Align::Center => pos.x - sz.x * 0.5,
            Align::Max => pos.x - sz.x,
        };
        let y = match align.vert {
            Align::Min => pos.y,
            Align::Center => pos.y - sz.y * 0.5,
            Align::Max => pos.y - sz.y,
        };
        if !text.is_empty() && color.a > 0 {
            self.add(Shape::Text(epaint::TextShape {
                pos,
                text,
                font_id,
                color,
                align,
                strong,
                angle: 0.0,
            }));
        }
        Rect::from_min_size(Pos2::new(x, y), sz)
    }

    pub fn layout_no_wrap(&self, text: String, font_id: FontId, color: Color32) -> Arc<Galley> {
        let sz = measure_text_advance(&text, &font_id, false);
        Arc::new(Galley {
            text,
            font_id,
            color,
            rect: Rect::from_min_size(Pos2::ZERO, sz),
        })
    }

    pub fn galley(&self, pos: Pos2, galley: Arc<Galley>, fallback_color: Color32) {
        self.add(Shape::Text(epaint::TextShape::new(
            pos,
            galley,
            fallback_color,
        )));
    }

    pub fn image(&self, texture_id: impl Into<TextureId>, rect: Rect, uv: Rect, tint: Color32) {
        let tid = texture_id.into();
        self.add(Shape::Image {
            texture_id: tid.0,
            rect,
            uv,
            tint,
        });
    }
}

fn push_f32(out: &mut Vec<u8>, v: f32) {
    out.extend_from_slice(&v.to_le_bytes());
}
fn push_u32(out: &mut Vec<u8>, v: u32) {
    out.extend_from_slice(&v.to_le_bytes());
}
fn push_rgba(out: &mut Vec<u8>, c: Color32) {
    out.extend_from_slice(&[c.r, c.g, c.b, c.a]);
}

pub fn encode_draw_cmds_binary(cmds: &[DrawCmd]) -> Vec<u8> {
    let mut out = Vec::with_capacity(cmds.len() * 36);
    let mut last_clip: Option<Rect> = None;
    for cmd in cmds {
        if matches!(cmd.shape, Shape::Noop) {
            continue;
        }
        if last_clip != Some(cmd.clip_rect) {
            out.push(1); // SetClip
            push_f32(&mut out, cmd.clip_rect.min.x);
            push_f32(&mut out, cmd.clip_rect.min.y);
            push_f32(&mut out, cmd.clip_rect.max.x);
            push_f32(&mut out, cmd.clip_rect.max.y);
            last_clip = Some(cmd.clip_rect);
        }
        encode_shape_into(&cmd.shape, &mut out);
    }
    out
}

fn encode_shape_into(shape: &Shape, out: &mut Vec<u8>) {
    match shape {
        Shape::Noop => {}
        Shape::Vec(items) => {
            for it in items {
                encode_shape_into(it, out);
            }
        }
        Shape::RectFilled {
            rect,
            corner_radius,
            fill,
        } => {
            out.push(2);
            push_f32(out, rect.min.x);
            push_f32(out, rect.min.y);
            push_f32(out, rect.max.x);
            push_f32(out, rect.max.y);
            push_f32(out, *corner_radius);
            push_rgba(out, *fill);
        }
        Shape::RectStroke {
            rect,
            corner_radius,
            stroke,
        } => {
            out.push(3);
            push_f32(out, rect.min.x);
            push_f32(out, rect.min.y);
            push_f32(out, rect.max.x);
            push_f32(out, rect.max.y);
            push_f32(out, *corner_radius);
            push_f32(out, stroke.width);
            push_rgba(out, stroke.color);
        }
        Shape::CircleFilled {
            center,
            radius,
            fill,
        } => {
            out.push(4);
            push_f32(out, center.x);
            push_f32(out, center.y);
            push_f32(out, *radius);
            push_rgba(out, *fill);
        }
        Shape::CircleStroke {
            center,
            radius,
            stroke,
        } => {
            out.push(5);
            push_f32(out, center.x);
            push_f32(out, center.y);
            push_f32(out, *radius);
            push_f32(out, stroke.width);
            push_rgba(out, stroke.color);
        }
        Shape::LineSegment { points, stroke } => {
            out.push(6);
            push_f32(out, points[0].x);
            push_f32(out, points[0].y);
            push_f32(out, points[1].x);
            push_f32(out, points[1].y);
            push_f32(out, stroke.width);
            push_rgba(out, stroke.color);
        }
        Shape::Path {
            points,
            closed,
            fill,
            stroke,
        } => {
            if points.len() < 2 {
                return;
            }
            out.push(7);
            out.push(u8::from(*closed));
            push_u32(out, points.len() as u32);
            for pt in points {
                push_f32(out, pt.x);
                push_f32(out, pt.y);
            }
            push_rgba(out, *fill);
            push_f32(out, stroke.width);
            push_rgba(out, stroke.color);
        }
        Shape::Mesh(mesh) => {
            if mesh.indices.len() < 3 || mesh.vertices.is_empty() {
                return;
            }
            out.push(8);
            push_u32(out, mesh.texture_id.0 as u32);
            push_u32(out, mesh.vertices.len() as u32);
            for v in &mesh.vertices {
                push_f32(out, v.pos.x);
                push_f32(out, v.pos.y);
                push_f32(out, v.uv.x);
                push_f32(out, v.uv.y);
                push_rgba(out, v.color);
            }
            push_u32(out, mesh.indices.len() as u32);
            for &idx in &mesh.indices {
                push_u32(out, idx);
            }
        }
        Shape::Text(t) => {
            out.push(9);
            push_f32(out, t.pos.x);
            push_f32(out, t.pos.y);
            push_f32(out, t.font_id.size);
            push_f32(out, t.angle);
            let h_align = match t.align.horiz {
                Align::Min => 0u8,
                Align::Center => 1u8,
                Align::Max => 2u8,
            };
            let v_align = match t.align.vert {
                Align::Min => 0u8,
                Align::Center => 1u8,
                Align::Max => 2u8,
            };
            let flags = h_align
                | (v_align << 2)
                | (u8::from(matches!(t.font_id.family, FontFamily::Monospace)) << 4)
                | (u8::from(t.strong) << 5);
            out.push(flags);
            push_rgba(out, t.color);
            let bytes = t.text.as_bytes();
            push_u32(out, bytes.len() as u32);
            out.extend_from_slice(bytes);
        }
        Shape::Image {
            texture_id,
            rect,
            uv,
            tint,
        } => {
            out.push(10);
            push_u32(out, *texture_id as u32);
            push_f32(out, rect.min.x);
            push_f32(out, rect.min.y);
            push_f32(out, rect.max.x);
            push_f32(out, rect.max.y);
            push_f32(out, uv.min.x);
            push_f32(out, uv.min.y);
            push_f32(out, uv.max.x);
            push_f32(out, uv.max.y);
            push_rgba(out, *tint);
        }
    }
}
