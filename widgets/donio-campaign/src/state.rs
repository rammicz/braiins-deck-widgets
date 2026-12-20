//! Widget domain state, campaign progress calculations, and lifecycle transitions.

use bmc_wasm_sdk::BitmapId;

use crate::config::WidgetConfig;

/// One campaign funding milestone parsed from Donio.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Milestone {
    pub amount_cents: u64,
    pub text: String,
}

/// Parsed Donio campaign telemetry.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CampaignStats {
    pub slug: String,
    pub title: String,
    pub author: Option<String>,
    pub currency: &'static str,
    pub current_amount_cents: u64,
    pub target_amount_cents: Option<u64>,
    pub donations_count: u64,
    pub status: String,
    pub days_left: Option<i64>,
    pub cover_image_url: Option<String>,
    pub milestones: Vec<Milestone>,
}

impl CampaignStats {
    /// Goal amount used as the 100% progress bar denominator:
    /// campaign target when set, otherwise the highest milestone if present.
    #[must_use]
    pub fn effective_goal_cents(&self) -> Option<u64> {
        if let Some(target) = self.target_amount_cents.filter(|&v| v > 0) {
            return Some(target);
        }
        self.milestones
            .iter()
            .map(|m| m.amount_cents)
            .max()
            .filter(|&v| v > 0)
    }

    /// Clamped `[0.0, 1.0]` fill ratio for the progress bar, or `None` for open-ended campaigns.
    #[must_use]
    pub fn progress_fraction(&self) -> Option<f32> {
        let goal = self.effective_goal_cents()?;
        let ratio = (self.current_amount_cents as f64 / goal as f64).clamp(0.0, 1.0);
        Some(ratio as f32)
    }

    /// Human-readable percentage string (e.g. `"17%"`, `"<1%"`, `"151%"`), if a goal exists.
    #[must_use]
    pub fn percent_label(&self) -> Option<String> {
        let goal = self.effective_goal_cents()?;
        if self.current_amount_cents == 0 {
            return Some("0%".to_owned());
        }
        if self.current_amount_cents < goal {
            let pct = ((self.current_amount_cents as f64 / goal as f64) * 100.0).floor() as u64;
            if pct == 0 {
                return Some("<1%".to_owned());
            }
            return Some(format!("{}%", pct.min(99)));
        }
        let pct = ((self.current_amount_cents as f64 / goal as f64) * 100.0).round() as u64;
        Some(format!("{pct}%"))
    }

    /// Whether the campaign has reached or exceeded its goal.
    #[must_use]
    pub fn is_goal_reached(&self) -> bool {
        self.effective_goal_cents()
            .is_some_and(|goal| self.current_amount_cents >= goal)
    }

    /// Next unreached milestone, if any.
    #[must_use]
    pub fn next_milestone(&self) -> Option<&Milestone> {
        self.milestones
            .iter()
            .find(|m| m.amount_cents > self.current_amount_cents)
    }
}

/// Lifecycle state of the active campaign fetch.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum FetchState {
    Loading,
    Loaded(Box<CampaignStats>),
    Error,
}

/// Complete in-memory state of the Donio Campaign widget.
#[derive(Clone, Debug)]
pub struct WidgetState {
    pub config: WidgetConfig,
    pub fetch_state: FetchState,
    pub consecutive_failures: u32,
    pub cover_bitmap: Option<BitmapId>,
    pub loaded_cover_url: Option<String>,
}

impl WidgetState {
    #[must_use]
    pub fn new(config: WidgetConfig) -> Self {
        Self {
            config,
            fetch_state: FetchState::Loading,
            consecutive_failures: 0,
            cover_bitmap: None,
            loaded_cover_url: None,
        }
    }

    /// Apply a new configuration snapshot.
    ///
    /// Returns `true` when the campaign URL changed and data must be re-fetched immediately.
    pub fn apply_config(&mut self, next: WidgetConfig) -> bool {
        let target_changed = self.config.target != next.target;
        self.config = next;
        if target_changed {
            self.fetch_state = FetchState::Loading;
            self.consecutive_failures = 0;
            self.cover_bitmap = None;
            self.loaded_cover_url = None;
        }
        target_changed
    }

    /// Record a successful campaign update.
    pub fn on_stats(&mut self, stats: CampaignStats) {
        self.consecutive_failures = 0;
        self.fetch_state = FetchState::Loaded(Box::new(stats));
    }

    /// Record a decoded cover bitmap for `url`.
    pub fn on_cover_loaded(&mut self, url: String, bitmap: BitmapId) {
        self.loaded_cover_url = Some(url);
        self.cover_bitmap = Some(bitmap);
    }

    /// Cover image URL needing fetch/decode when cover images are enabled.
    #[must_use]
    pub fn pending_cover_url(&self) -> Option<String> {
        if !self.config.show_cover_image {
            return None;
        }
        let FetchState::Loaded(stats) = &self.fetch_state else {
            return None;
        };
        let url = stats.cover_image_url.as_deref()?;
        if self.loaded_cover_url.as_deref() == Some(url) && self.cover_bitmap.is_some() {
            return None;
        }
        Some(url.to_owned())
    }

    /// Record a fetch/parse failure while preserving last good campaign data if loaded.
    pub fn on_failure(&mut self) {
        self.consecutive_failures = self.consecutive_failures.saturating_add(1);
        if matches!(self.fetch_state, FetchState::Loading) {
            self.fetch_state = FetchState::Error;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{CampaignStats, FetchState, Milestone, WidgetState};
    use crate::config::{CampaignTarget, DonioHost, WidgetConfig};

    fn sample_stats(current_cents: u64, target_cents: Option<u64>) -> CampaignStats {
        CampaignStats {
            slug: "ceska-ai".to_owned(),
            title: "NeoMarvin: komunitní neocloud z Česka".to_owned(),
            author: Some("Abago holding s.r.o.".to_owned()),
            currency: "Kč",
            current_amount_cents: current_cents,
            target_amount_cents: target_cents,
            donations_count: 27,
            status: "active".to_owned(),
            days_left: Some(85),
            cover_image_url: Some("https://static.donio.cz/sample.webp".to_owned()),
            milestones: vec![
                Milestone {
                    amount_cents: 8_750_000,
                    text: "První Mac Studio".to_owned(),
                },
                Milestone {
                    amount_cents: 35_000_000,
                    text: "Plný provoz".to_owned(),
                },
            ],
        }
    }

    #[test]
    fn computes_progress_fraction_percent_and_overfunding() {
        let s17 = sample_stats(5_950_000, Some(35_000_000));
        assert_eq!(s17.percent_label().as_deref(), Some("17%"));
        assert!(!s17.is_goal_reached());
        assert!((s17.progress_fraction().unwrap() - 0.17).abs() < 0.001);
        assert_eq!(s17.next_milestone().unwrap().amount_cents, 8_750_000);

        let s_tiny = sample_stats(10_000, Some(35_000_000));
        assert_eq!(s_tiny.percent_label().as_deref(), Some("<1%"));

        let s_near = sample_stats(34_999_900, Some(35_000_000));
        assert_eq!(s_near.percent_label().as_deref(), Some("99%"));

        let s_over = sample_stats(52_850_000, Some(35_000_000));
        assert_eq!(s_over.percent_label().as_deref(), Some("151%"));
        assert!(s_over.is_goal_reached());
        assert_eq!(s_over.progress_fraction(), Some(1.0));
    }

    #[test]
    fn preserves_loaded_stats_on_transient_failure_and_resets_on_target_change() {
        let mut state = WidgetState::new(WidgetConfig::default());
        state.on_stats(sample_stats(5_950_000, Some(35_000_000)));
        state.on_failure();
        assert!(matches!(state.fetch_state, FetchState::Loaded(_)));

        let next = WidgetConfig {
            target: CampaignTarget::new(DonioHost::Sk, "zachranme-vilyho".to_owned()),
            ..WidgetConfig::default()
        };
        assert!(state.apply_config(next));
        assert_eq!(state.fetch_state, FetchState::Loading);
        assert!(state.cover_bitmap.is_none());
    }
}
