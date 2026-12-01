//! Host-agnostic JSON Pointer query abstraction.
//!
//! On `wasm32`, widgets implement [`JsonQuery`] over `bmc_wasm_sdk::JsonDoc`, so JSON
//! parsing executes natively on the host (`serde_json`) at zero WASM fuel cost.
//! In native unit tests, [`JsonValue`] implements the same trait directly.

use crate::json_scan::JsonValue;

/// Read-only RFC 6901 JSON Pointer query interface.
pub trait JsonQuery {
    /// Return a string value at `ptr` (e.g. `"/day/0/app/title"`).
    fn str_at(&self, ptr: &str) -> Option<String>;

    /// Return a non-negative integer at `ptr` (accepts both JSON numbers and numeric strings).
    fn u128_at(&self, ptr: &str) -> Option<u128>;

    /// Return a `u64` at `ptr` (accepts both JSON numbers and numeric strings).
    fn u64_at(&self, ptr: &str) -> Option<u64> {
        self.u128_at(ptr).and_then(|v| u64::try_from(v).ok())
    }

    /// Return the element count of the JSON array/object at `ptr` (`""` = root).
    fn len_at(&self, ptr: &str) -> Option<usize>;
}

/// Escape a single RFC 6901 JSON Pointer path segment (`~` → `~0`, `/` → `~1`).
#[must_use]
pub fn escape_pointer_token(token: &str) -> String {
    let mut out = String::with_capacity(token.len() + 4);
    for ch in token.chars() {
        match ch {
            '~' => out.push_str("~0"),
            '/' => out.push_str("~1"),
            other => out.push(other),
        }
    }
    out
}

fn resolve_pointer<'a>(root: &'a JsonValue, ptr: &str) -> Option<&'a JsonValue> {
    if ptr.is_empty() {
        return Some(root);
    }
    let rest = ptr.strip_prefix('/')?;
    let mut cur = root;
    for raw_seg in rest.split('/') {
        let seg = unescape_pointer_token(raw_seg);
        match cur {
            JsonValue::Object(_) => cur = cur.get(&seg)?,
            JsonValue::Array(arr) => {
                let idx: usize = seg.parse().ok()?;
                cur = arr.get(idx)?;
            }
            _ => return None,
        }
    }
    Some(cur)
}

fn unescape_pointer_token(token: &str) -> String {
    if !token.contains('~') {
        return token.to_owned();
    }
    let mut out = String::with_capacity(token.len());
    let mut chars = token.chars();
    while let Some(c) = chars.next() {
        if c == '~' {
            match chars.next() {
                Some('0') => out.push('~'),
                Some('1') => out.push('/'),
                Some(other) => {
                    out.push('~');
                    out.push(other);
                }
                None => out.push('~'),
            }
        } else {
            out.push(c);
        }
    }
    out
}

impl JsonQuery for JsonValue {
    fn str_at(&self, ptr: &str) -> Option<String> {
        resolve_pointer(self, ptr)?.as_str().map(str::to_owned)
    }

    fn u128_at(&self, ptr: &str) -> Option<u128> {
        resolve_pointer(self, ptr)?.as_u128_flex()
    }

    fn len_at(&self, ptr: &str) -> Option<usize> {
        match resolve_pointer(self, ptr)? {
            JsonValue::Array(a) => Some(a.len()),
            JsonValue::Object(o) => Some(o.len()),
            _ => None,
        }
    }
}
