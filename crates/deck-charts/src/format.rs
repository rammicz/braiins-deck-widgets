//! Compact human-readable number, delta, and UTC date formatters.

use bmc_wasm_sdk::SystemTime;

/// Format a non-negative integer in compact SI-like notation (`950`, `12.5K`, `16.9M`, `424.3B`, `107.3T`).
#[must_use]
pub fn format_compact_u128(value: u128) -> String {
    format_compact_f64(value as f64)
}

/// Format a non-negative floating-point quantity in compact notation (`K`, `M`, `B`, `T`, `P`).
#[must_use]
pub fn format_compact_f64(value: f64) -> String {
    if !value.is_finite() || value <= 0.0 {
        return "0".to_owned();
    }

    const UNITS: &[(f64, &str)] = &[
        (1e15, "P"),
        (1e12, "T"),
        (1e9, "B"),
        (1e6, "M"),
        (1e3, "K"),
    ];

    for &(threshold, suffix) in UNITS {
        if value >= threshold {
            let scaled = value / threshold;
            return if scaled >= 100.0 {
                format!("{scaled:.1}{suffix}")
            } else if scaled >= 10.0 {
                format!("{scaled:.1}{suffix}")
            } else {
                format!("{scaled:.2}{suffix}")
            };
        }
    }

    format!("{:.0}", value.round())
}

/// Format a signed percentage change (e.g. `+14.2%`, `-3.8%`, `0.0%`).
#[must_use]
pub fn format_percent_delta(pct: f64) -> String {
    if !pct.is_finite() || pct.abs() < 0.05 {
        return "0.0%".to_owned();
    }
    if pct > 0.0 {
        format!("+{pct:.1}%")
    } else {
        format!("{pct:.1}%")
    }
}

/// Format a UTC UNIX timestamp (seconds) as `YYYY-MM-DD`.
#[must_use]
pub fn format_utc_date(unix_secs: i64) -> String {
    let dt = SystemTime { unix_secs }.utc();
    format!("{:04}-{:02}-{:02}", dt.year, dt.month, dt.day)
}

#[cfg(test)]
mod tests {
    use super::{format_compact_u128, format_percent_delta, format_utc_date};

    #[test]
    fn formats_compact_token_volumes() {
        assert_eq!(format_compact_u128(0), "0");
        assert_eq!(format_compact_u128(950), "950");
        assert_eq!(format_compact_u128(1_540), "1.54K");
        assert_eq!(format_compact_u128(16_903_722), "16.9M");
        assert_eq!(format_compact_u128(424_339_460_369), "424.3B");
        assert_eq!(format_compact_u128(2_052_240_986_848), "2.05T");
        assert_eq!(format_compact_u128(107_311_345_355_109), "107.3T");
    }

    #[test]
    fn formats_percentage_deltas() {
        assert_eq!(format_percent_delta(14.24), "+14.2%");
        assert_eq!(format_percent_delta(-3.81), "-3.8%");
        assert_eq!(format_percent_delta(0.02), "0.0%");
        assert_eq!(format_percent_delta(f64::NAN), "0.0%");
    }

    #[test]
    fn formats_utc_calendar_dates() {
        // 2026-12-01T00:00:00Z = 1_796_083_200
        assert_eq!(format_utc_date(1_796_083_200), "2026-12-01");
        assert_eq!(format_utc_date(1_796_083_200 - 7 * 86_400), "2026-11-24");
    }
}
