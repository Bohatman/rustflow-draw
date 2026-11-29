//! Core geometry, color, input, and style types for `rustflow-sui` (100% pure Rust `std`).

use crate::painter::{Align, Color32, Order, Pos2, Rect, Stroke, Vec2};
use std::hash::{Hash, Hasher};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Default)]
pub struct Id(pub u64);

impl Id {
    pub fn new(source: impl Hash) -> Self {
        let mut h = std::collections::hash_map::DefaultHasher::new();
        source.hash(&mut h);
        Self(h.finish())
    }

    pub fn with(self, child: impl Hash) -> Self {
        let mut h = std::collections::hash_map::DefaultHasher::new();
        self.0.hash(&mut h);
        child.hash(&mut h);
        Self(h.finish())
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct LayerId {
    pub order: Order,
    pub id: Id,
}

impl LayerId {
    pub const fn new(order: Order, id: Id) -> Self {
        Self { order, id }
    }

    pub fn background() -> Self {
        Self {
            order: Order::Background,
            id: Id(0),
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Direction {
    LeftToRight,
    RightToLeft,
    TopDown,
    BottomUp,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Layout {
    pub main_dir: Direction,
    pub cross_align: Align,
    pub main_wrap: bool,
}

impl Layout {
    pub const fn horizontal() -> Self {
        Self {
            main_dir: Direction::LeftToRight,
            cross_align: Align::Center,
            main_wrap: false,
        }
    }

    pub const fn horizontal_top() -> Self {
        Self {
            main_dir: Direction::LeftToRight,
            cross_align: Align::Min,
            main_wrap: false,
        }
    }

    pub const fn horizontal_wrapped() -> Self {
        Self {
            main_dir: Direction::LeftToRight,
            cross_align: Align::Center,
            main_wrap: true,
        }
    }

    pub const fn vertical() -> Self {
        Self {
            main_dir: Direction::TopDown,
            cross_align: Align::Min,
            main_wrap: false,
        }
    }

    pub const fn vertical_centered() -> Self {
        Self {
            main_dir: Direction::TopDown,
            cross_align: Align::Center,
            main_wrap: false,
        }
    }

    pub const fn left_to_right(cross_align: Align) -> Self {
        Self {
            main_dir: Direction::LeftToRight,
            cross_align,
            main_wrap: false,
        }
    }

    pub const fn right_to_left(cross_align: Align) -> Self {
        Self {
            main_dir: Direction::RightToLeft,
            cross_align,
            main_wrap: false,
        }
    }

    pub const fn top_down(cross_align: Align) -> Self {
        Self {
            main_dir: Direction::TopDown,
            cross_align,
            main_wrap: false,
        }
    }

    pub const fn is_horizontal(&self) -> bool {
        matches!(self.main_dir, Direction::LeftToRight | Direction::RightToLeft)
    }
}

impl Default for Layout {
    fn default() -> Self {
        Self::vertical()
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Key {
    ArrowDown,
    ArrowLeft,
    ArrowRight,
    ArrowUp,
    Escape,
    Tab,
    Backspace,
    Enter,
    Space,
    Delete,
    Home,
    End,
    PageUp,
    PageDown,
    Minus,
    Plus,
    Equals,
    Questionmark,
    Slash,
    Num0,
    Num1,
    Num2,
    Num3,
    Num4,
    Num5,
    Num6,
    Num7,
    Num8,
    Num9,
    A,
    B,
    C,
    D,
    E,
    F,
    G,
    H,
    I,
    J,
    K,
    L,
    M,
    N,
    O,
    P,
    Q,
    R,
    S,
    T,
    U,
    V,
    W,
    X,
    Y,
    Z,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Modifiers {
    pub alt: bool,
    pub ctrl: bool,
    pub shift: bool,
    pub mac_cmd: bool,
    pub command: bool,
}

#[derive(Clone, Debug, PartialEq)]
pub enum Event {
    Copy,
    Cut,
    Paste(String),
    Text(String),
    Key {
        key: Key,
        pressed: bool,
        modifiers: Modifiers,
    },
    PointerMoved(Pos2),
    PointerButton {
        pos: Pos2,
        button: usize,
        pressed: bool,
        modifiers: Modifiers,
    },
    Scroll(Vec2),
    Zoom(f32),
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct DroppedFile {
    pub path: Option<std::path::PathBuf>,
    pub name: String,
    pub bytes: Option<std::sync::Arc<[u8]>>,
}

#[derive(Clone, Debug, Default)]
pub struct RawInput {
    pub time: Option<f64>,
    pub screen_rect: Option<Rect>,
    pub events: Vec<Event>,
    pub dropped_files: Vec<DroppedFile>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PopupCloseBehavior {
    CloseOnClick,
    CloseOnClickOutside,
    IgnoreClicks,
}

pub trait IntoF32 {
    fn into_f32(self) -> f32;
}
impl IntoF32 for f32 {
    fn into_f32(self) -> f32 {
        self
    }
}
impl IntoF32 for i8 {
    fn into_f32(self) -> f32 {
        self as f32
    }
}
impl IntoF32 for u8 {
    fn into_f32(self) -> f32 {
        self as f32
    }
}
impl IntoF32 for i32 {
    fn into_f32(self) -> f32 {
        self as f32
    }
}
impl IntoF32 for u16 {
    fn into_f32(self) -> f32 {
        self as f32
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Margin {
    pub left: i8,
    pub right: i8,
    pub top: i8,
    pub bottom: i8,
}

impl Margin {
    pub const ZERO: Self = Self {
        left: 0,
        right: 0,
        top: 0,
        bottom: 0,
    };

    pub fn same(m: impl IntoF32) -> Self {
        let v = m.into_f32().round().clamp(-127.0, 127.0) as i8;
        Self {
            left: v,
            right: v,
            top: v,
            bottom: v,
        }
    }

    pub fn symmetric(x: impl IntoF32, y: impl IntoF32) -> Self {
        let xv = x.into_f32().round().clamp(-127.0, 127.0) as i8;
        let yv = y.into_f32().round().clamp(-127.0, 127.0) as i8;
        Self {
            left: xv,
            right: xv,
            top: yv,
            bottom: yv,
        }
    }

    pub fn leftf(&self) -> f32 {
        self.left as f32
    }
    pub fn rightf(&self) -> f32 {
        self.right as f32
    }
    pub fn topf(&self) -> f32 {
        self.top as f32
    }
    pub fn bottomf(&self) -> f32 {
        self.bottom as f32
    }
    pub fn sum(&self) -> Vec2 {
        Vec2::new((self.left + self.right) as f32, (self.top + self.bottom) as f32)
    }
}

impl From<f32> for Margin {
    fn from(v: f32) -> Self {
        Self::same(v)
    }
}
impl From<i8> for Margin {
    fn from(v: i8) -> Self {
        Self::same(v)
    }
}
impl From<i32> for Margin {
    fn from(v: i32) -> Self {
        Self::same(v)
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct CornerRadius {
    pub nw: u8,
    pub ne: u8,
    pub sw: u8,
    pub se: u8,
}

impl CornerRadius {
    pub const ZERO: Self = Self {
        nw: 0,
        ne: 0,
        sw: 0,
        se: 0,
    };

    pub fn same(r: impl IntoF32) -> Self {
        let v = r.into_f32().round().clamp(0.0, 255.0) as u8;
        Self {
            nw: v,
            ne: v,
            sw: v,
            se: v,
        }
    }

    pub fn max_f32(&self) -> f32 {
        self.nw.max(self.ne).max(self.sw).max(self.se) as f32
    }
}

impl From<u8> for CornerRadius {
    fn from(v: u8) -> Self {
        Self::same(v)
    }
}
impl From<i32> for CornerRadius {
    fn from(v: i32) -> Self {
        Self::same(v)
    }
}
impl From<f32> for CornerRadius {
    fn from(v: f32) -> Self {
        Self::same(v)
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum StrokeKind {
    #[default]
    Inside,
    Middle,
    Outside,
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Shadow {
    pub offset: [i8; 2],
    pub blur: u8,
    pub spread: u8,
    pub color: Color32,
}

impl Shadow {
    pub const NONE: Self = Self {
        offset: [0, 0],
        blur: 0,
        spread: 0,
        color: Color32::TRANSPARENT,
    };
}

pub mod style {
    #[derive(Clone, Copy, Debug, Default)]
    pub struct ScrollStyle {
        pub bar_width: f32,
        pub bar_inner_margin: f32,
        pub bar_outer_margin: f32,
        pub handle_min_length: f32,
        pub foreground_color: bool,
    }

    impl ScrollStyle {
        pub fn solid() -> Self {
            Self {
                bar_width: 6.0,
                bar_inner_margin: 2.0,
                bar_outer_margin: 1.0,
                handle_min_length: 20.0,
                foreground_color: false,
            }
        }
    }
}

pub mod scroll_area {
    #[derive(Clone, Copy, Debug, PartialEq, Eq)]
    pub enum ScrollBarVisibility {
        AlwaysHidden,
        VisibleWhenNeeded,
        AlwaysVisible,
    }
}

#[derive(Clone, Debug)]
pub struct WidgetVisuals {
    pub bg_fill: Color32,
    pub weak_bg_fill: Color32,
    pub bg_stroke: Stroke,
    pub fg_stroke: Stroke,
    pub corner_radius: CornerRadius,
}

impl Default for WidgetVisuals {
    fn default() -> Self {
        Self {
            bg_fill: Color32::from_rgb(228, 230, 238),
            weak_bg_fill: Color32::from_rgb(236, 238, 244),
            bg_stroke: Stroke::new(1.0, Color32::from_rgb(140, 146, 162)),
            fg_stroke: Stroke::new(1.2, Color32::from_rgb(20, 24, 36)),
            corner_radius: CornerRadius::same(3),
        }
    }
}

#[derive(Clone, Debug, Default)]
pub struct Widgets {
    pub noninteractive: WidgetVisuals,
    pub inactive: WidgetVisuals,
    pub hovered: WidgetVisuals,
    pub active: WidgetVisuals,
    pub open: WidgetVisuals,
}

#[derive(Clone, Debug)]
pub struct SelectionVisuals {
    pub bg_fill: Color32,
    pub stroke: Stroke,
}

impl Default for SelectionVisuals {
    fn default() -> Self {
        Self {
            bg_fill: Color32::from_rgb(37, 99, 235),
            stroke: Stroke::new(1.0, Color32::WHITE),
        }
    }
}

#[derive(Clone, Debug)]
pub struct Visuals {
    pub dark_mode: bool,
    pub panel_fill: Color32,
    pub window_fill: Color32,
    pub window_stroke: Stroke,
    pub window_corner_radius: CornerRadius,
    pub faint_bg_color: Color32,
    pub extreme_bg_color: Color32,
    pub slider_trailing_fill: bool,
    pub widgets: Widgets,
    pub selection: SelectionVisuals,
}

impl Visuals {
    pub fn dark() -> Self {
        let mut w = Widgets::default();
        w.noninteractive.bg_fill = Color32::from_rgb(32, 35, 44);
        w.noninteractive.bg_stroke = Stroke::new(1.0, Color32::from_rgb(70, 76, 92));
        w.noninteractive.fg_stroke = Stroke::new(1.0, Color32::from_rgb(226, 232, 240));
        w.inactive.bg_fill = Color32::from_rgb(56, 62, 78);
        w.inactive.weak_bg_fill = Color32::from_rgb(46, 50, 64);
        w.inactive.bg_stroke = Stroke::new(1.0, Color32::from_rgb(94, 104, 128));
        w.inactive.fg_stroke = Stroke::new(1.2, Color32::from_rgb(236, 240, 248));
        w.hovered.bg_fill = Color32::from_rgb(72, 80, 102);
        w.hovered.bg_stroke = Stroke::new(1.2, Color32::from_rgb(130, 160, 235));
        w.hovered.fg_stroke = Stroke::new(1.2, Color32::WHITE);
        w.active.bg_fill = Color32::from_rgb(37, 99, 235);
        w.active.fg_stroke = Stroke::new(1.2, Color32::WHITE);
        Self {
            dark_mode: true,
            panel_fill: Color32::from_rgb(28, 30, 38),
            window_fill: Color32::from_rgb(34, 37, 46),
            window_stroke: Stroke::new(1.0, Color32::from_rgb(76, 84, 104)),
            window_corner_radius: CornerRadius::same(4),
            faint_bg_color: Color32::from_rgb(24, 26, 34),
            extreme_bg_color: Color32::from_rgb(18, 20, 26),
            slider_trailing_fill: true,
            widgets: w,
            selection: SelectionVisuals {
                bg_fill: Color32::from_rgb(76, 118, 224),
                stroke: Stroke::new(1.0, Color32::WHITE),
            },
        }
    }

    pub fn light() -> Self {
        let mut w = Widgets::default();
        w.hovered.bg_fill = Color32::from_rgb(236, 240, 255);
        w.hovered.bg_stroke = Stroke::new(1.2, Color32::from_rgb(0, 0, 140));
        w.hovered.fg_stroke = Stroke::new(1.2, Color32::from_rgb(14, 18, 32));
        w.active.bg_fill = Color32::from_rgb(0, 0, 128);
        w.active.fg_stroke = Stroke::new(1.2, Color32::WHITE);
        Self {
            dark_mode: false,
            panel_fill: Color32::from_rgb(206, 206, 210),
            window_fill: Color32::from_rgb(220, 220, 224),
            window_stroke: Stroke::new(1.0, Color32::from_rgb(108, 112, 126)),
            window_corner_radius: CornerRadius::same(2),
            faint_bg_color: Color32::from_rgb(194, 194, 200),
            extreme_bg_color: Color32::WHITE,
            slider_trailing_fill: true,
            widgets: w,
            selection: SelectionVisuals {
                bg_fill: Color32::from_rgb(28, 72, 196),
                stroke: Stroke::new(1.0, Color32::WHITE),
            },
        }
    }

    pub fn window_fill(&self) -> Color32 {
        self.window_fill
    }
    pub fn window_stroke(&self) -> Stroke {
        self.window_stroke
    }
    pub fn text_color(&self) -> Color32 {
        self.widgets.noninteractive.fg_stroke.color
    }
    pub fn weak_text_color(&self) -> Color32 {
        let c = self.text_color();
        Color32::from_rgba_unmultiplied(c.r(), c.g(), c.b(), 172)
    }
}

impl Default for Visuals {
    fn default() -> Self {
        Self::light()
    }
}

#[derive(Clone, Debug)]
pub struct Spacing {
    pub item_spacing: Vec2,
    pub window_margin: Margin,
    pub button_padding: Vec2,
    pub slider_width: f32,
    pub slider_rail_height: f32,
    pub scroll: style::ScrollStyle,
}

impl Default for Spacing {
    fn default() -> Self {
        Self {
            item_spacing: Vec2::new(5.0, 4.0),
            window_margin: Margin::same(6),
            button_padding: Vec2::new(6.0, 3.0),
            slider_width: 130.0,
            slider_rail_height: 10.0,
            scroll: style::ScrollStyle::solid(),
        }
    }
}

#[derive(Clone, Debug, Default)]
pub struct Style {
    pub visuals: Visuals,
    pub spacing: Spacing,
    pub animation_time: f32,
}

#[derive(Clone, Debug)]
pub struct InputOptions {
    pub max_click_dist: f32,
}

impl Default for InputOptions {
    fn default() -> Self {
        Self { max_click_dist: 4.0 }
    }
}

#[derive(Clone, Debug, Default)]
pub struct Options {
    pub input_options: InputOptions,
}
