//! Immediate-mode UI (`Context`, `Ui`, widgets, panels, windows, popups, and `eframe` traits) in 100% pure Rust `std`.

use std::cell::{Cell, RefCell};
use std::collections::{HashMap, HashSet};
use std::rc::Rc;

use crate::painter::{
    measure_text_advance, Align, Align2, Color32, ColorImage, CursorIcon, DrawList, FontFamily,
    FontId, Order, Painter, Pos2, Rect, RichText, Sense, Shape, Stroke, TextStyle, TextureHandle,
    TextureOptions, Vec2,
};
use crate::types::{
    scroll_area::ScrollBarVisibility, CornerRadius, Direction, Event, Id, Key, LayerId, Layout,
    Margin, Modifiers, Options, PopupCloseBehavior, RawInput, Shadow, Spacing, StrokeKind, Style,
    Visuals,
};

#[derive(Clone, Copy, Debug, Default)]
pub struct MultiTouchInfo {
    pub zoom_delta: f32,
    pub translation_delta: Vec2,
    pub center_pos: Pos2,
}

#[derive(Clone, Debug, Default)]
pub struct PointerState {
    pub hover_pos: Option<Pos2>,
    pub interact_pos: Option<Pos2>,
    pub press_origin: Option<Pos2>,
    pub delta: Vec2,
    pub velocity: Vec2,
    pub primary_down: bool,
    pub primary_pressed: bool,
    pub primary_released: bool,
    pub secondary_down: bool,
    pub secondary_clicked: bool,
    pub middle_down: bool,
    pub any_down: bool,
    pub any_released: bool,
    pub button_double_clicked: bool,
}

impl PointerState {
    pub fn hover_pos(&self) -> Option<Pos2> {
        self.hover_pos
    }
    pub fn latest_pos(&self) -> Option<Pos2> {
        self.interact_pos.or(self.hover_pos)
    }
    pub fn interact_pos(&self) -> Option<Pos2> {
        self.interact_pos
    }
    pub fn press_origin(&self) -> Option<Pos2> {
        self.press_origin
    }
    pub fn delta(&self) -> Vec2 {
        self.delta
    }
    pub fn velocity(&self) -> Vec2 {
        self.velocity
    }
    pub fn primary_down(&self) -> bool {
        self.primary_down
    }
    pub fn primary_pressed(&self) -> bool {
        self.primary_pressed
    }
    pub fn primary_released(&self) -> bool {
        self.primary_released
    }
    pub fn secondary_down(&self) -> bool {
        self.secondary_down
    }
    pub fn secondary_clicked(&self) -> bool {
        self.secondary_clicked
    }
    pub fn middle_down(&self) -> bool {
        self.middle_down
    }
    pub fn any_down(&self) -> bool {
        self.any_down
    }
    pub fn any_pressed(&self) -> bool {
        self.primary_pressed
    }
    pub fn any_released(&self) -> bool {
        self.any_released
    }
    pub fn button_double_clicked(&self) -> bool {
        self.button_double_clicked
    }
}

#[derive(Clone, Debug, Default)]
pub struct InputState {
    pub time: f64,
    pub stable_dt: f32,
    pub pointer: PointerState,
    pub modifiers: Modifiers,
    pub smooth_scroll_delta: Vec2,
    pub raw_scroll_delta: Vec2,
    pub zoom_delta_val: f32,
    pub events: Vec<Event>,
    pub held_keys: HashSet<Key>,
    pub raw: RawInput,
    pub active_touches: usize,
    pub multi_touch_info: Option<MultiTouchInfo>,
}

impl InputState {
    pub fn key_pressed(&self, k: Key) -> bool {
        self.events
            .iter()
            .any(|e| matches!(e, Event::Key { key, pressed: true, .. } if *key == k))
    }
    pub fn key_down(&self, k: Key) -> bool {
        self.held_keys.contains(&k)
    }
    pub fn zoom_delta(&self) -> f32 {
        if self.zoom_delta_val == 0.0 {
            1.0
        } else {
            self.zoom_delta_val
        }
    }
    pub fn any_touches(&self) -> bool {
        self.active_touches > 0
    }
    pub fn multi_touch(&self) -> Option<MultiTouchInfo> {
        self.multi_touch_info
    }
}

#[derive(Clone, Debug, Default)]
pub struct Memory {
    pub open_popup: Option<Id>,
    pub popup_anchor_pos: Option<Pos2>,
    pub popup_last_rect: Option<Rect>,
    pub popup_trigger_rect: Option<Rect>,
    pub popup_opened_this_frame: bool,
    pub open_submenu: Option<Id>,
    pub submenu_last_rect: Option<Rect>,
    pub submenu_trigger_rect: Option<Rect>,
    pub submenu_opened_this_frame: bool,
    pub popup_sizes: HashMap<Id, Vec2>,
    pub focused: Option<Id>,
    pub prev_focused: Option<Id>,
    pub scroll_offsets: HashMap<Id, Vec2>,
    pub content_sizes: HashMap<Id, Vec2>,
    pub window_rects: HashMap<Id, Rect>,
    pub potential_drag_id: Option<Id>,
    pub dragging_id: Option<Id>,
}

impl Memory {
    pub fn toggle_popup(&mut self, id: Id) {
        if self.open_popup == Some(id) {
            self.close_popup();
        } else {
            self.open_popup = Some(id);
            self.popup_opened_this_frame = true;
            self.open_submenu = None;
            self.submenu_last_rect = None;
            self.submenu_trigger_rect = None;
        }
    }
    pub fn is_popup_open(&self, id: Id) -> bool {
        self.open_popup == Some(id)
    }
    pub fn close_popup(&mut self) {
        self.open_popup = None;
        self.popup_last_rect = None;
        self.popup_trigger_rect = None;
        self.open_submenu = None;
        self.submenu_last_rect = None;
        self.submenu_trigger_rect = None;
    }
}

pub struct ContextInner {
    pub screen_rect: Rect,
    pub style: Style,
    pub options: Options,
    pub input: InputState,
    pub memory: Memory,
    pub draw_list: DrawList,
    pub cursor_icon: CursorIcon,
    pub repaint_requested: bool,
    pub copied_text: Option<String>,
    pub textures: HashMap<u64, (usize, usize, Vec<u8>)>,
    pub dirty_textures: Vec<(u64, usize, usize, Vec<u8>)>,
    pub next_tex_id: u64,
    pub left_inset: f32,
    pub right_inset: f32,
    pub top_inset: f32,
    pub bottom_inset: f32,
    pub tooltip_text: Option<(Pos2, String)>,
    pub foreground_active_rects: Vec<Rect>,
    pub prev_foreground_rects: Vec<Rect>,
}

#[derive(Clone)]
pub struct Context {
    pub inner: Rc<RefCell<ContextInner>>,
}

impl std::fmt::Debug for Context {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("egui::Context")
    }
}

impl Default for Context {
    fn default() -> Self {
        Self::new()
    }
}

impl Context {
    pub fn new() -> Self {
        Self {
            inner: Rc::new(RefCell::new(ContextInner {
                screen_rect: Rect::from_min_max(Pos2::ZERO, Pos2::new(1280.0, 800.0)),
                style: Style::default(),
                options: Options::default(),
                input: InputState::default(),
                memory: Memory::default(),
                draw_list: DrawList::default(),
                cursor_icon: CursorIcon::Default,
                repaint_requested: false,
                copied_text: None,
                textures: HashMap::new(),
                dirty_textures: Vec::new(),
                next_tex_id: 1,
                left_inset: 0.0,
                right_inset: 0.0,
                top_inset: 0.0,
                bottom_inset: 0.0,
                tooltip_text: None,
                foreground_active_rects: Vec::new(),
                prev_foreground_rects: Vec::new(),
            })),
        }
    }

    pub fn begin_frame(&self, screen_rect: Rect, input: InputState) {
        let mut inner = self.inner.borrow_mut();
        // Close popup if primary pressed outside active popup, submenu, and trigger button
        if input.pointer.primary_pressed {
            if let Some(pos) = input.pointer.interact_pos {
                let in_popup = inner
                    .memory
                    .popup_last_rect
                    .is_some_and(|r| r.expand(4.0).contains(pos));
                let in_sub = inner
                    .memory
                    .submenu_last_rect
                    .is_some_and(|r| r.expand(4.0).contains(pos));
                let in_trigger = inner
                    .memory
                    .popup_trigger_rect
                    .is_some_and(|r| r.expand(2.0).contains(pos));
                if inner.memory.open_popup.is_some() && !in_popup && !in_sub && !in_trigger {
                    inner.memory.close_popup();
                }
            }
        }
        if input.key_pressed(Key::Escape) {
            if inner.memory.open_submenu.is_some() {
                inner.memory.open_submenu = None;
                inner.memory.submenu_last_rect = None;
                inner.memory.submenu_trigger_rect = None;
            } else if inner.memory.open_popup.is_some() {
                inner.memory.close_popup();
            }
        }
        if !input.pointer.primary_down && !input.pointer.primary_released {
            inner.memory.potential_drag_id = None;
            inner.memory.dragging_id = None;
        }
        inner.memory.prev_focused = inner.memory.focused;
        inner.memory.popup_opened_this_frame = false;
        inner.memory.submenu_opened_this_frame = false;
        inner.screen_rect = screen_rect;
        inner.input = input;
        inner.draw_list.clear();
        inner.cursor_icon = CursorIcon::Default;
        inner.repaint_requested = false;
        inner.left_inset = 0.0;
        inner.right_inset = 0.0;
        inner.top_inset = 0.0;
        inner.bottom_inset = 0.0;
        inner.tooltip_text = None;
        inner.foreground_active_rects.clear();
    }

    pub fn end_frame(&self) -> Vec<u8> {
        // Render tooltip if any (skip while popup menu is open so tooltips don't overlap menus)
        let has_menu = self.inner.borrow().memory.open_popup.is_some();
        let tooltip = self.inner.borrow_mut().tooltip_text.take();
        if !has_menu {
            if let Some((pos, text)) = tooltip {
                if !text.is_empty() {
                    let screen = self.screen_rect();
                    let font = FontId::proportional(11.5);
                    let sz = measure_text_advance(&text, &font, false) + Vec2::new(14.0, 8.0);
                    let tx = (pos.x + 12.0).clamp(4.0, (screen.max.x - sz.x - 4.0).max(4.0));
                    let ty = (pos.y + 18.0).clamp(4.0, (screen.max.y - sz.y - 4.0).max(4.0));
                    let r = Rect::from_min_size(Pos2::new(tx, ty), sz);
                    let p = Painter::new(self.clone(), LayerId::new(Order::Debug, Id(0xFFFF_FFFE)));
                    p.rect_filled(r, 5, Color32::from_rgba_unmultiplied(24, 28, 38, 240));
                    p.rect_stroke(
                        r,
                        5,
                        Stroke::new(1.0, Color32::from_rgb(80, 90, 112)),
                        StrokeKind::Inside,
                    );
                    p.text(
                        Pos2::new(r.min.x + 7.0, r.center().y),
                        Align2::LEFT_CENTER,
                        text,
                        font,
                        Color32::WHITE,
                    );
                }
            }
        }

        let mut inner = self.inner.borrow_mut();
        inner.prev_foreground_rects = inner.foreground_active_rects.clone();
        inner.draw_list.commands.sort_by_key(|cmd| match cmd.order {
            Order::Background => 0u8,
            Order::PanelResizeLine => 1,
            Order::Middle => 2,
            Order::Foreground => 3,
            Order::Tooltip => 4,
            Order::Debug => 5,
        });
        crate::painter::encode_draw_cmds_binary(&inner.draw_list.commands)
    }

    pub fn has_requested_repaint(&self) -> bool {
        self.inner.borrow().repaint_requested
    }

    pub fn take_dirty_textures(&self) -> Vec<(u64, usize, usize, Vec<u8>)> {
        std::mem::take(&mut self.inner.borrow_mut().dirty_textures)
    }

    pub fn take_copied_text(&self) -> Option<String> {
        self.inner.borrow_mut().copied_text.take()
    }

    pub fn cursor_icon(&self) -> CursorIcon {
        self.inner.borrow().cursor_icon
    }

    pub fn screen_rect(&self) -> Rect {
        self.inner.borrow().screen_rect
    }

    pub fn input<R>(&self, f: impl FnOnce(&InputState) -> R) -> R {
        let inner = self.inner.borrow();
        f(&inner.input)
    }

    pub fn memory<R>(&self, f: impl FnOnce(&Memory) -> R) -> R {
        let inner = self.inner.borrow();
        f(&inner.memory)
    }

    pub fn memory_mut<R>(&self, f: impl FnOnce(&mut Memory) -> R) -> R {
        let mut inner = self.inner.borrow_mut();
        f(&mut inner.memory)
    }

    pub fn style(&self) -> Rc<Style> {
        Rc::new(self.inner.borrow().style.clone())
    }

    pub fn set_style(&self, style: Style) {
        self.inner.borrow_mut().style = style;
    }

    pub fn options_mut(&self, f: impl FnOnce(&mut Options)) {
        f(&mut self.inner.borrow_mut().options);
    }

    pub fn set_cursor_icon(&self, icon: CursorIcon) {
        self.inner.borrow_mut().cursor_icon = icon;
    }

    pub fn request_repaint(&self) {
        self.inner.borrow_mut().repaint_requested = true;
    }

    pub fn copy_text(&self, text: String) {
        self.inner.borrow_mut().copied_text = Some(text);
    }

    pub fn wants_keyboard_input(&self) -> bool {
        self.inner.borrow().memory.focused.is_some()
    }

    pub fn load_texture(
        &self,
        _name: impl Into<String>,
        image: ColorImage,
        _options: TextureOptions,
    ) -> TextureHandle {
        let mut inner = self.inner.borrow_mut();
        let id = inner.next_tex_id;
        inner.next_tex_id += 1;
        let size = image.size;
        let rgba = image.to_rgba_bytes();
        inner
            .textures
            .insert(id, (size[0], size[1], rgba.clone()));
        inner
            .dirty_textures
            .push((id, size[0], size[1], rgba));
        TextureHandle { id, size }
    }

    pub fn layer_painter(&self, layer_id: LayerId) -> Painter {
        Painter::new(self.clone(), layer_id)
    }
}

#[derive(Clone, Debug)]
pub struct Response {
    pub rect: Rect,
    pub id: Id,
    pub clicked: bool,
    pub secondary_clicked: bool,
    pub double_clicked: bool,
    pub hovered: bool,
    pub drag_started: bool,
    pub dragged: bool,
    pub drag_stopped: bool,
    pub drag_delta: Vec2,
    pub changed: bool,
    pub has_focus: bool,
    pub lost_focus: bool,
    pub ctx: Context,
}

impl Response {
    pub fn clicked(&self) -> bool {
        self.clicked
    }
    pub fn secondary_clicked(&self) -> bool {
        self.secondary_clicked
    }
    pub fn double_clicked(&self) -> bool {
        self.double_clicked
    }
    pub fn hovered(&self) -> bool {
        self.hovered
    }
    pub fn drag_started(&self) -> bool {
        self.drag_started
    }
    pub fn dragged(&self) -> bool {
        self.dragged
    }
    pub fn drag_stopped(&self) -> bool {
        self.drag_stopped
    }
    pub fn drag_delta(&self) -> Vec2 {
        self.drag_delta
    }
    pub fn changed(&self) -> bool {
        self.changed
    }
    pub fn mark_changed(&mut self) {
        self.changed = true;
    }
    pub fn has_focus(&self) -> bool {
        self.has_focus
    }
    pub fn lost_focus(&self) -> bool {
        self.lost_focus
    }
    pub fn request_focus(&self) {
        self.ctx.inner.borrow_mut().memory.focused = Some(self.id);
    }
    pub fn interact_pointer_pos(&self) -> Option<Pos2> {
        self.ctx.inner.borrow().input.pointer.interact_pos
    }
    pub fn on_hover_text(self, text: impl Into<String>) -> Self {
        if self.hovered {
            let mut inner = self.ctx.inner.borrow_mut();
            if let Some(pos) = inner.input.pointer.hover_pos {
                inner.tooltip_text = Some((pos, text.into()));
            }
        }
        self
    }
    pub fn context_menu(&self, add_contents: impl FnOnce(&mut Ui)) {
        let menu_id = self.id.with("ctx_menu");
        if self.secondary_clicked {
            let mut inner = self.ctx.inner.borrow_mut();
            let pos = inner
                .input
                .pointer
                .interact_pos
                .or(inner.input.pointer.hover_pos)
                .unwrap_or_else(|| self.rect.left_bottom());
            inner.memory.open_popup = Some(menu_id);
            inner.memory.popup_anchor_pos = Some(pos);
            inner.memory.popup_trigger_rect = None;
            inner.memory.popup_opened_this_frame = true;
            inner.memory.open_submenu = None;
            inner.memory.submenu_last_rect = None;
            inner.memory.submenu_trigger_rect = None;
        }
        let anchor = {
            let inner = self.ctx.inner.borrow();
            if inner.memory.open_popup == Some(menu_id) {
                Some(
                    inner
                        .memory
                        .popup_anchor_pos
                        .unwrap_or_else(|| self.rect.left_bottom()),
                )
            } else {
                None
            }
        };
        if let Some(pos) = anchor {
            render_popup_panel(&self.ctx, menu_id, pos, 192.0, add_contents);
        }
    }
}

pub struct InnerResponse<R> {
    pub inner: R,
    pub response: Response,
}

pub struct Ui {
    pub max_rect: Rect,
    pub min_rect: Rect,
    pub cursor: Pos2,
    pub right_cursor_x: f32,
    pub layout: Layout,
    pub row_height: f32,
    pub clip_rect: Rect,
    pub layer: Order,
    pub id_seed: Id,
    pub next_auto_idx: u64,
    pub style: Style,
    pub enabled: bool,
    pub close_menu_flag: Rc<Cell<bool>>,
    pub painter_field: Painter,
    pub ctx: Context,
}

impl Ui {
    pub fn new_root(ctx: Context, rect: Rect, clip_rect: Rect, layer: Order, id_seed: Id, layout: Layout) -> Self {
        let style = ctx.inner.borrow().style.clone();
        let mut painter_field = Painter::new(ctx.clone(), LayerId::new(layer, id_seed));
        painter_field.set_clip_rect(clip_rect);
        let init_row_h = if layout.is_horizontal() && !layout.main_wrap {
            22.0
        } else {
            0.0
        };
        Self {
            max_rect: rect,
            min_rect: Rect::from_min_size(rect.min, Vec2::ZERO),
            cursor: rect.min,
            right_cursor_x: rect.max.x,
            layout,
            row_height: init_row_h,
            clip_rect,
            layer,
            id_seed,
            next_auto_idx: 0,
            style,
            enabled: true,
            close_menu_flag: Rc::new(Cell::new(false)),
            painter_field,
            ctx,
        }
    }

    pub fn ctx(&self) -> &Context {
        &self.ctx
    }
    pub fn painter(&self) -> &Painter {
        &self.painter_field
    }
    pub fn style(&self) -> &Style {
        &self.style
    }
    pub fn visuals(&self) -> &Visuals {
        &self.style.visuals
    }
    pub fn visuals_mut(&mut self) -> &mut Visuals {
        &mut self.style.visuals
    }
    pub fn spacing(&self) -> &Spacing {
        &self.style.spacing
    }
    pub fn spacing_mut(&mut self) -> &mut Spacing {
        &mut self.style.spacing
    }
    pub fn id(&self) -> Id {
        self.id_seed
    }
    pub fn make_persistent_id(&self, src: impl std::hash::Hash) -> Id {
        self.id_seed.with(src)
    }
    pub fn max_rect(&self) -> Rect {
        self.max_rect
    }
    pub fn min_rect(&self) -> Rect {
        self.min_rect
    }
    pub fn available_rect_before_wrap(&self) -> Rect {
        match self.layout.main_dir {
            Direction::RightToLeft => Rect::from_min_max(
                Pos2::new(self.cursor.x, self.cursor.y),
                Pos2::new(self.right_cursor_x.max(self.cursor.x), self.max_rect.max.y),
            ),
            _ => Rect::from_min_max(
                self.cursor,
                Pos2::new(
                    self.max_rect.max.x.max(self.cursor.x),
                    self.max_rect.max.y.max(self.cursor.y),
                ),
            ),
        }
    }
    pub fn available_size(&self) -> Vec2 {
        self.available_rect_before_wrap().size()
    }
    pub fn available_width(&self) -> f32 {
        self.available_size().x.max(0.0)
    }
    pub fn available_height(&self) -> f32 {
        self.available_size().y.max(0.0)
    }
    pub fn set_width(&mut self, w: f32) {
        self.max_rect.max.x = self.max_rect.min.x + w;
        self.right_cursor_x = self.max_rect.max.x;
        self.min_rect.max.x = self.min_rect.max.x.max(self.max_rect.max.x);
    }
    pub fn set_min_width(&mut self, w: f32) {
        if self.max_rect.width() < w {
            self.max_rect.max.x = self.max_rect.min.x + w;
            self.right_cursor_x = self.max_rect.max.x;
        }
        self.min_rect.max.x = self.min_rect.max.x.max(self.min_rect.min.x + w);
    }
    pub fn set_max_width(&mut self, w: f32) {
        if self.max_rect.width() > w {
            self.max_rect.max.x = self.max_rect.min.x + w;
            self.right_cursor_x = self.right_cursor_x.min(self.max_rect.max.x);
        }
    }
    pub fn set_min_height(&mut self, h: f32) {
        if self.max_rect.height() < h {
            self.max_rect.max.y = self.max_rect.min.y + h;
        }
        self.min_rect.max.y = self.min_rect.max.y.max(self.min_rect.min.y + h);
    }
    pub fn set_min_size(&mut self, s: Vec2) {
        self.set_min_width(s.x);
        self.set_min_height(s.y);
    }
    pub fn set_max_size(&mut self, s: Vec2) {
        self.set_max_width(s.x);
        if self.max_rect.height() > s.y {
            self.max_rect.max.y = self.max_rect.min.y + s.y;
        }
    }
    pub fn add_space(&mut self, amount: f32) {
        match self.layout.main_dir {
            Direction::LeftToRight => self.cursor.x += amount,
            Direction::RightToLeft => self.right_cursor_x -= amount,
            _ => self.cursor.y += amount,
        }
    }
    pub fn separator(&mut self) -> Response {
        let is_h = self.layout.is_horizontal();
        let desired = if is_h {
            Vec2::new(6.0, self.row_height.max(18.0))
        } else if matches!(self.layer, Order::Tooltip | Order::Debug) {
            Vec2::new((self.right_cursor_x - self.cursor.x).max(12.0), 6.0)
        } else {
            Vec2::new(self.available_width().max(12.0), 6.0)
        };
        let (rect, resp) = self.allocate_exact_size(desired, Sense::hover());
        let col = Color32::from_rgba_unmultiplied(
            self.visuals().window_stroke.color.r,
            self.visuals().window_stroke.color.g,
            self.visuals().window_stroke.color.b,
            135,
        );
        if is_h {
            let cx = rect.center().x;
            self.painter_field.line_segment(
                [Pos2::new(cx, rect.min.y + 2.0), Pos2::new(cx, rect.max.y - 2.0)],
                Stroke::new(1.0, col),
            );
        } else {
            let cy = rect.center().y;
            self.painter_field.line_segment(
                [Pos2::new(rect.min.x, cy), Pos2::new(rect.max.x, cy)],
                Stroke::new(1.0, col),
            );
        }
        resp
    }

    pub fn allocate_exact_size(&mut self, desired: Vec2, sense: Sense) -> (Rect, Response) {
        let sp = self.style.spacing.item_spacing;
        let rect = match self.layout.main_dir {
            Direction::LeftToRight => {
                if self.layout.main_wrap
                    && self.cursor.x > self.max_rect.min.x + 1.0
                    && self.cursor.x + desired.x > self.max_rect.max.x + 1.0
                {
                    self.cursor.x = self.max_rect.min.x;
                    self.cursor.y += self.row_height.max(desired.y) + sp.y;
                    self.row_height = 0.0;
                }
                let target_h = self.row_height.max(desired.y);
                let y = if !self.layout.main_wrap
                    && matches!(self.layout.cross_align, Align::Center)
                    && desired.y < target_h
                {
                    self.cursor.y + (target_h - desired.y) * 0.5
                } else {
                    self.cursor.y
                };
                let r = Rect::from_min_size(Pos2::new(self.cursor.x, y), desired);
                self.cursor.x += desired.x + sp.x;
                self.row_height = target_h;
                r
            }
            Direction::RightToLeft => {
                let x0 = self.right_cursor_x - desired.x;
                let target_h = self.row_height.max(desired.y);
                let y = if matches!(self.layout.cross_align, Align::Center) && desired.y < target_h {
                    self.cursor.y + (target_h - desired.y) * 0.5
                } else {
                    self.cursor.y
                };
                let r = Rect::from_min_size(Pos2::new(x0, y), desired);
                self.right_cursor_x = x0 - sp.x;
                self.row_height = target_h;
                r
            }
            _ => {
                let x = if matches!(self.layout.cross_align, Align::Center) {
                    self.max_rect.min.x + ((self.max_rect.width() - desired.x) * 0.5).max(0.0)
                } else {
                    self.cursor.x
                };
                let r = Rect::from_min_size(Pos2::new(x, self.cursor.y), desired);
                self.cursor.y += desired.y + sp.y;
                r
            }
        };

        let id = self.make_persistent_id(self.next_auto_idx);
        self.next_auto_idx += 1;
        let response = self.interact(rect, id, sense);
        let row_bound = if self.layout.is_horizontal() && !self.layout.main_wrap {
            Rect::from_min_size(
                Pos2::new(rect.min.x, self.cursor.y),
                Vec2::new(rect.width(), self.row_height),
            )
        } else {
            rect
        };
        self.min_rect = self.min_rect.union(row_bound);
        (rect, response)
    }

    pub fn allocate_painter(&mut self, desired: Vec2, sense: Sense) -> (Response, Painter) {
        let (rect, resp) = self.allocate_exact_size(desired, sense);
        let mut p = Painter::new(self.ctx.clone(), LayerId::new(self.layer, resp.id));
        p.set_clip_rect(self.clip_rect.intersect(rect));
        (resp, p)
    }

    pub fn interact(&self, rect: Rect, id: Id, sense: Sense) -> Response {
        let visible_rect = rect.intersect(self.clip_rect);
        let (
            hover_pos,
            interact_pos,
            press_origin,
            primary_down,
            primary_pressed,
            primary_released,
            secondary_clicked_raw,
            double_clicked_raw,
            delta,
            max_click_dist,
            blocked_by_fg,
            popup_blocking,
        ) = {
            let inner = self.ctx.inner.borrow();
            let p = &inner.input.pointer;
            let hpos = p.hover_pos;
            let in_any_popup = hpos.is_some_and(|hp| {
                inner
                    .memory
                    .popup_last_rect
                    .is_some_and(|pr| pr.contains(hp))
                    || inner
                        .memory
                        .submenu_last_rect
                        .is_some_and(|sr| sr.contains(hp))
            });
            let in_sub_only = hpos.is_some_and(|hp| {
                inner
                    .memory
                    .submenu_last_rect
                    .is_some_and(|sr| sr.contains(hp))
            });
            let blocked = match self.layer {
                Order::Background | Order::Middle | Order::PanelResizeLine => {
                    in_any_popup
                        || hpos.is_some_and(|hp| {
                            inner
                                .foreground_active_rects
                                .iter()
                                .any(|fr| fr.contains(hp))
                                || inner
                                    .prev_foreground_rects
                                    .iter()
                                    .any(|fr| fr.contains(hp))
                        })
                }
                Order::Foreground => in_any_popup,
                Order::Tooltip => in_sub_only,
                Order::Debug => false,
            };
            let pblock = !matches!(self.layer, Order::Tooltip | Order::Debug)
                && inner.memory.open_popup.is_some()
                && !inner.memory.popup_opened_this_frame
                && in_any_popup;
            (
                hpos,
                p.interact_pos,
                p.press_origin,
                p.primary_down,
                p.primary_pressed,
                p.primary_released,
                p.secondary_clicked,
                p.button_double_clicked,
                p.delta,
                inner.options.input_options.max_click_dist.max(6.0),
                blocked,
                pblock,
            )
        };

        let enabled = self.enabled && !blocked_by_fg && !popup_blocking;
        let hovered = enabled
            && visible_rect.width() > 0.0
            && visible_rect.height() > 0.0
            && hover_pos.is_some_and(|pos| visible_rect.contains(pos));

        if hovered && sense.click {
            self.ctx.set_cursor_icon(CursorIcon::PointingHand);
        }

        let moved_dist = match (press_origin, interact_pos) {
            (Some(a), Some(b)) => a.distance(b),
            _ => 0.0,
        };

        let mut inner = self.ctx.inner.borrow_mut();
        let was_focused = inner.memory.prev_focused == Some(id);
        if primary_pressed && sense.focusable {
            if hovered {
                inner.memory.focused = Some(id);
            } else if inner.memory.focused == Some(id) {
                inner.memory.focused = None;
            }
        }
        let has_focus = inner.memory.focused == Some(id);
        let lost_focus = was_focused && !has_focus;

        if sense.drag && hovered && primary_pressed && inner.memory.dragging_id.is_none() {
            inner.memory.potential_drag_id = Some(id);
        }
        let was_dragging = inner.memory.dragging_id == Some(id);
        let mut drag_started = false;
        if sense.drag
            && primary_down
            && inner.memory.potential_drag_id == Some(id)
            && inner.memory.dragging_id.is_none()
            && moved_dist > 3.5
        {
            inner.memory.dragging_id = Some(id);
            drag_started = true;
        }
        let is_dragging = inner.memory.dragging_id == Some(id);
        let dragged = is_dragging && primary_down && (delta.x != 0.0 || delta.y != 0.0 || was_dragging);
        let drag_stopped = was_dragging && primary_released;
        if primary_released {
            if inner.memory.potential_drag_id == Some(id) {
                inner.memory.potential_drag_id = None;
            }
            if was_dragging {
                inner.memory.dragging_id = None;
            }
        }

        let started_inside = press_origin
            .map(|po| visible_rect.expand(4.0).contains(po))
            .unwrap_or(true);
        let clicked = enabled
            && (sense.click || sense.drag)
            && hovered
            && primary_released
            && started_inside
            && (!sense.drag || !was_dragging && moved_dist <= max_click_dist * 2.5);
        let secondary_clicked = enabled && hovered && secondary_clicked_raw;
        let double_clicked = enabled && hovered && double_clicked_raw;

        Response {
            rect,
            id,
            clicked,
            secondary_clicked,
            double_clicked,
            hovered,
            drag_started,
            dragged,
            drag_stopped,
            drag_delta: if is_dragging || drag_stopped {
                delta
            } else {
                Vec2::ZERO
            },
            changed: false,
            has_focus,
            lost_focus,
            ctx: self.ctx.clone(),
        }
    }

    pub fn input<R>(&self, f: impl FnOnce(&InputState) -> R) -> R {
        self.ctx.input(f)
    }
    pub fn memory<R>(&self, f: impl FnOnce(&Memory) -> R) -> R {
        self.ctx.memory(f)
    }
    pub fn memory_mut<R>(&self, f: impl FnOnce(&mut Memory) -> R) -> R {
        self.ctx.memory_mut(f)
    }
    pub fn close_menu(&mut self) {
        self.close_menu_flag.set(true);
        let mut inner = self.ctx.inner.borrow_mut();
        inner.memory.close_popup();
    }

    pub fn horizontal<R>(&mut self, add_contents: impl FnOnce(&mut Ui) -> R) -> InnerResponse<R> {
        self.with_layout(Layout::horizontal(), add_contents)
    }
    pub fn horizontal_top<R>(&mut self, add_contents: impl FnOnce(&mut Ui) -> R) -> InnerResponse<R> {
        self.with_layout(Layout::horizontal_top(), add_contents)
    }
    pub fn horizontal_wrapped<R>(
        &mut self,
        add_contents: impl FnOnce(&mut Ui) -> R,
    ) -> InnerResponse<R> {
        self.with_layout(Layout::horizontal_wrapped(), add_contents)
    }
    pub fn vertical<R>(&mut self, add_contents: impl FnOnce(&mut Ui) -> R) -> InnerResponse<R> {
        self.with_layout(Layout::vertical(), add_contents)
    }
    pub fn vertical_centered<R>(
        &mut self,
        add_contents: impl FnOnce(&mut Ui) -> R,
    ) -> InnerResponse<R> {
        self.with_layout(Layout::vertical_centered(), add_contents)
    }

    pub fn with_layout<R>(
        &mut self,
        layout: Layout,
        add_contents: impl FnOnce(&mut Ui) -> R,
    ) -> InnerResponse<R> {
        let avail = self.available_rect_before_wrap();
        let child_id = self.make_persistent_id(self.next_auto_idx);
        self.next_auto_idx += 1;
        let init_row_h = if layout.is_horizontal() && !layout.main_wrap {
            22.0
        } else {
            0.0
        };
        let mut child_ui = Ui {
            max_rect: avail,
            min_rect: Rect::from_min_size(avail.min, Vec2::ZERO),
            cursor: avail.min,
            right_cursor_x: avail.max.x,
            layout,
            row_height: init_row_h,
            clip_rect: self.clip_rect,
            layer: self.layer,
            id_seed: child_id,
            next_auto_idx: 0,
            style: self.style.clone(),
            enabled: self.enabled,
            close_menu_flag: self.close_menu_flag.clone(),
            painter_field: self.painter_field.clone(),
            ctx: self.ctx.clone(),
        };
        let inner = add_contents(&mut child_ui);
        let used = child_ui.min_rect;
        if used.width() > 0.0 || used.height() > 0.0 {
            let sp = self.style.spacing.item_spacing;
            match self.layout.main_dir {
                Direction::LeftToRight => {
                    self.cursor.x = used.max.x + sp.x;
                    self.row_height = self.row_height.max(used.height());
                }
                Direction::RightToLeft => {
                    self.right_cursor_x = used.min.x - sp.x;
                    self.row_height = self.row_height.max(used.height());
                }
                _ => {
                    self.cursor.y = used.max.y + sp.y;
                }
            }
            self.min_rect = self.min_rect.union(used);
        }
        let response = self.interact(used, child_id, Sense::hover());
        InnerResponse { inner, response }
    }

    pub fn add_enabled_ui<R>(
        &mut self,
        enabled: bool,
        add_contents: impl FnOnce(&mut Ui) -> R,
    ) -> InnerResponse<R> {
        let prev = self.enabled;
        self.enabled = prev && enabled;
        let res = self.with_layout(self.layout, add_contents);
        self.enabled = prev;
        res
    }

    pub fn add_enabled(&mut self, enabled: bool, widget: impl Widget) -> Response {
        let prev = self.enabled;
        self.enabled = prev && enabled;
        let resp = widget.ui(self);
        self.enabled = prev;
        resp
    }

    pub fn add(&mut self, widget: impl Widget) -> Response {
        widget.ui(self)
    }

    pub fn add_sized(&mut self, size: impl Into<Vec2>, widget: impl Widget) -> Response {
        let sz = size.into();
        let sp = self.style.spacing.item_spacing;
        let slot_pos = match self.layout.main_dir {
            Direction::LeftToRight => {
                if self.layout.main_wrap
                    && self.cursor.x > self.max_rect.min.x + 1.0
                    && self.cursor.x + sz.x > self.max_rect.max.x + 1.0
                {
                    self.cursor.x = self.max_rect.min.x;
                    self.cursor.y += self.row_height.max(sz.y) + sp.y;
                    self.row_height = 0.0;
                }
                let target_h = self.row_height.max(sz.y);
                let y = if !self.layout.main_wrap
                    && matches!(self.layout.cross_align, Align::Center)
                    && sz.y < target_h
                {
                    self.cursor.y + (target_h - sz.y) * 0.5
                } else {
                    self.cursor.y
                };
                let p = Pos2::new(self.cursor.x, y);
                self.cursor.x += sz.x + sp.x;
                self.row_height = target_h;
                p
            }
            Direction::RightToLeft => {
                let x0 = self.right_cursor_x - sz.x;
                let target_h = self.row_height.max(sz.y);
                let y = if matches!(self.layout.cross_align, Align::Center) && sz.y < target_h {
                    self.cursor.y + (target_h - sz.y) * 0.5
                } else {
                    self.cursor.y
                };
                self.right_cursor_x = x0 - sp.x;
                self.row_height = target_h;
                Pos2::new(x0, y)
            }
            _ => {
                let x = if matches!(self.layout.cross_align, Align::Center) {
                    self.max_rect.min.x + ((self.max_rect.width() - sz.x) * 0.5).max(0.0)
                } else {
                    self.cursor.x
                };
                let p = Pos2::new(x, self.cursor.y);
                self.cursor.y += sz.y + sp.y;
                p
            }
        };
        let slot_rect = Rect::from_min_size(slot_pos, sz);
        let child_id = self.make_persistent_id(self.next_auto_idx);
        self.next_auto_idx += 1;
        let mut child_ui = Ui {
            max_rect: slot_rect,
            min_rect: slot_rect,
            cursor: slot_rect.min,
            right_cursor_x: slot_rect.max.x,
            layout: Layout::horizontal(),
            row_height: sz.y,
            clip_rect: self.clip_rect,
            layer: self.layer,
            id_seed: child_id,
            next_auto_idx: 0,
            style: self.style.clone(),
            enabled: self.enabled,
            close_menu_flag: self.close_menu_flag.clone(),
            painter_field: self.painter_field.clone(),
            ctx: self.ctx.clone(),
        };
        let mut resp = widget.ui(&mut child_ui);
        resp.rect = slot_rect;
        self.min_rect = self.min_rect.union(slot_rect);
        resp
    }

    pub fn label(&mut self, text: impl Into<RichText>) -> Response {
        let rt = text.into();
        let fsize = rt.size.unwrap_or(12.5);
        let font = FontId::new(
            fsize,
            if rt.monospace {
                FontFamily::Monospace
            } else {
                FontFamily::Proportional
            },
        );
        let col = rt.color.unwrap_or_else(|| {
            if rt.weak {
                self.visuals().weak_text_color()
            } else {
                self.visuals().text_color()
            }
        });
        let sz = measure_text_advance(&rt.text, &font, rt.strong) + Vec2::new(2.0, 2.0);
        let (rect, resp) = self.allocate_exact_size(sz, Sense::hover());
        self.painter_field.text_styled(
            Pos2::new(rect.min.x + 1.0, rect.center().y),
            Align2::LEFT_CENTER,
            rt.text,
            font,
            col,
            rt.strong,
        );
        resp
    }

    pub fn strong(&mut self, text: impl Into<RichText>) -> Response {
        self.label(text.into().strong())
    }

    pub fn heading(&mut self, text: impl Into<RichText>) -> Response {
        self.label(text.into().heading())
    }

    pub fn button(&mut self, text: impl Into<RichText>) -> Response {
        self.add(Button::new(text))
    }

    pub fn small_button(&mut self, text: impl Into<RichText>) -> Response {
        self.add(Button::new(text).small())
    }

    pub fn selectable_label(&mut self, checked: bool, text: impl Into<RichText>) -> Response {
        self.add(Button::new(text).selected(checked))
    }

    pub fn selectable_value<T: PartialEq + Clone>(
        &mut self,
        value: &mut T,
        selected_value: T,
        text: impl Into<RichText>,
    ) -> Response {
        let checked = *value == selected_value;
        let mut resp = self.selectable_label(checked, text);
        if resp.clicked && !checked {
            *value = selected_value;
            resp.changed = true;
        }
        resp
    }

    pub fn checkbox(&mut self, checked: &mut bool, text: impl Into<RichText>) -> Response {
        let rt = text.into();
        let font = FontId::proportional(rt.size.unwrap_or(12.0));
        let tsz = measure_text_advance(&rt.text, &font, rt.strong);
        let desired = Vec2::new(20.0 + tsz.x + 4.0, tsz.y.max(18.0));
        let (rect, mut resp) = self.allocate_exact_size(desired, Sense::click());
        if resp.clicked {
            *checked = !*checked;
            resp.changed = true;
        }
        let box_r = Rect::from_center_size(
            Pos2::new(rect.min.x + 8.0, rect.center().y),
            Vec2::splat(14.0),
        );
        let bg = if *checked {
            self.visuals().selection.bg_fill
        } else {
            self.visuals().extreme_bg_color
        };
        self.painter_field.rect_filled(box_r, 3, bg);
        self.painter_field.rect_stroke(
            box_r,
            3,
            self.visuals().widgets.inactive.bg_stroke,
            StrokeKind::Inside,
        );
        if *checked {
            let c = box_r.center();
            self.painter_field.line_segment(
                [Pos2::new(c.x - 3.5, c.y), Pos2::new(c.x - 1.0, c.y + 3.0)],
                Stroke::new(1.8, Color32::WHITE),
            );
            self.painter_field.line_segment(
                [
                    Pos2::new(c.x - 1.0, c.y + 3.0),
                    Pos2::new(c.x + 4.0, c.y - 3.0),
                ],
                Stroke::new(1.8, Color32::WHITE),
            );
        }
        self.painter_field.text_styled(
            Pos2::new(rect.min.x + 20.0, rect.center().y),
            Align2::LEFT_CENTER,
            rt.text,
            font,
            rt.color.unwrap_or_else(|| self.visuals().text_color()),
            rt.strong,
        );
        resp
    }

    pub fn text_edit_singleline(&mut self, text: &mut String) -> Response {
        self.add(TextEdit::singleline(text))
    }

    pub fn text_edit_multiline(&mut self, text: &mut String) -> Response {
        self.add(TextEdit::multiline(text))
    }

    pub fn color_edit_button_srgba(&mut self, srgba: &mut Color32) -> Response {
        let size = Vec2::new(32.0, 18.0);
        let (rect, mut resp) = self.allocate_exact_size(size, Sense::click());
        self.painter_field.rect_filled(rect, 3, *srgba);
        self.painter_field.rect_stroke(
            rect,
            3,
            self.visuals().widgets.inactive.bg_stroke,
            StrokeKind::Inside,
        );
        let popup_id = resp.id.with("color_popup");
        if resp.clicked {
            self.memory_mut(|mem| {
                mem.toggle_popup(popup_id);
                if mem.open_popup == Some(popup_id) {
                    mem.popup_trigger_rect = Some(rect);
                }
            });
        }
        if self.memory(|mem| mem.is_popup_open(popup_id)) {
            self.memory_mut(|mem| {
                mem.popup_trigger_rect = Some(rect);
            });
            let orig = *srgba;
            render_popup_panel(
                &self.ctx,
                popup_id,
                rect.left_bottom() + Vec2::new(0.0, 4.0),
                208.0,
                |pui| {
                    let mut r = srgba.r;
                    let mut g = srgba.g;
                    let mut b = srgba.b;
                    let mut a = srgba.a;
                    pui.add(Slider::new(&mut r, 0..=255).text("R"));
                    pui.add(Slider::new(&mut g, 0..=255).text("G"));
                    pui.add(Slider::new(&mut b, 0..=255).text("B"));
                    pui.add(Slider::new(&mut a, 0..=255).text("A"));
                    *srgba = Color32::from_rgba_unmultiplied(r, g, b, a);
                },
            );
            if *srgba != orig {
                resp.changed = true;
            }
        }
        resp
    }

    pub fn menu_button<R>(
        &mut self,
        title: impl Into<RichText>,
        add_contents: impl FnOnce(&mut Ui) -> R,
    ) -> InnerResponse<Option<R>> {
        let rt = title.into();
        let popup_id = self.make_persistent_id(&rt.text).with("menu");
        let in_parent_menu = matches!(self.layer, Order::Tooltip | Order::Debug);

        if in_parent_menu {
            let is_sub_open = self.memory(|mem| mem.open_submenu == Some(popup_id));
            let label_txt = format!("{}    ", rt.text);
            let mut btn = Button::new(RichText {
                text: label_txt,
                ..rt
            })
            .selected(is_sub_open);
            btn.is_submenu_item = true;
            let resp = self.add(btn);
            // Draw right submenu chevron
            let cx = resp.rect.max.x - 10.0;
            let cy = resp.rect.center().y;
            let chev_col = if is_sub_open {
                Color32::WHITE
            } else {
                self.visuals().text_color()
            };
            self.painter_field.add(Shape::convex_polygon(
                vec![
                    Pos2::new(cx - 2.0, cy - 3.5),
                    Pos2::new(cx + 2.5, cy),
                    Pos2::new(cx - 2.0, cy + 3.5),
                ],
                chev_col,
                Stroke::NONE,
            ));

            if resp.hovered || resp.clicked {
                self.memory_mut(|mem| {
                    if mem.open_submenu != Some(popup_id) {
                        mem.open_submenu = Some(popup_id);
                        mem.submenu_opened_this_frame = true;
                    }
                    mem.submenu_trigger_rect = Some(resp.rect);
                });
            }

            let inner = if self.memory(|mem| mem.open_submenu == Some(popup_id)) {
                let screen = self.ctx.screen_rect();
                let est_w = self
                    .memory(|mem| mem.popup_sizes.get(&popup_id).map(|s| s.x))
                    .unwrap_or(196.0);
                let pos_x = if resp.rect.max.x + 2.0 + est_w <= screen.max.x - 4.0 {
                    resp.rect.max.x + 2.0
                } else {
                    (resp.rect.min.x - est_w - 2.0).max(4.0)
                };
                let pos = Pos2::new(pos_x, resp.rect.min.y);
                Some(render_popup_panel_layered(
                    &self.ctx,
                    popup_id,
                    pos,
                    188.0,
                    Order::Debug,
                    true,
                    add_contents,
                ))
            } else {
                None
            };
            return InnerResponse {
                inner,
                response: resp,
            };
        }

        // Top-level / menubar button
        let is_open = self.memory(|mem| mem.is_popup_open(popup_id));
        let mut btn = Button::new(rt).selected(is_open);
        if !is_open {
            btn = btn.fill(Color32::TRANSPARENT).stroke(Stroke::NONE);
        }
        let resp = self.add(btn);

        let any_menubar_open = self.memory(|mem| {
            mem.open_popup.is_some()
                && mem
                    .popup_trigger_rect
                    .is_some_and(|tr| (tr.center().y - resp.rect.center().y).abs() < 12.0)
        });

        if resp.clicked {
            self.memory_mut(|mem| {
                mem.toggle_popup(popup_id);
                if mem.open_popup == Some(popup_id) {
                    mem.popup_trigger_rect = Some(resp.rect);
                }
            });
        } else if any_menubar_open && resp.hovered && !is_open {
            self.memory_mut(|mem| {
                mem.open_popup = Some(popup_id);
                mem.popup_trigger_rect = Some(resp.rect);
                mem.popup_opened_this_frame = true;
                mem.open_submenu = None;
                mem.submenu_last_rect = None;
                mem.submenu_trigger_rect = None;
            });
        }

        let inner = if self.memory(|mem| mem.is_popup_open(popup_id)) {
            self.memory_mut(|mem| {
                mem.popup_trigger_rect = Some(resp.rect);
            });
            let pos = Pos2::new(resp.rect.min.x, resp.rect.max.y + 2.0);
            Some(render_popup_panel(
                &self.ctx,
                popup_id,
                pos,
                214.0,
                add_contents,
            ))
        } else {
            None
        };
        InnerResponse {
            inner,
            response: resp,
        }
    }
}

fn render_popup_panel<R>(
    ctx: &Context,
    popup_id: Id,
    pos: Pos2,
    min_w: f32,
    add_contents: impl FnOnce(&mut Ui) -> R,
) -> R {
    render_popup_panel_layered(ctx, popup_id, pos, min_w, Order::Tooltip, false, add_contents)
}

fn render_popup_panel_layered<R>(
    ctx: &Context,
    popup_id: Id,
    pos: Pos2,
    min_w: f32,
    layer: Order,
    is_submenu: bool,
    add_contents: impl FnOnce(&mut Ui) -> R,
) -> R {
    let screen = ctx.screen_rect();
    let cached = ctx
        .inner
        .borrow()
        .memory
        .popup_sizes
        .get(&popup_id)
        .copied();
    let max_popup_w = (screen.width() - 16.0).clamp(min_w, 360.0);
    let est_w = cached
        .map(|s| s.x.clamp(min_w, max_popup_w))
        .unwrap_or(min_w.min(max_popup_w));
    let est_h = cached.map(|s| s.y.max(40.0)).unwrap_or(180.0);

    let px = pos.x.clamp(4.0, (screen.max.x - est_w - 6.0).max(4.0));
    let py = if pos.y + est_h > screen.max.y - 6.0 && pos.y > est_h + 8.0 {
        (pos.y - est_h).max(4.0)
    } else {
        pos.y.clamp(4.0, (screen.max.y - est_h.min(260.0) - 6.0).max(4.0))
    };
    let start = Pos2::new(px, py);

    let mut p = Painter::new(ctx.clone(), LayerId::new(layer, popup_id));
    p.set_clip_rect(screen);
    let shadow_slot = p.reserve_slot();
    let bg_slot = p.reserve_slot();
    let border_slot = p.reserve_slot();

    let close_flag = Rc::new(Cell::new(false));
    let style = ctx.inner.borrow().style.clone();
    let pad = 6.0;
    let inner_start = start + Vec2::splat(pad);
    let target_inner_w = (est_w - pad * 2.0).max(120.0);
    let max_inner_x = (inner_start.x + (max_popup_w - pad * 2.0).max(target_inner_w))
        .min(screen.max.x - pad - 4.0);
    let mut menu_ui = Ui {
        max_rect: Rect::from_min_max(
            inner_start,
            Pos2::new(
                max_inner_x.max(inner_start.x + target_inner_w),
                (screen.max.y - pad - 4.0).max(inner_start.y + 40.0),
            ),
        ),
        min_rect: Rect::from_min_size(inner_start, Vec2::new(target_inner_w, 0.0)),
        cursor: inner_start,
        right_cursor_x: inner_start.x + target_inner_w,
        layout: Layout::vertical(),
        row_height: 22.0,
        clip_rect: screen,
        layer,
        id_seed: popup_id,
        next_auto_idx: 0,
        style: style.clone(),
        enabled: true,
        close_menu_flag: close_flag.clone(),
        painter_field: p.clone(),
        ctx: ctx.clone(),
    };
    menu_ui.style.spacing.item_spacing = Vec2::new(4.0, 2.0);
    let out = add_contents(&mut menu_ui);
    let mut box_rect = menu_ui.min_rect.expand(pad);
    if box_rect.width() > max_popup_w {
        box_rect.max.x = box_rect.min.x + max_popup_w;
    }
    p.set_slot(
        shadow_slot,
        Shape::RectFilled {
            rect: box_rect.translate(Vec2::new(0.0, 3.0)),
            corner_radius: 6.0,
            fill: Color32::from_black_alpha(44),
        },
    );
    p.set_slot(
        bg_slot,
        Shape::RectFilled {
            rect: box_rect,
            corner_radius: 6.0,
            fill: style.visuals.window_fill,
        },
    );
    p.set_slot(
        border_slot,
        Shape::RectStroke {
            rect: box_rect,
            corner_radius: 6.0,
            stroke: style.visuals.window_stroke,
        },
    );
    {
        let mut inner = ctx.inner.borrow_mut();
        inner.memory.popup_sizes.insert(popup_id, box_rect.size());
        if is_submenu {
            inner.memory.submenu_last_rect = Some(box_rect);
        } else {
            inner.memory.popup_last_rect = Some(box_rect);
        }
        if close_flag.get() {
            inner.memory.close_popup();
        }
    }
    out
}

pub trait Widget {
    fn ui(self, ui: &mut Ui) -> Response;
}

#[derive(Clone)]
pub struct Button {
    text: RichText,
    fill: Option<Color32>,
    stroke: Option<Stroke>,
    corner_radius: Option<CornerRadius>,
    min_size: Vec2,
    small: bool,
    selected: bool,
    is_submenu_item: bool,
}

impl Button {
    pub fn new(text: impl Into<RichText>) -> Self {
        Self {
            text: text.into(),
            fill: None,
            stroke: None,
            corner_radius: None,
            min_size: Vec2::new(18.0, 20.0),
            small: false,
            selected: false,
            is_submenu_item: false,
        }
    }
    pub fn fill(mut self, fill: Color32) -> Self {
        self.fill = Some(fill);
        self
    }
    pub fn stroke(mut self, stroke: impl Into<Stroke>) -> Self {
        self.stroke = Some(stroke.into());
        self
    }
    pub fn corner_radius(mut self, cr: impl Into<CornerRadius>) -> Self {
        self.corner_radius = Some(cr.into());
        self
    }
    pub fn min_size(mut self, size: Vec2) -> Self {
        self.min_size = size;
        self
    }
    pub fn small(mut self) -> Self {
        self.small = true;
        self
    }
    pub fn selected(mut self, selected: bool) -> Self {
        self.selected = selected;
        self
    }
}

impl Widget for Button {
    fn ui(self, ui: &mut Ui) -> Response {
        let fsize = self.text.size.unwrap_or(if self.small { 11.0 } else { 12.0 });
        let font = FontId::new(
            fsize,
            if self.text.monospace {
                FontFamily::Monospace
            } else {
                FontFamily::Proportional
            },
        );
        let pad = if self.small {
            Vec2::new(5.0, 2.0)
        } else {
            ui.spacing().button_padding
        };
        let tsz = measure_text_advance(&self.text.text, &font, self.text.strong);
        let in_menu = matches!(ui.layer, Order::Tooltip | Order::Debug) && !ui.layout.is_horizontal();
        let mut desired = Vec2::new(
            tsz.x + pad.x * 2.0 + 6.0,
            (tsz.y + pad.y * 2.0).max(if self.small { 18.0 } else { 22.0 }),
        );
        desired = desired.max(self.min_size);
        if in_menu {
            let row_w = (ui.right_cursor_x - ui.cursor.x).max(0.0);
            desired.x = desired.x.max(row_w);
        } else if ui.max_rect.width() < 600.0 && ui.min_rect == ui.max_rect {
            desired = desired.max(ui.max_rect.size());
        }

        let (rect, resp) = ui.allocate_exact_size(desired, Sense::click());

        // Hovering a regular item inside the root popup closes any open sibling submenu
        if matches!(ui.layer, Order::Tooltip) && in_menu && !self.is_submenu_item && resp.hovered {
            ui.memory_mut(|mem| {
                mem.open_submenu = None;
                mem.submenu_last_rect = None;
                mem.submenu_trigger_rect = None;
            });
        }
        let cr = self
            .corner_radius
            .unwrap_or(ui.visuals().widgets.inactive.corner_radius);

        let fill = if self.selected {
            self.fill.unwrap_or(ui.visuals().selection.bg_fill)
        } else if resp.hovered && ui.enabled {
            match self.fill {
                Some(c) if c.a == 0 => Color32::from_rgba_unmultiplied(128, 140, 170, 34),
                Some(c) => Color32::from_rgba_unmultiplied(
                    c.r.saturating_add(14),
                    c.g.saturating_add(14),
                    c.b.saturating_add(14),
                    c.a,
                ),
                None => ui.visuals().widgets.hovered.bg_fill,
            }
        } else {
            self.fill
                .unwrap_or(if in_menu {
                    Color32::TRANSPARENT
                } else {
                    ui.visuals().widgets.inactive.weak_bg_fill
                })
        };

        let stroke = self.stroke.unwrap_or_else(|| {
            if in_menu && !resp.hovered && !self.selected {
                Stroke::NONE
            } else if resp.hovered {
                ui.visuals().widgets.hovered.bg_stroke
            } else {
                ui.visuals().widgets.inactive.bg_stroke
            }
        });

        let fg = self.text.color.unwrap_or_else(|| {
            if !ui.enabled {
                ui.visuals().weak_text_color()
            } else if self.selected {
                Color32::WHITE
            } else {
                ui.visuals().text_color()
            }
        });

        ui.painter_field.rect_filled(rect, cr, fill);
        ui.painter_field.rect_stroke(rect, cr, stroke, StrokeKind::Inside);

        let text_align = if in_menu || self.text.text.starts_with("  ") {
            (
                Pos2::new(rect.min.x + pad.x + 2.0, rect.center().y),
                Align2::LEFT_CENTER,
            )
        } else {
            (rect.center(), Align2::CENTER_CENTER)
        };
        ui.painter_field.text_styled(
            text_align.0,
            text_align.1,
            self.text.text,
            font,
            fg,
            self.text.strong,
        );
        resp
    }
}

pub struct TextEdit<'a> {
    text: &'a mut String,
    singleline: bool,
    hint_text: Option<String>,
    desired_width: Option<f32>,
    desired_rows: usize,
    monospace: bool,
    password: bool,
}

impl<'a> TextEdit<'a> {
    pub fn singleline(text: &'a mut String) -> Self {
        Self {
            text,
            singleline: true,
            hint_text: None,
            desired_width: None,
            desired_rows: 1,
            monospace: false,
            password: false,
        }
    }
    pub fn multiline(text: &'a mut String) -> Self {
        Self {
            text,
            singleline: false,
            hint_text: None,
            desired_width: None,
            desired_rows: 4,
            monospace: false,
            password: false,
        }
    }
    pub fn hint_text(mut self, hint: impl Into<String>) -> Self {
        self.hint_text = Some(hint.into());
        self
    }
    pub fn desired_width(mut self, w: f32) -> Self {
        self.desired_width = Some(w);
        self
    }
    pub fn desired_rows(mut self, rows: usize) -> Self {
        self.desired_rows = rows;
        self
    }
    pub fn font(mut self, style: TextStyle) -> Self {
        if matches!(style, TextStyle::Monospace) {
            self.monospace = true;
        }
        self
    }
    pub fn password(mut self, password: bool) -> Self {
        self.password = password;
        self
    }
}

impl<'a> Widget for TextEdit<'a> {
    fn ui(self, ui: &mut Ui) -> Response {
        let avail_w = if matches!(ui.layer, Order::Tooltip | Order::Debug) {
            (ui.right_cursor_x - ui.cursor.x).max(80.0)
        } else {
            ui.available_width().max(80.0)
        };
        let width = match self.desired_width {
            Some(w) if w.is_finite() => w.min(avail_w.max(w)),
            Some(_) => avail_w,
            None => avail_w,
        };
        let height = if self.singleline {
            22.0
        } else {
            (self.desired_rows as f32) * 16.5 + 10.0
        };
        let (rect, mut resp) = ui.allocate_exact_size(
            Vec2::new(width, height),
            Sense {
                click: true,
                drag: false,
                focusable: true,
            },
        );
        if resp.hovered {
            ui.ctx.set_cursor_icon(CursorIcon::Text);
        }
        if resp.clicked {
            resp.request_focus();
            resp.has_focus = true;
        }

        if resp.has_focus {
            let events = ui.input(|i| i.events.clone());
            for ev in events {
                match ev {
                    Event::Text(t) => {
                        self.text.push_str(&t);
                        resp.changed = true;
                    }
                    Event::Paste(p) => {
                        if self.singleline {
                            self.text.push_str(&p.replace(['\r', '\n'], " "));
                        } else {
                            self.text.push_str(&p);
                        }
                        resp.changed = true;
                    }
                    Event::Copy => {
                        ui.ctx.copy_text(self.text.clone());
                    }
                    Event::Cut => {
                        ui.ctx.copy_text(self.text.clone());
                        self.text.clear();
                        resp.changed = true;
                    }
                    Event::Key {
                        key: Key::Backspace,
                        pressed: true,
                        modifiers,
                    } => {
                        if modifiers.command || modifiers.ctrl {
                            self.text.clear();
                        } else {
                            self.text.pop();
                        }
                        resp.changed = true;
                    }
                    Event::Key {
                        key: Key::Enter,
                        pressed: true,
                        ..
                    } => {
                        if self.singleline {
                            ui.ctx.inner.borrow_mut().memory.focused = None;
                            resp.has_focus = false;
                            resp.lost_focus = true;
                        } else {
                            self.text.push('\n');
                            resp.changed = true;
                        }
                    }
                    Event::Key {
                        key: Key::A,
                        pressed: true,
                        modifiers,
                    } if modifiers.command || modifiers.ctrl => {}
                    _ => {}
                }
            }
        }

        let bg = ui.visuals().extreme_bg_color;
        let stroke = if resp.has_focus {
            Stroke::new(1.5, Color32::from_rgb(37, 99, 235))
        } else {
            ui.visuals().widgets.inactive.bg_stroke
        };
        ui.painter_field.rect_filled(rect, 4, bg);
        ui.painter_field
            .rect_stroke(rect, 4, stroke, StrokeKind::Inside);

        let text_painter = ui.painter_field.with_clip_rect(rect.shrink(3.0));
        let font = if self.monospace {
            FontId::monospace(11.5)
        } else {
            FontId::proportional(12.0)
        };

        if self.text.is_empty() {
            if let Some(hint) = self.hint_text {
                text_painter.text(
                    Pos2::new(rect.min.x + 6.0, if self.singleline { rect.center().y } else { rect.min.y + 5.0 }),
                    if self.singleline {
                        Align2::LEFT_CENTER
                    } else {
                        Align2::LEFT_TOP
                    },
                    hint,
                    font.clone(),
                    ui.visuals().weak_text_color(),
                );
            }
        } else {
            let shown = if self.password {
                "•".repeat(self.text.chars().count())
            } else {
                self.text.clone()
            };
            if self.singleline {
                text_painter.text(
                    Pos2::new(rect.min.x + 6.0, rect.center().y),
                    Align2::LEFT_CENTER,
                    &shown,
                    font.clone(),
                    ui.visuals().text_color(),
                );
            } else {
                for (li, line) in shown.lines().enumerate() {
                    let ly = rect.min.y + 5.0 + li as f32 * 16.0;
                    if ly > rect.max.y {
                        break;
                    }
                    text_painter.text(
                        Pos2::new(rect.min.x + 6.0, ly),
                        Align2::LEFT_TOP,
                        line,
                        font.clone(),
                        ui.visuals().text_color(),
                    );
                }
            }
        }

        if resp.has_focus {
            let tsz = measure_text_advance(
                if self.singleline {
                    self.text.as_str()
                } else {
                    self.text.lines().last().unwrap_or("")
                },
                &font,
                false,
            );
            let cx = (rect.min.x + 6.0 + tsz.x).min(rect.max.x - 4.0);
            let cy = if self.singleline {
                rect.center().y
            } else {
                let nlines = self.text.split('\n').count().saturating_sub(1);
                (rect.min.y + 12.0 + nlines as f32 * 16.0).min(rect.max.y - 6.0)
            };
            text_painter.line_segment(
                [Pos2::new(cx, cy - 6.5), Pos2::new(cx, cy + 6.5)],
                Stroke::new(1.3, Color32::from_rgb(37, 99, 235)),
            );
        }
        resp
    }
}

pub trait SliderNum: Copy + PartialOrd {
    fn to_f64(self) -> f64;
    fn from_f64(v: f64) -> Self;
    fn is_int() -> bool {
        false
    }
}

impl SliderNum for f32 {
    fn to_f64(self) -> f64 {
        self as f64
    }
    fn from_f64(v: f64) -> Self {
        v as f32
    }
}
impl SliderNum for f64 {
    fn to_f64(self) -> f64 {
        self
    }
    fn from_f64(v: f64) -> Self {
        v
    }
}
impl SliderNum for usize {
    fn to_f64(self) -> f64 {
        self as f64
    }
    fn from_f64(v: f64) -> Self {
        v.round().max(0.0) as usize
    }
    fn is_int() -> bool {
        true
    }
}
impl SliderNum for u32 {
    fn to_f64(self) -> f64 {
        self as f64
    }
    fn from_f64(v: f64) -> Self {
        v.round().max(0.0) as u32
    }
    fn is_int() -> bool {
        true
    }
}
impl SliderNum for i32 {
    fn to_f64(self) -> f64 {
        self as f64
    }
    fn from_f64(v: f64) -> Self {
        v.round() as i32
    }
    fn is_int() -> bool {
        true
    }
}
impl SliderNum for u8 {
    fn to_f64(self) -> f64 {
        self as f64
    }
    fn from_f64(v: f64) -> Self {
        v.round().clamp(0.0, 255.0) as u8
    }
    fn is_int() -> bool {
        true
    }
}

pub struct Slider<'a, NUM> {
    value: &'a mut NUM,
    range: std::ops::RangeInclusive<NUM>,
    text: Option<String>,
    suffix: Option<String>,
}

impl<'a, NUM: SliderNum> Slider<'a, NUM> {
    pub fn new(value: &'a mut NUM, range: std::ops::RangeInclusive<NUM>) -> Self {
        Self {
            value,
            range,
            text: None,
            suffix: None,
        }
    }
    pub fn text(mut self, text: impl Into<String>) -> Self {
        self.text = Some(text.into());
        self
    }
    pub fn suffix(mut self, suffix: impl Into<String>) -> Self {
        self.suffix = Some(suffix.into());
        self
    }
    pub fn step_by(self, _step: f64) -> Self {
        self
    }
    pub fn clamping(self, _clamp: bool) -> Self {
        self
    }
    pub fn fixed_decimals(self, _dec: usize) -> Self {
        self
    }
}

impl<'a, NUM: SliderNum> Widget for Slider<'a, NUM> {
    fn ui(self, ui: &mut Ui) -> Response {
        let total_w = if matches!(ui.layer, Order::Tooltip | Order::Debug) {
            (ui.right_cursor_x - ui.cursor.x).max(110.0)
        } else {
            ui.available_width().max(110.0)
        };
        let rail_w = if self.text.is_some() {
            (total_w - 66.0).max(72.0)
        } else {
            (total_w - 42.0).max(72.0)
        };
        let (rect, mut resp) =
            ui.allocate_exact_size(Vec2::new(total_w, 20.0), Sense::click_and_drag());
        let rail_rect = Rect::from_min_size(rect.min, Vec2::new(rail_w, 20.0));

        let min_v = (*self.range.start()).to_f64();
        let max_v = (*self.range.end()).to_f64();
        let span = (max_v - min_v).max(1e-9);

        let pressed_inside = resp.hovered && ui.input(|i| i.pointer.primary_pressed);
        if pressed_inside || resp.clicked || resp.drag_started || resp.dragged {
            if let Some(pos) = ui.input(|i| i.pointer.interact_pos) {
                let t = ((pos.x - rail_rect.min.x) as f64 / rail_rect.width().max(1.0) as f64)
                    .clamp(0.0, 1.0);
                let nv = NUM::from_f64(min_v + t * span);
                if nv.to_f64() != (*self.value).to_f64() {
                    *self.value = nv;
                    resp.changed = true;
                }
            }
        }

        let cur_v = (*self.value).to_f64();
        let t = ((cur_v - min_v) / span).clamp(0.0, 1.0) as f32;
        let track = Rect::from_center_size(rail_rect.center(), Vec2::new(rail_w, 6.0));
        ui.painter_field
            .rect_filled(track, 3, ui.visuals().extreme_bg_color);
        let fill_r = Rect::from_min_max(
            track.min,
            Pos2::new(track.min.x + track.width() * t, track.max.y),
        );
        ui.painter_field
            .rect_filled(fill_r, 3, ui.visuals().selection.bg_fill);
        ui.painter_field.rect_stroke(
            track,
            3,
            ui.visuals().widgets.inactive.bg_stroke,
            StrokeKind::Inside,
        );
        let knob_x = track.min.x + track.width() * t;
        ui.painter_field
            .circle_filled(Pos2::new(knob_x, track.center().y), 5.5, Color32::WHITE);
        ui.painter_field.circle_stroke(
            Pos2::new(knob_x, track.center().y),
            5.5,
            Stroke::new(1.5, ui.visuals().selection.bg_fill),
        );

        let val_txt = if NUM::is_int() {
            format!("{:.0}{}", cur_v, self.suffix.as_deref().unwrap_or(""))
        } else {
            format!("{:.1}{}", cur_v, self.suffix.as_deref().unwrap_or(""))
        };
        let right_lbl = match self.text {
            Some(lbl) if !lbl.is_empty() => format!("{lbl} {val_txt}"),
            _ => val_txt,
        };
        ui.painter_field.text(
            Pos2::new(rail_rect.max.x + 5.0, rect.center().y),
            Align2::LEFT_CENTER,
            right_lbl,
            FontId::proportional(10.5),
            ui.visuals().text_color(),
        );
        resp
    }
}

pub struct DragValue<'a, NUM> {
    value: &'a mut NUM,
    speed: f64,
    range: Option<std::ops::RangeInclusive<NUM>>,
    suffix: Option<String>,
    prefix: Option<String>,
}

impl<'a, NUM: SliderNum> DragValue<'a, NUM> {
    pub fn new(value: &'a mut NUM) -> Self {
        Self {
            value,
            speed: 1.0,
            range: None,
            suffix: None,
            prefix: None,
        }
    }
    pub fn speed(mut self, speed: impl Into<f64>) -> Self {
        self.speed = speed.into();
        self
    }
    pub fn range(mut self, range: std::ops::RangeInclusive<NUM>) -> Self {
        self.range = Some(range);
        self
    }
    pub fn clamp_existing_to_range(self, _c: bool) -> Self {
        self
    }
    pub fn suffix(mut self, suffix: impl Into<String>) -> Self {
        self.suffix = Some(suffix.into());
        self
    }
    pub fn prefix(mut self, prefix: impl Into<String>) -> Self {
        self.prefix = Some(prefix.into());
        self
    }
    pub fn fixed_decimals(self, _dec: usize) -> Self {
        self
    }
}

impl<'a, NUM: SliderNum> Widget for DragValue<'a, NUM> {
    fn ui(self, ui: &mut Ui) -> Response {
        let desired = Vec2::new(56.0, 20.0);
        let (rect, mut resp) = ui.allocate_exact_size(desired, Sense::click_and_drag());
        if resp.hovered || resp.dragged {
            ui.ctx.set_cursor_icon(CursorIcon::ResizeHorizontal);
        }
        let mut v = (*self.value).to_f64();
        if resp.dragged && resp.drag_delta.x != 0.0 {
            v += (resp.drag_delta.x as f64) * self.speed;
            if let Some(ref r) = self.range {
                v = v.clamp((*r.start()).to_f64(), (*r.end()).to_f64());
            }
            *self.value = NUM::from_f64(v);
            resp.changed = true;
        }
        ui.painter_field
            .rect_filled(rect, 3, ui.visuals().extreme_bg_color);
        ui.painter_field.rect_stroke(
            rect,
            3,
            ui.visuals().widgets.inactive.bg_stroke,
            StrokeKind::Inside,
        );
        let txt = if NUM::is_int() {
            format!(
                "{}{:.0}{}",
                self.prefix.as_deref().unwrap_or(""),
                v,
                self.suffix.as_deref().unwrap_or("")
            )
        } else {
            format!(
                "{}{:.1}{}",
                self.prefix.as_deref().unwrap_or(""),
                v,
                self.suffix.as_deref().unwrap_or("")
            )
        };
        ui.painter_field.text(
            rect.center(),
            Align2::CENTER_CENTER,
            txt,
            FontId::proportional(11.0),
            ui.visuals().text_color(),
        );
        resp
    }
}

pub struct ProgressBar {
    progress: f32,
    text: Option<String>,
    desired_width: Option<f32>,
}

impl ProgressBar {
    pub fn new(progress: f32) -> Self {
        Self {
            progress: progress.clamp(0.0, 1.0),
            text: None,
            desired_width: None,
        }
    }
    pub fn text(mut self, text: impl Into<String>) -> Self {
        self.text = Some(text.into());
        self
    }
    pub fn desired_width(mut self, w: f32) -> Self {
        self.desired_width = Some(w);
        self
    }
}

impl Widget for ProgressBar {
    fn ui(self, ui: &mut Ui) -> Response {
        let w = self.desired_width.unwrap_or_else(|| ui.available_width().max(120.0));
        let (rect, resp) = ui.allocate_exact_size(Vec2::new(w, 18.0), Sense::hover());
        ui.painter_field
            .rect_filled(rect, 4, ui.visuals().extreme_bg_color);
        let fill_r = Rect::from_min_max(
            rect.min,
            Pos2::new(rect.min.x + rect.width() * self.progress, rect.max.y),
        );
        ui.painter_field
            .rect_filled(fill_r, 4, ui.visuals().selection.bg_fill);
        ui.painter_field.rect_stroke(
            rect,
            4,
            ui.visuals().widgets.inactive.bg_stroke,
            StrokeKind::Inside,
        );
        if let Some(txt) = self.text {
            ui.painter_field.text(
                rect.center(),
                Align2::CENTER_CENTER,
                txt,
                FontId::proportional(11.0),
                Color32::WHITE,
            );
        }
        resp
    }
}

pub struct ComboBox {
    id_salt: Id,
    label: Option<String>,
    selected_text: String,
    width: Option<f32>,
}

impl ComboBox {
    pub fn from_id_salt(id_salt: impl std::hash::Hash) -> Self {
        Self {
            id_salt: Id::new(id_salt),
            label: None,
            selected_text: String::new(),
            width: None,
        }
    }
    pub fn from_label(label: impl Into<String>) -> Self {
        let lbl = label.into();
        Self {
            id_salt: Id::new(&lbl),
            label: Some(lbl),
            selected_text: String::new(),
            width: None,
        }
    }
    pub fn width(mut self, w: f32) -> Self {
        self.width = Some(w);
        self
    }
    pub fn selected_text(mut self, text: impl Into<RichText>) -> Self {
        self.selected_text = text.into().text;
        self
    }
    pub fn show_ui<R>(
        self,
        ui: &mut Ui,
        add_contents: impl FnOnce(&mut Ui) -> R,
    ) -> InnerResponse<Option<R>> {
        let popup_id = ui.make_persistent_id(self.id_salt).with("combo");
        let f = FontId::proportional(11.5);
        let auto_w = (measure_text_advance(&self.selected_text, &f, false).x + 26.0).max(74.0);
        let w = self.width.unwrap_or(auto_w);
        let (rect, resp) = ui.allocate_exact_size(Vec2::new(w, 22.0), Sense::click());
        if let Some(lbl) = &self.label {
            if !lbl.is_empty() {
                ui.label(lbl.as_str());
            }
        }
        if resp.clicked {
            ui.memory_mut(|mem| {
                mem.toggle_popup(popup_id);
                if mem.open_popup == Some(popup_id) {
                    mem.popup_trigger_rect = Some(rect);
                }
            });
        }
        let is_open = ui.memory(|mem| mem.is_popup_open(popup_id));
        let bg = if is_open || resp.hovered {
            ui.visuals().widgets.hovered.bg_fill
        } else {
            ui.visuals().extreme_bg_color
        };
        ui.painter_field.rect_filled(rect, 3, bg);
        ui.painter_field.rect_stroke(
            rect,
            3,
            if is_open {
                ui.visuals().widgets.hovered.bg_stroke
            } else {
                ui.visuals().widgets.inactive.bg_stroke
            },
            StrokeKind::Inside,
        );
        ui.painter_field.text(
            Pos2::new(rect.min.x + 6.0, rect.center().y),
            Align2::LEFT_CENTER,
            &self.selected_text,
            f,
            ui.visuals().text_color(),
        );
        let ax = rect.max.x - 10.0;
        let ay = rect.center().y;
        ui.painter_field.add(Shape::convex_polygon(
            vec![
                Pos2::new(ax - 3.5, ay - 2.0),
                Pos2::new(ax + 3.5, ay - 2.0),
                Pos2::new(ax, ay + 2.5),
            ],
            ui.visuals().text_color(),
            Stroke::NONE,
        ));

        let inner = if is_open {
            Some(render_popup_panel(
                &ui.ctx,
                popup_id,
                Pos2::new(rect.min.x, rect.max.y + 2.0),
                w.max(126.0),
                |pui| {
                    let r = add_contents(pui);
                    let should_close = {
                        let inner = pui.ctx.inner.borrow();
                        inner.input.pointer.primary_released
                            && !inner.memory.popup_opened_this_frame
                            && inner
                                .input
                                .pointer
                                .interact_pos
                                .is_some_and(|ip| !rect.contains(ip))
                    };
                    if should_close {
                        pui.close_menu();
                    }
                    r
                },
            ))
        } else {
            None
        };
        InnerResponse {
            inner,
            response: resp,
        }
    }
}

#[derive(Clone, Copy, Debug, Default)]
pub struct Frame {
    pub fill: Option<Color32>,
    pub stroke: Option<Stroke>,
    pub corner_radius: CornerRadius,
    pub inner_margin: Margin,
    pub outer_margin: Margin,
    pub shadow: Shadow,
}

impl Frame {
    pub fn new() -> Self {
        Self::default()
    }
    pub fn none() -> Self {
        Self::default()
    }
    pub fn popup(style: &Style) -> Self {
        Self {
            fill: Some(style.visuals.window_fill),
            stroke: Some(style.visuals.window_stroke),
            corner_radius: CornerRadius::same(6),
            inner_margin: Margin::same(6),
            outer_margin: Margin::ZERO,
            shadow: Shadow {
                offset: [0, 3],
                blur: 10,
                spread: 0,
                color: Color32::from_black_alpha(36),
            },
        }
    }
    pub fn fill(mut self, fill: Color32) -> Self {
        self.fill = Some(fill);
        self
    }
    pub fn stroke(mut self, stroke: impl Into<Stroke>) -> Self {
        self.stroke = Some(stroke.into());
        self
    }
    pub fn corner_radius(mut self, cr: impl Into<CornerRadius>) -> Self {
        self.corner_radius = cr.into();
        self
    }
    pub fn inner_margin(mut self, m: impl Into<Margin>) -> Self {
        self.inner_margin = m.into();
        self
    }
    pub fn outer_margin(mut self, m: impl Into<Margin>) -> Self {
        self.outer_margin = m.into();
        self
    }
    pub fn shadow(mut self, s: Shadow) -> Self {
        self.shadow = s;
        self
    }

    fn paint_into_slots(
        &self,
        painter: &Painter,
        shadow_slot: usize,
        bg_slot: usize,
        border_slot: usize,
        rect: Rect,
    ) {
        let cr = self.corner_radius.max_f32();
        if self.shadow.color.a > 0 && (self.shadow.blur > 0 || self.shadow.offset != [0, 0]) {
            painter.set_slot(
                shadow_slot,
                Shape::RectFilled {
                    rect: rect
                        .expand(self.shadow.spread as f32)
                        .translate(Vec2::new(
                            self.shadow.offset[0] as f32,
                            self.shadow.offset[1] as f32 + 2.0,
                        )),
                    corner_radius: cr + 2.0,
                    fill: self.shadow.color,
                },
            );
        }
        if let Some(fill) = self.fill {
            if fill.a > 0 {
                painter.set_slot(
                    bg_slot,
                    Shape::RectFilled {
                        rect,
                        corner_radius: cr,
                        fill,
                    },
                );
            }
        }
        if let Some(stroke) = self.stroke {
            if stroke.width > 0.0 && stroke.color.a > 0 {
                painter.set_slot(
                    border_slot,
                    Shape::RectStroke {
                        rect: rect.shrink(stroke.width * 0.5),
                        corner_radius: cr,
                        stroke,
                    },
                );
            }
        }
    }

    pub fn show<R>(self, ui: &mut Ui, add_contents: impl FnOnce(&mut Ui) -> R) -> InnerResponse<R> {
        let shadow_slot = ui.painter_field.reserve_slot();
        let bg_slot = ui.painter_field.reserve_slot();
        let border_slot = ui.painter_field.reserve_slot();

        let outer_avail = ui.available_rect_before_wrap();
        let inner_min = Pos2::new(
            outer_avail.min.x + self.outer_margin.leftf() + self.inner_margin.leftf(),
            outer_avail.min.y + self.outer_margin.topf() + self.inner_margin.topf(),
        );
        let inner_max = Pos2::new(
            (outer_avail.max.x - self.outer_margin.rightf() - self.inner_margin.rightf())
                .max(inner_min.x),
            (outer_avail.max.y - self.outer_margin.bottomf() - self.inner_margin.bottomf())
                .max(inner_min.y),
        );
        let child_id = ui.make_persistent_id(ui.next_auto_idx);
        ui.next_auto_idx += 1;
        let mut child_ui = Ui {
            max_rect: Rect::from_min_max(inner_min, inner_max),
            min_rect: Rect::from_min_size(inner_min, Vec2::ZERO),
            cursor: inner_min,
            right_cursor_x: inner_max.x,
            layout: Layout::vertical(),
            row_height: 0.0,
            clip_rect: ui.clip_rect,
            layer: ui.layer,
            id_seed: child_id,
            next_auto_idx: 0,
            style: ui.style.clone(),
            enabled: ui.enabled,
            close_menu_flag: ui.close_menu_flag.clone(),
            painter_field: ui.painter_field.clone(),
            ctx: ui.ctx.clone(),
        };
        let inner = add_contents(&mut child_ui);
        let content_r = child_ui.min_rect;
        let frame_rect = Rect::from_min_max(
            Pos2::new(
                content_r.min.x - self.inner_margin.leftf(),
                content_r.min.y - self.inner_margin.topf(),
            ),
            Pos2::new(
                content_r.max.x + self.inner_margin.rightf(),
                content_r.max.y + self.inner_margin.bottomf(),
            ),
        );
        self.paint_into_slots(&ui.painter_field, shadow_slot, bg_slot, border_slot, frame_rect);

        let sp = ui.style.spacing.item_spacing;
        let full_outer = Rect::from_min_max(
            Pos2::new(
                frame_rect.min.x - self.outer_margin.leftf(),
                frame_rect.min.y - self.outer_margin.topf(),
            ),
            Pos2::new(
                frame_rect.max.x + self.outer_margin.rightf(),
                frame_rect.max.y + self.outer_margin.bottomf(),
            ),
        );
        match ui.layout.main_dir {
            Direction::LeftToRight => {
                ui.cursor.x = full_outer.max.x + sp.x;
                ui.row_height = ui.row_height.max(full_outer.height());
            }
            Direction::RightToLeft => {
                ui.right_cursor_x = full_outer.min.x - sp.x;
                ui.row_height = ui.row_height.max(full_outer.height());
            }
            _ => {
                ui.cursor.y = full_outer.max.y + sp.y;
            }
        }
        ui.min_rect = ui.min_rect.union(full_outer);
        let response = ui.interact(frame_rect, child_id, Sense::hover());
        InnerResponse { inner, response }
    }
}

pub trait IntoAutoShrink {
    fn into_shrink(self) -> [bool; 2];
}
impl IntoAutoShrink for bool {
    fn into_shrink(self) -> [bool; 2] {
        [self, self]
    }
}
impl IntoAutoShrink for [bool; 2] {
    fn into_shrink(self) -> [bool; 2] {
        self
    }
}

pub struct ScrollArea {
    vertical: bool,
    horizontal: bool,
    id_salt: Option<Id>,
    max_height: Option<f32>,
    max_width: Option<f32>,
    visibility: ScrollBarVisibility,
}

impl ScrollArea {
    pub fn vertical() -> Self {
        Self {
            vertical: true,
            horizontal: false,
            id_salt: None,
            max_height: None,
            max_width: None,
            visibility: ScrollBarVisibility::VisibleWhenNeeded,
        }
    }
    pub fn horizontal() -> Self {
        Self {
            vertical: false,
            horizontal: true,
            id_salt: None,
            max_height: None,
            max_width: None,
            visibility: ScrollBarVisibility::VisibleWhenNeeded,
        }
    }
    pub fn both() -> Self {
        Self {
            vertical: true,
            horizontal: true,
            id_salt: None,
            max_height: None,
            max_width: None,
            visibility: ScrollBarVisibility::VisibleWhenNeeded,
        }
    }
    pub fn id_salt(mut self, id: impl std::hash::Hash) -> Self {
        self.id_salt = Some(Id::new(id));
        self
    }
    pub fn max_height(mut self, h: f32) -> Self {
        self.max_height = Some(h);
        self
    }
    pub fn max_width(mut self, w: f32) -> Self {
        self.max_width = Some(w);
        self
    }
    pub fn auto_shrink(self, _s: impl IntoAutoShrink) -> Self {
        self
    }
    pub fn scroll_bar_visibility(mut self, v: ScrollBarVisibility) -> Self {
        self.visibility = v;
        self
    }
    pub fn drag_to_scroll(self, _b: bool) -> Self {
        self
    }

    pub fn show<R>(self, ui: &mut Ui, add_contents: impl FnOnce(&mut Ui) -> R) -> InnerResponse<R> {
        self.show_viewport(ui, |cui, _vp| add_contents(cui))
    }

    pub fn show_rows<R>(
        self,
        ui: &mut Ui,
        row_height: f32,
        total_rows: usize,
        mut add_contents: impl FnMut(&mut Ui, std::ops::Range<usize>) -> R,
    ) -> InnerResponse<R> {
        let row_h = (row_height + ui.spacing().item_spacing.y).max(1.0);
        self.show_viewport(ui, |cui, vp| {
            let start = ((vp.min.y / row_h).floor() as usize).min(total_rows);
            let end = (((vp.max.y / row_h).ceil() as usize) + 2).min(total_rows);
            if start > 0 {
                cui.add_space(start as f32 * row_h);
            }
            let r = add_contents(cui, start..end);
            if end < total_rows {
                cui.add_space((total_rows - end) as f32 * row_h);
            }
            r
        })
    }

    pub fn show_viewport<R>(
        self,
        ui: &mut Ui,
        add_contents: impl FnOnce(&mut Ui, Rect) -> R,
    ) -> InnerResponse<R> {
        let id = self
            .id_salt
            .unwrap_or_else(|| ui.make_persistent_id(ui.next_auto_idx));
        ui.next_auto_idx += 1;

        if !self.vertical && self.horizontal {
            // Single-row horizontal scroll wrapper (e.g. menubar / toolbar)
            let avail = ui.available_rect_before_wrap();
            let w = self.max_width.map(|mw| mw.min(avail.width())).unwrap_or(avail.width());
            let row_cap_h = 26.0;
            let view_rect = Rect::from_min_size(avail.min, Vec2::new(w, row_cap_h));
            let clip = ui.clip_rect.intersect(view_rect);

            let (mut offset, prev_content_sz) = ui.memory(|mem| {
                (
                    mem.scroll_offsets.get(&id).copied().unwrap_or(Vec2::ZERO),
                    mem.content_sizes
                        .get(&id)
                        .copied()
                        .unwrap_or(Vec2::new(w, row_cap_h)),
                )
            });
            let max_scroll_x = (prev_content_sz.x - w).max(0.0);
            if max_scroll_x > 1.0 && ui.input(|i| i.pointer.hover_pos.is_some_and(|hp| clip.contains(hp))) {
                let dx = ui.input(|i| {
                    let td = if i.any_touches() && i.pointer.primary_down {
                        i.pointer.delta.x
                    } else {
                        0.0
                    };
                    let wh = if i.smooth_scroll_delta.x != 0.0 {
                        i.smooth_scroll_delta.x
                    } else {
                        i.smooth_scroll_delta.y
                    };
                    wh + td
                });
                offset.x = (offset.x - dx).clamp(0.0, max_scroll_x);
            } else {
                offset.x = offset.x.clamp(0.0, max_scroll_x);
            }

            let content_origin = Pos2::new(avail.min.x - offset.x, avail.min.y);
            let mut child_ui = Ui::new_root(
                ui.ctx.clone(),
                Rect::from_min_size(content_origin, Vec2::new(w.max(1400.0), row_cap_h)),
                clip,
                ui.layer,
                id,
                Layout::horizontal(),
            );
            child_ui.right_cursor_x = content_origin.x + w.max(prev_content_sz.x);
            child_ui.style = ui.style.clone();
            child_ui.enabled = ui.enabled;
            let inner = add_contents(&mut child_ui, Rect::from_min_size(Pos2::ZERO, Vec2::new(w, row_cap_h)));
            let content_w = (child_ui.min_rect.max.x - content_origin.x).max(w);
            let used_h = child_ui.min_rect.height().clamp(22.0, 30.0);
            ui.memory_mut(|mem| {
                mem.scroll_offsets.insert(id, Vec2::new(offset.x.clamp(0.0, (content_w - w).max(0.0)), 0.0));
                mem.content_sizes.insert(id, Vec2::new(content_w, used_h));
            });
            let used = Rect::from_min_size(avail.min, Vec2::new(w, used_h));
            ui.cursor.y = used.max.y + ui.spacing().item_spacing.y;
            ui.min_rect = ui.min_rect.union(used);
            let response = ui.interact(used, id, Sense::hover());
            return InnerResponse { inner, response };
        }

        let avail = ui.available_rect_before_wrap();
        let w = self
            .max_width
            .map(|mw| mw.min(avail.width()))
            .unwrap_or_else(|| avail.width().max(40.0));
        let h = self
            .max_height
            .map(|mh| mh.min(avail.height().max(mh.min(180.0))))
            .unwrap_or_else(|| avail.height().max(60.0));

        let view_rect = Rect::from_min_size(avail.min, Vec2::new(w, h));
        let clip = ui.clip_rect.intersect(view_rect);

        let (mut offset, prev_content_sz) = ui.memory(|mem| {
            (
                mem.scroll_offsets.get(&id).copied().unwrap_or(Vec2::ZERO),
                mem.content_sizes
                    .get(&id)
                    .copied()
                    .unwrap_or(Vec2::new(w, h)),
            )
        });

        let hovered = ui.input(|i| {
            i.pointer
                .hover_pos
                .is_some_and(|hp| clip.contains(hp))
        });
        if hovered {
            let (wheel, touch_drag) = ui.input(|i| {
                let td = if i.any_touches() && i.pointer.primary_down {
                    i.pointer.delta
                } else {
                    Vec2::ZERO
                };
                (i.smooth_scroll_delta, td)
            });
            if wheel.y != 0.0 || touch_drag.y != 0.0 {
                offset.y -= wheel.y + touch_drag.y;
            }
        }
        let max_scroll_y = (prev_content_sz.y - h).max(0.0);
        offset.y = offset.y.clamp(0.0, max_scroll_y);

        let bar_gutter = if !matches!(self.visibility, ScrollBarVisibility::AlwaysHidden)
            && prev_content_sz.y > h + 2.0
        {
            6.0
        } else {
            0.0
        };
        let virtual_vp = Rect::from_min_size(Pos2::new(0.0, offset.y), Vec2::new(w, h));
        let content_origin = Pos2::new(view_rect.min.x, view_rect.min.y - offset.y);
        let mut child_ui = Ui::new_root(
            ui.ctx.clone(),
            Rect::from_min_size(content_origin, Vec2::new((w - bar_gutter).max(40.0), 100_000.0)),
            clip,
            ui.layer,
            id,
            Layout::vertical(),
        );
        child_ui.style = ui.style.clone();
        child_ui.enabled = ui.enabled;
        child_ui.close_menu_flag = ui.close_menu_flag.clone();

        let inner = add_contents(&mut child_ui, virtual_vp);
        let content_h = (child_ui.min_rect.max.y - content_origin.y).max(0.0);
        let clamped_max = (content_h - h).max(0.0);
        offset.y = offset.y.clamp(0.0, clamped_max);

        ui.memory_mut(|mem| {
            mem.scroll_offsets.insert(id, offset);
            mem.content_sizes.insert(id, Vec2::new(w, content_h));
        });

        if !matches!(self.visibility, ScrollBarVisibility::AlwaysHidden) && content_h > h + 2.0 {
            let bar_w = ui.spacing().scroll.bar_width.max(4.0);
            let thumb_h = ((h / content_h) * h).clamp(22.0, h);
            let thumb_y =
                view_rect.min.y + (offset.y / clamped_max.max(1.0)) * (h - thumb_h).max(0.0);
            let thumb = Rect::from_min_size(
                Pos2::new(view_rect.max.x - bar_w - 1.0, thumb_y),
                Vec2::new(bar_w, thumb_h),
            );
            let sp = ui.painter_field.with_clip_rect(clip);
            sp.rect_filled(thumb, 3, Color32::from_rgba_unmultiplied(110, 118, 136, 150));
        }

        let actual_used_h = if self.max_height.is_some() {
            content_h.min(h)
        } else {
            h
        };
        let used = Rect::from_min_size(view_rect.min, Vec2::new(w, actual_used_h));
        ui.cursor.y = used.max.y + ui.spacing().item_spacing.y;
        ui.min_rect = ui.min_rect.union(used);
        let response = ui.interact(used, id, Sense::hover());
        InnerResponse { inner, response }
    }
}

pub struct TopBottomPanel {
    id: Id,
    top: bool,
    exact_height: Option<f32>,
    min_height: f32,
    frame: Option<Frame>,
}

impl TopBottomPanel {
    pub fn top(id_salt: impl std::hash::Hash) -> Self {
        Self {
            id: Id::new(id_salt),
            top: true,
            exact_height: None,
            min_height: 26.0,
            frame: None,
        }
    }
    pub fn bottom(id_salt: impl std::hash::Hash) -> Self {
        Self {
            id: Id::new(id_salt),
            top: false,
            exact_height: None,
            min_height: 28.0,
            frame: None,
        }
    }
    pub fn resizable(self, _b: bool) -> Self {
        self
    }
    pub fn min_height(mut self, h: f32) -> Self {
        self.min_height = h;
        self
    }
    pub fn max_height(self, _h: f32) -> Self {
        self
    }
    pub fn exact_height(mut self, h: f32) -> Self {
        self.exact_height = Some(h);
        self
    }
    pub fn show_separator_line(self, _b: bool) -> Self {
        self
    }
    pub fn frame(mut self, f: Frame) -> Self {
        self.frame = Some(f);
        self
    }

    pub fn show<R>(self, ctx: &Context, add_contents: impl FnOnce(&mut Ui) -> R) -> InnerResponse<R> {
        let screen = ctx.screen_rect();
        let style = ctx.inner.borrow().style.clone();
        let f = self.frame.unwrap_or_else(|| {
            Frame::new()
                .fill(style.visuals.panel_fill)
                .stroke(style.visuals.window_stroke)
                .inner_margin(Margin::symmetric(8, 4))
        });

        let p = Painter::new(ctx.clone(), LayerId::new(Order::Middle, self.id));
        let sh_slot = p.reserve_slot();
        let bg_slot = p.reserve_slot();
        let bd_slot = p.reserve_slot();

        if self.top {
            let y0 = screen.min.y + ctx.inner.borrow().top_inset;
            let inner_min = Pos2::new(screen.min.x + f.inner_margin.leftf(), y0 + f.inner_margin.topf());
            let inner_max = Pos2::new(screen.max.x - f.inner_margin.rightf(), screen.max.y);
            let mut ui = Ui::new_root(
                ctx.clone(),
                Rect::from_min_max(inner_min, inner_max),
                screen,
                Order::Middle,
                self.id,
                Layout::vertical(),
            );
            let inner = add_contents(&mut ui);
            let h = self.exact_height.unwrap_or_else(|| {
                (ui.min_rect.height() + f.inner_margin.topf() + f.inner_margin.bottomf())
                    .max(self.min_height)
            });
            let panel_rect = Rect::from_min_max(
                Pos2::new(screen.min.x, y0),
                Pos2::new(screen.max.x, y0 + h),
            );
            f.paint_into_slots(&p, sh_slot, bg_slot, bd_slot, panel_rect);
            ctx.inner.borrow_mut().top_inset += h;
            let response = ui.interact(panel_rect, self.id, Sense::hover());
            InnerResponse { inner, response }
        } else {
            let h = self.exact_height.unwrap_or(self.min_height.max(30.0));
            let y1 = screen.max.y - ctx.inner.borrow().bottom_inset;
            let y0 = y1 - h;
            let panel_rect = Rect::from_min_max(Pos2::new(screen.min.x, y0), Pos2::new(screen.max.x, y1));
            let inner_rect = Rect::from_min_max(
                Pos2::new(panel_rect.min.x + f.inner_margin.leftf(), panel_rect.min.y + f.inner_margin.topf()),
                Pos2::new(panel_rect.max.x - f.inner_margin.rightf(), panel_rect.max.y - f.inner_margin.bottomf()),
            );
            let mut ui = Ui::new_root(
                ctx.clone(),
                inner_rect,
                panel_rect,
                Order::Middle,
                self.id,
                Layout::horizontal(),
            );
            let inner = add_contents(&mut ui);
            f.paint_into_slots(&p, sh_slot, bg_slot, bd_slot, panel_rect);
            ctx.inner.borrow_mut().bottom_inset += h;
            let response = ui.interact(panel_rect, self.id, Sense::hover());
            InnerResponse { inner, response }
        }
    }
}

pub struct SidePanel {
    id: Id,
    left: bool,
    default_width: f32,
    min_w: f32,
    max_w: f32,
    frame: Option<Frame>,
}

impl SidePanel {
    pub fn left(id_salt: impl std::hash::Hash) -> Self {
        Self {
            id: Id::new(id_salt),
            left: true,
            default_width: 240.0,
            min_w: 160.0,
            max_w: 420.0,
            frame: None,
        }
    }
    pub fn right(id_salt: impl std::hash::Hash) -> Self {
        Self {
            id: Id::new(id_salt),
            left: false,
            default_width: 260.0,
            min_w: 180.0,
            max_w: 440.0,
            frame: None,
        }
    }
    pub fn resizable(self, _b: bool) -> Self {
        self
    }
    pub fn show_separator_line(self, _b: bool) -> Self {
        self
    }
    pub fn default_width(mut self, w: f32) -> Self {
        self.default_width = w;
        self
    }
    pub fn width_range(mut self, r: std::ops::RangeInclusive<f32>) -> Self {
        self.min_w = *r.start();
        self.max_w = *r.end();
        self
    }
    pub fn min_width(mut self, w: f32) -> Self {
        self.min_w = w;
        self
    }
    pub fn max_width(mut self, w: f32) -> Self {
        self.max_w = w;
        self
    }
    pub fn exact_width(mut self, w: f32) -> Self {
        self.default_width = w;
        self.min_w = w;
        self.max_w = w;
        self
    }
    pub fn frame(mut self, f: Frame) -> Self {
        self.frame = Some(f);
        self
    }

    pub fn show<R>(self, ctx: &Context, add_contents: impl FnOnce(&mut Ui) -> R) -> InnerResponse<R> {
        let width = self.default_width.clamp(self.min_w, self.max_w.max(self.min_w));
        let (screen, top, bottom, left, right, style) = {
            let b = ctx.inner.borrow();
            (
                b.screen_rect,
                b.top_inset,
                b.bottom_inset,
                b.left_inset,
                b.right_inset,
                b.style.clone(),
            )
        };
        let y0 = screen.min.y + top;
        let y1 = (screen.max.y - bottom).max(y0 + 20.0);
        let panel_rect = if self.left {
            ctx.inner.borrow_mut().left_inset += width;
            Rect::from_min_max(
                Pos2::new(screen.min.x + left, y0),
                Pos2::new(screen.min.x + left + width, y1),
            )
        } else {
            ctx.inner.borrow_mut().right_inset += width;
            Rect::from_min_max(
                Pos2::new(screen.max.x - right - width, y0),
                Pos2::new(screen.max.x - right, y1),
            )
        };

        let f = self
            .frame
            .unwrap_or_else(|| Frame::new().fill(style.visuals.panel_fill));
        let mut p = Painter::new(ctx.clone(), LayerId::new(Order::Middle, self.id));
        p.set_clip_rect(panel_rect);
        let sh = p.reserve_slot();
        let bg = p.reserve_slot();
        let bd = p.reserve_slot();
        f.paint_into_slots(&p, sh, bg, bd, panel_rect);

        let inner_rect = Rect::from_min_max(
            Pos2::new(
                panel_rect.min.x + f.inner_margin.leftf(),
                panel_rect.min.y + f.inner_margin.topf(),
            ),
            Pos2::new(
                panel_rect.max.x - f.inner_margin.rightf(),
                panel_rect.max.y - f.inner_margin.bottomf(),
            ),
        );
        let mut ui = Ui::new_root(
            ctx.clone(),
            inner_rect,
            panel_rect,
            Order::Middle,
            self.id,
            Layout::vertical(),
        );
        let inner = add_contents(&mut ui);
        let response = ui.interact(panel_rect, self.id, Sense::hover());
        InnerResponse { inner, response }
    }
}

pub struct CentralPanel {
    frame: Option<Frame>,
}

impl Default for CentralPanel {
    fn default() -> Self {
        Self { frame: None }
    }
}

impl CentralPanel {
    pub fn frame(mut self, f: Frame) -> Self {
        self.frame = Some(f);
        self
    }

    pub fn show<R>(self, ctx: &Context, add_contents: impl FnOnce(&mut Ui) -> R) -> InnerResponse<R> {
        let (screen, left, right, top, bottom, style) = {
            let b = ctx.inner.borrow();
            (
                b.screen_rect,
                b.left_inset,
                b.right_inset,
                b.top_inset,
                b.bottom_inset,
                b.style.clone(),
            )
        };
        let panel_rect = Rect::from_min_max(
            Pos2::new(screen.min.x + left, screen.min.y + top),
            Pos2::new(
                (screen.max.x - right).max(screen.min.x + left + 20.0),
                (screen.max.y - bottom).max(screen.min.y + top + 20.0),
            ),
        );
        let id = Id::new("central_panel");
        let f = self
            .frame
            .unwrap_or_else(|| Frame::new().fill(style.visuals.panel_fill));
        let mut p = Painter::new(ctx.clone(), LayerId::new(Order::Background, id));
        p.set_clip_rect(panel_rect);
        let sh = p.reserve_slot();
        let bg = p.reserve_slot();
        let bd = p.reserve_slot();
        f.paint_into_slots(&p, sh, bg, bd, panel_rect);

        let inner_rect = Rect::from_min_max(
            Pos2::new(
                panel_rect.min.x + f.inner_margin.leftf(),
                panel_rect.min.y + f.inner_margin.topf(),
            ),
            Pos2::new(
                panel_rect.max.x - f.inner_margin.rightf(),
                panel_rect.max.y - f.inner_margin.bottomf(),
            ),
        );
        let mut ui = Ui::new_root(
            ctx.clone(),
            inner_rect,
            panel_rect,
            Order::Background,
            id,
            Layout::vertical(),
        );
        let inner = add_contents(&mut ui);
        let response = ui.interact(panel_rect, id, Sense::hover());
        InnerResponse { inner, response }
    }
}

pub struct Window<'a> {
    id: Id,
    title: String,
    title_bar: bool,
    anchor: Option<(Align2, Vec2)>,
    fixed_pos: Option<Pos2>,
    size: Vec2,
    frame: Option<Frame>,
    open: Option<&'a mut bool>,
}

impl<'a> Window<'a> {
    pub fn new(title: impl Into<String>) -> Self {
        let t = title.into();
        Self {
            id: Id::new(&t),
            title: t,
            title_bar: true,
            anchor: None,
            fixed_pos: None,
            size: Vec2::new(420.0, 320.0),
            frame: None,
            open: None,
        }
    }
    pub fn id(mut self, id: Id) -> Self {
        self.id = id;
        self
    }
    pub fn title_bar(mut self, b: bool) -> Self {
        self.title_bar = b;
        self
    }
    pub fn anchor(mut self, align: Align2, offset: impl Into<Vec2>) -> Self {
        self.anchor = Some((align, offset.into()));
        self
    }
    pub fn default_pos(mut self, pos: impl Into<Pos2>) -> Self {
        if self.fixed_pos.is_none() {
            self.fixed_pos = Some(pos.into());
        }
        self
    }
    pub fn fixed_pos(mut self, pos: impl Into<Pos2>) -> Self {
        self.fixed_pos = Some(pos.into());
        self
    }
    pub fn default_size(mut self, size: impl Into<Vec2>) -> Self {
        self.size = size.into();
        self
    }
    pub fn fixed_size(mut self, size: impl Into<Vec2>) -> Self {
        self.size = size.into();
        self
    }
    pub fn min_width(mut self, w: f32) -> Self {
        self.size.x = self.size.x.max(w);
        self
    }
    pub fn max_width(mut self, w: f32) -> Self {
        self.size.x = self.size.x.min(w);
        self
    }
    pub fn collapsible(self, _b: bool) -> Self {
        self
    }
    pub fn resizable(self, _b: bool) -> Self {
        self
    }
    pub fn frame(mut self, f: Frame) -> Self {
        self.frame = Some(f);
        self
    }
    pub fn open(mut self, open: &'a mut bool) -> Self {
        self.open = Some(open);
        self
    }

    pub fn show<R>(mut self, ctx: &Context, add_contents: impl FnOnce(&mut Ui) -> R) -> Option<InnerResponse<R>> {
        if let Some(ref open) = self.open {
            if !**open {
                return None;
            }
        }
        let screen = ctx.screen_rect();
        let style = ctx.inner.borrow().style.clone();
        let f = self.frame.unwrap_or_else(|| {
            Frame::new()
                .fill(style.visuals.window_fill)
                .stroke(style.visuals.window_stroke)
                .corner_radius(8)
                .shadow(Shadow {
                    offset: [0, 8],
                    blur: 24,
                    spread: 1,
                    color: Color32::from_black_alpha(52),
                })
                .inner_margin(Margin::same(10))
        });

        let title_h = if self.title_bar { 28.0 } else { 0.0 };
        let initial_pos = if let Some(fp) = self.fixed_pos {
            fp
        } else if let Some((al, off)) = self.anchor {
            let x = match al.horiz {
                Align::Min => screen.min.x + off.x,
                Align::Center => screen.center().x - self.size.x * 0.5 + off.x,
                Align::Max => screen.max.x - self.size.x + off.x,
            };
            let y = match al.vert {
                Align::Min => screen.min.y + off.y,
                Align::Center => screen.center().y - self.size.y * 0.5 + off.y,
                Align::Max => screen.max.y - self.size.y + off.y,
            };
            Pos2::new(x.max(4.0), y.max(4.0))
        } else {
            Pos2::new(
                (screen.center().x - self.size.x * 0.5).max(8.0),
                (screen.center().y - self.size.y * 0.5).max(8.0),
            )
        };

        let mut p = Painter::new(ctx.clone(), LayerId::new(Order::Foreground, self.id));
        p.set_clip_rect(screen);
        let sh_slot = p.reserve_slot();
        let bg_slot = p.reserve_slot();
        let bd_slot = p.reserve_slot();

        let body_min = Pos2::new(
            initial_pos.x + f.inner_margin.leftf(),
            initial_pos.y + title_h + f.inner_margin.topf(),
        );
        let body_max = Pos2::new(
            initial_pos.x + self.size.x - f.inner_margin.rightf(),
            initial_pos.y + self.size.y - f.inner_margin.bottomf(),
        );

        let mut ui = Ui::new_root(
            ctx.clone(),
            Rect::from_min_max(
                body_min,
                Pos2::new(body_max.x.max(body_min.x), body_max.y.max(body_min.y)),
            ),
            screen,
            Order::Foreground,
            self.id,
            Layout::vertical(),
        );
        let inner = add_contents(&mut ui);

        let actual_w = (ui.min_rect.max.x - initial_pos.x + f.inner_margin.rightf()).max(self.size.x);
        let actual_h = (ui.min_rect.max.y - initial_pos.y + f.inner_margin.bottomf()).max(self.size.y);
        let win_rect = Rect::from_min_size(initial_pos, Vec2::new(actual_w, actual_h));

        f.paint_into_slots(&p, sh_slot, bg_slot, bd_slot, win_rect);
        ctx.inner.borrow_mut().foreground_active_rects.push(win_rect);

        if self.title_bar {
            let tbar = Rect::from_min_max(
                win_rect.min,
                Pos2::new(win_rect.max.x, win_rect.min.y + title_h),
            );
            p.line_segment(
                [tbar.left_bottom(), tbar.right_bottom()],
                Stroke::new(1.0, style.visuals.window_stroke.color),
            );
            p.text_styled(
                Pos2::new(tbar.min.x + 10.0, tbar.center().y),
                Align2::LEFT_CENTER,
                self.title,
                FontId::proportional(12.5),
                style.visuals.text_color(),
                true,
            );
            if let Some(open_ref) = &mut self.open {
                let close_r = Rect::from_center_size(
                    Pos2::new(tbar.max.x - 14.0, tbar.center().y),
                    Vec2::splat(18.0),
                );
                let (clicked_close, hov_close) = ctx.input(|i| {
                    let h = i.pointer.hover_pos.is_some_and(|hp| close_r.contains(hp));
                    let c = h && i.pointer.primary_released;
                    (c, h)
                });
                if hov_close {
                    ctx.set_cursor_icon(CursorIcon::PointingHand);
                    p.circle_filled(close_r.center(), 8.0, Color32::from_rgb(239, 68, 68));
                }
                let xcol = if hov_close {
                    Color32::WHITE
                } else {
                    style.visuals.text_color()
                };
                let c = close_r.center();
                p.line_segment(
                    [Pos2::new(c.x - 3.5, c.y - 3.5), Pos2::new(c.x + 3.5, c.y + 3.5)],
                    Stroke::new(1.5, xcol),
                );
                p.line_segment(
                    [Pos2::new(c.x + 3.5, c.y - 3.5), Pos2::new(c.x - 3.5, c.y + 3.5)],
                    Stroke::new(1.5, xcol),
                );
                if clicked_close {
                    **open_ref = false;
                }
            }
        }

        let response = Response {
            rect: win_rect,
            id: self.id,
            clicked: false,
            secondary_clicked: false,
            double_clicked: false,
            hovered: ctx.input(|i| i.pointer.hover_pos.is_some_and(|hp| win_rect.contains(hp))),
            drag_started: false,
            dragged: false,
            drag_stopped: false,
            drag_delta: Vec2::ZERO,
            changed: false,
            has_focus: false,
            lost_focus: false,
            ctx: ctx.clone(),
        };
        Some(InnerResponse { inner, response })
    }
}

pub struct Area {
    id_salt: Id,
    order: Order,
    fixed_pos: Option<Pos2>,
    anchor: Option<(Align2, Vec2)>,
}

impl Area {
    pub fn new(id_salt: impl std::hash::Hash) -> Self {
        Self {
            id_salt: Id::new(id_salt),
            order: Order::Foreground,
            fixed_pos: None,
            anchor: None,
        }
    }
    pub fn order(mut self, order: Order) -> Self {
        self.order = order;
        self
    }
    pub fn fixed_pos(mut self, pos: impl Into<Pos2>) -> Self {
        self.fixed_pos = Some(pos.into());
        self
    }
    pub fn default_pos(mut self, pos: impl Into<Pos2>) -> Self {
        if self.fixed_pos.is_none() {
            self.fixed_pos = Some(pos.into());
        }
        self
    }
    pub fn anchor(mut self, align: Align2, offset: impl Into<Vec2>) -> Self {
        self.anchor = Some((align, offset.into()));
        self
    }
    pub fn interactable(self, _interactable: bool) -> Self {
        self
    }

    pub fn show<R>(self, ctx: &Context, add_contents: impl FnOnce(&mut Ui) -> R) -> InnerResponse<R> {
        let screen = ctx.screen_rect();
        let pos = if let Some(fp) = self.fixed_pos {
            fp
        } else if let Some((al, off)) = self.anchor {
            let x = match al.horiz {
                Align::Min => screen.min.x + off.x,
                Align::Center => screen.center().x - 160.0 + off.x,
                Align::Max => screen.max.x - 320.0 + off.x,
            };
            let y = match al.vert {
                Align::Min => screen.min.y + off.y,
                Align::Center => screen.center().y - 120.0 + off.y,
                Align::Max => screen.max.y - 240.0 + off.y,
            };
            Pos2::new(x.max(4.0), y.max(4.0))
        } else {
            Pos2::new(40.0, 40.0)
        };
        let rect = Rect::from_min_max(pos, screen.max);
        let mut ui = Ui::new_root(
            ctx.clone(),
            rect,
            screen,
            self.order,
            self.id_salt,
            Layout::vertical(),
        );
        let inner = add_contents(&mut ui);
        let used = ui.min_rect;
        if matches!(self.order, Order::Foreground | Order::Tooltip) && used.width() > 0.0 {
            ctx.inner.borrow_mut().foreground_active_rects.push(used);
        }
        let response = Response {
            rect: used,
            id: self.id_salt,
            clicked: false,
            secondary_clicked: false,
            double_clicked: false,
            hovered: ctx.input(|i| i.pointer.hover_pos.is_some_and(|hp| used.contains(hp))),
            drag_started: false,
            dragged: false,
            drag_stopped: false,
            drag_delta: Vec2::ZERO,
            changed: false,
            has_focus: false,
            lost_focus: false,
            ctx: ctx.clone(),
        };
        InnerResponse { inner, response }
    }
}

pub fn popup_below_widget<R>(
    ui: &Ui,
    popup_id: Id,
    widget_response: &Response,
    close_behavior: PopupCloseBehavior,
    add_contents: impl FnOnce(&mut Ui) -> R,
) -> Option<R> {
    if !ui.memory(|mem| mem.is_popup_open(popup_id)) {
        return None;
    }
    let pos = Pos2::new(widget_response.rect.min.x, widget_response.rect.max.y + 3.0);
    let out = render_popup_panel(&ui.ctx, popup_id, pos, 160.0, |pui| {
        let r = add_contents(pui);
        if matches!(close_behavior, PopupCloseBehavior::CloseOnClick)
            && pui.ctx.inner.borrow().input.pointer.primary_released
            && !pui.ctx.inner.borrow().memory.popup_opened_this_frame
        {
            pui.close_menu();
        }
        r
    });
    Some(out)
}

#[derive(Clone, Default, Debug)]
pub struct ViewportBuilder {
    pub inner_size: Option<Vec2>,
    pub min_inner_size: Option<Vec2>,
    pub title: Option<String>,
}

impl ViewportBuilder {
    pub fn with_inner_size(mut self, size: impl Into<Vec2>) -> Self {
        self.inner_size = Some(size.into());
        self
    }
    pub fn with_min_inner_size(mut self, size: impl Into<Vec2>) -> Self {
        self.min_inner_size = Some(size.into());
        self
    }
    pub fn with_title(mut self, title: impl Into<String>) -> Self {
        self.title = Some(title.into());
        self
    }
}

pub mod eframe {
    use super::*;

    #[derive(Clone)]
    pub struct CreationContext<'a> {
        pub egui_ctx: Context,
        pub _marker: std::marker::PhantomData<&'a ()>,
    }

    impl<'a> CreationContext<'a> {
        pub fn new(egui_ctx: Context) -> Self {
            Self {
                egui_ctx,
                _marker: std::marker::PhantomData,
            }
        }
    }

    #[derive(Clone, Default)]
    pub struct Frame {}

    #[derive(Clone, Default)]
    pub struct NativeOptions {
        pub viewport: ViewportBuilder,
    }

    #[derive(Clone, Default)]
    pub struct WebOptions {}

    pub trait App {
        fn update(&mut self, ctx: &Context, frame: &mut Frame);
        fn clear_color(&self, _visuals: &Visuals) -> [f32; 4] {
            [0.9, 0.9, 0.9, 1.0]
        }
    }
}
