//! JSON parser, value representation, and serializer (RFC 8259 compliant).
//! Zero external crates, 100% pure Rust `std`.

use std::fmt::Write as _;

#[derive(Debug, Clone, PartialEq)]
pub enum JsonValue {
    Null,
    Bool(bool),
    Number(f64),
    Str(String),
    Array(Vec<JsonValue>),
    Object(Vec<(String, JsonValue)>),
}

impl JsonValue {
    pub fn obj() -> Self {
        JsonValue::Object(Vec::new())
    }

    pub fn insert(&mut self, key: impl Into<String>, val: JsonValue) {
        if let JsonValue::Object(map) = self {
            map.push((key.into(), val));
        }
    }

    pub fn get(&self, key: &str) -> Option<&JsonValue> {
        if let JsonValue::Object(map) = self {
            for (k, v) in map {
                if k == key {
                    return Some(v);
                }
            }
        }
        None
    }

    pub fn as_str(&self) -> Option<&str> {
        match self {
            JsonValue::Str(s) => Some(s),
            _ => None,
        }
    }

    pub fn as_f64(&self) -> Option<f64> {
        match self {
            JsonValue::Number(n) => Some(*n),
            _ => None,
        }
    }

    pub fn as_f32(&self) -> Option<f32> {
        self.as_f64().map(|n| n as f32)
    }

    pub fn as_i64(&self) -> Option<i64> {
        self.as_f64().map(|n| n as i64)
    }

    pub fn as_u64(&self) -> Option<u64> {
        self.as_f64().map(|n| n as u64)
    }

    pub fn as_usize(&self) -> Option<usize> {
        self.as_f64().map(|n| n as usize)
    }

    pub fn as_bool(&self) -> Option<bool> {
        match self {
            JsonValue::Bool(b) => Some(*b),
            _ => None,
        }
    }

    pub fn as_array(&self) -> Option<&[JsonValue]> {
        match self {
            JsonValue::Array(arr) => Some(arr),
            _ => None,
        }
    }

    pub fn as_object(&self) -> Option<&[(String, JsonValue)]> {
        match self {
            JsonValue::Object(obj) => Some(obj),
            _ => None,
        }
    }

    pub fn get_str(&self, key: &str) -> Option<&str> {
        self.get(key).and_then(|v| v.as_str())
    }

    pub fn get_f32(&self, key: &str) -> Option<f32> {
        self.get(key).and_then(|v| v.as_f32())
    }

    pub fn get_u64(&self, key: &str) -> Option<u64> {
        self.get(key).and_then(|v| v.as_u64())
    }

    pub fn get_i32(&self, key: &str) -> Option<i32> {
        self.get(key).and_then(|v| v.as_f64()).map(|n| n as i32)
    }

    pub fn get_bool(&self, key: &str) -> Option<bool> {
        self.get(key).and_then(|v| v.as_bool())
    }
}

struct Parser<'a> {
    bytes: &'a [u8],
    pos: usize,
    depth: usize,
}

impl<'a> Parser<'a> {
    fn new(input: &'a str) -> Self {
        Self {
            bytes: input.as_bytes(),
            pos: 0,
            depth: 0,
        }
    }

    fn peek(&self) -> Option<u8> {
        self.bytes.get(self.pos).copied()
    }

    fn next_byte(&mut self) -> Option<u8> {
        let b = self.bytes.get(self.pos).copied();
        if b.is_some() {
            self.pos += 1;
        }
        b
    }

    fn skip_whitespace(&mut self) {
        while let Some(b) = self.peek() {
            if b == b' ' || b == b'\t' || b == b'\n' || b == b'\r' {
                self.pos += 1;
            } else {
                break;
            }
        }
    }

    fn parse_value(&mut self) -> Result<JsonValue, String> {
        self.skip_whitespace();
        let b = self.peek().ok_or_else(|| "Unexpected EOF while parsing JSON".to_string())?;
        match b {
            b'n' => self.parse_null(),
            b't' | b'f' => self.parse_bool(),
            b'"' => self.parse_string_escaped().map(JsonValue::Str),
            b'[' => self.parse_array(),
            b'{' => self.parse_object(),
            b'-' | b'0'..=b'9' => self.parse_number(),
            _ => Err(format!("Unexpected character '{}' at byte position {}", b as char, self.pos)),
        }
    }

    fn parse_null(&mut self) -> Result<JsonValue, String> {
        if self.bytes.get(self.pos..self.pos + 4) == Some(b"null") {
            self.pos += 4;
            Ok(JsonValue::Null)
        } else {
            Err("Expected 'null'".to_string())
        }
    }

    fn parse_bool(&mut self) -> Result<JsonValue, String> {
        if self.bytes.get(self.pos..self.pos + 4) == Some(b"true") {
            self.pos += 4;
            Ok(JsonValue::Bool(true))
        } else if self.bytes.get(self.pos..self.pos + 5) == Some(b"false") {
            self.pos += 5;
            Ok(JsonValue::Bool(false))
        } else {
            Err("Expected boolean ('true' or 'false')".to_string())
        }
    }

    fn parse_hex_4(&mut self) -> Result<u16, String> {
        if self.pos + 4 > self.bytes.len() {
            return Err("Unexpected EOF in \\uXXXX escape".to_string());
        }
        let slice = &self.bytes[self.pos..self.pos + 4];
        self.pos += 4;
        let s = std::str::from_utf8(slice).map_err(|_| "Invalid hex in \\uXXXX")?;
        u16::from_str_radix(s, 16).map_err(|_| format!("Invalid hex digits in \\uXXXX: {}", s))
    }

    fn parse_array(&mut self) -> Result<JsonValue, String> {
        if self.depth >= 256 {
            return Err("max JSON nesting depth exceeded".into());
        }
        self.depth += 1;
        let res = (|| {
            if self.next_byte() != Some(b'[') {
                return Err("Expected '['".to_string());
            }
            self.skip_whitespace();
            let mut arr = Vec::new();
            if self.peek() == Some(b']') {
                self.next_byte();
                return Ok(JsonValue::Array(arr));
            }

            loop {
                arr.push(self.parse_value()?);
                self.skip_whitespace();
                match self.next_byte() {
                    Some(b',') => self.skip_whitespace(),
                    Some(b']') => break,
                    Some(other) => return Err(format!("Expected ',' or '}}', found '{}'", other as char)),
                    None => return Err("Unterminated array".to_string()),
                }
            }
            Ok(JsonValue::Array(arr))
        })();
        self.depth -= 1;
        res
    }

    fn parse_object(&mut self) -> Result<JsonValue, String> {
        if self.depth >= 256 {
            return Err("max JSON nesting depth exceeded".into());
        }
        self.depth += 1;
        let res = (|| {
            if self.next_byte() != Some(b'{') {
                return Err("Expected '{'".to_string());
            }
            self.skip_whitespace();
            let mut obj = Vec::new();
            if self.peek() == Some(b'}') {
                self.next_byte();
                return Ok(JsonValue::Object(obj));
            }

            loop {
                self.skip_whitespace();
                if self.peek() != Some(b'"') {
                    return Err("Expected string key in object".to_string());
                }
                let key = self.parse_string_escaped()?;
                self.skip_whitespace();
                if self.next_byte() != Some(b':') {
                    return Err("Expected ':' after object key".to_string());
                }
                self.skip_whitespace();
                let val = self.parse_value()?;
                obj.push((key, val));
                self.skip_whitespace();
                match self.next_byte() {
                    Some(b',') => self.skip_whitespace(),
                    Some(b'}') => break,
                    Some(other) => return Err(format!("Expected ',' or '}}', found '{}'", other as char)),
                    None => return Err("Unterminated object".to_string()),
                }
            }
            Ok(JsonValue::Object(obj))
        })();
        self.depth -= 1;
        res
    }

    fn parse_number(&mut self) -> Result<JsonValue, String> {
        let start = self.pos;
        if self.peek() == Some(b'-') {
            self.pos += 1;
        }
        if self.peek() == Some(b'0') {
            self.pos += 1;
        } else if matches!(self.peek(), Some(b'1'..=b'9')) {
            while matches!(self.peek(), Some(b'0'..=b'9')) {
                self.pos += 1;
            }
        } else {
            return Err("Invalid number".to_string());
        }

        if self.peek() == Some(b'.') {
            self.pos += 1;
            if !matches!(self.peek(), Some(b'0'..=b'9')) {
                return Err("Expected digit after decimal point".to_string());
            }
            while matches!(self.peek(), Some(b'0'..=b'9')) {
                self.pos += 1;
            }
        }

        if matches!(self.peek(), Some(b'e' | b'E')) {
            self.pos += 1;
            if matches!(self.peek(), Some(b'+' | b'-')) {
                self.pos += 1;
            }
            if !matches!(self.peek(), Some(b'0'..=b'9')) {
                return Err("Expected digit in exponent".to_string());
            }
            while matches!(self.peek(), Some(b'0'..=b'9')) {
                self.pos += 1;
            }
        }

        let num_str = std::str::from_utf8(&self.bytes[start..self.pos])
            .map_err(|_| "Invalid number encoding")?;
        let n = num_str
            .parse::<f64>()
            .map_err(|e| format!("Failed to parse number '{}': {}", num_str, e))?;
        Ok(JsonValue::Number(n))
    }

    fn parse_string_escaped(&mut self) -> Result<String, String> {
        if self.next_byte() != Some(b'"') {
            return Err("Expected opening quote for string".to_string());
        }

        let mut result = String::new();
        let mut start = self.pos;

        while self.pos < self.bytes.len() {
            let b = self.bytes[self.pos];
            self.pos += 1;

            if b == b'"' {
                let slice = std::str::from_utf8(&self.bytes[start..self.pos - 1])
                    .map_err(|e| format!("Invalid UTF-8 in string: {}", e))?;
                result.push_str(slice);
                return Ok(result);
            }

            if b == b'\\' {
                let slice = std::str::from_utf8(&self.bytes[start..self.pos - 1])
                    .map_err(|e| format!("Invalid UTF-8 in string: {}", e))?;
                result.push_str(slice);

                let esc = self.next_byte().ok_or_else(|| "Unterminated escape sequence".to_string())?;
                match esc {
                    b'"' => result.push('"'),
                    b'\\' => result.push('\\'),
                    b'/' => result.push('/'),
                    b'b' => result.push('\x08'),
                    b'f' => result.push('\x0c'),
                    b'n' => result.push('\n'),
                    b'r' => result.push('\r'),
                    b't' => result.push('\t'),
                    b'u' => {
                        let hex_val = self.parse_hex_4()?;
                        if (0xD800..=0xDBFF).contains(&hex_val) {
                            if self.bytes.get(self.pos..self.pos + 2) == Some(b"\\u") {
                                self.pos += 2;
                                let low_val = self.parse_hex_4()?;
                                if (0xDC00..=0xDFFF).contains(&low_val) {
                                    let cp = 0x10000 + (((hex_val - 0xD800) as u32) << 10) + ((low_val - 0xDC00) as u32);
                                    if let Some(ch) = char::from_u32(cp) {
                                        result.push(ch);
                                    } else {
                                        return Err("Invalid Unicode scalar value from surrogate pair".to_string());
                                    }
                                } else {
                                    return Err("Expected low surrogate after high surrogate".to_string());
                                }
                            } else {
                                return Err("Expected low surrogate after high surrogate".to_string());
                            }
                        } else if let Some(ch) = char::from_u32(hex_val as u32) {
                            result.push(ch);
                        } else {
                            return Err("Invalid Unicode scalar value".to_string());
                        }
                    }
                    _ => return Err(format!("Invalid escape character '{}'", esc as char)),
                }
                start = self.pos;
            }
        }
        Err("Unterminated string".to_string())
    }
}

pub fn parse_json(input: &str) -> Result<JsonValue, String> {
    let mut parser = Parser::new(input);
    parser.skip_whitespace();
    let val = parser.parse_value()?;
    parser.skip_whitespace();
    if parser.pos < parser.bytes.len() {
        return Err(format!("Unexpected trailing garbage at byte position {}", parser.pos));
    }
    Ok(val)
}

pub fn to_json_string(val: &JsonValue) -> String {
    let mut out = String::with_capacity(128);
    serialize_compact(val, &mut out);
    out
}

fn serialize_compact(val: &JsonValue, out: &mut String) {
    match val {
        JsonValue::Null => out.push_str("null"),
        JsonValue::Bool(true) => out.push_str("true"),
        JsonValue::Bool(false) => out.push_str("false"),
        JsonValue::Number(n) => {
            if n.is_finite() && n.fract() == 0.0 && n.abs() < 1e15 {
                let _ = write!(out, "{}", *n as i64);
            } else if n.is_finite() {
                let _ = write!(out, "{}", n);
            } else {
                out.push_str("0");
            }
        }
        JsonValue::Str(s) => serialize_string(s, out),
        JsonValue::Array(arr) => {
            out.push('[');
            for (i, item) in arr.iter().enumerate() {
                if i > 0 {
                    out.push(',');
                }
                serialize_compact(item, out);
            }
            out.push(']');
        }
        JsonValue::Object(obj) => {
            out.push('{');
            for (i, (k, v)) in obj.iter().enumerate() {
                if i > 0 {
                    out.push(',');
                }
                serialize_string(k, out);
                out.push(':');
                serialize_compact(v, out);
            }
            out.push('}');
        }
    }
}

fn serialize_string(s: &str, out: &mut String) {
    out.push('"');
    for c in s.chars() {
        match c {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\x08' => out.push_str("\\b"),
            '\x0c' => out.push_str("\\f"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            ch if ch.is_ascii_control() => {
                let _ = write!(out, "\\u{:04x}", ch as u32);
            }
            ch => out.push(ch),
        }
    }
    out.push('"');
}

pub fn to_json_pretty(val: &JsonValue) -> String {
    let mut out = String::with_capacity(256);
    serialize_pretty(val, 0, &mut out);
    out
}

fn serialize_pretty(val: &JsonValue, indent: usize, out: &mut String) {
    match val {
        JsonValue::Null => out.push_str("null"),
        JsonValue::Bool(true) => out.push_str("true"),
        JsonValue::Bool(false) => out.push_str("false"),
        JsonValue::Number(n) => {
            if n.is_finite() && n.fract() == 0.0 && n.abs() < 1e15 {
                let _ = write!(out, "{}", *n as i64);
            } else if n.is_finite() {
                let _ = write!(out, "{}", n);
            } else {
                out.push_str("0");
            }
        }
        JsonValue::Str(s) => serialize_string(s, out),
        JsonValue::Array(arr) => {
            if arr.is_empty() {
                out.push_str("[]");
            } else {
                out.push_str("[\n");
                let next_indent = indent + 2;
                for (i, item) in arr.iter().enumerate() {
                    if i > 0 {
                        out.push_str(",\n");
                    }
                    for _ in 0..next_indent {
                        out.push(' ');
                    }
                    serialize_pretty(item, next_indent, out);
                }
                out.push('\n');
                for _ in 0..indent {
                    out.push(' ');
                }
                out.push(']');
            }
        }
        JsonValue::Object(obj) => {
            if obj.is_empty() {
                out.push_str("{}");
            } else {
                out.push_str("{\n");
                let next_indent = indent + 2;
                for (i, (k, v)) in obj.iter().enumerate() {
                    if i > 0 {
                        out.push_str(",\n");
                    }
                    for _ in 0..next_indent {
                        out.push(' ');
                    }
                    serialize_string(k, out);
                    out.push_str(": ");
                    serialize_pretty(v, next_indent, out);
                }
                out.push('\n');
                for _ in 0..indent {
                    out.push(' ');
                }
                out.push('}');
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_parse_primitives() {
        assert_eq!(parse_json("null"), Ok(JsonValue::Null));
        assert_eq!(parse_json("true"), Ok(JsonValue::Bool(true)));
        assert_eq!(parse_json("false"), Ok(JsonValue::Bool(false)));
        assert_eq!(parse_json("42"), Ok(JsonValue::Number(42.0)));
        assert_eq!(parse_json("-12.34e+5"), Ok(JsonValue::Number(-1234000.0)));
        assert_eq!(parse_json("\"hello\\nworld\""), Ok(JsonValue::Str("hello\nworld".to_string())));
    }

    #[test]
    fn test_unicode_surrogate_pairs() {
        let json = "\"\\uD83D\\uDE80\"";
        let parsed = parse_json(json).unwrap();
        assert_eq!(parsed, JsonValue::Str("🚀".to_string()));
    }

    #[test]
    fn test_nested_objects_and_arrays() {
        let input = r#"{
            "name": "RustFlow",
            "version": 1,
            "features": ["json", "canvas", "websocket"],
            "active": true,
            "meta": null
        }"#;
        let val = parse_json(input).unwrap();
        assert_eq!(val.get_str("name"), Some("RustFlow"));
        assert_eq!(val.get_u64("version"), Some(1));
        assert_eq!(val.get_bool("active"), Some(true));
        assert!(val.get("meta").unwrap().as_str().is_none());

        let arr = val.get("features").unwrap().as_array().unwrap();
        assert_eq!(arr.len(), 3);
        assert_eq!(arr[0].as_str(), Some("json"));
    }

    #[test]
    fn test_round_trip() {
        let mut obj = JsonValue::obj();
        obj.insert("a", JsonValue::Bool(true));
        obj.insert("b", JsonValue::Number(100.0));
        let compact = to_json_string(&obj);
        let pretty = to_json_pretty(&obj);

        let parsed_compact = parse_json(&compact).unwrap();
        let parsed_pretty = parse_json(&pretty).unwrap();

        assert_eq!(obj, parsed_compact);
        assert_eq!(obj, parsed_pretty);
    }

    #[test]
    fn test_malformed() {
        assert!(parse_json("{").is_err());
        assert!(parse_json("[1, 2,").is_err());
        assert!(parse_json("{\"a\": 1} extra").is_err());
        assert!(parse_json("\"unclosed").is_err());
    }
}
