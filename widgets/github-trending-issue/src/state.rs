//! Domain state, active-issue cycling, and avatar tracking for GitHub Trending Issue.

use bmc_wasm_sdk::BitmapId;

use crate::config::{IssueSort, WidgetConfig};

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TrendingIssue {
    pub repo: String,
    pub number: u64,
    pub title: String,
    pub reactions: u64,
    pub comments: u64,
    pub author: String,
    pub avatar_url: Option<String>,
    pub created_date: String,
    pub label: Option<String>,
}

impl TrendingIssue {
    /// Primary ranking score according to the selected sort mode.
    #[must_use]
    pub const fn primary_metric(&self, sort: IssueSort) -> u64 {
        match sort {
            IssueSort::Reactions => self.reactions,
            IssueSort::Comments => self.comments,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum FetchState {
    Loading,
    Loaded(Vec<TrendingIssue>),
    Empty,
    Error,
}

#[derive(Clone, Debug)]
pub struct WidgetState {
    pub config: WidgetConfig,
    pub fetch_state: FetchState,
    pub selected_index: usize,
    pub avatar_bitmap: Option<BitmapId>,
    pub loaded_avatar_url: Option<String>,
}

impl WidgetState {
    #[must_use]
    pub fn new(config: WidgetConfig) -> Self {
        Self {
            config,
            fetch_state: FetchState::Loading,
            selected_index: 0,
            avatar_bitmap: None,
            loaded_avatar_url: None,
        }
    }

    pub fn apply_config(&mut self, next: WidgetConfig) -> bool {
        let query_changed = self.config.window != next.window
            || self.config.sort != next.sort
            || self.config.repo != next.repo
            || self.config.language != next.language
            || self.config.github_token != next.github_token;
        self.config = next;
        if query_changed {
            self.fetch_state = FetchState::Loading;
            self.selected_index = 0;
            self.avatar_bitmap = None;
            self.loaded_avatar_url = None;
        }
        query_changed
    }

    pub fn on_issues(&mut self, issues: Vec<TrendingIssue>) {
        if issues.is_empty() {
            self.fetch_state = FetchState::Empty;
            self.selected_index = 0;
        } else {
            if self.selected_index >= issues.len() {
                self.selected_index = 0;
            }
            self.fetch_state = FetchState::Loaded(issues);
        }
    }

    /// Cycle to the next trending issue when the user taps the widget.
    /// Returns `true` if the active issue actually changed.
    pub fn cycle_next(&mut self) -> bool {
        let FetchState::Loaded(issues) = &self.fetch_state else {
            return false;
        };
        if issues.len() <= 1 {
            return false;
        }
        self.selected_index = (self.selected_index + 1) % issues.len();
        self.avatar_bitmap = None;
        self.loaded_avatar_url = None;
        true
    }

    /// Currently displayed issue.
    #[must_use]
    pub fn active_issue(&self) -> Option<&TrendingIssue> {
        let FetchState::Loaded(issues) = &self.fetch_state else {
            return None;
        };
        issues.get(self.selected_index).or_else(|| issues.first())
    }

    pub fn on_failure(&mut self) {
        if matches!(self.fetch_state, FetchState::Loading) {
            self.fetch_state = FetchState::Error;
        }
    }

    pub fn on_avatar_loaded(&mut self, url: String, bitmap: BitmapId) {
        self.loaded_avatar_url = Some(url);
        self.avatar_bitmap = Some(bitmap);
    }

    #[must_use]
    pub fn pending_avatar_url(&self) -> Option<String> {
        if !self.config.show_avatar {
            return None;
        }
        let url = self.active_issue()?.avatar_url.as_deref()?;
        if self.loaded_avatar_url.as_deref() == Some(url) && self.avatar_bitmap.is_some() {
            return None;
        }
        Some(url.to_owned())
    }
}

#[cfg(test)]
mod tests {
    use super::{FetchState, TrendingIssue, WidgetState};
    use crate::config::WidgetConfig;

    fn sample_issue(number: u64) -> TrendingIssue {
        TrendingIssue {
            repo: "edde746/plezy".to_owned(),
            number,
            title: format!("Issue #{number}"),
            reactions: 118,
            comments: 69,
            author: "edde746".to_owned(),
            avatar_url: Some(format!("https://avatars.githubusercontent.com/u/{number}?s=160")),
            created_date: "2026-11-26".to_owned(),
            label: Some("beta".to_owned()),
        }
    }

    #[test]
    fn preserves_loaded_issues_on_transient_error_and_cycles_on_tap() {
        let mut st = WidgetState::new(WidgetConfig::default());
        st.on_issues(vec![sample_issue(1), sample_issue(2)]);
        assert_eq!(st.active_issue().unwrap().number, 1);
        assert!(st.pending_avatar_url().is_some());

        assert!(st.cycle_next());
        assert_eq!(st.active_issue().unwrap().number, 2);
        assert!(st.cycle_next());
        assert_eq!(st.active_issue().unwrap().number, 1);

        st.on_failure();
        assert!(matches!(st.fetch_state, FetchState::Loaded(_)));

        let mut next = WidgetConfig::default();
        next.repo = Some("rust-lang/rust".to_owned());
        assert!(st.apply_config(next));
        assert_eq!(st.fetch_state, FetchState::Loading);
    }
}
