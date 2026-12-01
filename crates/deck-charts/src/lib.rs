//! Shared UI primitives, sparkline charts, leaderboard bars, compact formatters,
//! and persistent time-series history for Braiins Deck WASM widgets.

pub mod badge;
pub mod bars;
pub mod format;
pub mod history;
pub mod sparkline;

pub use badge::{circular_avatar, github_badge, openrouter_badge};
pub use bars::{BarEntry, leaderboard_bars};
pub use format::{format_compact_f64, format_compact_u128, format_percent_delta, format_utc_date};
pub use history::{HistorySeries, Sample};
pub use sparkline::{SparklineStyle, TREND_DOWN, TREND_NEUTRAL, TREND_UP, sparkline_draws, sparkline_points};
