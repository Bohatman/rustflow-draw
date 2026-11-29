use std::collections::BTreeMap;

use bohat_draw_wasm::{
    bohat_wasm_clear_rgba, bohat_wasm_cursor_icon, bohat_wasm_frame, bohat_wasm_frame_len,
    bohat_wasm_init, bohat_wasm_needs_repaint, bohat_wasm_on_key, bohat_wasm_on_pointer_button,
    bohat_wasm_on_pointer_move, bohat_wasm_on_wheel, bohat_wasm_wants_keyboard,
};

#[derive(Debug, Default)]
struct ParsedDrawStats {
    total_bytes: usize,
    total_cmds: usize,
    opcode_counts: BTreeMap<u8, usize>,
    text_labels: Vec<String>,
}

fn read_u32_le(buf: &[u8], off: &mut usize) -> u32 {
    let end = *off + 4;
    assert!(end <= buf.len(), "truncated u32 at offset {} (len={})", *off, buf.len());
    let val = u32::from_le_bytes([buf[*off], buf[*off + 1], buf[*off + 2], buf[*off + 3]]);
    *off = end;
    val
}

fn read_f32_le(buf: &[u8], off: &mut usize) -> f32 {
    let end = *off + 4;
    assert!(end <= buf.len(), "truncated f32 at offset {} (len={})", *off, buf.len());
    let val = f32::from_le_bytes([buf[*off], buf[*off + 1], buf[*off + 2], buf[*off + 3]]);
    *off = end;
    val
}

fn skip_bytes(buf: &[u8], off: &mut usize, n: usize, label: &str) {
    let end = *off + n;
    assert!(
        end <= buf.len(),
        "truncated {} ({} bytes) at offset {} (len={})",
        label,
        n,
        *off,
        buf.len()
    );
    *off = end;
}

/// Validates 100% byte-for-byte framing against `crates/sui/src/painter.rs` & `apps/studio/index.html`.
fn verify_binary_draw_buffer(buf: &[u8]) -> ParsedDrawStats {
    let mut stats = ParsedDrawStats {
        total_bytes: buf.len(),
        ..Default::default()
    };
    let mut off = 0usize;

    while off < buf.len() {
        let op = buf[off];
        off += 1;
        stats.total_cmds += 1;
        *stats.opcode_counts.entry(op).or_insert(0) += 1;

        match op {
            1 => {
                // SetClip: 4x f32
                for _ in 0..4 {
                    let v = read_f32_le(buf, &mut off);
                    assert!(v.is_finite(), "non-finite SetClip coord");
                }
            }
            2 => {
                // RectFilled: 5x f32 + 4x u8 RGBA
                for _ in 0..5 {
                    let _ = read_f32_le(buf, &mut off);
                }
                skip_bytes(buf, &mut off, 4, "RectFilled RGBA");
            }
            3 => {
                // RectStroke: 6x f32 + 4x u8 RGBA
                for _ in 0..6 {
                    let _ = read_f32_le(buf, &mut off);
                }
                skip_bytes(buf, &mut off, 4, "RectStroke RGBA");
            }
            4 => {
                // CircleFilled: 3x f32 + 4x u8 RGBA
                for _ in 0..3 {
                    let _ = read_f32_le(buf, &mut off);
                }
                skip_bytes(buf, &mut off, 4, "CircleFilled RGBA");
            }
            5 => {
                // CircleStroke: 4x f32 + 4x u8 RGBA
                for _ in 0..4 {
                    let _ = read_f32_le(buf, &mut off);
                }
                skip_bytes(buf, &mut off, 4, "CircleStroke RGBA");
            }
            6 => {
                // LineSegment: 5x f32 + 4x u8 RGBA
                for _ in 0..5 {
                    let _ = read_f32_le(buf, &mut off);
                }
                skip_bytes(buf, &mut off, 4, "LineSegment RGBA");
            }
            7 => {
                // Path: closed(u8) + count(u32) + count*(f32,f32) + fill(4) + sw(f32) + stroke(4)
                skip_bytes(buf, &mut off, 1, "Path closed");
                let count = read_u32_le(buf, &mut off) as usize;
                assert!(count >= 2, "Path with < 2 points emitted");
                skip_bytes(buf, &mut off, count * 8, "Path points");
                skip_bytes(buf, &mut off, 4, "Path fill");
                let _ = read_f32_le(buf, &mut off);
                skip_bytes(buf, &mut off, 4, "Path stroke");
            }
            8 => {
                // Mesh: tex_id(u32) + v_len(u32) + v_len*20 + i_len(u32) + i_len*4
                let _tex_id = read_u32_le(buf, &mut off);
                let v_len = read_u32_le(buf, &mut off) as usize;
                assert!(v_len > 0, "Mesh with 0 vertices");
                skip_bytes(buf, &mut off, v_len * 20, "Mesh vertices");
                let i_len = read_u32_le(buf, &mut off) as usize;
                assert!(i_len >= 3, "Mesh with < 3 indices");
                for _ in 0..i_len {
                    let idx = read_u32_le(buf, &mut off) as usize;
                    assert!(idx < v_len, "Mesh index {} >= v_len {}", idx, v_len);
                }
            }
            9 => {
                // Text: 4x f32 + flags(u8) + rgba(4) + t_len(u32) + utf8 bytes
                for _ in 0..4 {
                    let _ = read_f32_le(buf, &mut off);
                }
                skip_bytes(buf, &mut off, 5, "Text flags + RGBA");
                let t_len = read_u32_le(buf, &mut off) as usize;
                assert!(
                    off + t_len <= buf.len(),
                    "truncated Text payload ({} bytes) at offset {} (len={})",
                    t_len,
                    off,
                    buf.len()
                );
                let s = std::str::from_utf8(&buf[off..off + t_len])
                    .expect("Text command contains invalid UTF-8");
                stats.text_labels.push(s.to_string());
                off += t_len;
            }
            10 => {
                // Image: tex_id(u32) + 8x f32 + tint(4)
                let _tex_id = read_u32_le(buf, &mut off);
                for _ in 0..8 {
                    let _ = read_f32_le(buf, &mut off);
                }
                skip_bytes(buf, &mut off, 4, "Image tint RGBA");
            }
            other => panic!("Unknown binary draw opcode {} at offset {}", other, off - 1),
        }
    }

    assert_eq!(off, buf.len(), "Draw buffer ended at {} instead of {}", off, buf.len());
    stats
}

fn run_frame_and_verify(w: f32, h: f32, t: f64) -> ParsedDrawStats {
    let ptr = bohat_wasm_frame(w, h, t, 0.016);
    let len = bohat_wasm_frame_len();
    assert!(!ptr.is_null(), "bohat_wasm_frame returned null ptr");
    assert!(len > 500, "expected draw buffer > 500 bytes, got {}", len);
    let bytes = unsafe { std::slice::from_raw_parts(ptr, len) };
    verify_binary_draw_buffer(bytes)
}

#[test]
fn studio_headless_c_abi_draw_buffer_and_interactions() {
    bohat_wasm_init(1280.0, 800.0);

    // Frame 1: Initial desktop render (1280x800)
    let f1 = run_frame_and_verify(1280.0, 800.0, 0.016);
    assert!(f1.total_bytes > 500);
    assert!(f1.opcode_counts.contains_key(&1), "expected SetClip (op 1)");
    assert!(f1.opcode_counts.contains_key(&2), "expected RectFilled (op 2)");
    assert!(f1.opcode_counts.contains_key(&9), "expected Text (op 9)");
    eprintln!(
        "Frame 1 (1280x800): {} bytes, {} cmds, opcodes={:?}",
        f1.total_bytes, f1.total_cmds, f1.opcode_counts
    );
    assert!(
        f1.text_labels.iter().any(|s| s.contains("File"))
            && f1.text_labels.iter().any(|s| s.contains("Edit"))
            && f1.text_labels.iter().any(|s| s.contains("View")),
        "expected top menubar File/Edit/View labels in frame 1 text commands, got {:?}",
        &f1.text_labels[..f1.text_labels.len().min(20)]
    );

    let _ = bohat_wasm_clear_rgba();
    let _ = bohat_wasm_cursor_icon();
    let _ = bohat_wasm_needs_repaint();
    let _ = bohat_wasm_wants_keyboard();

    let mut t = 0.032;

    // Click top menubar items (File, Edit, View) around y=16
    for x in [52.0f32, 95.0, 138.0] {
        bohat_wasm_on_pointer_move(x, 16.0, 0, 0);
        bohat_wasm_on_pointer_button(x, 16.0, 0, 1, 0, 0);
        let _ = run_frame_and_verify(1280.0, 800.0, t);
        t += 0.016;

        bohat_wasm_on_pointer_button(x, 16.0, 0, 0, 0, 0);
        let _ = run_frame_and_verify(1280.0, 800.0, t);
        t += 0.016;
    }

    // Dismiss any open menu via Escape
    bohat_wasm_on_key(27, 1, 0);
    bohat_wasm_on_key(27, 0, 0);
    let _ = run_frame_and_verify(1280.0, 800.0, t);
    t += 0.016;

    // Canvas drag / pan (middle-button drag across center canvas) + wheel zoom
    bohat_wasm_on_pointer_move(640.0, 420.0, 0, 0);
    bohat_wasm_on_pointer_button(640.0, 420.0, 1, 1, 0, 0);
    let _ = run_frame_and_verify(1280.0, 800.0, t);
    t += 0.016;

    bohat_wasm_on_pointer_move(720.0, 470.0, 4, 0);
    let _ = run_frame_and_verify(1280.0, 800.0, t);
    t += 0.016;

    bohat_wasm_on_pointer_button(720.0, 470.0, 1, 0, 0, 0);
    bohat_wasm_on_wheel(0.0, -120.0, 1.0, 0);
    bohat_wasm_on_wheel(0.0, 0.0, 1.15, 0);
    let _ = run_frame_and_verify(1280.0, 800.0, t);
    t += 0.016;

    // Keyboard shortcuts: 'A' (65), Ctrl+Z (90, mods=2), '+' (187), '-' (189)
    for (kc, mods) in [(65u32, 0u32), (90, 2), (187, 0), (189, 0)] {
        bohat_wasm_on_key(kc, 1, mods);
        bohat_wasm_on_key(kc, 0, mods);
        let _ = run_frame_and_verify(1280.0, 800.0, t);
        t += 0.016;
    }

    // Responsive viewport resize: Mobile (375x667) -> Desktop (1440x900)
    let mobile = run_frame_and_verify(375.0, 667.0, t);
    assert!(mobile.total_bytes > 500 && mobile.total_cmds > 10);
    t += 0.016;

    let desktop = run_frame_and_verify(1440.0, 900.0, t);
    assert!(desktop.total_bytes > 500 && desktop.total_cmds > 10);
    eprintln!(
        "Mobile (375x667): {} bytes / {} cmds | Desktop (1440x900): {} bytes / {} cmds",
        mobile.total_bytes, mobile.total_cmds, desktop.total_bytes, desktop.total_cmds
    );
}
