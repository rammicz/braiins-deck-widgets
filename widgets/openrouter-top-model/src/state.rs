//! Domain state and persistent KV history management for OpenRouter Top Model.

use deck_charts::{HistorySeries, Sample};
use openrouter::ModelLeaderboard;

use crate::config::WidgetConfig;

pub const MAX_HISTORY_POINTS: usize = 48;
/// Coalesce samples within 30 minutes in zero-key mode so the sparkline shows real progression.
pub const HISTORY_BUCKET_SECS: i64 = 1_800;

#[derive(Clone, Debug, PartialEq)]
pub enum FetchState {
    Loading,
    Loaded(ModelLeaderboard),
    Error,
}

#[derive(Clone, Debug)]
pub struct WidgetState {
    pub config: WidgetConfig,
    pub fetch_state: FetchState,
    pub history: HistorySeries,
}

impl WidgetState {
    #[must_use]
    pub fn new(config: WidgetConfig) -> Self {
        Self {
            config,
            fetch_state: FetchState::Loading,
            history: HistorySeries::new("", MAX_HISTORY_POINTS, HISTORY_BUCKET_SECS),
        }
    }

    /// Restore previously persisted KV history if present.
    pub fn restore_history(&mut self, encoded: &str) {
        if let Some(series) = HistorySeries::decode(encoded, MAX_HISTORY_POINTS, HISTORY_BUCKET_SECS)
        {
            self.history = series;
        }
    }

    /// Apply new configuration; returns `true` when source/window changed and requires immediate refetch.
    pub fn apply_config(&mut self, next: WidgetConfig) -> bool {
        let refetch = self.config.api_key != next.api_key
            || (next.has_api_key() && self.config.history_days != next.history_days);
        self.config = next;
        refetch
    }

    /// Record a freshly fetched leaderboard and update the sparkline series.
    pub fn on_leaderboard(&mut self, lb: ModelLeaderboard, now_secs: i64) {
        if let Some(leader) = lb.leader() {
            if lb.daily_series.len() >= 2 {
                // Official Data API gave us a complete chronological daily series.
                let samples: Vec<Sample> = lb
                    .daily_series
                    .iter()
                    .enumerate()
                    .map(|(i, (_, val))| Sample {
                        ts_secs: i as i64 * 86_400,
                        value: *val,
                    })
                    .collect();
                self.history
                    .replace_values(leader.permaslug.clone(), samples);
            } else {
                // Zero-key snapshot mode: accumulate real samples over time in KV.
                if self.history.label != leader.permaslug {
                    self.history = HistorySeries::new(
                        leader.permaslug.clone(),
                        MAX_HISTORY_POINTS,
                        HISTORY_BUCKET_SECS,
                    );
                }
                self.history.push(now_secs, leader.total_tokens as f64);
            }
        }
        self.fetch_state = FetchState::Loaded(lb);
    }

    /// Preserve last good data on transient failure; only show Error on cold start.
    pub fn on_failure(&mut self) {
        if matches!(self.fetch_state, FetchState::Loading) {
            self.fetch_state = FetchState::Error;
        }
    }

    /// Active sparkline numeric series (either Data API daily series or accumulated KV history).
    #[must_use]
    pub fn chart_values(&self) -> Vec<f64> {
        self.history.values()
    }

    /// Trend percentage across the active sparkline series.
    #[must_use]
    pub fn trend_pct(&self) -> Option<f64> {
        self.history.change_pct()
    }
}

#[cfg(test)]
mod tests {
    use openrouter::{ModelEntry, ModelLeaderboard};

    use super::{FetchState, WidgetState};
    use crate::config::WidgetConfig;

    fn sample_lb(with_daily: bool) -> ModelLeaderboard {
        ModelLeaderboard {
            top_models: vec![ModelEntry {
                permaslug: "deepseek/deepseek-v4.1-flash".to_owned(),
                display_name: "DeepSeek V4.1 Flash".to_owned(),
                author: "deepseek".to_owned(),
                total_tokens: 107_300_000_000_000,
                requests: Some(1_245_000_000),
            }],
            daily_series: if with_daily {
                vec![
                    ("2026-11-28".to_owned(), 10e12),
                    ("2026-11-29".to_owned(), 12e12),
                    ("2026-11-30".to_owned(), 15e12),
                ]
            } else {
                Vec::new()
            },
            as_of: Some("2026-11-30".to_owned()),
            source_is_data_api: with_daily,
        }
    }

    #[test]
    fn data_api_populates_full_sparkline_immediately() {
        let mut st = WidgetState::new(WidgetConfig::default());
        st.on_leaderboard(sample_lb(true), 1_000);
        assert_eq!(st.chart_values().len(), 3);
        assert!((st.trend_pct().unwrap() - 50.0).abs() < 1e-6);
    }

    #[test]
    fn zero_key_mode_accumulates_kv_history_and_survives_transient_errors() {
        let mut st = WidgetState::new(WidgetConfig::default());
        st.on_leaderboard(sample_lb(false), 1_000);
        assert_eq!(st.chart_values().len(), 1);

        let mut second = sample_lb(false);
        second.top_models[0].total_tokens = 120_000_000_000_000;
        st.on_leaderboard(second, 5_000);
        assert_eq!(st.chart_values().len(), 2);
        assert!(st.trend_pct().unwrap() > 10.0);

        st.on_failure();
        assert!(matches!(st.fetch_state, FetchState::Loaded(_)));
    }
}
