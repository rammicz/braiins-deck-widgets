//! Fast, zero-allocation JSON slice extraction from OpenRouter's Next.js RSC stream.
//!
//! Avoids UTF-8 validating or parsing the ~210 KB of unused query payloads
//! (`performance`, `taskSpend`, `benchmarks`), keeping WASM callback fuel usage
//! under ~5% of the 10M instruction budget.

const STATE_DATA_MARKER: &[u8] = b"\"state\":{\"data\":";
const APPS_QUERY_KEY: &[u8] = b"\"queryKey\":[\"rankings\",\"apps\"]";
const MODELS_QUERY_KEY: &[u8] = b"\"queryKey\":[\"rankings\",\"models\"";
const MODEL_LINKS_MARKER: &[u8] = b"\"modelLinks\":{";

/// Fast Boyer-Moore-Horspool forward search for `needle` in `haystack`.
#[must_use]
pub fn find_bytes(haystack: &[u8], needle: &[u8]) -> Option<usize> {
    let n = needle.len();
    let h = haystack.len();
    if n == 0 || n > h {
        return None;
    }

    let mut shift = [n; 256];
    for (i, &b) in needle[..n - 1].iter().enumerate() {
        shift[usize::from(b)] = n - 1 - i;
    }

    let last = n - 1;
    let mut i = 0;
    while i + n <= h {
        let mut j = last;
        while haystack[i + j] == needle[j] {
            if j == 0 {
                return Some(i);
            }
            j -= 1;
        }
        i += shift[usize::from(haystack[i + last])];
    }
    None
}

/// Backward search for the last occurrence of `needle` inside `haystack`.
#[must_use]
pub fn rfind_bytes(haystack: &[u8], needle: &[u8]) -> Option<usize> {
    let n = needle.len();
    if n == 0 || n > haystack.len() {
        return None;
    }
    let first = needle[0];
    let mut i = haystack.len() - n;
    loop {
        if haystack[i] == first && &haystack[i..i + n] == needle {
            return Some(i);
        }
        if i == 0 {
            return None;
        }
        i -= 1;
    }
}

/// Starting at the opening `{` or `[` of a JSON value in `bytes`, scan forward without
/// heap allocation to find the matching closing `}` or `]` and return the exact slice.
#[must_use]
pub fn balanced_json_slice(bytes: &[u8]) -> Option<&[u8]> {
    let start = bytes.iter().position(|b| !b.is_ascii_whitespace())?;
    let open = *bytes.get(start)?;
    if open != b'{' && open != b'[' {
        return None;
    }

    let mut depth: usize = 0;
    let mut in_string = false;
    let mut i = start;
    while i < bytes.len() {
        let b = bytes[i];
        if in_string {
            if b == b'\\' {
                i += 2;
                continue;
            }
            if b == b'"' {
                in_string = false;
            }
        } else {
            match b {
                b'"' => in_string = true,
                b'{' | b'[' => depth += 1,
                b'}' | b']' => {
                    depth = depth.checked_sub(1)?;
                    if depth == 0 {
                        return Some(&bytes[start..=i]);
                    }
                }
                _ => {}
            }
        }
        i += 1;
    }
    None
}

/// Extract the `"state":{"data": ...}` JSON slice belonging to the query identified by `query_key_needle`.
///
/// In React Query dehydrated RSC state, each query object stores `"state":{"data":...}`
/// immediately before `"queryKey":[...]`. Also supports `"queryKey"` appearing before `"state"`
/// as a fallback for synthetic test payloads.
fn extract_query_data<'a>(rsc: &'a [u8], query_key_needle: &[u8], max_lookback: usize) -> Option<&'a [u8]> {
    let qk_pos = find_bytes(rsc, query_key_needle)?;

    // Primary layout (live OpenRouter RSC): `"state":{"data":...}` precedes `"queryKey"`.
    let lookback_start = qk_pos.saturating_sub(max_lookback);
    if let Some(rel) = rfind_bytes(&rsc[lookback_start..qk_pos], STATE_DATA_MARKER) {
        let data_start = lookback_start + rel + STATE_DATA_MARKER.len();
        if let Some(slice) = balanced_json_slice(&rsc[data_start..qk_pos]) {
            return Some(slice);
        }
    }

    // Alternate layout (key before state): `"queryKey":[...],"state":{"data":...}`.
    let lookahead_end = (qk_pos + max_lookback).min(rsc.len());
    if let Some(rel) = find_bytes(&rsc[qk_pos..lookahead_end], STATE_DATA_MARKER) {
        let data_start = qk_pos + rel + STATE_DATA_MARKER.len();
        return balanced_json_slice(&rsc[data_start..]);
    }

    None
}

/// Extract only the `{"day":[...],"week":[...],"month":[...]}` apps JSON slice (~29 KB).
#[must_use]
pub fn extract_apps_data_json(rsc: &[u8]) -> Option<&[u8]> {
    extract_query_data(rsc, APPS_QUERY_KEY, 96 * 1024)
}

/// Extract only the weekly models JSON array slice (~15 KB).
#[must_use]
pub fn extract_models_data_json(rsc: &[u8]) -> Option<&[u8]> {
    extract_query_data(rsc, MODELS_QUERY_KEY, 64 * 1024)
}

/// Extract only the `"modelLinks":{...}` friendly-name map (~1.3 KB).
#[must_use]
pub fn extract_model_links_json(rsc: &[u8]) -> Option<&[u8]> {
    let idx = find_bytes(rsc, MODEL_LINKS_MARKER)?;
    let start = idx + b"\"modelLinks\":".len();
    balanced_json_slice(&rsc[start..])
}

#[cfg(test)]
mod tests {
    use super::{
        balanced_json_slice, extract_apps_data_json, extract_model_links_json,
        extract_models_data_json, find_bytes,
    };

    #[test]
    fn finds_bytes_with_bmh() {
        assert_eq!(find_bytes(b"hello world", b"world"), Some(6));
        assert_eq!(find_bytes(b"hello world", b"xyz"), None);
    }

    #[test]
    fn balances_json_skipping_escaped_quotes_and_braces() {
        let raw = br#"{"a":"text with } and \"}","b":[1,2]}trailing"#;
        assert_eq!(
            balanced_json_slice(raw),
            Some(&raw[..raw.len() - b"trailing".len()])
        );
    }

    #[test]
    fn extracts_apps_models_and_links_in_live_rsc_order() {
        let rsc = br#"noise{"state":{"data":{"day":[{"rank":1}]}},"queryKey":["rankings","apps"]}more{"state":{"data":[{"model_permaslug":"a/b"}]},"queryKey":["rankings","models",{"view":"week"}]}tail{"modelLinks":{"a/b":{"shortName":"A B"}}}"#;
        assert_eq!(extract_apps_data_json(rsc), Some(&br#"{"day":[{"rank":1}]}"#[..]));
        assert_eq!(
            extract_models_data_json(rsc),
            Some(&br#"[{"model_permaslug":"a/b"}]"#[..])
        );
        assert_eq!(
            extract_model_links_json(rsc),
            Some(&br#"{"a/b":{"shortName":"A B"}}"#[..])
        );
    }
}
