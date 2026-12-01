//! Domain models for OpenRouter model and agent/app leaderboards.

/// Aggregation time window for rankings.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TimeWindow {
    Day,
    Week,
    Month,
}

impl TimeWindow {
    /// Parse from manifest parameter value (`day`, `week`, `month`).
    #[must_use]
    pub fn from_param(raw: &str) -> Self {
        match raw.trim().to_ascii_lowercase().as_str() {
            "day" | "24h" | "1d" => Self::Day,
            "month" | "30d" | "1m" => Self::Month,
            _ => Self::Week,
        }
    }

    /// Short uppercase badge shown on the widget (`24H`, `7D`, `30D`).
    #[must_use]
    pub const fn short_label(self) -> &'static str {
        match self {
            Self::Day => "24H",
            Self::Week => "7D",
            Self::Month => "30D",
        }
    }

    /// Key used inside OpenRouter's public apps dataset (`day`, `week`, `month`).
    #[must_use]
    pub const fn apps_key(self) -> &'static str {
        match self {
            Self::Day => "day",
            Self::Week => "week",
            Self::Month => "month",
        }
    }

    /// Number of calendar days represented by this window.
    #[must_use]
    pub const fn days(self) -> i64 {
        match self {
            Self::Day => 1,
            Self::Week => 7,
            Self::Month => 30,
        }
    }
}

/// Filtering strategy for OpenRouter Top Agent / App rankings.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AgentFilter {
    /// Prefer coding/personal/CLI agent apps (`cli-agent`, `personal-agent`, `ide-extension`, `coding`).
    AgentsOnly,
    /// Include all public apps on OpenRouter regardless of category.
    AllApps,
}

impl AgentFilter {
    #[must_use]
    pub fn from_param(raw: &str) -> Self {
        match raw.trim().to_ascii_lowercase().as_str() {
            "all" | "all_apps" => Self::AllApps,
            _ => Self::AgentsOnly,
        }
    }

    /// Returns true if an app's categories qualify under this filter.
    #[must_use]
    pub fn matches_categories(self, categories: &[String]) -> bool {
        match self {
            Self::AllApps => true,
            Self::AgentsOnly => categories.iter().any(|cat| {
                let c = cat.to_ascii_lowercase();
                c.contains("agent") || c.contains("coding") || c.contains("ide")
            }),
        }
    }
}

/// One ranked LLM model on OpenRouter.
#[derive(Clone, Debug, PartialEq)]
pub struct ModelEntry {
    pub permaslug: String,
    pub display_name: String,
    pub author: String,
    pub total_tokens: u128,
    pub requests: Option<u64>,
}

/// Parsed OpenRouter model leaderboard with optional daily historical series for the `#1` model.
#[derive(Clone, Debug, PartialEq)]
pub struct ModelLeaderboard {
    pub top_models: Vec<ModelEntry>,
    /// Chronological `(YYYY-MM-DD, tokens)` points for the leading model when fetched via Data API.
    pub daily_series: Vec<(String, f64)>,
    pub as_of: Option<String>,
    pub source_is_data_api: bool,
}

impl ModelLeaderboard {
    /// Leading (`#1`) model entry.
    #[must_use]
    pub fn leader(&self) -> Option<&ModelEntry> {
        self.top_models.first()
    }
}

/// One ranked application / AI agent on OpenRouter.
#[derive(Clone, Debug, PartialEq)]
pub struct AppEntry {
    pub title: String,
    pub slug: String,
    pub categories: Vec<String>,
    pub total_tokens: u128,
    pub requests: Option<u64>,
    pub rank: Option<u32>,
    /// Daily token pace across windows when available from public rankings.
    pub day_tokens: Option<u128>,
    pub week_tokens: Option<u128>,
    pub month_tokens: Option<u128>,
}

impl AppEntry {
    /// Estimate current daily token pace trend vs. 7-day daily average, in percent.
    #[must_use]
    pub fn pace_trend_pct(&self) -> Option<f64> {
        let day = self.day_tokens? as f64;
        let week_avg = self.week_tokens? as f64 / 7.0;
        if week_avg <= 0.0 {
            return None;
        }
        Some(((day - week_avg) / week_avg) * 100.0)
    }

    /// Build a 3-point daily-rate trend series `[month_avg, week_avg, today]` when all three
    /// windows are available (useful as an immediate baseline chart before KV history accumulates).
    #[must_use]
    pub fn pace_baseline_series(&self) -> Vec<f64> {
        let mut pts = Vec::with_capacity(3);
        if let Some(m) = self.month_tokens {
            pts.push(m as f64 / 30.0);
        }
        if let Some(w) = self.week_tokens {
            pts.push(w as f64 / 7.0);
        }
        if let Some(d) = self.day_tokens {
            pts.push(d as f64);
        }
        pts
    }
}

/// Parsed OpenRouter agent / app leaderboard.
#[derive(Clone, Debug, PartialEq)]
pub struct AppLeaderboard {
    pub top_apps: Vec<AppEntry>,
    pub window: TimeWindow,
    pub as_of: Option<String>,
    pub source_is_data_api: bool,
}

impl AppLeaderboard {
    /// Leading (`#1`) agent / app entry.
    #[must_use]
    pub fn leader(&self) -> Option<&AppEntry> {
        self.top_apps.first()
    }
}
