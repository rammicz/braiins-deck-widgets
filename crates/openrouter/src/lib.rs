//! Hybrid OpenRouter leaderboard data layer.
//!
//! Supports both zero-configuration public rankings (`https://openrouter.ai/rankings` via `RSC: 1`)
//! and the official OpenRouter Data API (`/api/v1/datasets/rankings-daily` and
//! `/api/v1/datasets/app-rankings`) when an optional OpenRouter API key is provided.

pub mod data_api;
pub mod json_query;
pub mod json_scan;
pub mod rsc_parser;
pub mod slice_extract;
pub mod types;

pub use data_api::{
    build_app_rankings_url, build_auth_headers, build_rankings_daily_url, parse_app_rankings,
    parse_app_rankings_from_query, parse_rankings_daily, parse_rankings_daily_from_query,
    prettify_model_slug,
};
pub use json_query::JsonQuery;
pub use rsc_parser::{
    RANKINGS_RSC_HEADERS, RANKINGS_RSC_URL, parse_apps_from_query, parse_apps_from_rsc,
    parse_models_from_query, parse_models_from_rsc,
};
pub use slice_extract::{
    extract_apps_data_json, extract_model_links_json, extract_models_data_json,
};
pub use types::{
    AgentFilter, AppEntry, AppLeaderboard, ModelEntry, ModelLeaderboard, TimeWindow,
};
