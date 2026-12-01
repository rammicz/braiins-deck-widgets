//! Minimal, zero-dependency JSON parser supporting both full JSON documents
//! and prefix decoding from embedded Next.js RSC stream slices.

/// Lightweight JSON DOM node.
#[derive(Clone, Debug, PartialEq)]
pub enum JsonValue {
    Null,
    Bool(bool),
    Int(i128),
    Float(f64),
    Str(String),
    Array(Vec<JsonValue>),
    Object(Vec<(String, JsonValue)>),
}

impl JsonValue {
    /// Look up a field by key on a JSON object.
    #[must_use]
    pub fn get(&self, key: &str) -> Option<&JsonValue> {
        let Self::Object(entries) = self else {
            return None;
        };
        entries.iter().find(|(k, _)| k == key).map(|(_, v)| v)
    }

    #[must_use]
    pub fn as_str(&self) -> Option<&str> {
        match self {
            Self::Str(s) => Some(s.as_str()),
            _ => None,
        }
    }

    #[must_use]
    pub fn as_array(&self) -> Option<&[JsonValue]> {
        match self {
            Self::Array(a) => Some(a.as_slice()),
            _ => None,
        }
    }

    #[must_use]
    pub fn as_object(&self) -> Option<&[(String, JsonValue)]> {
        match self {
            Self::Object(o) => Some(o.as_slice()),
            _ => None,
        }
    }

    /// Parse a non-negative integer stored either as a JSON number or a decimal string
    /// (OpenRouter serializes 64-bit token counts as strings in several endpoints).
    #[must_use]
    pub fn as_u128_flex(&self) -> Option<u128> {
        match self {
            Self::Int(n) if *n >= 0 => Some(*n as u128),
            Self::Float(f) if f.is_finite() && *f >= 0.0 => Some(*f as u128),
            Self::Str(s) => s.trim().parse::<u128>().ok(),
            _ => None,
        }
    }

    #[must_use]
    pub fn as_u64_flex(&self) -> Option<u64> {
        self.as_u128_flex().and_then(|v| u64::try_from(v).ok())
    }
}

/// Parse one JSON value starting at byte index 0 of `input`, returning `(value, bytes_consumed)`.
#[must_use]
pub fn parse_prefix(input: &str) -> Option<(JsonValue, usize)> {
    let mut parser = Parser {
        bytes: input.as_bytes(),
        pos: 0,
    };
    parser.skip_ws();
    let val = parser.parse_value(0)?;
    Some((val, parser.pos))
}

/// Parse a complete JSON document.
#[must_use]
pub fn parse_json(input: &str) -> Option<JsonValue> {
    let (val, _) = parse_prefix(input)?;
    Some(val)
}

const MAX_DEPTH: usize = 64;

struct Parser<'a> {
    bytes: &'a [u8],
    pos: usize,
}

impl<'a> Parser<'a> {
    fn peek(&self) -> Option<u8> {
        self.bytes.get(self.pos).copied()
    }

    fn skip_ws(&mut self) {
        while let Some(b) = self.peek() {
            if matches!(b, b' ' | b'\t' | b'\r' | b'\n') {
                self.pos += 1;
            } else {
                break;
            }
        }
    }

    fn parse_value(&mut self, depth: usize) -> Option<JsonValue> {
        if depth > MAX_DEPTH {
            return None;
        }
        self.skip_ws();
        match self.peek()? {
            b'{' => self.parse_object(depth + 1),
            b'[' => self.parse_array(depth + 1),
            b'"' => self.parse_string().map(JsonValue::Str),
            b't' => self.expect_literal(b"true").map(|()| JsonValue::Bool(true)),
            b'f' => self
                .expect_literal(b"false")
                .map(|()| JsonValue::Bool(false)),
            b'n' => self.expect_literal(b"null").map(|()| JsonValue::Null),
            b'-' | b'0'..=b'9' => self.parse_number(),
            _ => None,
        }
    }

    fn expect_literal(&mut self, lit: &[u8]) -> Option<()> {
        if self.bytes.get(self.pos..self.pos + lit.len()) == Some(lit) {
            self.pos += lit.len();
            Some(())
        } else {
            None
        }
    }

    fn parse_object(&mut self, depth: usize) -> Option<JsonValue> {
        self.pos += 1; // '{'
        self.skip_ws();
        let mut entries = Vec::new();
        if self.peek() == Some(b'}') {
            self.pos += 1;
            return Some(JsonValue::Object(entries));
        }
        loop {
            self.skip_ws();
            if self.peek() != Some(b'"') {
                return None;
            }
            let key = self.parse_string()?;
            self.skip_ws();
            if self.peek() != Some(b':') {
                return None;
            }
            self.pos += 1;
            let value = self.parse_value(depth)?;
            entries.push((key, value));
            self.skip_ws();
            match self.peek()? {
                b',' => {
                    self.pos += 1;
                }
                b'}' => {
                    self.pos += 1;
                    return Some(JsonValue::Object(entries));
                }
                _ => return None,
            }
        }
    }

    fn parse_array(&mut self, depth: usize) -> Option<JsonValue> {
        self.pos += 1; // '['
        self.skip_ws();
        let mut items = Vec::new();
        if self.peek() == Some(b']') {
            self.pos += 1;
            return Some(JsonValue::Array(items));
        }
        loop {
            let item = self.parse_value(depth)?;
            items.push(item);
            self.skip_ws();
            match self.peek()? {
                b',' => {
                    self.pos += 1;
                }
                b']' => {
                    self.pos += 1;
                    return Some(JsonValue::Array(items));
                }
                _ => return None,
            }
        }
    }

    fn parse_string(&mut self) -> Option<String> {
        if self.peek() != Some(b'"') {
            return None;
        }
        self.pos += 1;
        let mut out = String::new();
        let mut chunk_start = self.pos;

        while self.pos < self.bytes.len() {
            let b = self.bytes[self.pos];
            if b == b'"' {
                out.push_str(core::str::from_utf8(&self.bytes[chunk_start..self.pos]).ok()?);
                self.pos += 1;
                return Some(out);
            }
            if b == b'\\' {
                out.push_str(core::str::from_utf8(&self.bytes[chunk_start..self.pos]).ok()?);
                self.pos += 1;
                let esc = *self.bytes.get(self.pos)?;
                self.pos += 1;
                match esc {
                    b'"' => out.push('"'),
                    b'\\' => out.push('\\'),
                    b'/' => out.push('/'),
                    b'b' => out.push('\u{0008}'),
                    b'f' => out.push('\u{000C}'),
                    b'n' => out.push('\n'),
                    b'r' => out.push('\r'),
                    b't' => out.push('\t'),
                    b'u' => {
                        let code = self.parse_hex4()?;
                        if (0xD800..=0xDBFF).contains(&code)
                            && self.bytes.get(self.pos..self.pos + 2) == Some(b"\\u")
                        {
                            self.pos += 2;
                            let low = self.parse_hex4()?;
                            if (0xDC00..=0xDFFF).contains(&low) {
                                let combined = 0x10000
                                    + ((u32::from(code) - 0xD800) << 10)
                                    + (u32::from(low) - 0xDC00);
                                if let Some(ch) = char::from_u32(combined) {
                                    out.push(ch);
                                }
                            }
                        } else if let Some(ch) = char::from_u32(u32::from(code)) {
                            out.push(ch);
                        }
                    }
                    _ => return None,
                }
                chunk_start = self.pos;
            } else {
                self.pos += 1;
            }
        }
        None
    }

    fn parse_hex4(&mut self) -> Option<u16> {
        let slice = self.bytes.get(self.pos..self.pos + 4)?;
        let s = core::str::from_utf8(slice).ok()?;
        let val = u16::from_str_radix(s, 16).ok()?;
        self.pos += 4;
        Some(val)
    }

    fn parse_number(&mut self) -> Option<JsonValue> {
        let start = self.pos;
        if self.peek() == Some(b'-') {
            self.pos += 1;
        }
        let mut is_float = false;
        while let Some(b) = self.peek() {
            match b {
                b'0'..=b'9' => self.pos += 1,
                b'.' | b'e' | b'E' | b'+' | b'-' if self.pos > start => {
                    is_float = true;
                    self.pos += 1;
                }
                _ => break,
            }
        }
        let slice = core::str::from_utf8(&self.bytes[start..self.pos]).ok()?;
        if !is_float
            && let Ok(n) = slice.parse::<i128>()
        {
            return Some(JsonValue::Int(n));
        }
        let f = slice.parse::<f64>().ok()?;
        Some(JsonValue::Float(f))
    }
}

#[cfg(test)]
mod tests {
    use super::{JsonValue, parse_json, parse_prefix};

    #[test]
    fn parses_objects_arrays_strings_and_large_numbers() {
        let doc = parse_json(
            r#"{"title":"Claude \"Code\"","total_tokens":"2052240986848","count":16903722,"ok":true,"tags":["cli-agent","coding"]}"#,
        )
        .unwrap();
        assert_eq!(doc.get("title").and_then(JsonValue::as_str), Some("Claude \"Code\""));
        assert_eq!(
            doc.get("total_tokens").and_then(JsonValue::as_u128_flex),
            Some(2_052_240_986_848)
        );
        assert_eq!(doc.get("count").and_then(JsonValue::as_u64_flex), Some(16_903_722));
    }

    #[test]
    fn parses_prefix_followed_by_rsc_trailing_bytes() {
        let (val, consumed) = parse_prefix(r#"[{"a":1},{"a":2}]trailing_rsc_chunk"#).unwrap();
        assert_eq!(val.as_array().unwrap().len(), 2);
        assert_eq!(&r#"[{"a":1},{"a":2}]trailing_rsc_chunk"#[consumed..], "trailing_rsc_chunk");
    }
}
