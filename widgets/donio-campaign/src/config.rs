//! Widget configuration parsing and Donio campaign URL/slug normalization.

use bmc_wasm_sdk::params::Params;

pub const DEFAULT_CAMPAIGN: &str = "https://donio.cz/ceska-ai";
pub const DEFAULT_REFRESH_MINUTES: i32 = 20;
const MIN_REFRESH_MINUTES: i32 = 5;
const MAX_REFRESH_MINUTES: i32 = 120;

/// Supported Donio regional domains.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DonioHost {
    Cz,
    Sk,
}

impl DonioHost {
    #[must_use]
    pub const fn domain(self) -> &'static str {
        match self {
            Self::Cz => "donio.cz",
            Self::Sk => "donio.sk",
        }
    }

    #[must_use]
    pub const fn tld(self) -> &'static str {
        match self {
            Self::Cz => "cz",
            Self::Sk => "sk",
        }
    }

    #[must_use]
    pub const fn currency_symbol(self) -> &'static str {
        match self {
            Self::Cz => "Kč",
            Self::Sk => "€",
        }
    }
}

/// Normalized Donio campaign target resolved from user input.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CampaignTarget {
    pub host: DonioHost,
    pub slug: String,
    pub url: String,
}

impl CampaignTarget {
    #[must_use]
    pub fn new(host: DonioHost, slug: String) -> Self {
        let url = format!("https://{}/{slug}", host.domain());
        Self { host, slug, url }
    }

    #[must_use]
    pub fn default_target() -> Self {
        Self::new(DonioHost::Cz, "ceska-ai".to_owned())
    }
}

/// Complete validated widget configuration.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct WidgetConfig {
    pub campaign_input: String,
    pub target: CampaignTarget,
    pub show_cover_image: bool,
    pub show_milestones: bool,
    pub refresh_minutes: i32,
}

impl Default for WidgetConfig {
    fn default() -> Self {
        Self {
            campaign_input: DEFAULT_CAMPAIGN.to_owned(),
            target: CampaignTarget::default_target(),
            show_cover_image: true,
            show_milestones: true,
            refresh_minutes: DEFAULT_REFRESH_MINUTES,
        }
    }
}

impl WidgetConfig {
    /// Materialize a validated [`WidgetConfig`] from a runtime params snapshot.
    #[must_use]
    pub fn from_params(snap: &Params) -> Self {
        let raw_campaign = snap.get_str("campaign").unwrap_or(DEFAULT_CAMPAIGN);
        let target = normalize_campaign(raw_campaign).unwrap_or_else(CampaignTarget::default_target);
        let show_cover_image = snap.get_bool("show_cover_image").unwrap_or(true);
        let show_milestones = snap.get_bool("show_milestones").unwrap_or(true);
        let refresh_minutes = snap
            .get_i32("refresh_minutes")
            .unwrap_or(DEFAULT_REFRESH_MINUTES)
            .clamp(MIN_REFRESH_MINUTES, MAX_REFRESH_MINUTES);

        Self {
            campaign_input: raw_campaign.trim().to_owned(),
            target,
            show_cover_image,
            show_milestones,
            refresh_minutes,
        }
    }

    /// Refresh interval in milliseconds.
    #[must_use]
    pub fn refresh_interval_ms(&self) -> u32 {
        let mins = u32::try_from(
            self.refresh_minutes
                .clamp(MIN_REFRESH_MINUTES, MAX_REFRESH_MINUTES),
        )
        .unwrap_or(20);
        mins.saturating_mul(60_000)
    }
}

/// Normalize a user-supplied Donio URL or bare campaign slug.
///
/// Accepts forms such as `https://donio.cz/ceska-ai`, `donio.cz/ceska-ai?utm=...`,
/// `https://donio.sk/zachranme-vilyho`, or `ceska-ai`.
#[must_use]
pub fn normalize_campaign(raw: &str) -> Option<CampaignTarget> {
    let mut s = raw.trim();
    if s.is_empty() {
        return None;
    }

    let mut host = DonioHost::Cz;
    for (prefix, detected_host) in [
        ("https://www.donio.cz/", DonioHost::Cz),
        ("http://www.donio.cz/", DonioHost::Cz),
        ("https://donio.cz/", DonioHost::Cz),
        ("http://donio.cz/", DonioHost::Cz),
        ("www.donio.cz/", DonioHost::Cz),
        ("donio.cz/", DonioHost::Cz),
        ("https://www.donio.sk/", DonioHost::Sk),
        ("http://www.donio.sk/", DonioHost::Sk),
        ("https://donio.sk/", DonioHost::Sk),
        ("http://donio.sk/", DonioHost::Sk),
        ("www.donio.sk/", DonioHost::Sk),
        ("donio.sk/", DonioHost::Sk),
    ] {
        if let Some(rest) = strip_ascii_prefix_ci(s, prefix) {
            s = rest;
            host = detected_host;
            break;
        }
    }

    // Drop query string, fragment, and trailing subpaths (e.g. /prispět or /aktuality).
    let slug = s
        .trim_start_matches('/')
        .split(['/', '?', '#'])
        .next()
        .unwrap_or("")
        .trim();

    if slug.is_empty() || slug.len() > 128 {
        return None;
    }

    if !slug
        .chars()
        .all(|c| c.is_ascii_alphanumeric() || matches!(c, '-' | '_'))
    {
        return None;
    }

    Some(CampaignTarget::new(host, slug.to_owned()))
}

fn strip_ascii_prefix_ci<'a>(input: &'a str, prefix: &str) -> Option<&'a str> {
    let head = input.get(..prefix.len())?;
    if head.eq_ignore_ascii_case(prefix) {
        Some(&input[prefix.len()..])
    } else {
        None
    }
}

#[cfg(test)]
mod tests {
    use super::{CampaignTarget, DonioHost, WidgetConfig, normalize_campaign};

    #[test]
    fn normalizes_cz_sk_urls_and_bare_slugs() {
        assert_eq!(
            normalize_campaign("https://donio.cz/ceska-ai"),
            Some(CampaignTarget::new(DonioHost::Cz, "ceska-ai".to_owned()))
        );
        assert_eq!(
            normalize_campaign("  https://www.donio.cz/ceska-ai/?utm_source=x#top  "),
            Some(CampaignTarget::new(DonioHost::Cz, "ceska-ai".to_owned()))
        );
        assert_eq!(
            normalize_campaign("ceska-ai"),
            Some(CampaignTarget::new(DonioHost::Cz, "ceska-ai".to_owned()))
        );
        assert_eq!(
            normalize_campaign("https://donio.sk/zachranme-vilyho"),
            Some(CampaignTarget::new(
                DonioHost::Sk,
                "zachranme-vilyho".to_owned()
            ))
        );
        assert_eq!(normalize_campaign("   "), None);
        assert_eq!(normalize_campaign("https://evil.example/foo"), None);
    }

    #[test]
    fn default_config_targets_ceska_ai() {
        let cfg = WidgetConfig::default();
        assert_eq!(cfg.target.url, "https://donio.cz/ceska-ai");
        assert_eq!(cfg.target.host.currency_symbol(), "Kč");
        assert_eq!(cfg.refresh_minutes, 20);
        assert_eq!(cfg.refresh_interval_ms(), 1_200_000);

        let too_fast = WidgetConfig {
            refresh_minutes: 1,
            ..WidgetConfig::default()
        };
        assert_eq!(too_fast.refresh_interval_ms(), 300_000);
    }
}
