//! GitHub Search Issues API URL builder and JSON Pointer parser.

use deck_charts::format_utc_date;

use crate::config::WidgetConfig;
use crate::state::TrendingIssue;

const SEARCH_ISSUES_BASE: &str = "https://api.github.com/search/issues";

/// Read-only JSON Pointer lookup abstraction (implemented by `JsonDoc` on wasm32 and by mocks in tests).
pub trait JsonLookup {
    fn str_at(&self, path: &str) -> Option<String>;
    fn i64_at(&self, path: &str) -> Option<i64>;
    fn len_at(&self, path: &str) -> Option<usize>;
}

/// Build HTTP request headers for GitHub API (with optional Bearer token).
#[must_use]
pub fn build_headers(token: &str) -> String {
    let mut headers = String::from(
        "User-Agent: braiins-deck-widgets/0.1\nAccept: application/vnd.github+json\nX-GitHub-Api-Version: 2022-11-28",
    );
    let trimmed = token.trim();
    if !trimmed.is_empty() {
        headers.push_str("\nAuthorization: Bearer ");
        headers.push_str(trimmed);
    }
    headers
}

/// Build the GitHub Search Issues URL for the configured window, sort order, and optional filters.
#[must_use]
pub fn build_search_url(config: &WidgetConfig, now_secs: i64) -> String {
    let since_secs = now_secs.saturating_sub(config.window.days() * 86_400);
    let since_date = format_utc_date(since_secs);

    let mut q = format!("is:issue+is:open+created:%3E{since_date}");
    if let Some(repo) = &config.repo {
        q.push_str("+repo:");
        q.push_str(repo);
    }
    if let Some(lang) = &config.language {
        q.push_str("+language:");
        q.push_str(&encode_query_token(lang));
    }

    format!(
        "{SEARCH_ISSUES_BASE}?q={q}&sort={}&order=desc&per_page=5",
        config.sort.api_value()
    )
}

fn encode_query_token(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    for b in s.bytes() {
        match b {
            b'+' => out.push_str("%2B"),
            b'#' => out.push_str("%23"),
            _ => out.push(char::from(b)),
        }
    }
    out
}

/// Extract `owner/repo` from GitHub's `repository_url` (e.g. `https://api.github.com/repos/foo/bar`).
#[must_use]
pub fn extract_repo_full_name(repository_url: &str) -> String {
    if let Some(rest) = repository_url.strip_prefix("https://api.github.com/repos/") {
        return rest.trim_matches('/').to_owned();
    }
    let parts: Vec<&str> = repository_url.trim_end_matches('/').rsplit('/').take(2).collect();
    if parts.len() == 2 {
        format!("{}/{}", parts[1], parts[0])
    } else {
        repository_url.to_owned()
    }
}

/// Parse up to 5 trending issues from a GitHub Search Issues API response.
#[must_use]
pub fn parse_trending_issues(doc: &impl JsonLookup) -> Vec<TrendingIssue> {
    let count = doc.len_at("/items").unwrap_or(0).min(5);
    let mut out = Vec::with_capacity(count);

    for i in 0..count {
        let base = format!("/items/{i}");
        let Some(title) = doc.str_at(&format!("{base}/title")) else {
            continue;
        };
        let number = doc
            .i64_at(&format!("{base}/number"))
            .and_then(|n| u64::try_from(n).ok())
            .unwrap_or(0);
        let repo = doc
            .str_at(&format!("{base}/repository_url"))
            .map(|u| extract_repo_full_name(&u))
            .unwrap_or_else(|| "github".to_owned());
        let reactions = doc
            .i64_at(&format!("{base}/reactions/total_count"))
            .and_then(|n| u64::try_from(n).ok())
            .unwrap_or(0);
        let comments = doc
            .i64_at(&format!("{base}/comments"))
            .and_then(|n| u64::try_from(n).ok())
            .unwrap_or(0);
        let author = doc
            .str_at(&format!("{base}/user/login"))
            .unwrap_or_else(|| "unknown".to_owned());
        let avatar_url = doc
            .str_at(&format!("{base}/user/avatar_url"))
            .map(|url| append_avatar_size(&url));
        let created_date = doc
            .str_at(&format!("{base}/created_at"))
            .map(|ts| ts.split('T').next().unwrap_or(&ts).to_owned())
            .unwrap_or_default();
        let label = doc.str_at(&format!("{base}/labels/0/name"));

        out.push(TrendingIssue {
            repo,
            number,
            title,
            reactions,
            comments,
            author,
            avatar_url,
            created_date,
            label,
        });
    }

    out
}

fn append_avatar_size(url: &str) -> String {
    if url.contains("s=") {
        return url.to_owned();
    }
    let sep = if url.contains('?') { '&' } else { '?' };
    format!("{url}{sep}s=160")
}

#[cfg(test)]
mod tests {
    use std::collections::HashMap;

    use super::{JsonLookup, build_search_url, extract_repo_full_name, parse_trending_issues};
    use crate::config::{IssueSort, IssueWindow, WidgetConfig};

    struct MapJson {
        strings: HashMap<String, String>,
        ints: HashMap<String, i64>,
        lens: HashMap<String, usize>,
    }

    impl JsonLookup for MapJson {
        fn str_at(&self, path: &str) -> Option<String> {
            self.strings.get(path).cloned()
        }
        fn i64_at(&self, path: &str) -> Option<i64> {
            self.ints.get(path).copied()
        }
        fn len_at(&self, path: &str) -> Option<usize> {
            self.lens.get(path).copied()
        }
    }

    #[test]
    fn builds_filtered_search_url() {
        let cfg = WidgetConfig {
            window: IssueWindow::Week,
            sort: IssueSort::Reactions,
            repo: Some("BraiinsForge/bmc-main".to_owned()),
            language: Some("c++".to_owned()),
            ..WidgetConfig::default()
        };
        let url = build_search_url(&cfg, 1_796_083_200); // 2026-12-01
        assert!(url.contains("created:%3E2026-11-24"));
        assert!(url.contains("+repo:BraiinsForge/bmc-main"));
        assert!(url.contains("+language:c%2B%2B"));
        assert!(url.contains("&sort=reactions&order=desc"));
    }

    #[test]
    fn parses_github_search_issues_response() {
        let mut strings = HashMap::new();
        strings.insert(
            "/items/0/repository_url".to_owned(),
            "https://api.github.com/repos/mistralai/mistral-vibe".to_owned(),
        );
        strings.insert("/items/0/title".to_owned(), "Mistral Vibe Plan".to_owned());
        strings.insert("/items/0/user/login".to_owned(), "isidorn".to_owned());
        strings.insert(
            "/items/0/user/avatar_url".to_owned(),
            "https://avatars.githubusercontent.com/u/1926584?v=4".to_owned(),
        );
        strings.insert("/items/0/created_at".to_owned(), "2026-11-27T14:09:17Z".to_owned());
        strings.insert("/items/0/labels/0/name".to_owned(), "Monthly Plan".to_owned());

        let mut ints = HashMap::new();
        ints.insert("/items/0/number".to_owned(), 1678);
        ints.insert("/items/0/reactions/total_count".to_owned(), 67);
        ints.insert("/items/0/comments".to_owned(), 14);

        let mut lens = HashMap::new();
        lens.insert("/items".to_owned(), 1);

        let issues = parse_trending_issues(&MapJson {
            strings,
            ints,
            lens,
        });
        assert_eq!(issues.len(), 1);
        assert_eq!(issues[0].repo, "mistralai/mistral-vibe");
        assert_eq!(issues[0].number, 1678);
        assert_eq!(issues[0].reactions, 67);
        assert_eq!(issues[0].comments, 14);
        assert_eq!(issues[0].created_date, "2026-11-27");
        assert_eq!(
            issues[0].avatar_url.as_deref(),
            Some("https://avatars.githubusercontent.com/u/1926584?v=4&s=160")
        );
        assert_eq!(
            extract_repo_full_name("https://api.github.com/repos/a/b"),
            "a/b"
        );
    }
}
