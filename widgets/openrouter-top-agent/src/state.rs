//! Domain state and persistent KV history for OpenRouter Top Agent.

use deck_charts::HistorySeries;
use openrouter::AppLeaderboard;

use crate::config::WidgetConfig;

pub const MAX_HISTORY_POINTS: usize = 48;
pub const HISTORY_BUCKET_SECS: i64 = 1_800;

#[derive(Clone, Debug, PartialEq)]
pub enum FetchState {
    Loading,
    Loaded(AppLeaderboard),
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

    pub fn restore_history(&mut self, encoded: &str) {
        if let Some(series) = HistorySeries::decode(encoded, MAX_HISTORY_POINTS, HISTORY_BUCKET_SECS)
        {
            self.history = series;
        }
    }

    pub fn apply_config(&mut self, next: WidgetConfig) -> bool {
        let refetch = self.config.window != next.window
            || self.config.filter != next.filter
            || self.config.api_key != next.api_key;
        self.config = next;
        refetch
    }

    pub fn on_leaderboard(&mut self, lb: AppLeaderboard, now_secs: i64) {
        if let Some(leader) = lb.leader() {
            let key = format!("{}:{}", leader.title, lb.window.apps_key());
            if self.history.label != key {
                self.history = HistorySeries::new(key, MAX_HISTORY_POINTS, HISTORY_BUCKET_SECS);
            }
            self.history.push(now_secs, leader.total_tokens as f64);
        }
        self.fetch_state = FetchState::Loaded(lb);
    }

    pub fn on_failure(&mut self) {
        if matches!(self.fetch_state, FetchState::Loading) {
            self.fetch_state = FetchState::Error;
        }
    }

    /// Best sparkline series: accumulated KV samples once >= 2 points exist, otherwise
    /// the leader's `[30d_avg, 7d_avg, 24h]` daily pace trajectory (immediate on first load!).
    #[must_use]
    pub fn chart_values(&self) -> Vec<f64> {
        let kv = self.history.values();
        if kv.len() >= 2 {
            return kv;
        }
        if let FetchState::Loaded(lb) = &self.fetch_state
            && let Some(leader) = lb.leader()
        {
            let pace = leader.pace_baseline_series();
            if pace.len() >= 2 {
                return pace;
            }
            let mut rank_curve: Vec<f64> = lb
                .top_apps
                .iter()
                .take(6)
                .map(|a| a.total_tokens as f64)
                .collect();
            rank_curve.reverse();
            return rank_curve;
        }
        Vec::new()
    }

    /// Trend percentage: KV delta once accumulated, otherwise immediate daily-vs-weekly pace trend.
    #[must_use]
    pub fn trend_pct(&self) -> Option<f64> {
        if let Some(kv_delta) = self.history.change_pct() {
            return Some(kv_delta);
        }
        if let FetchState::Loaded(lb) = &self.fetch_state
            && let Some(leader) = lb.leader()
        {
            return leader.pace_trend_pct();
        }
        None
    }
}

#[cfg(test)]
mod tests {
    use openrouter::{AppEntry, AppLeaderboard, TimeWindow};

    use super::{FetchState, WidgetState};
    use crate::config::WidgetConfig;

    fn sample_lb() -> AppLeaderboard {
        AppLeaderboard {
            top_apps: vec![AppEntry {
                title: "Claude Code".to_owned(),
                slug: "claude-code".to_owned(),
                categories: vec!["cli-agent".to_owned()],
                total_tokens: 14_000_000_000_000,
                requests: Some(115_000_000),
                rank: Some(1),
                day_tokens: Some(2_300_000_000_000),
                week_tokens: Some(14_000_000_000_000),
                month_tokens: Some(50_000_000_000_000),
            }],
            window: TimeWindow::Week,
            as_of: None,
            source_is_data_api: false,
        }
    }

    #[test]
    fn exposes_immediate_pace_sparkline_and_trend_on_first_fetch() {
        let mut st = WidgetState::new(WidgetConfig::default());
        st.on_leaderboard(sample_lb(), 1_000);
        assert_eq!(st.chart_values().len(), 3);
        // 2.3T vs 2.0T/day avg => +15%
        assert!((st.trend_pct().unwrap() - 15.0).abs() < 0.1);
        st.on_failure();
        assert!(matches!(st.fetch_state, FetchState::Loaded(_)));
    }
}
