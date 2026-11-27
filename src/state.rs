//! Widget domain state and transitions.

use bmc_wasm_sdk::BitmapId;

use crate::config::WidgetConfig;

/// Parsed YouTube channel metrics shown on the widget.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ChannelStats {
    pub title: String,
    pub handle: String,
    pub subscribers: String,
    pub videos: Option<String>,
    pub avatar_url: Option<String>,
}

/// Lifecycle state for the active channel fetch.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum FetchState {
    Loading,
    Loaded(ChannelStats),
    Error,
}

/// Complete in-memory state of the YouTube Subscribers widget.
#[derive(Clone, Debug)]
pub struct WidgetState {
    pub config: WidgetConfig,
    pub cached_browse_id: Option<String>,
    pub fetch_state: FetchState,
    pub consecutive_failures: u32,
    pub avatar_bitmap: Option<BitmapId>,
    pub loaded_avatar_url: Option<String>,
}

impl WidgetState {
    #[must_use]
    pub fn new(config: WidgetConfig) -> Self {
        Self {
            config,
            cached_browse_id: None,
            fetch_state: FetchState::Loading,
            consecutive_failures: 0,
            avatar_bitmap: None,
            loaded_avatar_url: None,
        }
    }

    /// Apply a new configuration snapshot.
    ///
    /// Returns `true` when the target handle changed and data should be re-fetched immediately.
    pub fn apply_config(&mut self, next: WidgetConfig) -> bool {
        let handle_changed = !self.config.handle.eq_ignore_ascii_case(&next.handle);
        self.config = next;
        if handle_changed {
            self.cached_browse_id = None;
            self.fetch_state = FetchState::Loading;
            self.consecutive_failures = 0;
            self.avatar_bitmap = None;
            self.loaded_avatar_url = None;
        }
        handle_changed
    }

    /// Record a freshly resolved channel `browseId`.
    pub fn set_browse_id(&mut self, browse_id: String) {
        self.cached_browse_id = Some(browse_id);
    }

    /// Record a successful channel stats update.
    pub fn on_stats(&mut self, stats: ChannelStats) {
        self.consecutive_failures = 0;
        self.fetch_state = FetchState::Loaded(stats);
    }

    /// Record a decoded channel avatar bitmap for `url`.
    pub fn on_avatar_loaded(&mut self, url: String, bitmap: BitmapId) {
        self.loaded_avatar_url = Some(url);
        self.avatar_bitmap = Some(bitmap);
    }

    /// Returns the avatar URL to download when channel logos are enabled and the current
    /// channel's avatar has not yet been decoded.
    #[must_use]
    pub fn pending_avatar_url(&self) -> Option<String> {
        if !self.config.show_channel_logo {
            return None;
        }
        let FetchState::Loaded(stats) = &self.fetch_state else {
            return None;
        };
        let url = stats.avatar_url.as_deref()?;
        if self.loaded_avatar_url.as_deref() == Some(url) && self.avatar_bitmap.is_some() {
            return None;
        }
        Some(url.to_owned())
    }

    /// Record a fetch/parse failure while preserving last good data when available.
    pub fn on_failure(&mut self) {
        self.consecutive_failures = self.consecutive_failures.saturating_add(1);
        // After repeated browse failures, drop the cached browseId so the next retry re-resolves.
        if self.consecutive_failures >= 3 {
            self.cached_browse_id = None;
        }
        if matches!(self.fetch_state, FetchState::Loading) {
            self.fetch_state = FetchState::Error;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{ChannelStats, FetchState, WidgetState};
    use crate::config::WidgetConfig;

    fn sample_stats() -> ChannelStats {
        ChannelStats {
            title: "Jirka Hernik".to_owned(),
            handle: "@jirkahernik".to_owned(),
            subscribers: "17.9K".to_owned(),
            videos: Some("520 videos".to_owned()),
            avatar_url: Some("https://yt3.googleusercontent.com/sample=s160".to_owned()),
        }
    }

    #[test]
    fn keeps_last_good_stats_on_transient_failure() {
        let mut state = WidgetState::new(WidgetConfig::default());
        state.set_browse_id("UC9xyobUju3jFwbwT-Kbo-IA".to_owned());
        state.on_stats(sample_stats());
        state.on_failure();
        assert!(matches!(state.fetch_state, FetchState::Loaded(_)));
        assert!(state.cached_browse_id.is_some());

        state.on_failure();
        state.on_failure();
        assert!(state.cached_browse_id.is_none());
        assert!(matches!(state.fetch_state, FetchState::Loaded(_)));
    }

    #[test]
    fn changing_handle_resets_state_and_cache() {
        let mut state = WidgetState::new(WidgetConfig::default());
        state.set_browse_id("UC123".to_owned());
        state.on_stats(sample_stats());
        assert!(state.pending_avatar_url().is_some());

        let mut next = WidgetConfig::default();
        next.handle = "@veritasium".to_owned();
        assert!(state.apply_config(next));
        assert!(state.cached_browse_id.is_none());
        assert!(state.avatar_bitmap.is_none());
        assert_eq!(state.fetch_state, FetchState::Loading);
    }

    #[test]
    fn pending_avatar_respects_show_channel_logo_toggle() {
        let mut cfg = WidgetConfig::default();
        cfg.show_channel_logo = false;
        let mut state = WidgetState::new(cfg);
        state.on_stats(sample_stats());
        assert!(state.pending_avatar_url().is_none());

        let mut enabled = WidgetConfig::default();
        enabled.show_channel_logo = true;
        assert!(!state.apply_config(enabled));
        assert_eq!(
            state.pending_avatar_url().as_deref(),
            Some("https://yt3.googleusercontent.com/sample=s160")
        );
    }
}
