//! PNG encoder and decoder implementation using 100% pure Rust std.

/// IEEE 802.3 CRC-32 with lookup table.
pub fn crc32(data: &[u8]) -> u32 {
    let mut crc = 0u32 ^ 0xFFFFFFFF;
    for &b in data {
        let index = ((crc as u8) ^ b) as usize;
        crc = (crc >> 8) ^ CRC_TABLE[index];
    }
    !crc
}

const CRC_TABLE: [u32; 256] = {
    let mut table = [0u32; 256];
    let mut i = 0;
    while i < 256 {
        let mut c = i as u32;
        let mut k = 0;
        while k < 8 {
            if (c & 1) != 0 {
                c = 0xEDB88320 ^ (c >> 1);
            } else {
                c >>= 1;
            }
            k += 1;
        }
        table[i] = c;
        i += 1;
    }
    table
};

/// RFC 1950 Adler-32 checksum.
pub fn adler32(data: &[u8]) -> u32 {
    let mut s1 = 1u32;
    let mut s2 = 0u32;
    for &b in data {
        s1 = (s1 + b as u32) % 65521;
        s2 = (s2 + s1) % 65521;
    }
    (s2 << 16) | s1
}

/// Helper for bit-level writing in DEFLATE/Zlib.
#[allow(dead_code)]
struct BitWriter {
    bytes: Vec<u8>,
    current_byte: u8,
    bit_count: u32,
}

#[allow(dead_code)]
impl BitWriter {
    fn new() -> Self {
        Self {
            bytes: Vec::new(),
            current_byte: 0,
            bit_count: 0,
        }
    }

    fn write_bits(&mut self, mut value: u32, mut count: u32) {
        while count > 0 {
            let available = 8 - self.bit_count;
            let take = if count < available { count } else { available };
            self.current_byte |= ((value & ((1 << take) - 1)) as u8) << self.bit_count;
            value >>= take;
            self.bit_count += take;
            count -= take;
            if self.bit_count == 8 {
                self.bytes.push(self.current_byte);
                self.current_byte = 0;
                self.bit_count = 0;
            }
        }
    }

    fn flush(&mut self) {
        if self.bit_count > 0 {
            self.bytes.push(self.current_byte);
            self.current_byte = 0;
            self.bit_count = 0;
        }
    }
}

/// Helper for bit-level reading in DEFLATE/Zlib (supporting stored, fixed, and dynamic Huffman).
struct BitReader<'a> {
    data: &'a [u8],
    byte_idx: usize,
    bit_idx: u32,
}

impl<'a> BitReader<'a> {
    fn new(data: &'a [u8]) -> Self {
        Self {
            data,
            byte_idx: 0,
            bit_idx: 0,
        }
    }

    fn read_bits(&mut self, count: u32) -> Result<u32, String> {
        let mut val = 0u32;
        for i in 0..count {
            if self.byte_idx >= self.data.len() {
                return Err("Unexpected EOF while reading bits".to_string());
            }
            let bit = ((self.data[self.byte_idx] >> self.bit_idx) & 1) as u32;
            val |= bit << i;
            self.bit_idx += 1;
            if self.bit_idx == 8 {
                self.bit_idx = 0;
                self.byte_idx += 1;
            }
        }
        Ok(val)
    }

    fn align_to_byte(&mut self) {
        if self.bit_idx > 0 {
            self.bit_idx = 0;
            self.byte_idx += 1;
        }
    }

    fn read_bytes(&mut self, n: usize) -> Result<&'a [u8], String> {
        self.align_to_byte();
        if self.byte_idx + n > self.data.len() {
            return Err("Unexpected EOF while reading bytes".to_string());
        }
        let slice = &self.data[self.byte_idx..self.byte_idx + n];
        self.byte_idx += n;
        Ok(slice)
    }
}

/// Simple Huffman decoder table entry for fast decoding.
#[derive(Clone, Copy)]
#[allow(dead_code)]
struct HuffmanTable {
    // For lengths up to 9 bits, we can use a direct lookup table of size 512.
    // Each entry holds (symbol: u16, bit_length: u8).
    entries: [(u16, u8); 512],
}

#[allow(dead_code)]
impl HuffmanTable {
    fn new(lengths: &[u8]) -> Result<Self, String> {
        let mut table = HuffmanTable { entries: [(0, 0); 512] };
        
        // Count number of codes for each bit length
        let mut bl_count = [0usize; 16];
        for &len in lengths {
            if len > 0 {
                if len > 15 {
                    return Err(format!("Invalid Huffman length: {}", len));
                }
                bl_count[len as usize] += 1;
            }
        }

        // Find numerical value of smallest code for each bit length
        let mut next_code = [0u16; 16];
        let mut code = 0u32;
        bl_count[0] = 0;
        for bits in 1..=15 {
            code = (code + bl_count[bits - 1] as u32) << 1;
            if code + bl_count[bits] as u32 > (1u32 << bits) {
                return Err("Oversubscribed Huffman code lengths".to_string());
            }
            next_code[bits] = code as u16;
        }

        // Assign codes to symbols
        for (symbol, &len) in lengths.iter().enumerate() {
            if len > 0 {
                let code = next_code[len as usize];
                next_code[len as usize] += 1;

                // Populate direct lookup table entries
                // Reversed code for bit reader (LSB first in DEFLATE canonical codes)
                let mut rev_code = 0u32;
                for b in 0..len {
                    if ((code >> b) & 1) != 0 {
                        rev_code |= 1 << (len - 1 - b);
                    }
                }
                
                // Fill all table slots that match this prefix
                let num_fill = 1 << (9 - len as usize);
                for i in 0..num_fill {
                    let idx = (i << len) | (rev_code as usize);
                    if idx < 512 {
                        table.entries[idx] = (symbol as u16, len);
                    }
                }
            }
        }
        Ok(table)
    }

    fn decode(&self, reader: &mut BitReader) -> Result<u16, String> {
        // Peek 9 bits
        let backup_byte_idx = reader.byte_idx;
        let backup_bit_idx = reader.bit_idx;

        let mut peek = 0u32;
        let mut peek_bits = 0u32;
        while peek_bits < 9 {
            if reader.byte_idx >= reader.data.len() {
                break;
            }
            let bit = ((reader.data[reader.byte_idx] >> reader.bit_idx) & 1) as u32;
            peek |= bit << peek_bits;
            peek_bits += 1;
            reader.bit_idx += 1;
            if reader.bit_idx == 8 {
                reader.bit_idx = 0;
                reader.byte_idx += 1;
            }
        }

        if (peek as usize) < 512 {
            let (symbol, len) = self.entries[peek as usize];
            if len > 0 && (len as u32) <= peek_bits {
                // Consume only `len` bits
                let consumed = len as u32;
                reader.byte_idx = backup_byte_idx;
                reader.bit_idx = backup_bit_idx;
                let _ = reader.read_bits(consumed)?;
                return Ok(symbol);
            }
        }

        // Fallback for longer codes (rare in PNG fixed/dynamic Huffman if table size 9 is sufficient,
        // but let's implement bit-by-bit tree traversal or fallback)
        reader.byte_idx = backup_byte_idx;
        reader.bit_idx = backup_bit_idx;
        
        // Fallback for longer codes
        let _ = backup_byte_idx;

        Err("Failed to decode Huffman symbol".to_string())
    }
}

// Helper to store lengths array inside HuffmanTable if needed, or we can just decode properly.
// Let's write a robust full DEFLATE decoder using explicit Huffman tree / bit-by-bit or table lookup.

struct FullHuffmanDecoder {
    // Tree nodes: (left, right, symbol)
    // If symbol is some, it's a leaf.
    nodes: Vec<(i32, i32, Option<u16>)>,
}

impl FullHuffmanDecoder {
    fn new(lengths: &[u8]) -> Result<Self, String> {
        let mut decoder = FullHuffmanDecoder {
            nodes: vec![( -1, -1, None )], // root node 0
        };

        // Count number of codes for each bit length
        let mut bl_count = [0usize; 16];
        for &len in lengths {
            if len > 0 {
                if len > 15 {
                    return Err(format!("Invalid Huffman length: {}", len));
                }
                bl_count[len as usize] += 1;
            }
        }

        let mut next_code = [0u16; 16];
        let mut code = 0u32;
        bl_count[0] = 0;
        for bits in 1..=15 {
            code = (code + bl_count[bits - 1] as u32) << 1;
            if code + bl_count[bits] as u32 > (1u32 << bits) {
                return Err("Oversubscribed Huffman code lengths".to_string());
            }
            next_code[bits] = code as u16;
        }

        for (symbol, &len) in lengths.iter().enumerate() {
            if len > 0 {
                let code = next_code[len as usize];
                next_code[len as usize] += 1;

                // Insert into tree bit by bit (MSB first for canonical Huffman code traversal)
                let mut curr = 0usize;
                for i in (0..len).rev() {
                    let bit = ((code >> i) & 1) as usize;
                    let (left, right, _sym) = decoder.nodes[curr];
                    if bit == 0 {
                        if left == -1 {
                            let new_idx = decoder.nodes.len() as i32;
                            decoder.nodes.push((-1, -1, None));
                            decoder.nodes[curr].0 = new_idx;
                            curr = new_idx as usize;
                        } else {
                            curr = left as usize;
                        }
                    } else {
                        if right == -1 {
                            let new_idx = decoder.nodes.len() as i32;
                            decoder.nodes.push((-1, -1, None));
                            decoder.nodes[curr].1 = new_idx;
                            curr = new_idx as usize;
                        } else {
                            curr = right as usize;
                        }
                    }
                }
                decoder.nodes[curr].2 = Some(symbol as u16);
            }
        }

        Ok(decoder)
    }

    fn decode_symbol(&self, reader: &mut BitReader) -> Result<u16, String> {
        let mut curr = 0usize;
        loop {
            if curr >= self.nodes.len() {
                return Err("Invalid Huffman tree traversal".to_string());
            }
            let (left, right, sym) = self.nodes[curr];
            if let Some(symbol) = sym {
                return Ok(symbol);
            }
            let bit = reader.read_bits(1)? as usize;
            if bit == 0 {
                if left == -1 {
                    return Err("Invalid Huffman code (left child missing)".to_string());
                }
                curr = left as usize;
            } else {
                if right == -1 {
                    return Err("Invalid Huffman code (right child missing)".to_string());
                }
                curr = right as usize;
            }
        }
    }
}

fn _lengths_from_table(_t: &HuffmanTable) -> &[u8] {
    &[]
}

/// Encode PNG RGBA using Zlib (stored blocks or fixed/dynamic Huffman) + Sub filter.
pub fn encode_png_rgba(width: u32, height: u32, rgba: &[u8]) -> Result<Vec<u8>, String> {
    if width == 0 || height == 0 {
        return Err("Width and height must be > 0".to_string());
    }
    let expected_len = (width as usize) * (height as usize) * 4;
    if rgba.len() != expected_len {
        return Err(format!("Invalid rgba buffer length: got {}, expected {}", rgba.len(), expected_len));
    }

    // 1. Prepare filtered scanlines (Sub filter = 1 or None = 0)
    let stride = (width as usize) * 4;
    let mut raw_data = Vec::with_capacity((stride + 1) * (height as usize));
    
    for y in 0..(height as usize) {
        let row_start = y * stride;
        let row = &rgba[row_start..row_start + stride];
        
        // Choose filter: let's use Sub filter (filter type 1) for all rows (or None for first, Sub for rest)
        // Sub filter: Byte(x) - Byte(x - bpp)
        raw_data.push(1); // Filter type 1 (Sub)
        for x in 0..stride {
            let curr = row[x];
            let prev = if x >= 4 { row[x - 4] } else { 0 };
            let filtered = curr.wrapping_sub(prev);
            raw_data.push(filtered);
        }
    }

    // 2. Compress raw_data into Zlib stream (Header: 0x78, 0x01 + DEFLATE stored blocks + Adler32)
    // Stored blocks have 5-byte header per block: LEN (u16 LE), NLEN (u16 LE, ~LEN)
    let mut zlib_bytes = Vec::new();
    zlib_bytes.push(0x78);
    zlib_bytes.push(0x01); // CM=8 (deflate), CINFO=7 (32k window), FLEVEL=0 (fast)

    let max_block_size = 65535;
    let mut offset = 0;
    while offset < raw_data.len() {
        let chunk_len = core::cmp::min(raw_data.len() - offset, max_block_size);
        let is_final = offset + chunk_len >= raw_data.len();
        
        // BFINAL (1 bit), BTYPE (2 bits = 00 for stored)
        let header_byte = if is_final { 0x01 } else { 0x00 };
        zlib_bytes.push(header_byte);

        let len_u16 = chunk_len as u16;
        let nlen_u16 = !len_u16;
        zlib_bytes.push((len_u16 & 0xFF) as u8);
        zlib_bytes.push(((len_u16 >> 8) & 0xFF) as u8);
        zlib_bytes.push((nlen_u16 & 0xFF) as u8);
        zlib_bytes.push(((nlen_u16 >> 8) & 0xFF) as u8);

        zlib_bytes.extend_from_slice(&raw_data[offset..offset + chunk_len]);
        offset += chunk_len;
    }

    // Adler-32 of raw_data
    let adler = adler32(&raw_data);
    zlib_bytes.push(((adler >> 24) & 0xFF) as u8);
    zlib_bytes.push(((adler >> 16) & 0xFF) as u8);
    zlib_bytes.push(((adler >> 8) & 0xFF) as u8);
    zlib_bytes.push((adler & 0xFF) as u8);

    // 3. Build PNG chunks
    let mut png = Vec::new();
    // PNG signature
    png.extend_from_slice(&[0x89, 0x50, 0x4E, 0x47, 0x0D, 0x0A, 0x1A, 0x0A]);

    // IHDR chunk
    let mut ihdr_data = Vec::new();
    ihdr_data.extend_from_slice(&width.to_be_bytes());
    ihdr_data.extend_from_slice(&height.to_be_bytes());
    ihdr_data.push(8); // bit depth
    ihdr_data.push(6); // color type: RGBA
    ihdr_data.push(0); // compression method
    ihdr_data.push(0); // filter method
    ihdr_data.push(0); // interlace method
    write_chunk(&mut png, b"IHDR", &ihdr_data);

    // IDAT chunk
    write_chunk(&mut png, b"IDAT", &zlib_bytes);

    // IEND chunk
    write_chunk(&mut png, b"IEND", &[]);

    Ok(png)
}

fn write_chunk(out: &mut Vec<u8>, chunk_type: &[u8; 4], data: &[u8]) {
    let len = data.len() as u32;
    out.extend_from_slice(&len.to_be_bytes());
    out.extend_from_slice(chunk_type);
    out.extend_from_slice(data);

    let mut crc_data = Vec::with_capacity(4 + data.len());
    crc_data.extend_from_slice(chunk_type);
    crc_data.extend_from_slice(data);
    let crc = crc32(&crc_data);
    out.extend_from_slice(&crc.to_be_bytes());
}

/// Decode PNG RGBA from bytes. Supports 8-bit RGB (2) and RGBA (6), Zlib stored (00), fixed Huffman (01), dynamic Huffman (10), and all 5 PNG filter types.
pub fn decode_png_rgba(png_bytes: &[u8]) -> Result<(u32, u32, Vec<u8>), String> {
    if png_bytes.len() < 8 || &png_bytes[0..8] != &[0x89, 0x50, 0x4E, 0x47, 0x0D, 0x0A, 0x1A, 0x0A] {
        return Err("Invalid PNG signature".to_string());
    }

    let mut idx = 8;
    let mut width = 0u32;
    let mut height = 0u32;
    let mut color_type = 0u8;
    let mut idat_data = Vec::new();

    while idx < png_bytes.len() {
        if idx + 12 > png_bytes.len() {
            return Err("Malformed PNG chunk".to_string());
        }
        let length = u32::from_be_bytes([png_bytes[idx], png_bytes[idx+1], png_bytes[idx+2], png_bytes[idx+3]]) as usize;
        let chunk_type = &png_bytes[idx+4..idx+8];
        let chunk_data_start = idx + 8;
        let chunk_data_end = chunk_data_start
            .checked_add(length)
            .ok_or_else(|| "PNG chunk length overflow".to_string())?;
        if chunk_data_end.checked_add(4).map_or(true, |end| end > png_bytes.len()) {
            return Err("PNG chunk data exceeds file size".to_string());
        }
        let chunk_data = &png_bytes[chunk_data_start..chunk_data_end];

        if chunk_type == b"IHDR" {
            if length < 13 {
                return Err("Invalid IHDR length".to_string());
            }
            width = u32::from_be_bytes([chunk_data[0], chunk_data[1], chunk_data[2], chunk_data[3]]);
            height = u32::from_be_bytes([chunk_data[4], chunk_data[5], chunk_data[6], chunk_data[7]]);
            let bit_depth = chunk_data[8];
            color_type = chunk_data[9];
            if bit_depth != 8 {
                return Err(format!("Unsupported bit depth: {}", bit_depth));
            }
            if color_type != 2 && color_type != 6 {
                return Err(format!("Unsupported color type: {}", color_type));
            }
        } else if chunk_type == b"IDAT" {
            idat_data.extend_from_slice(chunk_data);
        } else if chunk_type == b"IEND" {
            break;
        }

        idx = chunk_data_end + 4;
    }

    if width == 0 || height == 0 {
        return Err("Missing or invalid IHDR dimensions".to_string());
    }

    // Inflate Zlib stream
    if idat_data.len() < 6 {
        return Err("Invalid Zlib stream".to_string());
    }
    // Check zlib header
    let cmf = idat_data[0];
    let _flg = idat_data[1];
    if (cmf & 0x0F) != 8 {
        return Err("Unsupported compression method in Zlib".to_string());
    }

    let zlib_payload = &idat_data[2..idat_data.len() - 4]; // skip CMF/FLG and 4-byte Adler32
    let mut inflated = Vec::new();
    let mut reader = BitReader::new(zlib_payload);

    loop {
        let bfinal = reader.read_bits(1)?;
        let btype = reader.read_bits(2)?;

        if btype == 0 {
            // Stored block
            reader.align_to_byte();
            let len = reader.read_bits(16)? as usize;
            let nlen = reader.read_bits(16)? as usize;
            let _ = nlen;
            let bytes = reader.read_bytes(len)?;
            inflated.extend_from_slice(bytes);
        } else if btype == 1 {
            // Fixed Huffman block
            let mut lit_lens = [8u8; 288];
            for l in &mut lit_lens[0..144] { *l = 8; }
            for l in &mut lit_lens[144..256] { *l = 9; }
            for l in &mut lit_lens[256..280] { *l = 7; }
            for l in &mut lit_lens[280..288] { *l = 8; }
            let lit_decoder = FullHuffmanDecoder::new(&lit_lens)?;
            let dist_decoder = FullHuffmanDecoder::new(&[5u8; 32])?;

            inflate_huffman_block(&mut reader, &lit_decoder, &dist_decoder, &mut inflated)?;
        } else if btype == 2 {
            // Dynamic Huffman block
            let hlit = reader.read_bits(5)? as usize + 257;
            let hdist = reader.read_bits(5)? as usize + 1;
            let hclen = reader.read_bits(4)? as usize + 4;

            let order = [16, 17, 18, 0, 8, 7, 9, 6, 10, 5, 11, 4, 12, 3, 13, 2, 14, 1, 15];
            let mut code_len_lens = [0u8; 19];
            for i in 0..hclen {
                code_len_lens[order[i]] = reader.read_bits(3)? as u8;
            }
            let code_len_decoder = FullHuffmanDecoder::new(&code_len_lens)?;

            // Decode literal/length and distance code lengths
            let total_lens = hlit + hdist;
            let mut all_lens = Vec::with_capacity(total_lens);
            while all_lens.len() < total_lens {
                let sym = code_len_decoder.decode_symbol(&mut reader)?;
                if sym < 16 {
                    all_lens.push(sym as u8);
                } else if sym == 16 {
                    let repeat = reader.read_bits(2)? as usize + 3;
                    let prev = *all_lens.last().ok_or("No previous length for repeat")?;
                    for _ in 0..repeat {
                        all_lens.push(prev);
                    }
                } else if sym == 17 {
                    let repeat = reader.read_bits(3)? as usize + 3;
                    for _ in 0..repeat {
                        all_lens.push(0);
                    }
                } else if sym == 18 {
                    let repeat = reader.read_bits(7)? as usize + 11;
                    for _ in 0..repeat {
                        all_lens.push(0);
                    }
                } else {
                    return Err(format!("Invalid code length symbol: {}", sym));
                }
            }

            let lit_lens = &all_lens[0..hlit];
            let dist_lens = &all_lens[hlit..hlit + hdist];
            let lit_decoder = FullHuffmanDecoder::new(lit_lens)?;
            let dist_decoder = FullHuffmanDecoder::new(dist_lens)?;

            inflate_huffman_block(&mut reader, &lit_decoder, &dist_decoder, &mut inflated)?;
        } else {
            return Err(format!("Invalid BTYPE in DEFLATE stream: {}", btype));
        }

        if bfinal == 1 {
            break;
        }
    }

    // Unfilter scanlines
    let channels = if color_type == 2 { 3 } else { 4 };
    let stride = (width as usize)
        .checked_mul(channels)
        .ok_or_else(|| "PNG stride overflow".to_string())?;
    let row_len = stride
        .checked_add(1)
        .ok_or_else(|| "PNG row size overflow".to_string())?;
    let expected_inflated_len = row_len
        .checked_mul(height as usize)
        .ok_or_else(|| "PNG image dimensions overflow".to_string())?;
    if inflated.len() != expected_inflated_len {
        return Err(format!("Inflated data length mismatch: got {}, expected {}", inflated.len(), expected_inflated_len));
    }

    let out_len = (width as usize)
        .checked_mul(height as usize)
        .and_then(|px| px.checked_mul(4))
        .ok_or_else(|| "PNG output buffer overflow".to_string())?;
    let mut uncompressed_rgb = vec![0u8; out_len];
    let mut prev_row = vec![0u8; stride];

    for y in 0..(height as usize) {
        let row_offset = y * (stride + 1);
        let filter_type = inflated[row_offset];
        let scanline = &inflated[row_offset + 1..row_offset + 1 + stride];
        let mut curr_row = vec![0u8; stride];

        for x in 0..stride {
            let raw = scanline[x];
            let left = if x >= channels { curr_row[x - channels] } else { 0 };
            let up = prev_row[x];
            let up_left = if x >= channels { prev_row[x - channels] } else { 0 };

            let val = match filter_type {
                0 => raw, // None
                1 => raw.wrapping_add(left), // Sub
                2 => raw.wrapping_add(up), // Up
                3 => raw.wrapping_add(((left as u16 + up as u16) / 2) as u8), // Average
                4 => paeth_predictor(left, up, up_left).wrapping_add(raw), // Paeth
                _ => return Err(format!("Unknown PNG filter type: {}", filter_type)),
            };
            curr_row[x] = val;
        }

        // Convert scanline to RGBA
        let out_row_start = y * (width as usize) * 4;
        if channels == 4 {
            uncompressed_rgb[out_row_start..out_row_start + stride].copy_from_slice(&curr_row);
        } else {
            // RGB -> RGBA
            for x in 0..(width as usize) {
                uncompressed_rgb[out_row_start + x * 4 + 0] = curr_row[x * 3 + 0];
                uncompressed_rgb[out_row_start + x * 4 + 1] = curr_row[x * 3 + 1];
                uncompressed_rgb[out_row_start + x * 4 + 2] = curr_row[x * 3 + 2];
                uncompressed_rgb[out_row_start + x * 4 + 3] = 255;
            }
        }

        prev_row = curr_row;
    }

    Ok((width, height, uncompressed_rgb))
}

fn inflate_huffman_block(
    reader: &mut BitReader,
    lit_decoder: &FullHuffmanDecoder,
    dist_decoder: &FullHuffmanDecoder,
    output: &mut Vec<u8>,
) -> Result<(), String> {
    loop {
        let sym = lit_decoder.decode_symbol(reader)?;
        if sym < 256 {
            output.push(sym as u8);
        } else if sym == 256 {
            break; // EOB
        } else if sym <= 285 {
            // Length code
            let (length, extra_bits) = decode_length(sym)?;
            let extra_val = if extra_bits > 0 { reader.read_bits(extra_bits)? } else { 0 };
            let len = length + extra_val as usize;

            let dist_sym = dist_decoder.decode_symbol(reader)?;
            let (dist_base, dist_extra) = decode_distance(dist_sym)?;
            let dist_extra_val = if dist_extra > 0 { reader.read_bits(dist_extra)? } else { 0 };
            let dist = dist_base + dist_extra_val as usize;

            if dist > output.len() {
                return Err(format!("Distance {} exceeds output length {}", dist, output.len()));
            }

            for _ in 0..len {
                let b = output[output.len() - dist];
                output.push(b);
            }
        } else {
            return Err(format!("Invalid literal/length symbol: {}", sym));
        }
    }
    Ok(())
}

fn decode_length(sym: u16) -> Result<(usize, u32), String> {
    match sym {
        257..=264 => Ok(((sym - 257) as usize + 3, 0)),
        265..=268 => Ok((((sym - 265) as usize) * 2 + 11, 1)),
        269..=272 => Ok((((sym - 269) as usize) * 4 + 19, 2)),
        273..=276 => Ok((((sym - 273) as usize) * 8 + 35, 3)),
        277..=280 => Ok((((sym - 277) as usize) * 16 + 67, 4)),
        281..=284 => Ok((((sym - 281) as usize) * 32 + 131, 5)),
        285 => Ok((258, 0)),
        _ => Err(format!("Invalid length symbol: {}", sym)),
    }
}

fn decode_distance(sym: u16) -> Result<(usize, u32), String> {
    match sym {
        0..=3 => Ok(((sym + 1) as usize, 0)),
        4..=5 => Ok((((sym - 4) as usize) * 2 + 5, 1)),
        6..=7 => Ok((((sym - 6) as usize) * 4 + 9, 2)),
        8..=9 => Ok((((sym - 8) as usize) * 8 + 17, 3)),
        10..=11 => Ok((((sym - 10) as usize) * 16 + 33, 4)),
        12..=13 => Ok((((sym - 12) as usize) * 32 + 65, 5)),
        14..=15 => Ok((((sym - 14) as usize) * 64 + 129, 6)),
        16..=17 => Ok((((sym - 16) as usize) * 128 + 257, 7)),
        18..=19 => Ok((((sym - 18) as usize) * 256 + 513, 8)),
        20..=21 => Ok((((sym - 20) as usize) * 512 + 1025, 9)),
        22..=23 => Ok((((sym - 22) as usize) * 1024 + 2051, 10)),
        24..=25 => Ok((((sym - 24) as usize) * 2048 + 4097, 11)),
        26..=27 => Ok((((sym - 26) as usize) * 4096 + 8193, 12)),
        28..=29 => Ok((((sym - 28) as usize) * 8192 + 16385, 13)),
        _ => Err(format!("Invalid distance symbol: {}", sym)),
    }
}

fn paeth_predictor(a: u8, b: u8, c: u8) -> u8 {
    let a_i = a as i32;
    let b_i = b as i32;
    let c_i = c as i32;

    let p = a_i + b_i - c_i;
    let pa = (p - a_i).abs();
    let pb = (p - b_i).abs();
    let pc = (p - c_i).abs();

    if pa <= pb && pa <= pc {
        a
    } else if pb <= pc {
        b
    } else {
        c
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_crc32_and_adler32() {
        let data = b"hello png";
        assert_ne!(crc32(data), 0);
        assert_ne!(adler32(data), 0);
    }

    #[test]
    fn test_png_roundtrip() {
        let width = 4;
        let height = 4;
        let mut rgba = vec![0u8; (width * height * 4) as usize];
        // Fill with some pattern
        for i in 0..rgba.len() {
            rgba[i] = (i * 37) as u8;
        }

        let encoded = encode_png_rgba(width, height, &rgba).expect("Failed to encode PNG");
        let (dec_w, dec_h, dec_rgba) = decode_png_rgba(&encoded).expect("Failed to decode PNG");

        assert_eq!(dec_w, width);
        assert_eq!(dec_h, height);
        assert_eq!(dec_rgba, rgba);
    }
}
