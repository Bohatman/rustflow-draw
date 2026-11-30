//! Animated GIF (GIF89a) encoder implementation using 100% pure Rust std.

/// Encodes an animated GIF89a byte stream with a 256-color web-cube + grayscale palette and LZW compression.
pub fn encode_animated_gif_rgba(
    width: u16,
    height: u16,
    frames_rgba: &[Vec<u8>],
    delay_cs: u16,
) -> Result<Vec<u8>, String> {
    if width == 0 || height == 0 {
        return Err("Width and height must be > 0".to_string());
    }
    if frames_rgba.is_empty() {
        return Err("At least one frame is required".to_string());
    }

    let expected_len = (width as usize) * (height as usize) * 4;
    for (i, frame) in frames_rgba.iter().enumerate() {
        if frame.len() != expected_len {
            return Err(format!(
                "Frame {} length mismatch: got {}, expected {}",
                i,
                frame.len(),
                expected_len
            ));
        }
    }

    let mut gif = Vec::new();

    // 1. GIF Header
    gif.extend_from_slice(b"GIF89a");

    // 2. Logical Screen Descriptor
    gif.extend_from_slice(&width.to_le_bytes());
    gif.extend_from_slice(&height.to_le_bytes());
    // Packed fields: Global Color Table Flag (1), Color Resolution (7 = 3 bits -> 8bpp), Sort Flag (0), Size of Global Color Table (7 = 3 bits -> 2^(7+1) = 256 colors)
    gif.push(0xF7);
    gif.push(0); // Background Color Index
    gif.push(0); // Pixel Aspect Ratio (0)

    // 3. Global Color Table (256 colors: 6x6x6 RGB web cube = 216 colors + 40 grayscale ramp = 256 colors)
    let mut palette = Vec::with_capacity(256 * 3);
    // 6x6x6 cube
    for r in 0..6 {
        for g in 0..6 {
            for b in 0..6 {
                palette.push((r * 51) as u8);
                palette.push((g * 51) as u8);
                palette.push((b * 51) as u8);
            }
        }
    }
    // Remaining 40 colors: grayscale ramp
    let current_count = palette.len() / 3;
    for i in 0..(256 - current_count) {
        let v = (i * 255 / 39) as u8;
        palette.push(v);
        palette.push(v);
        palette.push(v);
    }
    gif.extend_from_slice(&palette);

    // 4. Netscape 2.0 Application Extension (Infinite Loop)
    gif.extend_from_slice(&[
        0x21, 0xFF, 0x0B, 0x4E, 0x45, 0x54, 0x53, 0x43, 0x41, 0x50, 0x45, 0x32, 0x2e, 0x30, 0x03,
        0x01, 0x00, 0x00, 0x00,
    ]);

    // 5. Frames
    for frame_rgba in frames_rgba {
        // Graphic Control Extension
        gif.extend_from_slice(&[
            0x21,
            0xF9,
            0x04,
            0x04, // Packed: Disposal method 1 (do not dispose)
            (delay_cs & 0xFF) as u8,
            ((delay_cs >> 8) & 0xFF) as u8,
            0, // Transparent Color Index (none)
            0, // Block Terminator
        ]);

        // Image Descriptor
        gif.push(0x2C); // Image separator
        gif.extend_from_slice(&0u16.to_le_bytes()); // Left
        gif.extend_from_slice(&0u16.to_le_bytes()); // Top
        gif.extend_from_slice(&width.to_le_bytes());
        gif.extend_from_slice(&height.to_le_bytes());
        gif.push(0x00); // Packed fields: no local color table

        // Quantize frame RGBA to 8-bit palette indices using O(1) nearest palette matching
        let mut indices = Vec::with_capacity((width as usize) * (height as usize));
        for chunk in frame_rgba.chunks_exact(4) {
            let r = chunk[0];
            let g = chunk[1];
            let b = chunk[2];
            let a = chunk[3];
            if a < 128 {
                // Treat transparent as color index 0 or handle transparency
                indices.push(0);
            } else {
                let idx = nearest_palette_color(r, g, b, &palette);
                indices.push(idx);
            }
        }

        // LZW Compress indices
        let lzw_bytes = lzw_compress(&indices, 8);

        // Table Based Image Data: LZW Minimum Code Size (8 bits for 256-color palette)
        gif.push(8);

        // Write LZW bytes in sub-blocks (max 255 bytes each)
        for chunk in lzw_bytes.chunks(255) {
            gif.push(chunk.len() as u8);
            gif.extend_from_slice(chunk);
        }
        gif.push(0x00); // Block Terminator
    }

    // 6. Trailer
    gif.push(0x3B);

    Ok(gif)
}

/// O(1) nearest color in 6x6x6 web cube (0..216) + 40-step grayscale ramp (216..256).
#[inline]
fn nearest_palette_color(r: u8, g: u8, b: u8, _palette: &[u8]) -> u8 {
    let ri = ((r as u32 * 5 + 127) / 255) as i32;
    let gi = ((g as u32 * 5 + 127) / 255) as i32;
    let bi = ((b as u32 * 5 + 127) / 255) as i32;
    let cr = ri * 51;
    let cg = gi * 51;
    let cb = bi * 51;
    let cube_idx = (ri * 36 + gi * 6 + bi) as u8;
    let dr = r as i32 - cr;
    let dg = g as i32 - cg;
    let db = b as i32 - cb;
    let cube_dist = dr * dr + dg * dg + db * db;

    // Also compare against closest entry in the 40-step grayscale ramp (216..256)
    let luma = (r as i32 * 77 + g as i32 * 150 + b as i32 * 29) >> 8;
    let g_step = ((luma * 39 + 127) / 255).clamp(0, 39);
    let gv = g_step * 255 / 39;
    let gdr = r as i32 - gv;
    let gdg = g as i32 - gv;
    let gdb = b as i32 - gv;
    let gray_dist = gdr * gdr + gdg * gdg + gdb * gdb;

    if gray_dist < cube_dist {
        (216 + g_step) as u8
    } else {
        cube_idx
    }
}

/// Fast zero-allocation GIF LZW compressor (O(1) open-addressed table, min_code_size = 8).
fn lzw_compress(indices: &[u8], min_code_size: u8) -> Vec<u8> {
    const TABLE_SIZE: usize = 8192;
    const TABLE_MASK: usize = TABLE_SIZE - 1;
    const EMPTY: u32 = 0xFFFF_FFFF;

    let clear_code = 1u16 << min_code_size; // 256
    let eoi_code = clear_code + 1; // 257

    let mut table = vec![EMPTY; TABLE_SIZE];
    let mut next_code = eoi_code + 1;
    let mut code_size = (min_code_size as u32) + 1;
    let mut out_bits = BitStreamWriter::new();
    out_bits.bytes.reserve(indices.len() / 2 + 64);

    out_bits.write(clear_code as u32, code_size);

    if indices.is_empty() {
        out_bits.write(eoi_code as u32, code_size);
        out_bits.flush();
        return out_bits.bytes;
    }

    let mut prefix = indices[0] as u16;
    for &byte in &indices[1..] {
        let key = ((prefix as u32) << 8) | (byte as u32);
        let mut slot = ((key.wrapping_mul(2654435761)) >> 19) as usize & TABLE_MASK;
        let mut found: Option<u16> = None;
        loop {
            let entry = table[slot];
            if entry == EMPTY {
                break;
            }
            if (entry >> 12) == key {
                found = Some((entry & 0x0FFF) as u16);
                break;
            }
            slot = (slot + 1) & TABLE_MASK;
        }

        if let Some(code) = found {
            prefix = code;
        } else {
            out_bits.write(prefix as u32, code_size);
            if next_code < 4096 {
                table[slot] = (key << 12) | (next_code as u32);
                next_code += 1;
                if (next_code as usize) > (1usize << code_size) && code_size < 12 {
                    code_size += 1;
                }
            }
            if next_code >= 4096 {
                out_bits.write(clear_code as u32, code_size);
                table.fill(EMPTY);
                next_code = eoi_code + 1;
                code_size = (min_code_size as u32) + 1;
            }
            prefix = byte as u16;
        }
    }

    out_bits.write(prefix as u32, code_size);
    out_bits.write(eoi_code as u32, code_size);
    out_bits.flush();
    out_bits.bytes
}

struct BitStreamWriter {
    bytes: Vec<u8>,
    accumulator: u32,
    bit_count: u32,
}

impl BitStreamWriter {
    fn new() -> Self {
        Self {
            bytes: Vec::new(),
            accumulator: 0,
            bit_count: 0,
        }
    }

    fn write(&mut self, value: u32, count: u32) {
        self.accumulator |= value << self.bit_count;
        self.bit_count += count;
        while self.bit_count >= 8 {
            self.bytes.push((self.accumulator & 0xFF) as u8);
            self.accumulator >>= 8;
            self.bit_count -= 8;
        }
    }

    fn flush(&mut self) {
        if self.bit_count > 0 {
            self.bytes.push((self.accumulator & 0xFF) as u8);
            self.accumulator = 0;
            self.bit_count = 0;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_encode_animated_gif_rgba() {
        let width = 2;
        let height = 2;
        let frame1 = vec![
            255, 0, 0, 255, 0, 255, 0, 255,
            0, 0, 255, 255, 255, 255, 255, 255,
        ];
        let frame2 = vec![
            255, 255, 0, 255, 0, 255, 255, 255,
            255, 0, 255, 255, 0, 0, 0, 255,
        ];
        let frames = vec![frame1, frame2];

        let gif_bytes = encode_animated_gif_rgba(width, height, &frames, 10)
            .expect("Failed to encode animated GIF");

        assert!(gif_bytes.starts_with(b"GIF89a"));
        assert_eq!(*gif_bytes.last().unwrap(), 0x3B);
    }
}
