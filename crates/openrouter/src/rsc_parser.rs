//! Zero-key parser for OpenRouter's public rankings RSC stream (`https://openrouter.ai/rankings`).
//!
//! Uses [`crate::slice_extract`] to jump straight to the small `apps` (~29 KB) or `models` (~15 KB)
//! JSON slice without touching the rest of the 375 KB RSC response, then queries fields via
//! [`JsonQuery`] (backed by host-side `serde_json` on `wasm32`).

use std::collections::HashMap;

use crate::data_api::prettify_model_slug;
use crate::json_query::{JsonQuery, escape_pointer_token};
use crate::json_scan::parse_json;
use crate::slice_extract::{
    extract_apps_data_json, extract_model_links_json, extract_models_data_json,
};
use crate::types::{
    AgentFilter, AppEntry, AppLeaderboard, ModelEntry, ModelLeaderboard, TimeWindow,
};

pub const RANKINGS_RSC_URL: &str = "https://openrouter.ai/rankings";
pub const RANKINGS_RSC_HEADERS: &str = "User-Agent: Mozilla/5.0 (BraiinsDeckWidget)\nRSC: 1";

fn author_from_slug(slug: &str) -> String {
    slug.split('/').next().unwrap_or("openrouter").to_owned()
}

/// Parse Top Models from extracted `models` array and optional `modelLinks` object via [`JsonQuery`].
#[must_use]
pub fn parse_models_from_query(
    models_doc: &impl JsonQuery,
    links_doc: Option<&impl JsonQuery>,
) -> Option<ModelLeaderboard> {
    let count = models_doc.len_at("").unwrap_or(0).min(60);
    if count == 0 {
        return None;
    }

    let mut by_slug: HashMap<String, (u128, u64)> = HashMap::new();
    let mut latest_date: Option<String> = None;

    for i in 0..count {
        let base = format!("/{i}");
        let Some(slug) = models_doc.str_at(&format!("{base}/model_permaslug")) else {
            continue;
        };
        if slug.eq_ignore_ascii_case("other") {
            continue;
        }
        let prompt = models_doc
            .u128_at(&format!("{base}/total_prompt_tokens"))
            .unwrap_or(0);
        let completion = models_doc
            .u128_at(&format!("{base}/total_completion_tokens"))
            .unwrap_or(0);
        let reasoning = models_doc
            .u128_at(&format!("{base}/total_native_tokens_reasoning"))
            .unwrap_or(0);
        let total = prompt.saturating_add(completion).saturating_add(reasoning);
        let reqs = models_doc.u64_at(&format!("{base}/count")).unwrap_or(0);

        if let Some(d) = models_doc.str_at(&format!("{base}/date")) {
            let day = d.split_whitespace().next().unwrap_or(&d);
            if latest_date.as_deref().is_none_or(|cur| day > cur) {
                latest_date = Some(day.to_owned());
            }
        }

        let entry = by_slug.entry(slug).or_insert((0, 0));
        entry.0 = entry.0.saturating_add(total);
        entry.1 = entry.1.saturating_add(reqs);
    }

    let mut models: Vec<ModelEntry> = by_slug
        .into_iter()
        .filter(|(_, (tokens, _))| *tokens > 0)
        .map(|(slug, (total_tokens, requests))| {
            let escaped = escape_pointer_token(&slug);
            let display_name = links_doc
                .and_then(|d| d.str_at(&format!("/{escaped}/shortName")))
                .unwrap_or_else(|| prettify_model_slug(&slug));
            let author = links_doc
                .and_then(|d| d.str_at(&format!("/{escaped}/author")))
                .unwrap_or_else(|| author_from_slug(&slug));
            ModelEntry {
                permaslug: slug,
                display_name,
                author,
                total_tokens,
                requests: (requests > 0).then_some(requests),
            }
        })
        .collect();

    models.sort_by(|a, b| b.total_tokens.cmp(&a.total_tokens));
    if models.is_empty() {
        return None;
    }

    Some(ModelLeaderboard {
        top_models: models,
        daily_series: Vec::new(),
        as_of: latest_date,
        source_is_data_api: false,
    })
}

/// Convenience pure-Rust parser for native tests / callers without a host `JsonDoc`.
#[must_use]
pub fn parse_models_from_rsc(body: &str) -> Option<ModelLeaderboard> {
    let models_bytes = extract_models_data_json(body.as_bytes())?;
    let models_doc = parse_json(core::str::from_utf8(models_bytes).ok()?)?;
    let links_doc = extract_model_links_json(body.as_bytes())
        .and_then(|b| core::str::from_utf8(b).ok())
        .and_then(parse_json);
    parse_models_from_query(&models_doc, links_doc.as_ref())
}

struct RawAppRow {
    id: String,
    title: String,
    slug: String,
    categories: Vec<String>,
    total_tokens: u128,
    requests: Option<u64>,
    rank: Option<u32>,
}

fn read_app_window(doc: &impl JsonQuery, win_key: &str) -> Vec<RawAppRow> {
    let count = doc.len_at(&format!("/{win_key}")).unwrap_or(0).min(25);
    let mut rows = Vec::with_capacity(count);
    for i in 0..count {
        let base = format!("/{win_key}/{i}");
        let Some(total_tokens) = doc.u128_at(&format!("{base}/total_tokens")) else {
            continue;
        };
        let Some(title) = doc
            .str_at(&format!("{base}/app/title"))
            .map(|s| s.trim().to_owned())
            .filter(|s| !s.is_empty())
        else {
            continue;
        };
        let id = doc
            .u64_at(&format!("{base}/app_id"))
            .map(|n| n.to_string())
            .unwrap_or_else(|| title.to_ascii_lowercase());
        let slug = doc
            .str_at(&format!("{base}/app/origin_url"))
            .or_else(|| doc.str_at(&format!("{base}/app/url")))
            .unwrap_or_else(|| title.clone());
        let cat_count = doc
            .len_at(&format!("{base}/app/categories"))
            .unwrap_or(0)
            .min(6);
        let mut categories = Vec::with_capacity(cat_count);
        for c in 0..cat_count {
            if let Some(cat) = doc.str_at(&format!("{base}/app/categories/{c}")) {
                categories.push(cat);
            }
        }
        let requests = doc.u64_at(&format!("{base}/total_requests"));
        let rank = doc
            .u64_at(&format!("{base}/rank"))
            .and_then(|r| u32::try_from(r).ok());

        rows.push(RawAppRow {
            id,
            title,
            slug,
            categories,
            total_tokens,
            requests,
            rank,
        });
    }
    rows
}

/// Parse Top Agents / Apps from an extracted `apps` data document via [`JsonQuery`].
#[must_use]
pub fn parse_apps_from_query(
    apps_doc: &impl JsonQuery,
    window: TimeWindow,
    filter: AgentFilter,
) -> Option<AppLeaderboard> {
    let day_rows = read_app_window(apps_doc, "day");
    let week_rows = read_app_window(apps_doc, "week");
    let month_rows = read_app_window(apps_doc, "month");

    let day_map: HashMap<String, u128> = day_rows
        .iter()
        .map(|r| (r.id.clone(), r.total_tokens))
        .collect();
    let week_map: HashMap<String, u128> = week_rows
        .iter()
        .map(|r| (r.id.clone(), r.total_tokens))
        .collect();
    let month_map: HashMap<String, u128> = month_rows
        .iter()
        .map(|r| (r.id.clone(), r.total_tokens))
        .collect();

    let primary = match window {
        TimeWindow::Day if !day_rows.is_empty() => day_rows,
        TimeWindow::Month if !month_rows.is_empty() => month_rows,
        _ if !week_rows.is_empty() => week_rows,
        _ if !day_rows.is_empty() => day_rows,
        _ => month_rows,
    };

    let build_entries = |rows: &[RawAppRow], apply_filter: bool| -> Vec<AppEntry> {
        let mut entries: Vec<AppEntry> = rows
            .iter()
            .filter(|r| !apply_filter || filter.matches_categories(&r.categories))
            .map(|r| AppEntry {
                title: r.title.clone(),
                slug: r.slug.clone(),
                categories: r.categories.clone(),
                total_tokens: r.total_tokens,
                requests: r.requests,
                rank: r.rank,
                day_tokens: day_map.get(&r.id).copied(),
                week_tokens: week_map.get(&r.id).copied(),
                month_tokens: month_map.get(&r.id).copied(),
            })
            .collect();
        entries.sort_by(|a, b| b.total_tokens.cmp(&a.total_tokens));
        entries
    };

    let mut top_apps = build_entries(&primary, true);
    if top_apps.is_empty() {
        top_apps = build_entries(&primary, false);
    }
    if top_apps.is_empty() {
        return None;
    }

    Some(AppLeaderboard {
        top_apps,
        window,
        as_of: None,
        source_is_data_api: false,
    })
}

/// Convenience pure-Rust parser for native tests / callers without a host `JsonDoc`.
#[must_use]
pub fn parse_apps_from_rsc(
    body: &str,
    window: TimeWindow,
    filter: AgentFilter,
) -> Option<AppLeaderboard> {
    let apps_bytes = extract_apps_data_json(body.as_bytes())?;
    let apps_doc = parse_json(core::str::from_utf8(apps_bytes).ok()?)?;
    parse_apps_from_query(&apps_doc, window, filter)
}

#[cfg(test)]
mod tests {
    use super::{parse_apps_from_rsc, parse_models_from_rsc};
    use crate::types::{AgentFilter, TimeWindow};

    const SAMPLE_RSC: &str = r#"1a:{"queries":[
        {"state":{"data":{
            "day":[
                {"app_id":1,"total_tokens":"2100000000000","total_requests":17000000,"rank":1,"app":{"title":"Claude Code","categories":["cli-agent"],"origin_url":"https://claude.ai"}},
                {"app_id":2,"total_tokens":"1900000000000","total_requests":18000000,"rank":2,"app":{"title":"Hermes Agent","categories":["personal-agent","cli-agent"]}},
                {"app_id":3,"total_tokens":"5000000000000","total_requests":9000000,"rank":1,"app":{"title":"Generic Chat","categories":["chat"]}}
            ],
            "week":[
                {"app_id":1,"total_tokens":"14000000000000","total_requests":115000000,"rank":1,"app":{"title":"Claude Code","categories":["cli-agent"]}},
                {"app_id":2,"total_tokens":"15000000000000","total_requests":130000000,"rank":2,"app":{"title":"Hermes Agent","categories":["personal-agent","cli-agent"]}},
                {"app_id":3,"total_tokens":"25000000000000","total_requests":50000000,"rank":1,"app":{"title":"Generic Chat","categories":["chat"]}}
            ],
            "month":[
                {"app_id":1,"total_tokens":"50000000000000","total_requests":450000000,"rank":1,"app":{"title":"Claude Code","categories":["cli-agent"]}},
                {"app_id":2,"total_tokens":"58000000000000","total_requests":510000000,"rank":2,"app":{"title":"Hermes Agent","categories":["personal-agent","cli-agent"]}}
            ]
        }},"queryKey":["rankings","apps"]},
        {"state":{"data":[
            {"date":"2026-11-30 00:00:00","model_permaslug":"deepseek/deepseek-v4.1-flash-20261017","total_prompt_tokens":106000000000000,"total_completion_tokens":1300000000000,"total_native_tokens_reasoning":0,"count":1245645513},
            {"date":"2026-11-30 00:00:00","model_permaslug":"openai/gpt-6-luna","total_prompt_tokens":7000000000000,"total_completion_tokens":200000000000,"total_native_tokens_reasoning":0,"count":90000000}
        ]},"queryKey":["rankings","models",{"view":"week"}]}
    ]}
    2b:{"modelLinks":{"deepseek/deepseek-v4.1-flash-20261017":{"shortName":"DeepSeek V4.1 Flash","author":"deepseek"}}}"#;

    #[test]
    fn parses_top_models_and_resolves_short_names() {
        let lb = parse_models_from_rsc(SAMPLE_RSC).unwrap();
        assert_eq!(lb.top_models.len(), 2);
        let top = lb.leader().unwrap();
        assert_eq!(top.display_name, "DeepSeek V4.1 Flash");
        assert_eq!(top.author, "deepseek");
        assert_eq!(top.total_tokens, 107_300_000_000_000);
        assert_eq!(lb.as_of.as_deref(), Some("2026-11-30"));
    }

    #[test]
    fn filters_agents_only_and_crosslinks_windows() {
        let lb = parse_apps_from_rsc(SAMPLE_RSC, TimeWindow::Week, AgentFilter::AgentsOnly).unwrap();
        assert_eq!(lb.top_apps.len(), 2);
        let leader = lb.leader().unwrap();
        assert_eq!(leader.title, "Hermes Agent");
        assert_eq!(leader.day_tokens, Some(1_900_000_000_000));
        assert_eq!(leader.week_tokens, Some(15_000_000_000_000));
        assert_eq!(leader.month_tokens, Some(58_000_000_000_000));
        assert!(leader.pace_trend_pct().is_some());
        assert_eq!(leader.pace_baseline_series().len(), 3);

        let all = parse_apps_from_rsc(SAMPLE_RSC, TimeWindow::Week, AgentFilter::AllApps).unwrap();
        assert_eq!(all.leader().unwrap().title, "Generic Chat");
    }
}
