pub mod app;
pub mod canvas;
pub mod collab;
pub mod inventory;
pub mod panels;
pub mod platform;
pub mod theme;
pub mod wasm_host;

pub use egui::eframe;

use app::BohatDrawApp;
use egui::eframe::App as _;
use std::cell::RefCell;

struct WasmStudioRuntime {
    ctx: egui::Context,
    frame: egui::eframe::Frame,
    app: BohatDrawApp,
    next_input: egui::InputState,
    held_keys: std::collections::HashSet<egui::Key>,
    last_draw_bytes: Vec<u8>,
    last_clear_rgba: u32,
}

impl WasmStudioRuntime {
    fn new(width: f32, height: f32) -> Self {
        let ctx = egui::Context::new();
        let cc = egui::eframe::CreationContext::new(ctx.clone());
        let mut app = BohatDrawApp::new(&cc);
        app.bridge.viewport.screen_width = width.max(320.0);
        app.bridge.viewport.screen_height = height.max(240.0);
        Self {
            ctx,
            frame: egui::eframe::Frame::default(),
            app,
            next_input: egui::InputState::default(),
            held_keys: std::collections::HashSet::new(),
            last_draw_bytes: Vec::with_capacity(64 * 1024),
            last_clear_rgba: 0x9A9AA0FF,
        }
    }
}

thread_local! {
    static STUDIO_RT: RefCell<Option<WasmStudioRuntime>> = const { RefCell::new(None) };
}

fn map_key_code(code: u32) -> Option<egui::Key> {
    use egui::Key;
    match code {
        8 => Some(Key::Backspace),
        9 => Some(Key::Tab),
        13 => Some(Key::Enter),
        27 => Some(Key::Escape),
        32 => Some(Key::Space),
        37 => Some(Key::ArrowLeft),
        38 => Some(Key::ArrowUp),
        39 => Some(Key::ArrowRight),
        40 => Some(Key::ArrowDown),
        46 => Some(Key::Delete),
        48 => Some(Key::Num0),
        49 => Some(Key::Num1),
        50 => Some(Key::Num2),
        51 => Some(Key::Num3),
        52 => Some(Key::Num4),
        53 => Some(Key::Num5),
        54 => Some(Key::Num6),
        55 => Some(Key::Num7),
        56 => Some(Key::Num8),
        57 => Some(Key::Num9),
        65 => Some(Key::A),
        66 => Some(Key::B),
        67 => Some(Key::C),
        68 => Some(Key::D),
        69 => Some(Key::E),
        70 => Some(Key::F),
        71 => Some(Key::G),
        72 => Some(Key::H),
        73 => Some(Key::I),
        74 => Some(Key::J),
        75 => Some(Key::K),
        76 => Some(Key::L),
        77 => Some(Key::M),
        78 => Some(Key::N),
        79 => Some(Key::O),
        80 => Some(Key::P),
        81 => Some(Key::Q),
        82 => Some(Key::R),
        83 => Some(Key::S),
        84 => Some(Key::T),
        85 => Some(Key::U),
        86 => Some(Key::V),
        87 => Some(Key::W),
        88 => Some(Key::X),
        89 => Some(Key::Y),
        90 => Some(Key::Z),
        187 | 61 | 107 => Some(Key::Plus),
        189 | 173 | 109 => Some(Key::Minus),
        191 => Some(Key::Questionmark),
        _ => None,
    }
}

fn decode_mods(bits: u32) -> egui::Modifiers {
    egui::Modifiers {
        shift: (bits & 1) != 0,
        ctrl: (bits & 2) != 0,
        alt: (bits & 4) != 0,
        mac_cmd: (bits & 8) != 0,
        command: (bits & 10) != 0,
    }
}

#[no_mangle]
pub extern "C" fn bohat_wasm_alloc(size: usize) -> *mut u8 {
    let mut buf = Vec::<u8>::with_capacity(size.max(1));
    let ptr = buf.as_mut_ptr();
    std::mem::forget(buf);
    ptr
}

#[no_mangle]
pub unsafe extern "C" fn bohat_wasm_dealloc(ptr: *mut u8, cap: usize) {
    if !ptr.is_null() && cap > 0 {
        drop(Vec::from_raw_parts(ptr, 0, cap));
    }
}

#[no_mangle]
pub extern "C" fn bohat_wasm_init(width: f32, height: f32) {
    STUDIO_RT.with(|cell| {
        *cell.borrow_mut() = Some(WasmStudioRuntime::new(width, height));
    });
}

#[no_mangle]
pub extern "C" fn bohat_wasm_frame(width: f32, height: f32, time_sec: f64, dt_sec: f32) -> *const u8 {
    STUDIO_RT.with(|cell| {
        let mut guard = cell.borrow_mut();
        let rt = guard.get_or_insert_with(|| WasmStudioRuntime::new(width, height));

        let mut input = std::mem::take(&mut rt.next_input);
        input.time = time_sec;
        input.stable_dt = dt_sec.clamp(0.001, 0.1);
        input.held_keys = rt.held_keys.clone();

        // Carry persistent pointer coordinates & button down state into next frame
        rt.next_input.pointer.hover_pos = input.pointer.hover_pos;
        rt.next_input.pointer.interact_pos = input.pointer.interact_pos;
        rt.next_input.pointer.press_origin = if input.pointer.any_down {
            input.pointer.press_origin
        } else {
            None
        };
        rt.next_input.pointer.primary_down = input.pointer.primary_down;
        rt.next_input.pointer.secondary_down = input.pointer.secondary_down;
        rt.next_input.pointer.middle_down = input.pointer.middle_down;
        rt.next_input.pointer.any_down = input.pointer.any_down;
        rt.next_input.modifiers = input.modifiers;
        rt.next_input.active_touches = input.active_touches;

        let screen = egui::Rect::from_min_size(
            egui::Pos2::ZERO,
            egui::Vec2::new(width.max(1.0), height.max(1.0)),
        );
        rt.ctx.begin_frame(screen, input);
        rt.app.update(&rt.ctx, &mut rt.frame);

        let cc = rt.app.clear_color(&rt.ctx.style().visuals);
        let r = (cc[0].clamp(0.0, 1.0) * 255.0) as u32;
        let g = (cc[1].clamp(0.0, 1.0) * 255.0) as u32;
        let b = (cc[2].clamp(0.0, 1.0) * 255.0) as u32;
        let a = (cc[3].clamp(0.0, 1.0) * 255.0) as u32;
        rt.last_clear_rgba = (r << 24) | (g << 16) | (b << 8) | a;

        #[cfg(target_arch = "wasm32")]
        {
            for (tex_id, tw, th, rgba) in rt.ctx.take_dirty_textures() {
                unsafe {
                    wasm_host::bohat_js_upload_texture(
                        tex_id as u32,
                        tw as u32,
                        th as u32,
                        rgba.as_ptr(),
                        rgba.len(),
                    );
                }
            }
            if let Some(copied) = rt.ctx.take_copied_text() {
                wasm_host::js_copy_text(&copied);
            }
        }

        rt.last_draw_bytes = rt.ctx.end_frame();
        rt.last_draw_bytes.as_ptr()
    })
}

#[no_mangle]
pub extern "C" fn bohat_wasm_frame_len() -> usize {
    STUDIO_RT.with(|cell| {
        cell.borrow()
            .as_ref()
            .map(|rt| rt.last_draw_bytes.len())
            .unwrap_or(0)
    })
}

#[no_mangle]
pub extern "C" fn bohat_wasm_clear_rgba() -> u32 {
    STUDIO_RT.with(|cell| {
        cell.borrow()
            .as_ref()
            .map(|rt| rt.last_clear_rgba)
            .unwrap_or(0x9A9AA0FF)
    })
}

#[no_mangle]
pub extern "C" fn bohat_wasm_cursor_icon() -> u32 {
    STUDIO_RT.with(|cell| {
        let Some(rt) = cell.borrow().as_ref().map(|r| r.ctx.cursor_icon()) else {
            return 0;
        };
        match rt {
            egui::CursorIcon::Default => 0,
            egui::CursorIcon::PointingHand => 1,
            egui::CursorIcon::Grab => 2,
            egui::CursorIcon::Grabbing => 3,
            egui::CursorIcon::Crosshair => 4,
            egui::CursorIcon::Text => 5,
            egui::CursorIcon::ResizeHorizontal => 6,
            egui::CursorIcon::ResizeVertical => 7,
            egui::CursorIcon::ResizeNwSe => 8,
            egui::CursorIcon::ResizeNeSw => 9,
            egui::CursorIcon::Move => 10,
            egui::CursorIcon::None => 11,
            egui::CursorIcon::NotAllowed => 0,
        }
    })
}

#[no_mangle]
pub extern "C" fn bohat_wasm_needs_repaint() -> u32 {
    STUDIO_RT.with(|cell| {
        cell.borrow()
            .as_ref()
            .map(|rt| {
                u32::from(rt.ctx.has_requested_repaint() || rt.app.has_live_animations())
            })
            .unwrap_or(0)
    })
}

#[no_mangle]
pub extern "C" fn bohat_wasm_wants_keyboard() -> u32 {
    STUDIO_RT.with(|cell| {
        cell.borrow()
            .as_ref()
            .map(|rt| u32::from(rt.ctx.wants_keyboard_input()))
            .unwrap_or(0)
    })
}

#[no_mangle]
pub extern "C" fn bohat_wasm_on_pointer_move(x: f32, y: f32, buttons: u32, mods: u32) {
    STUDIO_RT.with(|cell| {
        if let Some(rt) = cell.borrow_mut().as_mut() {
            let pos = egui::Pos2::new(x, y);
            if let Some(prev) = rt.next_input.pointer.interact_pos {
                let d = pos - prev;
                rt.next_input.pointer.delta = rt.next_input.pointer.delta + d;
                rt.next_input.pointer.velocity = d * 60.0;
            }
            rt.next_input.pointer.hover_pos = Some(pos);
            rt.next_input.pointer.interact_pos = Some(pos);
            rt.next_input.pointer.primary_down = (buttons & 1) != 0;
            rt.next_input.pointer.secondary_down = (buttons & 2) != 0;
            rt.next_input.pointer.middle_down = (buttons & 4) != 0;
            rt.next_input.pointer.any_down = buttons != 0;
            rt.next_input.modifiers = decode_mods(mods);
        }
    });
}

#[no_mangle]
pub extern "C" fn bohat_wasm_on_pointer_button(
    x: f32,
    y: f32,
    button: u32,
    pressed: u32,
    double_click: u32,
    mods: u32,
) {
    STUDIO_RT.with(|cell| {
        if let Some(rt) = cell.borrow_mut().as_mut() {
            let pos = egui::Pos2::new(x, y);
            rt.next_input.pointer.hover_pos = Some(pos);
            rt.next_input.pointer.interact_pos = Some(pos);
            rt.next_input.modifiers = decode_mods(mods);
            let is_down = pressed != 0;
            match button {
                0 => {
                    rt.next_input.pointer.primary_down = is_down;
                    if is_down {
                        rt.next_input.pointer.primary_pressed = true;
                        rt.next_input.pointer.press_origin = Some(pos);
                        if double_click != 0 {
                            rt.next_input.pointer.button_double_clicked = true;
                        }
                    } else {
                        rt.next_input.pointer.primary_released = true;
                        rt.next_input.pointer.any_released = true;
                    }
                }
                2 => {
                    rt.next_input.pointer.secondary_down = is_down;
                    if !is_down {
                        rt.next_input.pointer.secondary_clicked = true;
                        rt.next_input.pointer.any_released = true;
                    }
                }
                1 => {
                    rt.next_input.pointer.middle_down = is_down;
                    if is_down {
                        rt.next_input.pointer.press_origin = Some(pos);
                    } else {
                        rt.next_input.pointer.any_released = true;
                    }
                }
                _ => {}
            }
            rt.next_input.pointer.any_down = rt.next_input.pointer.primary_down
                || rt.next_input.pointer.secondary_down
                || rt.next_input.pointer.middle_down;
        }
    });
}

#[no_mangle]
pub extern "C" fn bohat_wasm_on_wheel(dx: f32, dy: f32, pinch_zoom: f32, mods: u32) {
    STUDIO_RT.with(|cell| {
        if let Some(rt) = cell.borrow_mut().as_mut() {
            rt.next_input.modifiers = decode_mods(mods);
            rt.next_input.smooth_scroll_delta =
                rt.next_input.smooth_scroll_delta + egui::Vec2::new(dx, dy);
            rt.next_input.raw_scroll_delta =
                rt.next_input.raw_scroll_delta + egui::Vec2::new(dx, dy);
            if pinch_zoom != 1.0 && pinch_zoom > 0.0 {
                let cur = if rt.next_input.zoom_delta_val == 0.0 {
                    1.0
                } else {
                    rt.next_input.zoom_delta_val
                };
                rt.next_input.zoom_delta_val = cur * pinch_zoom;
            }
        }
    });
}

#[no_mangle]
pub extern "C" fn bohat_wasm_on_touch_gesture(
    active_touches: u32,
    zoom_delta: f32,
    pan_dx: f32,
    pan_dy: f32,
) {
    STUDIO_RT.with(|cell| {
        if let Some(rt) = cell.borrow_mut().as_mut() {
            rt.next_input.active_touches = active_touches as usize;
            if active_touches >= 2 {
                let prev = rt
                    .next_input
                    .multi_touch_info
                    .unwrap_or(egui::MultiTouchInfo {
                        zoom_delta: 1.0,
                        translation_delta: egui::Vec2::ZERO,
                        center_pos: rt.next_input.pointer.interact_pos.unwrap_or(egui::Pos2::ZERO),
                    });
                rt.next_input.multi_touch_info = Some(egui::MultiTouchInfo {
                    zoom_delta: prev.zoom_delta * if zoom_delta > 0.0 { zoom_delta } else { 1.0 },
                    translation_delta: prev.translation_delta + egui::Vec2::new(pan_dx, pan_dy),
                    center_pos: rt.next_input.pointer.interact_pos.unwrap_or(prev.center_pos),
                });
            }
        }
    });
}

#[no_mangle]
pub extern "C" fn bohat_wasm_on_key(key_code: u32, pressed: u32, mods: u32) {
    let Some(key) = map_key_code(key_code) else {
        return;
    };
    STUDIO_RT.with(|cell| {
        if let Some(rt) = cell.borrow_mut().as_mut() {
            let m = decode_mods(mods);
            rt.next_input.modifiers = m;
            if pressed != 0 {
                rt.held_keys.insert(key);
            } else {
                rt.held_keys.remove(&key);
            }
            rt.next_input.events.push(egui::Event::Key {
                key,
                pressed: pressed != 0,
                modifiers: m,
            });
        }
    });
}

#[no_mangle]
pub unsafe extern "C" fn bohat_wasm_on_text(ptr: *const u8, len: usize) {
    if ptr.is_null() || len == 0 {
        return;
    }
    let slice = std::slice::from_raw_parts(ptr, len);
    let Ok(s) = std::str::from_utf8(slice) else {
        return;
    };
    let clean: String = s.chars().filter(|c| !c.is_control()).collect();
    if clean.is_empty() {
        return;
    }
    STUDIO_RT.with(|cell| {
        if let Some(rt) = cell.borrow_mut().as_mut() {
            rt.next_input.events.push(egui::Event::Text(clean));
        }
    });
}

#[no_mangle]
pub unsafe extern "C" fn bohat_wasm_on_clipboard_action(kind: u32, ptr: *const u8, len: usize) {
    STUDIO_RT.with(|cell| {
        if let Some(rt) = cell.borrow_mut().as_mut() {
            match kind {
                0 => rt.next_input.events.push(egui::Event::Copy),
                1 => rt.next_input.events.push(egui::Event::Cut),
                2 => {
                    if !ptr.is_null() && len > 0 {
                        let slice = std::slice::from_raw_parts(ptr, len);
                        if let Ok(s) = std::str::from_utf8(slice) {
                            rt.next_input.events.push(egui::Event::Paste(s.to_string()));
                        }
                    }
                }
                _ => {}
            }
        }
    });
}

#[no_mangle]
pub unsafe extern "C" fn bohat_wasm_on_http_done(
    req_id: u32,
    status: u32,
    ptr: *const u8,
    len: usize,
) {
    let text = if ptr.is_null() || len == 0 {
        String::new()
    } else {
        String::from_utf8_lossy(std::slice::from_raw_parts(ptr, len)).into_owned()
    };
    wasm_host::deliver_http_done(req_id, status, text, inventory::format_http_error);
}

#[no_mangle]
pub unsafe extern "C" fn bohat_wasm_on_ws_event(
    ws_id: u32,
    kind: u32,
    ptr: *const u8,
    len: usize,
) {
    let ev = match kind {
        1 => wasm_host::HostWsEvent::Opened,
        2 => {
            let txt = if ptr.is_null() || len == 0 {
                String::new()
            } else {
                String::from_utf8_lossy(std::slice::from_raw_parts(ptr, len)).into_owned()
            };
            wasm_host::HostWsEvent::Text(txt)
        }
        _ => wasm_host::HostWsEvent::Closed,
    };
    wasm_host::deliver_ws_event(ws_id, ev);
}

#[no_mangle]
pub unsafe extern "C" fn bohat_wasm_on_file_picked(
    kind: u32,
    target_lo: u32,
    target_hi: u32,
    name_ptr: *const u8,
    name_len: usize,
    data_ptr: *const u8,
    data_len: usize,
) {
    let name = if name_ptr.is_null() || name_len == 0 {
        "file".to_string()
    } else {
        String::from_utf8_lossy(std::slice::from_raw_parts(name_ptr, name_len)).into_owned()
    };
    let bytes = if data_ptr.is_null() || data_len == 0 {
        Vec::new()
    } else {
        std::slice::from_raw_parts(data_ptr, data_len).to_vec()
    };
    let target = if (target_hi & 0x8000_0000) != 0 {
        let hi = (target_hi & 0x7fff_ffff) as u64;
        Some((hi << 32) | (target_lo as u64))
    } else {
        None
    };
    wasm_host::deliver_picked_file(kind, target, name, bytes);
}
