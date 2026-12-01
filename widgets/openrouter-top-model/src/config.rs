//! Widget configuration parsing and validation for OpenRouter Top Model.

use bmc_wasm_sdk::params::Params;

pub const DEFAULT_HISTORY_DAYS: i32 = 14;
pub const DEFAULT_REFRESH_MINUTES: i32 = 15;
const MIN_HISTORY_DAYS: i32 = 7;
const MAX_HISTORY_DAYS: i32 = 30;
const MIN_REFRESH_MINUTES: i32 = 5;
const MAX_REFRESH_MINUTES: i32 = 120;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct WidgetConfig {
    pub api_key: String,
    pub history_days: i32,
    pub show_runner_ups: bool,
    pub refresh_minutes: i32,
}

impl Default for WidgetConfig {
    fn default() -> Self {
        Self {
            api_key: String::new(),
            history_days: DEFAULT_HISTORY_DAYS,
            show_runner_ups: true,
            refresh_minutes: DEFAULT_REFRESH_MINUTES,
        }
    }
}

impl WidgetConfig {
    #[must_use]
    pub fn from_params(snap: &Params) -> Self {
        let api_key = snap.get_str("api_key").unwrap_or("").trim().to_owned();
        let history_days = snap
            .get_i32("history_days")
            .unwrap_or(DEFAULT_HISTORY_DAYS)
            .clamp(MIN_HISTORY_DAYS, MAX_HISTORY_DAYS);
        let show_runner_ups = snap.get_bool("show_runner_ups").unwrap_or(true);
        let refresh_minutes = snap
            .get_i32("refresh_minutes")
            .unwrap_or(DEFAULT_REFRESH_MINUTES)
            .clamp(MIN_REFRESH_MINUTES, MAX_REFRESH_MINUTES);

        Self {
            api_key,
            history_days,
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
    use super::WidgetConfig;

    #[test]
    fn default_config_is_zero_key_with_15m_refresh() {
        let cfg = WidgetConfig::default();
        assert!(!cfg.has_api_key());
        assert_eq!(cfg.history_days, 14);
        assert_eq!(cfg.refresh_interval_ms(), 900_000);
    }
}
