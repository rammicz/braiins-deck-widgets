//! Official OpenRouter Data API client helpers and host-JSON-ready parsers.
//!
//! Endpoints:
//! - `GET https://openrouter.ai/api/v1/datasets/rankings-daily`
//! - `GET https://openrouter.ai/api/v1/datasets/app-rankings`

use std::collections::HashMap;

use crate::json_query::JsonQuery;
use crate::json_scan::parse_json;
use crate::types::{AppEntry, AppLeaderboard, ModelEntry, ModelLeaderboard, TimeWindow};

const RANKINGS_DAILY_BASE: &str = "https://openrouter.ai/api/v1/datasets/rankings-daily";
const APP_RANKINGS_BASE: &str = "https://openrouter.ai/api/v1/datasets/app-rankings";

/// Build newline-separated HTTP headers for authenticated OpenRouter Data API calls.
#[must_use]
pub fn build_auth_headers(api_key: &str) -> String {
    format!(
        "Authorization: Bearer {}\nAccept: application/json\nUser-Agent: BraiinsDeckWidget/1.0",
        api_key.trim()
    )
}

/// Build the `rankings-daily` query URL for an inclusive UTC date range (`YYYY-MM-DD`).
#[must_use]
pub fn build_rankings_daily_url(start_date: &str, end_date: &str) -> String {
    format!("{RANKINGS_DAILY_BASE}?start_date={start_date}&end_date={end_date}&period=day")
}

/// Build the `app-rankings` query URL.
#[must_use]
pub fn build_app_rankings_url(sort: &str, category: Option<&str>, limit: usize) -> String {
    let mut url = format!("{APP_RANKINGS_BASE}?sort={sort}&limit={limit}");
    if let Some(cat) = category
        && !cat.is_empty()
    {
        url.push_str("&category=");
        url.push_str(cat);
    }
    url
}

/// Parse `/api/v1/datasets/rankings-daily` via [`JsonQuery`] (zero-fuel host JSON on `wasm32`).
#[must_use]
pub fn parse_rankings_daily_from_query(doc: &impl JsonQuery) -> Option<ModelLeaderboard> {
    let count = doc.len_at("/data").unwrap_or(0).min(1600);
    if count == 0 {
        return None;
    }
    let as_of = doc
        .str_at("/meta/endDate")
        .or_else(|| doc.str_at("/meta/asOf"));

    let mut totals: HashMap<String, u128> = HashMap::new();
    let mut by_model_day: HashMap<String, HashMap<String, u128>> = HashMap::new();

    for i in 0..count {
        let base = format!("/data/{i}");
        let Some(slug) = doc.str_at(&format!("{base}/model_permaslug")) else {
            continue;
        };
        if slug.eq_ignore_ascii_case("other") {
            continue;
        }
        let Some(date) = doc.str_at(&format!("{base}/date")) else {
            continue;
        };
        let tokens = doc
            .u128_at(&format!("{base}/totalTokens"))
            .or_else(|| doc.u128_at(&format!("{base}/total_tokens")))
            .unwrap_or(0);
        if tokens == 0 {
            continue;
        }

        let day = date.split_whitespace().next().unwrap_or(&date).to_owned();
        *totals.entry(slug.clone()).or_insert(0) += tokens;
        *by_model_day.entry(slug).or_default().entry(day).or_insert(0) += tokens;
    }

    let mut top_models: Vec<ModelEntry> = totals
        .into_iter()
        .map(|(slug, total_tokens)| {
            let author = slug.split('/').next().unwrap_or("openrouter").to_owned();
            let display_name = prettify_model_slug(&slug);
            ModelEntry {
                permaslug: slug,
                display_name,
                author,
                total_tokens,
                requests: None,
            }
        })
        .collect();

    top_models.sort_by(|a, b| b.total_tokens.cmp(&a.total_tokens));
    let leader_slug = top_models.first()?.permaslug.clone();

    let mut daily_series: Vec<(String, f64)> = by_model_day
        .remove(&leader_slug)
        .unwrap_or_default()
        .into_iter()
        .map(|(d, t)| (d, t as f64))
        .collect();
    daily_series.sort_by(|a, b| a.0.cmp(&b.0));

    Some(ModelLeaderboard {
        top_models,
        daily_series,
        as_of,
        source_is_data_api: true,
    })
}

/// Convenience parser for `/api/v1/datasets/rankings-daily` from raw JSON string.
#[must_use]
pub fn parse_rankings_daily(body: &str) -> Option<ModelLeaderboard> {
    let doc = parse_json(body)?;
    parse_rankings_daily_from_query(&doc)
}

/// Parse `/api/v1/datasets/app-rankings` via [`JsonQuery`] (zero-fuel host JSON on `wasm32`).
#[must_use]
pub fn parse_app_rankings_from_query(
    doc: &impl JsonQuery,
    window: TimeWindow,
) -> Option<AppLeaderboard> {
    let count = doc.len_at("/data").unwrap_or(0).min(25);
    if count == 0 {
        return None;
    }
    let as_of = doc
        .str_at("/meta/endDate")
        .or_else(|| doc.str_at("/meta/asOf"));

    let mut top_apps = Vec::with_capacity(count);
    for i in 0..count {
        let base = format!("/data/{i}");
        let Some(title) = doc.str_at(&format!("{base}/title")) else {
            continue;
        };
        let total_tokens = doc
            .u128_at(&format!("{base}/totalTokens"))
            .or_else(|| doc.u128_at(&format!("{base}/total_tokens")))
            .unwrap_or(0);
        if total_tokens == 0 {
            continue;
        }
        let slug = doc
            .str_at(&format!("{base}/appSlug"))
            .or_else(|| doc.str_at(&format!("{base}/url")))
            .unwrap_or_else(|| title.clone());
        let rank = doc
            .u64_at(&format!("{base}/rank"))
            .and_then(|r| u32::try_from(r).ok());
        let mut categories = Vec::new();
        if let Some(cat) = doc.str_at(&format!("{base}/category")) {
            categories.push(cat);
        } else {
            let cat_len = doc.len_at(&format!("{base}/categories")).unwrap_or(0).min(6);
            for c in 0..cat_len {
                if let Some(cat) = doc.str_at(&format!("{base}/categories/{c}")) {
                    categories.push(cat);
                }
            }
        }

        top_apps.push(AppEntry {
            title,
            slug,
            categories,
            total_tokens,
            requests: None,
            rank,
            day_tokens: None,
            week_tokens: None,
            month_tokens: None,
        });
    }

    if top_apps.is_empty() {
        return None;
    }

    Some(AppLeaderboard {
        top_apps,
        window,
        as_of,
        source_is_data_api: true,
    })
}

/// Convenience parser for `/api/v1/datasets/app-rankings` from raw JSON string.
#[must_use]
pub fn parse_app_rankings(body: &str, window: TimeWindow) -> Option<AppLeaderboard> {
    let doc = parse_json(body)?;
    parse_app_rankings_from_query(&doc, window)
}

/// Turn an OpenRouter permaslug such as `deepseek/deepseek-v4.1-flash-20261017`
/// into a compact human-readable label like `DeepSeek V4.1 Flash`.
#[must_use]
pub fn prettify_model_slug(slug: &str) -> String {
    let model_part = slug.split('/').nth(1).unwrap_or(slug);
    let model_part = model_part.split(':').next().unwrap_or(model_part);
    let mut parts: Vec<&str> = model_part.split('-').collect();
    if parts.len() > 1
        && let Some(&last) = parts.last()
        && last.len() == 8
        && last.bytes().all(|b| b.is_ascii_digit())
    {
        parts.pop();
    } else if parts.len() > 3 {
        let n = parts.len();
        if parts[n - 3].len() == 4
            && parts[n - 2].len() == 2
            && parts[n - 1].len() == 2
            && parts[n - 3..].iter().all(|p| p.bytes().all(|b| b.is_ascii_digit()))
        {
            parts.truncate(n - 3);
        }
    }

    parts
        .into_iter()
        .filter(|p| !p.is_empty())
        .map(format_token_word)
        .collect::<Vec<_>>()
        .join(" ")
}

fn format_token_word(word: &str) -> String {
    match word.to_ascii_lowercase().as_str() {
        "gpt" => "GPT".to_owned(),
        "glm" => "GLM".to_owned(),
        "llm" => "LLM".to_owned(),
        "deepseek" => "DeepSeek".to_owned(),
        "minimax" => "MiniMax".to_owned(),
        "openai" => "OpenAI".to_owned(),
        _ => {
            let mut chars = word.chars();
            match chars.next() {
                Some(first) => {
                    let mut s = String::with_capacity(word.len());
                    for c in first.to_uppercase() {
                        s.push(c);
                    }
                    s.push_str(chars.as_str());
                    s
                }
                None => String::new(),
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{parse_app_rankings, parse_rankings_daily, prettify_model_slug};
    use crate::types::TimeWindow;

    #[test]
    fn prettifies_model_permaslugs() {
        assert_eq!(
            prettify_model_slug("deepseek/deepseek-v4.1-flash-20261017"),
            "DeepSeek V4.1 Flash"
        );
        assert_eq!(
            prettify_model_slug("openai/gpt-4o-2024-05-13"),
            "GPT 4o"
        );
        assert_eq!(
            prettify_model_slug("anthropic/claude-opus-5.5"),
            "Claude Opus 5.5"
        );
    }

    #[test]
    fn parses_official_rankings_daily_with_chronological_series() {
        let json = r#"{
            "data": [
                {"date":"2026-11-29","model_permaslug":"deepseek/deepseek-v4.1-flash-20261017","totalTokens":"15000000000000"},
                {"date":"2026-11-28","model_permaslug":"deepseek/deepseek-v4.1-flash-20261017","totalTokens":"12000000000000"},
                {"date":"2026-11-30","model_permaslug":"deepseek/deepseek-v4.1-flash-20261017","totalTokens":"18000000000000"},
                {"date":"2026-11-30","model_permaslug":"other","totalTokens":"99000000000000"},
                {"date":"2026-11-30","model_permaslug":"openai/gpt-6-luna","totalTokens":"7000000000000"}
            ],
            "meta": {"startDate":"2026-11-28","endDate":"2026-11-30","version":"v1"}
        }"#;
        let lb = parse_rankings_daily(json).unwrap();
        assert!(lb.source_is_data_api);
        assert_eq!(lb.top_models.len(), 2);
        assert_eq!(lb.leader().unwrap().display_name, "DeepSeek V4.1 Flash");
        assert_eq!(lb.leader().unwrap().total_tokens, 45_000_000_000_000);
        assert_eq!(lb.daily_series.len(), 3);
        assert_eq!(lb.daily_series[0].0, "2026-11-28");
        assert_eq!(lb.daily_series[2].0, "2026-11-30");
    }

    #[test]
    fn parses_official_app_rankings() {
        let json = r#"{
            "data": [
                {"rank":1,"appSlug":"claude-code","title":"Claude Code","totalTokens":"2050000000000","category":"coding"},
                {"rank":2,"appSlug":"hermes-agent","title":"Hermes Agent","totalTokens":"1950000000000","category":"coding"}
            ],
            "meta": {"endDate":"2026-11-30"}
        }"#;
        let lb = parse_app_rankings(json, TimeWindow::Week).unwrap();
        assert!(lb.source_is_data_api);
        assert_eq!(lb.leader().unwrap().title, "Claude Code");
        assert_eq!(lb.leader().unwrap().total_tokens, 2_050_000_000_000);
    }
}
