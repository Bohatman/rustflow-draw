use std::io::{Read, Write};
use std::net::{TcpListener, TcpStream};
use std::thread;

use rustflow_stdx::crypto::{sha1, sha256, websocket_accept_key};
use rustflow_stdx::encoding::{base64_encode, hex_encode};
use rustflow_stdx::gif::encode_animated_gif_rgba;
use rustflow_stdx::http_ws::{
    read_http_request, read_ws_frame, upgrade_websocket, write_ws_frame, HttpResponse, WsOpcode,
};
use rustflow_stdx::json::{parse_json, to_json_pretty, to_json_string, JsonValue};
use rustflow_stdx::png::{decode_png_rgba, encode_png_rgba};

// ---------------------------------------------------------------------------
// 1. RFC 8259 JSON edge cases & malformed-input fuzzing
// ---------------------------------------------------------------------------

#[test]
fn json_rfc8259_deep_nesting_and_roundtrip() {
    // 64-level nested arrays
    let depth = 64;
    let mut nested_arr = String::new();
    for _ in 0..depth {
        nested_arr.push('[');
    }
    nested_arr.push_str("42");
    for _ in 0..depth {
        nested_arr.push(']');
    }
    let parsed = parse_json(&nested_arr).expect("64-level nested array should parse");
    let mut cur = &parsed;
    for _ in 0..depth {
        cur = &cur.as_array().expect("expected array")[0];
    }
    assert_eq!(cur.as_i64(), Some(42));
    assert_eq!(to_json_string(&parsed), nested_arr);

    // 64-level nested objects
    let mut nested_obj = String::new();
    for i in 0..depth {
        nested_obj.push_str(&format!("{{\"k{}\":", i));
    }
    nested_obj.push_str("\"leaf\"");
    for _ in 0..depth {
        nested_obj.push('}');
    }
    let parsed_obj = parse_json(&nested_obj).expect("64-level nested object should parse");
    let mut cur_obj = &parsed_obj;
    for i in 0..depth {
        let key = format!("k{}", i);
        cur_obj = cur_obj.get(&key).expect("expected key");
    }
    assert_eq!(cur_obj.as_str(), Some("leaf"));
    let pretty = to_json_pretty(&parsed_obj);
    assert_eq!(parse_json(&pretty).unwrap(), parsed_obj);
}

#[test]
fn json_rfc8259_unicode_escapes_and_surrogates() {
    // BMP escapes, mixed case hex, non-ASCII, and UTF-16 surrogate pairs
    let input = r#"{
        "ascii": "\u0041\u0062\u0063",
        "cjk": "\u4E2D\u6587",
        "rocket": "\uD83D\uDE80",
        "grin": "\ud83d\ude00",
        "clef": "\uD834\uDD1E",
        "raw_utf8": "こんにちは🦀"
    }"#;
    let val = parse_json(input).expect("unicode escapes should parse");
    assert_eq!(val.get_str("ascii"), Some("Abc"));
    assert_eq!(val.get_str("cjk"), Some("中文"));
    assert_eq!(val.get_str("rocket"), Some("🚀"));
    assert_eq!(val.get_str("grin"), Some("😀"));
    assert_eq!(val.get_str("clef"), Some("𝄞"));
    assert_eq!(val.get_str("raw_utf8"), Some("こんにちは🦀"));

    // Round-trip serialization preserves Unicode strings
    let serialized = to_json_string(&val);
    let reparsed = parse_json(&serialized).expect("re-parse serialized unicode");
    assert_eq!(reparsed, val);
}

#[test]
fn json_rfc8259_scientific_notation_and_escapes() {
    let input = r#"{
        "zero": 0,
        "neg_zero": -0,
        "sci_pos": 1e5,
        "sci_plus": 1E+5,
        "sci_neg": 1.25e-4,
        "sci_neg_val": -6.022E23,
        "sci_zero_exp": 42e0,
        "escapes": "quote:\" backslash:\\ slash:\/ bs:\b ff:\f nl:\n cr:\r tab:\t"
    }"#;
    let val = parse_json(input).expect("scientific notation & escapes should parse");
    assert_eq!(val.get("zero").and_then(|v| v.as_f64()), Some(0.0));
    assert_eq!(val.get("neg_zero").and_then(|v| v.as_f64()), Some(-0.0));
    assert_eq!(val.get("sci_pos").and_then(|v| v.as_f64()), Some(1e5));
    assert_eq!(val.get("sci_plus").and_then(|v| v.as_f64()), Some(1e5));
    assert_eq!(val.get("sci_neg").and_then(|v| v.as_f64()), Some(1.25e-4));
    assert_eq!(
        val.get("sci_neg_val").and_then(|v| v.as_f64()),
        Some(-6.022e23)
    );
    assert_eq!(val.get("sci_zero_exp").and_then(|v| v.as_f64()), Some(42.0));
    assert_eq!(
        val.get_str("escapes"),
        Some("quote:\" backslash:\\ slash:/ bs:\x08 ff:\x0c nl:\n cr:\r tab:\t")
    );

    let rt = parse_json(&to_json_string(&val)).unwrap();
    assert_eq!(rt.get_str("escapes"), val.get_str("escapes"));
}

#[test]
fn json_malformed_inputs_never_panic() {
    let malformed_cases = [
        "",
        "   \t\r\n  ",
        // Truncated strings & escapes
        "\"",
        "\"hello",
        "\"hello\\",
        "\"hello\\u",
        "\"hello\\u1",
        "\"hello\\u12",
        "\"hello\\u123",
        "\"hello\\uD83D",
        "\"hello\\uD83D\\",
        "\"hello\\uD83D\\u",
        "\"hello\\uD83D\\uDE",
        // Invalid hex & surrogate escapes
        "\"\\uZZZZ\"",
        "\"\\u123G\"",
        "\"\\uD800\"",
        "\"\\uD800\\u0041\"",
        "\"\\uDC00\"",
        "\"\\uDFFF\"",
        "\"\\x41\"",
        "\"\\a\"",
        // Trailing commas
        "[1,]",
        "[1, 2, ]",
        "{\"a\": 1,}",
        "{\"a\": 1, \"b\": 2, }",
        "[,]",
        "{,}",
        // Unclosed braces / brackets / missing colons
        "{",
        "[",
        "{\"a\"",
        "{\"a\":",
        "{\"a\": 1",
        "[1, 2",
        "[[1]",
        "{\"a\": [1, 2}",
        "{\"a\" 1}",
        "{1: 2}",
        // Invalid numbers & literals
        "-",
        "+1",
        "01",
        "-01",
        ".5",
        "1.",
        "1e",
        "1e+",
        "1e-",
        "NaN",
        "Infinity",
        "nul",
        "tru",
        "fals",
        "true false",
        "{} []",
        "]",
        "}",
    ];

    for case in malformed_cases {
        let res = parse_json(case);
        assert!(res.is_err(), "malformed JSON should fail: {:?}", case);
    }

    // Deterministic byte-level fuzzing around a valid JSON payload (zero panics)
    let seed_json = br#"{"id":123,"arr":[true,false,null,-1.5e2],"s":"a\n\uD83D\uDE80"}"#;
    let mut state: u64 = 0xCAFE_BABE_1234_5678;
    let mut next_u64 = || {
        state = state.wrapping_mul(6364136223846793005).wrapping_add(1);
        state
    };
    for i in 0..500 {
        let mut mutated = seed_json.to_vec();
        let len = mutated.len();
        match i % 3 {
            0 => {
                // Truncate at various offsets
                let cut = (next_u64() as usize) % (len + 1);
                mutated.truncate(cut);
            }
            1 => {
                // Mutate 1..=4 bytes
                let flips = 1 + ((next_u64() as usize) % 4);
                for _ in 0..flips {
                    let idx = (next_u64() as usize) % len;
                    mutated[idx] = (next_u64() & 0xFF) as u8;
                }
            }
            _ => {
                // Random ASCII-ish bytes
                let rlen = (next_u64() as usize) % 64;
                mutated = (0..rlen).map(|_| ((next_u64() % 96) + 32) as u8).collect();
            }
        }
        if let Ok(s) = std::str::from_utf8(&mutated) {
            let _ = parse_json(s);
        }
    }
}

// ---------------------------------------------------------------------------
// 2. FIPS 180-4 SHA-256 & SHA-1 multi-block + RFC 6455 websocket_accept_key
// ---------------------------------------------------------------------------

#[test]
fn fips_180_4_sha256_multiblock_vectors() {
    // 56-byte (1 block after padding -> wait: 56 + 1 + 8 = 65 -> 2 blocks!)
    let v56 = b"abcdbcdecdefdefgefghfghighijhijkijkljklmklmnlmnomnopnopq";
    assert_eq!(
        hex_encode(&sha256(v56)),
        "248d6a61d20638b8e5c026930c3e6039a33ce45964ff2167f6ecedd419db06c1"
    );

    // 112-byte (>64 bytes, 2 blocks) NIST FIPS 180-4 / CAVP vector
    let v112 = b"abcdefghbcdefghicdefghijdefghijkefghijklfghijklmghijklmnhijklmnoijklmnopjklmnopqklmnopqrlmnopqrsmnopqrstnopqrstu";
    assert_eq!(v112.len(), 112);
    assert_eq!(
        hex_encode(&sha256(v112)),
        "cf5b16a778af8380036ce59e7b0492370b249b11e8f07a51afac45037afee9d1"
    );

    // >128 bytes: 1,000,000 'a's (FIPS 180-4 standard long message vector)
    let million_a = vec![b'a'; 1_000_000];
    assert_eq!(
        hex_encode(&sha256(&million_a)),
        "cdc76e5c9914fb9281a1c7e284d73e67f1809a48a497200e046d39ccc7112cd0"
    );
}

#[test]
fn fips_180_4_sha1_multiblock_and_rfc6455_accept() {
    // Empty vector
    assert_eq!(
        hex_encode(&sha1(b"")),
        "da39a3ee5e6b4b0d3255bfef95601890afd80709"
    );

    // 56-byte (2 blocks after padding)
    let v56 = b"abcdbcdecdefdefgefghfghighijhijkijkljklmklmnlmnomnopnopq";
    assert_eq!(
        hex_encode(&sha1(v56)),
        "84983e441c3bd26ebaae4aa1f95129e5e54670f1"
    );

    // 112-byte (>64 bytes)
    let v112 = b"abcdefghbcdefghicdefghijdefghijkefghijklfghijklmghijklmnhijklmnoijklmnopjklmnopqklmnopqrlmnopqrsmnopqrstnopqrstu";
    assert_eq!(
        hex_encode(&sha1(v112)),
        "a49b2446a02c645bf419f995b67091253a04a259"
    );

    // >128 bytes: 1,000,000 'a's (FIPS 180-4 SHA-1 long vector)
    let million_a = vec![b'a'; 1_000_000];
    assert_eq!(
        hex_encode(&sha1(&million_a)),
        "34aa973cd4c4daa4f61eeb2bdbad27316534016f"
    );

    // RFC 6455 Section 1.3 & 4.2.2 WebSocket handshake accept key
    assert_eq!(
        websocket_accept_key("dGhlIHNhbXBsZSBub25jZQ=="),
        "s3pPLMBiTxaQ9kYGzzhZRbK+xOo="
    );
    assert_eq!(
        websocket_accept_key("  dGhlIHNhbXBsZSBub25jZQ==\r\n"),
        "s3pPLMBiTxaQ9kYGzzhZRbK+xOo="
    );

    // Cross-check arbitrary 16-byte nonce
    let key = base64_encode(&[1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13, 14, 15, 16]);
    let expected_raw = format!("{}258EAFA5-E914-47DA-95CA-C5AB0DC85B11", key);
    let expected = base64_encode(&sha1(expected_raw.as_bytes()));
    assert_eq!(websocket_accept_key(&key), expected);
}

// ---------------------------------------------------------------------------
// 3. PNG encode -> decode RGBA pixel-exact & corrupt PNG fuzzing
// ---------------------------------------------------------------------------

fn make_gradient_rgba(width: u32, height: u32) -> Vec<u8> {
    let mut rgba = Vec::with_capacity((width as usize) * (height as usize) * 4);
    for y in 0..height {
        for x in 0..width {
            let r = ((x * 255) / width.max(1)) as u8;
            let g = ((y * 255) / height.max(1)) as u8;
            let b = (((x ^ y) * 17) & 0xFF) as u8;
            let a = if (x + y) % 5 == 0 { 128 } else { 255 };
            rgba.extend_from_slice(&[r, g, b, a]);
        }
    }
    rgba
}

#[test]
fn png_encode_decode_pixel_exact_sizes() {
    for (w, h) in [(1u32, 1u32), (17, 13), (128, 96), (256, 128)] {
        let rgba = make_gradient_rgba(w, h);
        let encoded = encode_png_rgba(w, h, &rgba).expect("PNG encode failed");
        assert_eq!(
            &encoded[0..8],
            &[0x89, 0x50, 0x4E, 0x47, 0x0D, 0x0A, 0x1A, 0x0A]
        );
        let (dw, dh, decoded) = decode_png_rgba(&encoded).expect("PNG decode failed");
        assert_eq!((dw, dh), (w, h));
        assert_eq!(decoded.len(), rgba.len());
        assert_eq!(decoded, rgba, "pixel mismatch for {}x{}", w, h);
    }

    // Invalid encoder arguments
    assert!(encode_png_rgba(0, 10, &[]).is_err());
    assert!(encode_png_rgba(10, 0, &[]).is_err());
    assert!(encode_png_rgba(2, 2, &[0u8; 15]).is_err());
}

fn build_png_with_chunks(ihdr: &[u8], idat: &[u8]) -> Vec<u8> {
    let mut out = vec![0x89, 0x50, 0x4E, 0x47, 0x0D, 0x0A, 0x1A, 0x0A];
    for (ctype, data) in [(b"IHDR", ihdr), (b"IDAT", idat), (b"IEND", &[][..])] {
        out.extend_from_slice(&(data.len() as u32).to_be_bytes());
        out.extend_from_slice(ctype);
        out.extend_from_slice(data);
        out.extend_from_slice(&[0, 0, 0, 0]); // dummy CRC (decoder skips CRC check)
    }
    out
}

#[test]
fn png_corrupt_inputs_never_panic() {
    let valid = encode_png_rgba(8, 8, &make_gradient_rgba(8, 8)).unwrap();

    // Truncations of valid PNG
    for cut in 0..valid.len() {
        let _ = decode_png_rgba(&valid[..cut]);
    }

    // Crafted malformed PNGs
    let bad_sig = b"NOTAPNG\x00\x00\x00\x00";
    assert!(decode_png_rgba(bad_sig).is_err());

    // Zero dimensions in IHDR
    let ihdr_zero = [0, 0, 0, 0, 0, 0, 0, 1, 8, 6, 0, 0, 0];
    assert!(decode_png_rgba(&build_png_with_chunks(&ihdr_zero, &[0x78, 0x01, 1, 0, 0, 0, 0, 0])).is_err());

    // Huge dimensions in IHDR (overflow check)
    let ihdr_huge = [0x80, 0, 0, 0, 0x80, 0, 0, 0, 8, 6, 0, 0, 0];
    assert!(decode_png_rgba(&build_png_with_chunks(&ihdr_huge, &[0x78, 0x01, 1, 0, 0, 0xFF, 0xFF, 0, 0, 0, 1])).is_err());

    // Unsupported bit depth & color type
    let ihdr_bad_depth = [0, 0, 0, 1, 0, 0, 0, 1, 16, 6, 0, 0, 0];
    assert!(decode_png_rgba(&build_png_with_chunks(&ihdr_bad_depth, &[0x78, 0x01, 0, 0, 0, 0])).is_err());
    let ihdr_bad_color = [0, 0, 0, 1, 0, 0, 0, 1, 8, 3, 0, 0, 0];
    assert!(decode_png_rgba(&build_png_with_chunks(&ihdr_bad_color, &[0x78, 0x01, 0, 0, 0, 0])).is_err());

    // Invalid zlib CMF
    let ihdr_1x1 = [0, 0, 0, 1, 0, 0, 0, 1, 8, 6, 0, 0, 0];
    assert!(decode_png_rgba(&build_png_with_chunks(&ihdr_1x1, &[0x79, 0x01, 0, 0, 0, 0, 0, 0])).is_err());

    // Invalid DEFLATE BTYPE=3
    assert!(decode_png_rgba(&build_png_with_chunks(&ihdr_1x1, &[0x78, 0x01, 0b0000_0111, 0, 0, 0, 1])).is_err());

    // Dynamic Huffman (BTYPE=2) with oversubscribed code lengths
    let mut dyn_oversub = vec![0x78, 0x01];
    // bfinal=1, btype=2 (bits: 1, 0, 1 -> 0b101), hlit=0 (5 bits), hdist=0 (5 bits), hclen=15 (4 bits -> 19)
    // Plus 19 * 3 bits of code_len = 1 (0b001 repeated)
    dyn_oversub.extend_from_slice(&[0x05, 0xF0, 0x49, 0x92, 0x24, 0x49, 0x92, 0x24, 0x49, 0x92, 0x24, 0, 0, 0, 0]);
    assert!(decode_png_rgba(&build_png_with_chunks(&ihdr_1x1, &dyn_oversub)).is_err());

    // Unknown PNG filter type (5)
    let bad_filter_zlib = [
        0x78, 0x01,
        0x01, 0x05, 0x00, 0xFA, 0xFF, // stored block len=5
        5, 0, 0, 0, 0,                // filter=5, 1 RGBA pixel
        0, 0, 0, 1,
    ];
    assert!(decode_png_rgba(&build_png_with_chunks(&ihdr_1x1, &bad_filter_zlib)).is_err());

    // Deterministic mutation fuzzing over valid PNG
    let mut state: u64 = 0xDEAD_BEEF_9876_5432;
    let mut next_u64 = || {
        state = state.wrapping_mul(6364136223846793005).wrapping_add(1);
        state
    };
    for _ in 0..300 {
        let mut mutated = valid.clone();
        // Skip first 8 signature bytes half the time so we exercise chunk & deflate parsing deeply
        let start_idx = if next_u64() % 2 == 0 { 8 } else { 0 };
        let flips = 1 + ((next_u64() as usize) % 6);
        for _ in 0..flips {
            let idx = start_idx + ((next_u64() as usize) % (mutated.len() - start_idx));
            mutated[idx] = (next_u64() & 0xFF) as u8;
        }
        let _ = decode_png_rgba(&mutated);
    }
}

// ---------------------------------------------------------------------------
// 4. Animated GIF89a multi-frame encode header/extension/trailer validation
// ---------------------------------------------------------------------------

#[test]
fn gif89a_multiframe_structure_validation() {
    let w: u16 = 8;
    let h: u16 = 6;
    let px_count = (w as usize) * (h as usize);
    let mut frame1 = Vec::with_capacity(px_count * 4);
    let mut frame2 = Vec::with_capacity(px_count * 4);
    let mut frame3 = Vec::with_capacity(px_count * 4);
    for i in 0..px_count {
        frame1.extend_from_slice(&[(i * 7) as u8, 0, 0, 255]);
        frame2.extend_from_slice(&[0, (i * 11) as u8, 0, 255]);
        frame3.extend_from_slice(&[0, 0, (i * 13) as u8, 255]);
    }

    let delay_cs: u16 = 25;
    let gif = encode_animated_gif_rgba(w, h, &[frame1, frame2, frame3], delay_cs)
        .expect("GIF encode failed");

    // 1. Header: GIF89a (bytes 0..6)
    assert_eq!(&gif[0..6], b"GIF89a");

    // 2. Logical Screen Descriptor (bytes 6..13)
    assert_eq!(u16::from_le_bytes([gif[6], gif[7]]), w);
    assert_eq!(u16::from_le_bytes([gif[8], gif[9]]), h);
    assert_eq!(gif[10], 0xF7); // GCT=1, 8bpp, 256 colors
    assert_eq!(gif[11], 0); // Background index
    assert_eq!(gif[12], 0); // Pixel aspect ratio

    // 3. Global Color Table (256 * 3 = 768 bytes -> bytes 13..781)
    let mut pos = 13 + 256 * 3;

    // 4. Netscape 2.0 Application Extension
    let expected_netscape = [
        0x21, 0xFF, 0x0B, b'N', b'E', b'T', b'S', b'C', b'A', b'P', b'E', b'2', b'.', b'0',
        0x03, 0x01, 0x00, 0x00, 0x00,
    ];
    assert_eq!(&gif[pos..pos + expected_netscape.len()], &expected_netscape);
    pos += expected_netscape.len();

    // 5. Walk all 3 frames: Graphic Control Extension + Image Descriptor + Table Based Image Data
    for frame_idx in 0..3 {
        // Graphic Control Extension (8 bytes)
        assert_eq!(gif[pos], 0x21, "frame {} GCE introducer", frame_idx);
        assert_eq!(gif[pos + 1], 0xF9, "frame {} GCE label", frame_idx);
        assert_eq!(gif[pos + 2], 0x04, "frame {} GCE size", frame_idx);
        assert_eq!(
            u16::from_le_bytes([gif[pos + 4], gif[pos + 5]]),
            delay_cs,
            "frame {} delay_cs",
            frame_idx
        );
        assert_eq!(gif[pos + 7], 0x00, "frame {} GCE terminator", frame_idx);
        pos += 8;

        // Image Descriptor (10 bytes)
        assert_eq!(gif[pos], 0x2C, "frame {} image separator", frame_idx);
        assert_eq!(u16::from_le_bytes([gif[pos + 5], gif[pos + 6]]), w);
        assert_eq!(u16::from_le_bytes([gif[pos + 7], gif[pos + 8]]), h);
        assert_eq!(gif[pos + 9], 0x00); // no local color table
        pos += 10;

        // Table Based Image Data: LZW minimum code size (8) + sub-blocks ending in 0x00
        assert_eq!(
            gif[pos], 8,
            "frame {} missing/invalid LZW minimum code size byte (expected 8, found {})",
            frame_idx, gif[pos]
        );
        pos += 1;
        loop {
            let sub_len = gif[pos] as usize;
            pos += 1;
            if sub_len == 0 {
                break;
            }
            pos += sub_len;
            assert!(pos < gif.len(), "frame {} sub-block overran buffer", frame_idx);
        }
    }

    // 6. Trailer (0x3B) at exact end
    assert_eq!(pos + 1, gif.len(), "unexpected trailing bytes after frames");
    assert_eq!(gif[pos], 0x3B);

    // Larger 32x32 multi-frame GIF exercising multi-sub-block (>255B) LZW and code-width growth
    let big_px = 32usize * 32usize;
    let big_frames: Vec<Vec<u8>> = (0..3u8)
        .map(|f| {
            let mut buf = Vec::with_capacity(big_px * 4);
            for y in 0..32u8 {
                for x in 0..32u8 {
                    buf.extend_from_slice(&[
                        x.wrapping_mul(17).wrapping_add(y.wrapping_mul(31)).wrapping_add(f * 51),
                        y.wrapping_mul(23).wrapping_add(x.wrapping_mul(7)).wrapping_add(f * 19),
                        (x ^ y).wrapping_mul(13).wrapping_add(f * 37),
                        255,
                    ]);
                }
            }
            buf
        })
        .collect();
    let big_gif = encode_animated_gif_rgba(32, 32, &big_frames, 10).expect("32x32 GIF encode failed");
    assert_eq!(&big_gif[0..6], b"GIF89a");
    assert_eq!(*big_gif.last().unwrap(), 0x3B);

    // Error handling checks
    assert!(encode_animated_gif_rgba(0, 4, &[vec![0; 16]], 10).is_err());
    assert!(encode_animated_gif_rgba(4, 0, &[vec![0; 16]], 10).is_err());
    assert!(encode_animated_gif_rgba(4, 4, &[], 10).is_err());
    assert!(encode_animated_gif_rgba(4, 4, &[vec![0; 10]], 10).is_err());
}

// ---------------------------------------------------------------------------
// 5. Live loopback TcpListener HTTP/1.1 + WebSocket upgrade + 65536B round-trip
// ---------------------------------------------------------------------------

#[test]
fn loopback_http_and_websocket_65536_payload_roundtrip() {
    let listener = TcpListener::bind("127.0.0.1:0").expect("bind loopback");
    let addr = listener.local_addr().unwrap();

    let server_handle = thread::spawn(move || {
        // Connection 1: HTTP/1.1 POST JSON echo
        {
            let (mut stream, _) = listener.accept().expect("accept http");
            let req = read_http_request(&mut stream, 1024 * 1024)
                .expect("read http req")
                .expect("expected request");
            assert_eq!(req.method, "POST");
            assert_eq!(req.path, "/api/ping");
            assert_eq!(req.query_param("mode").as_deref(), Some("fast"));
            assert_eq!(req.header("x-custom"), Some("rustflow"));
            let body_json = parse_json(std::str::from_utf8(&req.body).unwrap()).unwrap();
            let mut resp_obj = JsonValue::obj();
            resp_obj.insert("ok", JsonValue::Bool(true));
            resp_obj.insert(
                "echo",
                body_json.get("msg").cloned().unwrap_or(JsonValue::Null),
            );
            HttpResponse::json(200, to_json_string(&resp_obj))
                .write_to(&mut stream)
                .expect("write http resp");
        }

        // Connection 2: WebSocket upgrade + 65536-byte payload + 65535-byte payload + Close
        {
            let (mut stream, _) = listener.accept().expect("accept ws");
            let req = read_http_request(&mut stream, 4096)
                .expect("read ws upgrade req")
                .expect("expected ws req");
            assert!(req.is_websocket_upgrade());
            upgrade_websocket(&req, &mut stream).expect("ws upgrade failed");

            // Frame 1: 65536-byte Binary (uses 64-bit extended payload length 127)
            let f1 = read_ws_frame(&mut stream).expect("read 65536B frame");
            assert_eq!(f1.opcode, WsOpcode::Binary);
            assert_eq!(f1.payload.len(), 65536);
            write_ws_frame(&mut stream, WsOpcode::Binary, &f1.payload, None)
                .expect("echo 65536B frame");

            // Frame 2: 65535-byte Text (uses 16-bit extended payload length 126)
            let f2 = read_ws_frame(&mut stream).expect("read 65535B frame");
            assert_eq!(f2.opcode, WsOpcode::Text);
            assert_eq!(f2.payload.len(), 65535);
            write_ws_frame(&mut stream, WsOpcode::Text, &f2.payload, None)
                .expect("echo 65535B frame");

            // Frame 3: Close
            let f3 = read_ws_frame(&mut stream).expect("read close frame");
            assert_eq!(f3.opcode, WsOpcode::Close);
            write_ws_frame(&mut stream, WsOpcode::Close, &f3.payload, None)
                .expect("echo close frame");
        }
    });

    // Client 1: HTTP/1.1 POST
    {
        let mut client = TcpStream::connect(addr).expect("connect http");
        let payload = br#"{"msg":"hello-stdx"}"#;
        let raw_req = format!(
            "POST /api/ping?mode=fast HTTP/1.1\r\n\
             Host: {}\r\n\
             X-Custom: rustflow\r\n\
             Content-Length: {}\r\n\
             Connection: close\r\n\
             \r\n",
            addr,
            payload.len()
        );
        client.write_all(raw_req.as_bytes()).unwrap();
        client.write_all(payload).unwrap();
        client.flush().unwrap();

        let mut raw_resp = Vec::new();
        client.read_to_end(&mut raw_resp).unwrap();
        let resp_str = String::from_utf8(raw_resp).unwrap();
        assert!(resp_str.starts_with("HTTP/1.1 200 OK\r\n"));
        assert!(resp_str.contains("X-Content-Type-Options: nosniff\r\n"));
        let (_, body) = resp_str.split_once("\r\n\r\n").unwrap();
        let parsed = parse_json(body).unwrap();
        assert_eq!(parsed.get_bool("ok"), Some(true));
        assert_eq!(parsed.get_str("echo"), Some("hello-stdx"));
    }

    // Client 2: WebSocket handshake + verify Sec-WebSocket-Accept + 65536B round-trip
    {
        let mut ws = TcpStream::connect(addr).expect("connect ws");
        let client_key = "dGhlIHNhbXBsZSBub25jZQ==";
        let hs = format!(
            "GET /ws/collab HTTP/1.1\r\n\
             Host: {}\r\n\
             Upgrade: websocket\r\n\
             Connection: Upgrade\r\n\
             Sec-WebSocket-Key: {}\r\n\
             Sec-WebSocket-Version: 13\r\n\
             \r\n",
            addr, client_key
        );
        ws.write_all(hs.as_bytes()).unwrap();
        ws.flush().unwrap();

        let mut hs_resp = Vec::new();
        let mut b = [0u8; 1];
        loop {
            ws.read_exact(&mut b).unwrap();
            hs_resp.push(b[0]);
            if hs_resp.ends_with(b"\r\n\r\n") {
                break;
            }
        }
        let hs_str = String::from_utf8(hs_resp).unwrap();
        assert!(hs_str.starts_with("HTTP/1.1 101 Switching Protocols\r\n"));
        let expected_accept = websocket_accept_key(client_key);
        assert!(
            hs_str.contains(&format!("Sec-WebSocket-Accept: {}\r\n", expected_accept)),
            "missing/wrong Sec-WebSocket-Accept in: {}",
            hs_str
        );

        // Send 65536-byte masked Binary frame
        let big_payload: Vec<u8> = (0..65536).map(|i| ((i * 131 + 7) & 0xFF) as u8).collect();
        let mask1 = Some([0xA1, 0xB2, 0xC3, 0xD4]);
        write_ws_frame(&mut ws, WsOpcode::Binary, &big_payload, mask1).unwrap();
        let echo1 = read_ws_frame(&mut ws).unwrap();
        assert_eq!(echo1.opcode, WsOpcode::Binary);
        assert_eq!(echo1.payload.len(), 65536);
        assert_eq!(echo1.payload, big_payload);

        // Send 65535-byte masked Text frame
        let text_payload = vec![b'Z'; 65535];
        let mask2 = Some([0x11, 0x22, 0x33, 0x44]);
        write_ws_frame(&mut ws, WsOpcode::Text, &text_payload, mask2).unwrap();
        let echo2 = read_ws_frame(&mut ws).unwrap();
        assert_eq!(echo2.opcode, WsOpcode::Text);
        assert_eq!(echo2.payload, text_payload);

        // Send Close frame
        write_ws_frame(&mut ws, WsOpcode::Close, &[0x03, 0xE8], mask1).unwrap();
        let echo3 = read_ws_frame(&mut ws).unwrap();
        assert_eq!(echo3.opcode, WsOpcode::Close);
        assert_eq!(echo3.payload, &[0x03, 0xE8]);
    }

    server_handle.join().unwrap();
}
