//! Configuration parsing for OpenRouter Top Agent.

use bmc_wasm_sdk::params::Params;
use openrouter::{AgentFilter, TimeWindow};

pub const DEFAULT_REFRESH_MINUTES: i32 = 15;
const MIN_REFRESH_MINUTES: i32 = 5;
const MAX_REFRESH_MINUTES: i32 = 120;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct WidgetConfig {
    pub window: TimeWindow,
    pub filter: AgentFilter,
    pub api_key: String,
    pub show_runner_ups: bool,
    pub refresh_minutes: i32,
}

impl Default for WidgetConfig {
    fn default() -> Self {
        Self {
            window: TimeWindow::Week,
            filter: AgentFilter::AgentsOnly,
            api_key: String::new(),
            show_runner_ups: true,
            refresh_minutes: DEFAULT_REFRESH_MINUTES,
        }
    }
}

impl WidgetConfig {
    #[must_use]
    pub fn from_params(snap: &Params) -> Self {
        let window = TimeWindow::from_param(snap.get_str("window").unwrap_or("week"));
        let filter = AgentFilter::from_param(snap.get_str("filter").unwrap_or("agents"));
        let api_key = snap.get_str("api_key").unwrap_or("").trim().to_owned();
        let show_runner_ups = snap.get_bool("show_runner_ups").unwrap_or(true);
        let refresh_minutes = snap
            .get_i32("refresh_minutes")
            .unwrap_or(DEFAULT_REFRESH_MINUTES)
            .clamp(MIN_REFRESH_MINUTES, MAX_REFRESH_MINUTES);

        Self {
            window,
            filter,
            api_key,
            show_runner_ups,
            refresh_minutes,
        }
    }

    #[must_use]
    pub fn has_api_key(&self) -> bool {
        !self.api_key.is_empty()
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

#[cfg(test)]
mod tests {
    use openrouter::{AgentFilter, TimeWindow};

    use super::WidgetConfig;

    #[test]
    fn defaults_to_weekly_agents_zero_key() {
        let cfg = WidgetConfig::default();
        assert_eq!(cfg.window, TimeWindow::Week);
        assert_eq!(cfg.filter, AgentFilter::AgentsOnly);
        assert!(!cfg.has_api_key());
        assert_eq!(cfg.refresh_interval_ms(), 900_000);
    }
}
