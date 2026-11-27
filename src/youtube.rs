//! YouTube InnerTube request builders and response parsers.
//!
//! Uses a two-step unauthenticated InnerTube flow:
//! 1. `POST /youtubei/v1/navigation/resolve_url` -> resolves `@handle` to `UC...` `browseId`.
//! 2. `POST /youtubei/v1/browse` (playlists tab params) -> fetches compact channel header JSON
//!    containing title, canonical handle, subscriber count, and video count.

use crate::state::ChannelStats;

pub const RESOLVE_URL_ENDPOINT: &str =
    "https://www.youtube.com/youtubei/v1/navigation/resolve_url?prettyPrint=false";
pub const BROWSE_ENDPOINT: &str =
    "https://www.youtube.com/youtubei/v1/browse?prettyPrint=false";

/// Compact playlists-tab browse params: returns full channel header metadata in ~130 KB
/// instead of ~880 KB for the default home tab.
const PLAYLISTS_TAB_PARAMS: &str = "EglwbGF5bGlzdHPyBgQKAkIA";

const CLIENT_CONTEXT_JSON: &str =
    r#""context":{"client":{"clientName":"WEB","clientVersion":"2.20241126.01.00","hl":"en","gl":"US"}}"#;

pub const REQUEST_HEADERS: &str = "Content-Type: application/json\nAccept: application/json\nOrigin: https://www.youtube.com\nUser-Agent: Mozilla/5.0 (X11; Linux x86_64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/131.0.0.0 Safari/537.36";

/// Abstraction over RFC 6901 JSON Pointer string lookup (Dependency Inversion).
///
/// Implemented by `bmc_wasm_sdk::JsonDoc` on wasm32 and by lightweight maps in native tests.
pub trait JsonLookup {
    fn str_at(&self, path: &str) -> Option<String>;
}

/// Build the JSON POST body for resolving a `@handle` into a YouTube `browseId`.
#[must_use]
pub fn build_resolve_url_body(handle: &str) -> String {
    let mut out = String::with_capacity(CLIENT_CONTEXT_JSON.len() + handle.len() + 64);
    out.push('{');
    out.push_str(CLIENT_CONTEXT_JSON);
    out.push_str(r#","url":"https://www.youtube.com/"#);
    push_json_escaped(&mut out, handle);
    out.push_str(r#""}"#);
    out
}

/// Build the JSON POST body for fetching a channel's header metadata by `browseId`.
#[must_use]
pub fn build_browse_body(browse_id: &str) -> String {
    let mut out = String::with_capacity(CLIENT_CONTEXT_JSON.len() + browse_id.len() + 64);
    out.push('{');
    out.push_str(CLIENT_CONTEXT_JSON);
    out.push_str(r#","browseId":""#);
    push_json_escaped(&mut out, browse_id);
    out.push_str(r#"","params":""#);
    out.push_str(PLAYLISTS_TAB_PARAMS);
    out.push_str(r#""}"#);
    out
}

/// Extract the `UC...` channel `browseId` from a `resolve_url` response.
#[must_use]
pub fn parse_browse_id(doc: &impl JsonLookup) -> Option<String> {
    let id = doc.str_at("/endpoint/browseEndpoint/browseId")?;
    let trimmed = id.trim();
    if trimmed.is_empty() {
        None
    } else {
        Some(trimmed.to_owned())
    }
}

/// Extract channel title, handle, subscriber count, and optional video count from a `browse` reply.
#[must_use]
pub fn parse_channel_stats(doc: &impl JsonLookup, fallback_handle: &str) -> Option<ChannelStats> {
    if let Some(stats) = parse_page_header(doc, fallback_handle) {
        return Some(stats);
    }
    parse_legacy_c4_header(doc, fallback_handle)
}

fn parse_page_header(doc: &impl JsonLookup, fallback_handle: &str) -> Option<ChannelStats> {
    let title = doc
        .str_at("/header/pageHeaderRenderer/pageTitle")
        .or_else(|| {
            doc.str_at(
                "/header/pageHeaderRenderer/content/pageHeaderViewModel/title/dynamicTextViewModel/text/content",
            )
        })
        .map(|s| clean_bidi(&s));

    let mut handle: Option<String> = None;
    let mut subscribers: Option<String> = None;
    let mut videos: Option<String> = None;

    const ROW_PREFIX: &str =
        "/header/pageHeaderRenderer/content/pageHeaderViewModel/metadata/contentMetadataViewModel/metadataRows/";

    for row_idx in 0..4_u8 {
        for part_idx in 0..4_u8 {
            let mut path = String::with_capacity(ROW_PREFIX.len() + 40);
            path.push_str(ROW_PREFIX);
            path.push((b'0' + row_idx) as char);
            path.push_str("/metadataParts/");
            path.push((b'0' + part_idx) as char);
            path.push_str("/text/content");

            let Some(raw) = doc.str_at(&path) else {
                continue;
            };
            let text = clean_bidi(&raw);
            if text.is_empty() {
                continue;
            }

            if text.starts_with('@') && handle.is_none() {
                handle = Some(text);
            } else if subscribers.is_none() && contains_ascii_ci(&text, "subscriber") {
                subscribers = extract_subscriber_count(&text);
            } else if videos.is_none() && contains_ascii_ci(&text, "video") {
                videos = Some(text);
            }
        }
    }

    let subscribers = subscribers?;
    let handle = handle.unwrap_or_else(|| fallback_handle.to_owned());
    let title = title
        .filter(|t| !t.is_empty())
        .unwrap_or_else(|| handle.clone());
    let avatar_url = parse_page_header_avatar(doc);

    Some(ChannelStats {
        title,
        handle,
        subscribers,
        videos,
        avatar_url,
    })
}

fn parse_page_header_avatar(doc: &impl JsonLookup) -> Option<String> {
    const PREFIX: &str =
        "/header/pageHeaderRenderer/content/pageHeaderViewModel/image/decoratedAvatarViewModel/avatar/avatarViewModel/image/sources/";
    for idx in [2_u8, 1_u8, 0_u8] {
        let mut path = String::with_capacity(PREFIX.len() + 8);
        path.push_str(PREFIX);
        path.push((b'0' + idx) as char);
        path.push_str("/url");
        if let Some(raw) = doc.str_at(&path)
            && let Some(url) = normalize_avatar_url(&raw)
        {
            return Some(url);
        }
    }
    None
}

fn parse_legacy_c4_header(doc: &impl JsonLookup, fallback_handle: &str) -> Option<ChannelStats> {
    let sub_raw = doc
        .str_at("/header/c4TabbedHeaderRenderer/subscriberCountText/simpleText")
        .or_else(|| doc.str_at("/header/c4TabbedHeaderRenderer/subscriberCountText/runs/0/text"))?;
    let subscribers = extract_subscriber_count(&clean_bidi(&sub_raw))?;

    let handle = doc
        .str_at("/header/c4TabbedHeaderRenderer/channelHandleText/runs/0/text")
        .map(|s| clean_bidi(&s))
        .filter(|s| !s.is_empty())
        .unwrap_or_else(|| fallback_handle.to_owned());

    let title = doc
        .str_at("/header/c4TabbedHeaderRenderer/title")
        .map(|s| clean_bidi(&s))
        .filter(|s| !s.is_empty())
        .unwrap_or_else(|| handle.clone());

    let videos = doc
        .str_at("/header/c4TabbedHeaderRenderer/videosCountText/runs/0/text")
        .map(|s| clean_bidi(&s))
        .filter(|s| !s.is_empty());

    let avatar_url = [2_u8, 1_u8, 0_u8].into_iter().find_map(|idx| {
        let mut path = String::from("/header/c4TabbedHeaderRenderer/avatar/thumbnails/");
        path.push((b'0' + idx) as char);
        path.push_str("/url");
        doc.str_at(&path).and_then(|u| normalize_avatar_url(&u))
    });

    Some(ChannelStats {
        title,
        handle,
        subscribers,
        videos,
        avatar_url,
    })
}

/// Normalize an avatar thumbnail URL, upgrading protocol-relative `//...` URLs to `https://`.
#[must_use]
pub fn normalize_avatar_url(raw: &str) -> Option<String> {
    let trimmed = raw.trim();
    if trimmed.starts_with("https://") {
        Some(trimmed.to_owned())
    } else if trimmed.starts_with("//") {
        let mut out = String::with_capacity(trimmed.len() + 6);
        out.push_str("https:");
        out.push_str(trimmed);
        Some(out)
    } else {
        None
    }
}

/// Extract the numeric/compact subscriber figure from strings like `"17.9K subscribers"`
/// or `"1 subscriber"` or `"No subscribers"`.
#[must_use]
pub fn extract_subscriber_count(raw: &str) -> Option<String> {
    let cleaned = clean_bidi(raw);
    let trimmed = cleaned.trim();
    if trimmed.is_empty() {
        return None;
    }

    // Handle "No subscribers" cleanly.
    if contains_ascii_ci(trimmed, "no subscriber") {
        return Some("0".to_owned());
    }

    // Take the token immediately preceding "subscriber" (or the first token if formatted cleanly).
    let lower = trimmed.to_ascii_lowercase();
    if let Some(idx) = lower.find("subscriber") {
        let prefix = trimmed[..idx].trim();
        let token = prefix
            .split(|c: char| c == '•' || c == '·')
            .next_back()
            .unwrap_or(prefix)
            .trim();
        if !token.is_empty() {
            return Some(token.to_owned());
        }
    }

    trimmed.split_whitespace().next().map(ToOwned::to_owned)
}

/// Remove Unicode directional isolate / bidi control marks YouTube embeds around handles & counts.
#[must_use]
pub fn clean_bidi(input: &str) -> String {
    input
        .chars()
        .filter(|c| {
            !matches!(
                *c,
                '\u{200E}' | '\u{200F}' | '\u{202A}'..='\u{202E}' | '\u{2066}'..='\u{2069}'
            )
        })
        .collect::<String>()
        .trim()
        .to_owned()
}

fn contains_ascii_ci(haystack: &str, needle_lower: &str) -> bool {
    haystack.to_ascii_lowercase().contains(needle_lower)
}

fn push_json_escaped(out: &mut String, s: &str) {
    for c in s.chars() {
        match c {
            '"' => out.push_str(r#"\""#),
            '\\' => out.push_str(r#"\\"#),
            '\n' => out.push_str(r#"\n"#),
            '\r' => out.push_str(r#"\r"#),
            '\t' => out.push_str(r#"\t"#),
            c if c.is_control() => {}
            c => out.push(c),
        }
    }
}

#[cfg(test)]
mod tests {
    use std::collections::HashMap;

    use super::{
        JsonLookup, build_browse_body, build_resolve_url_body, extract_subscriber_count,
        parse_browse_id, parse_channel_stats,
    };

    struct MapDoc(HashMap<&'static str, &'static str>);

    impl JsonLookup for MapDoc {
        fn str_at(&self, path: &str) -> Option<String> {
            self.0.get(path).map(|v| (*v).to_owned())
        }
    }

    #[test]
    fn builds_valid_request_bodies() {
        let r = build_resolve_url_body("@jirkahernik");
        assert!(r.contains(r#""url":"https://www.youtube.com/@jirkahernik""#));

        let b = build_browse_body("UC9xyobUju3jFwbwT-Kbo-IA");
        assert!(b.contains(r#""browseId":"UC9xyobUju3jFwbwT-Kbo-IA""#));
        assert!(b.contains(r#""params":"EglwbGF5bGlzdHPyBgQKAkIA""#));
    }

    #[test]
    fn parses_page_header_stats() {
        let mut map = HashMap::new();
        map.insert("/header/pageHeaderRenderer/pageTitle", "Jirka Hernik");
        map.insert(
            "/header/pageHeaderRenderer/content/pageHeaderViewModel/metadata/contentMetadataViewModel/metadataRows/0/metadataParts/0/text/content",
            "\u{200e}@jirkahernik",
        );
        map.insert(
            "/header/pageHeaderRenderer/content/pageHeaderViewModel/metadata/contentMetadataViewModel/metadataRows/1/metadataParts/0/text/content",
            "17.9K subscribers",
        );
        map.insert(
            "/header/pageHeaderRenderer/content/pageHeaderViewModel/metadata/contentMetadataViewModel/metadataRows/1/metadataParts/1/text/content",
            "520 videos",
        );
        map.insert(
            "/header/pageHeaderRenderer/content/pageHeaderViewModel/image/decoratedAvatarViewModel/avatar/avatarViewModel/image/sources/2/url",
            "https://yt3.googleusercontent.com/sample=s160-c-k-c0x00ffffff-no-rj",
        );

        let stats = parse_channel_stats(&MapDoc(map), "@jirkahernik").expect("should parse");
        assert_eq!(stats.title, "Jirka Hernik");
        assert_eq!(stats.handle, "@jirkahernik");
        assert_eq!(stats.subscribers, "17.9K");
        assert_eq!(stats.videos.as_deref(), Some("520 videos"));
        assert_eq!(
            stats.avatar_url.as_deref(),
            Some("https://yt3.googleusercontent.com/sample=s160-c-k-c0x00ffffff-no-rj")
        );
    }

    #[test]
    fn parses_browse_id() {
        let mut map = HashMap::new();
        map.insert(
            "/endpoint/browseEndpoint/browseId",
            "UC9xyobUju3jFwbwT-Kbo-IA",
        );
        assert_eq!(
            parse_browse_id(&MapDoc(map)).as_deref(),
            Some("UC9xyobUju3jFwbwT-Kbo-IA")
        );
    }

    #[test]
    fn extracts_subscriber_numbers() {
        assert_eq!(
            extract_subscriber_count("17.9K subscribers").as_deref(),
            Some("17.9K")
        );
        assert_eq!(
            extract_subscriber_count("21.5M subscribers").as_deref(),
            Some("21.5M")
        );
        assert_eq!(
            extract_subscriber_count("1 subscriber").as_deref(),
            Some("1")
        );
        assert_eq!(
            extract_subscriber_count("No subscribers").as_deref(),
            Some("0")
        );
        assert_eq!(
            extract_subscriber_count("\u{200e}\u{2068}@jirkahernik\u{2069} • \u{2068}17.9K subscribers\u{2069}")
                .as_deref(),
            Some("17.9K")
        );
    }
}
