//! Widget configuration parsing and YouTube handle normalization.

use bmc_wasm_sdk::params::Params;

pub const DEFAULT_HANDLE: &str = "@jirkahernik";
pub const DEFAULT_REFRESH_MINUTES: i32 = 5;
const MIN_REFRESH_MINUTES: i32 = 1;
const MAX_REFRESH_MINUTES: i32 = 60;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct WidgetConfig {
    pub handle: String,
    pub show_channel_logo: bool,
    pub show_channel_name: bool,
    pub show_video_count: bool,
    pub refresh_minutes: i32,
}

impl Default for WidgetConfig {
    fn default() -> Self {
        Self {
            handle: DEFAULT_HANDLE.to_owned(),
            show_channel_logo: true,
            show_channel_name: true,
            show_video_count: true,
            refresh_minutes: DEFAULT_REFRESH_MINUTES,
        }
    }
}

impl WidgetConfig {
    /// Materialize a validated [`WidgetConfig`] from a runtime params snapshot.
    #[must_use]
    pub fn from_params(snap: &Params) -> Self {
        let raw_handle = snap.get_str("handle").unwrap_or(DEFAULT_HANDLE);
        let handle = normalize_handle(raw_handle).unwrap_or_else(|| DEFAULT_HANDLE.to_owned());

        let show_channel_logo = snap.get_bool("show_channel_logo").unwrap_or(true);
        let show_channel_name = snap.get_bool("show_channel_name").unwrap_or(true);
        let show_video_count = snap.get_bool("show_video_count").unwrap_or(true);
        let refresh_minutes = snap
            .get_i32("refresh_minutes")
            .unwrap_or(DEFAULT_REFRESH_MINUTES)
            .clamp(MIN_REFRESH_MINUTES, MAX_REFRESH_MINUTES);

        Self {
            handle,
            show_channel_logo,
            show_channel_name,
            show_video_count,
            refresh_minutes,
        }
    }

    /// Refresh interval in milliseconds.
    #[must_use]
    pub fn refresh_interval_ms(&self) -> u32 {
        let mins = u32::try_from(self.refresh_minutes.clamp(MIN_REFRESH_MINUTES, MAX_REFRESH_MINUTES))
            .unwrap_or(5);
        mins.saturating_mul(60_000)
    }
}

/// Normalize user input into a canonical `@handle` string.
///
/// Accepts forms such as `@jirkahernik`, `jirkahernik`, or
/// `https://www.youtube.com/@jirkahernik/videos`.
#[must_use]
pub fn normalize_handle(raw: &str) -> Option<String> {
    let mut s = raw.trim();
    if s.is_empty() {
        return None;
    }

    for prefix in [
        "https://www.youtube.com/",
        "http://www.youtube.com/",
        "https://youtube.com/",
        "http://youtube.com/",
        "https://m.youtube.com/",
        "www.youtube.com/",
        "youtube.com/",
    ] {
        if let Some(rest) = s.strip_prefix(prefix) {
            s = rest;
            break;
        }
    }

    // Drop trailing path segments or query/fragment parts.
    if let Some((head, _)) = s.split_once(['/', '?', '#']) {
        s = head;
    }

    let bare = s.trim().trim_start_matches('@');
    if bare.is_empty() || bare.len() > 63 {
        return None;
    }

    // Reject characters that cannot appear in a YouTube handle or could break URL/JSON syntax.
    if !bare.chars().all(|c| {
        !c.is_control()
            && !c.is_whitespace()
            && !matches!(c, '"' | '\\' | '/' | '?' | '#' | '&' | '<' | '>')
    }) {
        return None;
    }

    let mut out = String::with_capacity(bare.len() + 1);
    out.push('@');
    out.push_str(bare);
    Some(out)
}

#[cfg(test)]
mod tests {
    use super::{DEFAULT_HANDLE, WidgetConfig, normalize_handle};

    #[test]
    fn normalizes_handles_and_urls() {
        assert_eq!(
            normalize_handle("@jirkahernik").as_deref(),
            Some("@jirkahernik")
        );
        assert_eq!(
            normalize_handle("  jirkahernik  ").as_deref(),
            Some("@jirkahernik")
        );
        assert_eq!(
            normalize_handle("https://www.youtube.com/@jirkahernik/videos?view=0").as_deref(),
            Some("@jirkahernik")
        );
        assert_eq!(normalize_handle("   "), None);
        assert_eq!(normalize_handle("@bad\"handle"), None);
    }

    #[test]
    fn default_config_uses_jirkahernik() {
        let cfg = WidgetConfig::default();
        assert_eq!(cfg.handle, DEFAULT_HANDLE);
        assert_eq!(cfg.refresh_interval_ms(), 300_000);
    }
}
