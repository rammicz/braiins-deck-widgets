//! Donio RSC client headers, zero-fuel `"project"` JSON slice extractor,
//! JSON Pointer parser, and Czech/Slovak currency & date formatters.

use crate::config::CampaignTarget;
use crate::state::{CampaignStats, Milestone};

/// Next.js RSC request headers — returns compact ~230 KB `text/x-component` stream
/// instead of the full ~880 KB SSR HTML document.
pub const RSC_REQUEST_HEADERS: &str =
    "User-Agent: Mozilla/5.0 (BraiinsDeckWidget)\nRSC: 1\nAccept: text/x-component";

const PROJECT_MARKER: &[u8] = b"\"project\":{\"id\":";
const NBSP: char = '\u{a0}';

/// Abstraction over RFC 6901 JSON Pointer lookup (Dependency Inversion).
///
/// Implemented by `bmc_wasm_sdk::JsonDoc` on wasm32 and by lightweight maps in native tests.
pub trait JsonLookup {
    fn str_at(&self, path: &str) -> Option<String>;
    fn i64_at(&self, path: &str) -> Option<i64>;
    fn len_at(&self, path: &str) -> Option<usize>;
}

/// Locate the `"project":{"id":...}` JSON object slice inside a Donio RSC response
/// without decoding or scanning the rest of the stream.
#[must_use]
pub fn extract_project_json(rsc: &[u8]) -> Option<&[u8]> {
    let idx = find_bytes(rsc, PROJECT_MARKER)?;
    let obj_start = idx + b"\"project\":".len();
    balanced_json_object(&rsc[obj_start..])
}

fn find_bytes(haystack: &[u8], needle: &[u8]) -> Option<usize> {
    let n = needle.len();
    if n == 0 || n > haystack.len() {
        return None;
    }
    let mut shift = [n; 256];
    for (i, &b) in needle[..n - 1].iter().enumerate() {
        shift[usize::from(b)] = n - 1 - i;
    }
    let last = n - 1;
    let mut i = 0;
    while i + n <= haystack.len() {
        let mut j = last;
        while haystack[i + j] == needle[j] {
            if j == 0 {
                return Some(i);
            }
            j -= 1;
        }
        i += shift[usize::from(haystack[i + last])];
    }
    None
}

fn balanced_json_object(bytes: &[u8]) -> Option<&[u8]> {
    if bytes.first().copied() != Some(b'{') {
        return None;
    }
    let mut depth: usize = 0;
    let mut in_string = false;
    let mut i = 0;
    while i < bytes.len() {
        let b = bytes[i];
        if in_string {
            if b == b'\\' {
                i += 2;
                continue;
            }
            if b == b'"' {
                in_string = false;
            }
        } else {
            match b {
                b'"' => in_string = true,
                b'{' => depth += 1,
                b'}' => {
                    depth = depth.checked_sub(1)?;
                    if depth == 0 {
                        return Some(&bytes[..=i]);
                    }
                }
                _ => {}
            }
        }
        i += 1;
    }
    None
}

/// Parse Donio campaign statistics from the extracted `project` JSON document.
#[must_use]
pub fn parse_campaign_stats(
    doc: &impl JsonLookup,
    target: &CampaignTarget,
    now_unix_secs: i64,
) -> Option<CampaignStats> {
    let current_amount_cents = doc
        .i64_at("/statistics/currentAmountInCents")
        .and_then(|v| u64::try_from(v).ok())?;

    let target_amount_cents = doc
        .i64_at("/statistics/targetAmountInCents")
        .and_then(|v| u64::try_from(v).ok())
        .filter(|&v| v > 0);

    let donations_count = doc
        .i64_at("/statistics/donationsCount")
        .and_then(|v| u64::try_from(v).ok())
        .unwrap_or(0);

    let slug = doc
        .str_at("/slug")
        .map(|s| s.trim().to_owned())
        .filter(|s| !s.is_empty())
        .unwrap_or_else(|| target.slug.clone());

    let title = doc
        .str_at("/content/currentName")
        .or_else(|| doc.str_at("/content/baseName"))
        .map(|s| s.trim().to_owned())
        .filter(|s| !s.is_empty())
        .unwrap_or_else(|| slug.clone());

    let author = doc
        .str_at("/content/texts/author")
        .map(|s| s.trim().to_owned())
        .filter(|s| !s.is_empty());

    let status = doc
        .str_at("/state/status")
        .map(|s| s.trim().to_owned())
        .filter(|s| !s.is_empty())
        .unwrap_or_else(|| "active".to_owned());

    let days_left = doc
        .str_at("/timestamps/scheduledEnding")
        .and_then(|ts| parse_iso_days_left(&ts, now_unix_secs));

    let cover_image_url = doc
        .str_at("/content/mainPhoto/sizes/smallCropped/path")
        .or_else(|| doc.str_at("/content/mainPhoto/sizes/miniCropped/path"))
        .or_else(|| doc.str_at("/content/mainPhoto/sizes/small/path"))
        .map(|s| s.trim().to_owned())
        .filter(|s| s.starts_with("https://") || s.starts_with("http://"));

    let milestone_count = doc.len_at("/milestones").unwrap_or(0).min(5);
    let mut milestones = Vec::with_capacity(milestone_count);
    for i in 0..milestone_count {
        let Some(amount_cents) = doc
            .i64_at(&format!("/milestones/{i}/amountInCents"))
            .and_then(|v| u64::try_from(v).ok())
            .filter(|&v| v > 0)
        else {
            continue;
        };
        let text = doc
            .str_at(&format!("/milestones/{i}/text"))
            .map(|s| s.trim().to_owned())
            .unwrap_or_default();
        milestones.push(Milestone { amount_cents, text });
    }
    milestones.sort_by_key(|m| m.amount_cents);

    Some(CampaignStats {
        slug,
        title,
        author,
        currency: target.host.currency_symbol(),
        current_amount_cents,
        target_amount_cents,
        donations_count,
        status,
        days_left,
        cover_image_url,
        milestones,
    })
}

/// Format an amount stored in cents (haléře/eurocents) with Czech/Slovak non-breaking space grouping,
/// e.g. `5_950_000` + `"Kč"` → `"59\u{a0}500\u{a0}Kč"`.
#[must_use]
pub fn format_currency_amount(cents: u64, currency: &str) -> String {
    let whole = cents / 100;
    let grouped = format_grouped_u64(whole);
    let mut out = String::with_capacity(grouped.len() + currency.len() + 2);
    out.push_str(&grouped);
    out.push(NBSP);
    out.push_str(currency);
    out
}

/// Format an integer with non-breaking space thousands separators (`59 500`, `1 250 000`).
#[must_use]
pub fn format_grouped_u64(value: u64) -> String {
    let digits = value.to_string();
    let len = digits.len();
    let mut out = String::with_capacity(len + len / 3);
    for (idx, ch) in digits.chars().enumerate() {
        if idx > 0 && (len - idx).is_multiple_of(3) {
            out.push(NBSP);
        }
        out.push(ch);
    }
    out
}

/// Compute whole days remaining until an ISO-8601 date (`YYYY-MM-DD...`).
#[must_use]
pub fn parse_iso_days_left(iso: &str, now_unix_secs: i64) -> Option<i64> {
    let date_part = iso.trim().split('T').next()?;
    let mut parts = date_part.split('-');
    let year: i64 = parts.next()?.parse().ok()?;
    let month: i64 = parts.next()?.parse().ok()?;
    let day: i64 = parts.next()?.parse().ok()?;
    if !(1..=12).contains(&month) || !(1..=31).contains(&day) {
        return None;
    }

    let end_days = days_from_civil(year, month, day);
    let now_days = now_unix_secs.div_euclid(86_400);
    Some((end_days - now_days).max(0))
}

/// Howard Hinnant's civil-to-days algorithm (days since 1970-01-01).
const fn days_from_civil(year: i64, month: i64, day: i64) -> i64 {
    let y = if month <= 2 { year - 1 } else { year };
    let era = if y >= 0 { y } else { y - 399 } / 400;
    let yoe = y - era * 400;
    let m = month;
    let doy = (153 * (m + if m > 2 { -3 } else { 9 }) + 2) / 5 + day - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    era * 146_097 + doe - 719_468
}

#[cfg(test)]
mod tests {
    use std::collections::HashMap;

    use super::{
        JsonLookup, extract_project_json, format_currency_amount, format_grouped_u64,
        parse_campaign_stats, parse_iso_days_left,
    };
    use crate::config::CampaignTarget;

    struct MockDoc {
        strs: HashMap<&'static str, &'static str>,
        ints: HashMap<&'static str, i64>,
        lens: HashMap<&'static str, usize>,
    }

    impl JsonLookup for MockDoc {
        fn str_at(&self, path: &str) -> Option<String> {
            self.strs.get(path).map(|s| (*s).to_owned())
        }

        fn i64_at(&self, path: &str) -> Option<i64> {
            self.ints.get(path).copied()
        }

        fn len_at(&self, path: &str) -> Option<usize> {
            self.lens.get(path).copied()
        }
    }

    #[test]
    fn extracts_project_json_slice_from_rsc_stream() {
        let rsc = br#"9:I[123]
ae:["$","$Laf",null,{"values":{"project":{"id":"abc","slug":"ceska-ai","content":{"currentName":"NeoMarvin: \"AI\" {test}"},"statistics":{"currentAmountInCents":5950000,"targetAmountInCents":35000000}}}}]
af:["$","div"]"#;
        let slice = extract_project_json(rsc).expect("should extract project json");
        let text = core::str::from_utf8(slice).unwrap();
        assert!(text.starts_with("{\"id\":\"abc\""));
        assert!(text.ends_with("\"targetAmountInCents\":35000000}}"));
    }

    #[test]
    fn parses_campaign_stats_and_milestones() {
        let doc = MockDoc {
            strs: HashMap::from([
                ("/slug", "ceska-ai"),
                (
                    "/content/currentName",
                    "NeoMarvin: komunitní neocloud z Česka",
                ),
                ("/content/texts/author", "Abago holding s.r.o."),
                ("/state/status", "active"),
                ("/timestamps/scheduledEnding", "2027-03-16T22:59:59.000+00:00"),
                (
                    "/content/mainPhoto/sizes/smallCropped/path",
                    "https://static.donio.cz/photos/projects/small-cropped/a/2/test.webp",
                ),
                ("/milestones/0/text", "První Mac Studio"),
                ("/milestones/1/text", "2× Mac Studio"),
            ]),
            ints: HashMap::from([
                ("/statistics/currentAmountInCents", 5_950_000),
                ("/statistics/targetAmountInCents", 35_000_000),
                ("/statistics/donationsCount", 27),
                ("/milestones/0/amountInCents", 8_750_000),
                ("/milestones/1/amountInCents", 35_000_000),
            ]),
            lens: HashMap::from([("/milestones", 2)]),
        };

        // 2026-12-20T00:00:00Z = 1_797_724_800? Let's verify via parse_iso_days_left:
        // 2026-12-20 -> 2027-03-16 is 86 days.
        let now_2026_12_20 = super::days_from_civil(2026, 12, 20) * 86_400;
        let stats = parse_campaign_stats(&doc, &CampaignTarget::default_target(), now_2026_12_20)
            .expect("stats should parse");

        assert_eq!(stats.title, "NeoMarvin: komunitní neocloud z Česka");
        assert_eq!(stats.current_amount_cents, 5_950_000);
        assert_eq!(stats.target_amount_cents, Some(35_000_000));
        assert_eq!(stats.donations_count, 27);
        assert_eq!(stats.days_left, Some(86));
        assert_eq!(stats.milestones.len(), 2);
        assert_eq!(stats.currency, "Kč");
    }

    #[test]
    fn formats_currency_and_groups_digits() {
        assert_eq!(format_grouped_u64(0), "0");
        assert_eq!(format_grouped_u64(950), "950");
        assert_eq!(format_grouped_u64(59_500), "59\u{a0}500");
        assert_eq!(format_grouped_u64(151_284_599), "151\u{a0}284\u{a0}599");
        assert_eq!(
            format_currency_amount(5_950_000, "Kč"),
            "59\u{a0}500\u{a0}Kč"
        );
        assert_eq!(
            format_currency_amount(399_989_054, "€"),
            "3\u{a0}999\u{a0}890\u{a0}€"
        );
    }

    #[test]
    fn parses_iso_days_left_accurately() {
        let now = super::days_from_civil(2026, 12, 20) * 86_400;
        assert_eq!(
            parse_iso_days_left("2026-12-25T23:59:59Z", now),
            Some(5)
        );
        assert_eq!(
            parse_iso_days_left("2026-12-10T00:00:00Z", now),
            Some(0)
        );
    }
}
