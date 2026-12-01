//! Configuration parsing and sanitization for GitHub Trending Issue.

use bmc_wasm_sdk::params::Params;

pub const DEFAULT_REFRESH_MINUTES: i32 = 15;
const MIN_REFRESH_MINUTES: i32 = 5;
const MAX_REFRESH_MINUTES: i32 = 120;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum IssueWindow {
    Day,
    Week,
    Month,
}

impl IssueWindow {
    #[must_use]
    pub fn from_param(raw: &str) -> Self {
        match raw.trim().to_ascii_lowercase().as_str() {
            "1d" | "day" | "24h" => Self::Day,
            "30d" | "month" | "1m" => Self::Month,
            _ => Self::Week,
        }
    }

    #[must_use]
    pub const fn days(self) -> i64 {
        match self {
            Self::Day => 1,
            Self::Week => 7,
            Self::Month => 30,
        }
    }

    #[must_use]
    pub const fn short_label(self) -> &'static str {
        match self {
            Self::Day => "24H",
            Self::Week => "7D",
            Self::Month => "30D",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum IssueSort {
    Reactions,
    Comments,
}

impl IssueSort {
    #[must_use]
    pub fn from_param(raw: &str) -> Self {
        match raw.trim().to_ascii_lowercase().as_str() {
            "comments" => Self::Comments,
            _ => Self::Reactions,
        }
    }

    #[must_use]
    pub const fn api_value(self) -> &'static str {
        match self {
            Self::Reactions => "reactions",
            Self::Comments => "comments",
        }
    }

    #[must_use]
    pub const fn metric_label(self) -> &'static str {
        match self {
            Self::Reactions => "REACTIONS",
            Self::Comments => "COMMENTS",
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct WidgetConfig {
    pub window: IssueWindow,
    pub sort: IssueSort,
    pub repo: Option<String>,
    pub language: Option<String>,
    pub show_avatar: bool,
    pub github_token: String,
    pub refresh_minutes: i32,
}

impl Default for WidgetConfig {
    fn default() -> Self {
        Self {
            window: IssueWindow::Week,
            sort: IssueSort::Reactions,
            repo: None,
            language: None,
            show_avatar: true,
            github_token: String::new(),
            refresh_minutes: DEFAULT_REFRESH_MINUTES,
        }
    }
}

impl WidgetConfig {
    #[must_use]
    pub fn from_params(snap: &Params) -> Self {
        let window = IssueWindow::from_param(snap.get_str("window").unwrap_or("7d"));
        let sort = IssueSort::from_param(snap.get_str("sort").unwrap_or("reactions"));
        let repo = snap.get_str("repo").and_then(sanitize_repo);
        let language = snap.get_str("language").and_then(sanitize_language);
        let show_avatar = snap.get_bool("show_avatar").unwrap_or(true);
        let github_token = snap.get_str("github_token").unwrap_or("").trim().to_owned();
        let refresh_minutes = snap
            .get_i32("refresh_minutes")
            .unwrap_or(DEFAULT_REFRESH_MINUTES)
            .clamp(MIN_REFRESH_MINUTES, MAX_REFRESH_MINUTES);

        Self {
            window,
            sort,
            repo,
            language,
            show_avatar,
            github_token,
            refresh_minutes,
        }
    }

    #[must_use]
    pub fn refresh_interval_ms(&self) -> u32 {
        let mins = u32::try_from(
            self.refresh_minutes
                .clamp(MIN_REFRESH_MINUTES, MAX_REFRESH_MINUTES),
        )
        .unwrap_or(15);
        mins.saturating_mul(60_000)
    }
}

/// Normalize an optional `owner/repo` filter (also accepts full `https://github.com/owner/repo` URLs).
#[must_use]
pub fn sanitize_repo(raw: &str) -> Option<String> {
    let mut s = raw.trim();
    if s.is_empty() {
        return None;
    }
    for prefix in [
        "https://github.com/",
        "http://github.com/",
        "github.com/",
    ] {
        if let Some(rest) = s.strip_prefix(prefix) {
            s = rest;
            break;
        }
    }
    let s = s.trim_matches('/');
    let mut parts = s.split('/');
    let owner = parts.next()?.trim();
    let name = parts.next()?.trim();
    if owner.is_empty() || name.is_empty() {
        return None;
    }
    let valid = |seg: &str| {
        seg.len() <= 100
            && seg
                .bytes()
                .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_' | b'.'))
    };
    if !valid(owner) || !valid(name) {
        return None;
    }
    Some(format!("{owner}/{name}"))
}

/// Normalize an optional programming language token (e.g. `rust`, `c++`, `typescript`).
#[must_use]
pub fn sanitize_language(raw: &str) -> Option<String> {
    let s = raw.trim().to_ascii_lowercase();
    if s.is_empty() || s.len() > 32 {
        return None;
    }
    if !s
        .bytes()
        .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_' | b'+' | b'#'))
    {
        return None;
    }
    Some(s)
}

#[cfg(test)]
mod tests {
    use super::{sanitize_language, sanitize_repo};

    #[test]
    fn sanitizes_repo_slugs_and_urls() {
        assert_eq!(sanitize_repo("torvalds/linux").as_deref(), Some("torvalds/linux"));
        assert_eq!(
            sanitize_repo("https://github.com/BraiinsForge/bmc-main/issues").as_deref(),
            Some("BraiinsForge/bmc-main")
        );
        assert_eq!(sanitize_repo("invalid_no_slash"), None);
        assert_eq!(sanitize_repo("   "), None);
    }

    #[test]
    fn sanitizes_languages() {
        assert_eq!(sanitize_language("  Rust ").as_deref(), Some("rust"));
        assert_eq!(sanitize_language("c++").as_deref(), Some("c++"));
        assert_eq!(sanitize_language("bad lang!"), None);
    }
}
