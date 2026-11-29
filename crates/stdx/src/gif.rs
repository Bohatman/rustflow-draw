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

/// O(1) nearest color in 6x6x6 web cube + grayscale palette.
fn nearest_palette_color(r: u8, g: u8, b: u8, palette: &[u8]) -> u8 {
    // Fast approximation or exact search over 256 colors
    let mut best_idx = 0u8;
    let mut min_dist = i32::MAX;

    // To make it super fast and accurate, we can check the 216 web cube indices directly or scan palette.
    // Scanning 256 colors takes negligible time (~256 ops per pixel).
    for i in 0..256 {
        let pr = palette[i * 3] as i32;
        let pg = palette[i * 3 + 1] as i32;
        let pb = palette[i * 3 + 2] as i32;

        let dr = r as i32 - pr;
        let dg = g as i32 - pg;
        let db = b as i32 - pb;
        let dist = dr * dr + dg * dg + db * db;

        if dist < min_dist {
            min_dist = dist;
            best_idx = i as u8;
            if dist == 0 {
                break;
            }
        }
    }

    best_idx
}

/// GIF LZW compression with minimum code size 8, clear code 256, EOI 257.
fn lzw_compress(indices: &[u8], min_code_size: u8) -> Vec<u8> {
    let clear_code = 1usize << min_code_size; // 256
    let eoi_code = clear_code + 1; // 257

    let mut dict = LzwEncoderDict::new(min_code_size);
    let mut out_bits = BitStreamWriter::new();

    out_bits.write(clear_code as u32, dict.code_size);

    let mut current_prefix = Vec::new();

    for &idx in indices {
        if current_prefix.is_empty() {
            current_prefix.push(idx);
            continue;
        }

        let mut next_pattern = current_prefix.clone();
        next_pattern.push(idx);

        if let Some(_code) = dict.lookup(&next_pattern) {
            current_prefix = next_pattern;
        } else {
            let code = dict.lookup(&current_prefix).unwrap();
            out_bits.write(code as u32, dict.code_size);
            dict.insert(next_pattern);

            if dict.needs_code_size_inc() {
                dict.code_size += 1;
            }

            if dict.is_full() {
                out_bits.write(clear_code as u32, dict.code_size);
                dict.reset(min_code_size);
            }

            current_prefix = vec![idx];
        }
    }

    if !current_prefix.is_empty() {
        let code = dict.lookup(&current_prefix).unwrap();
        out_bits.write(code as u32, dict.code_size);
    }

    out_bits.write(eoi_code as u32, dict.code_size);
    out_bits.flush();
    out_bits.bytes
}

struct LzwEncoderDict {
    // Simple mapping from Vec<u8> to u16 code using a vector or linear search / small hash table
    // Since GIF LZW dictionary max size is 4096, a vector of entries or custom hash works great.
    entries: Vec<Vec<u8>>,
    code_size: u32,
}

impl LzwEncoderDict {
    fn new(min_code_size: u8) -> Self {
        let mut dict = Self {
            entries: Vec::with_capacity(4096),
            code_size: (min_code_size as u32) + 1,
        };
        dict.reset(min_code_size);
        dict
    }

    fn reset(&mut self, min_code_size: u8) {
        self.entries.clear();
        let clear_code = 1 << min_code_size;
        // Populate single-byte entries (0 .. clear_code - 1)
        for i in 0..clear_code {
            self.entries.push(vec![i as u8]);
        }
        // Clear code and EOI placeholders
        self.entries.push(vec![]); // clear code placeholder
        self.entries.push(vec![]); // EOI placeholder
        self.code_size = (min_code_size as u32) + 1;
    }

    fn lookup(&self, pattern: &[u8]) -> Option<usize> {
        // Linear search or optimized lookup (dictionary size <= 4096, very fast in practice)
        for (i, entry) in self.entries.iter().enumerate() {
            if entry == pattern {
                return Some(i);
            }
        }
        None
    }

    fn insert(&mut self, pattern: Vec<u8>) {
        if self.entries.len() < 4096 {
            self.entries.push(pattern);
        }
    }

    fn needs_code_size_inc(&self) -> bool {
        let max_code = 1usize << self.code_size;
        self.entries.len() > max_code && self.code_size < 12
    }

    fn is_full(&self) -> bool {
        self.entries.len() >= 4096
    }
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
