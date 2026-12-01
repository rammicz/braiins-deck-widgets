//! Bounded, serializable time-series history for persistent sparkline charts.

/// A single timestamped numeric sample.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Sample {
    pub ts_secs: i64,
    pub value: f64,
}

/// Bounded ring-like history of timestamped samples persisted in the Deck KV store.
#[derive(Clone, Debug, PartialEq)]
pub struct HistorySeries {
    pub label: String,
    pub samples: Vec<Sample>,
    max_len: usize,
    min_bucket_secs: i64,
}

impl HistorySeries {
    /// Create an empty series with a capacity cap and minimum spacing between distinct samples.
    #[must_use]
    pub fn new(label: impl Into<String>, max_len: usize, min_bucket_secs: i64) -> Self {
        Self {
            label: label.into(),
            samples: Vec::new(),
            max_len: max_len.max(2),
            min_bucket_secs: min_bucket_secs.max(1),
        }
    }

    /// Record a new sample. If the last sample falls within `min_bucket_secs`, updates it in place
    /// so rapid refreshes do not flood the sparkline with flat duplicate points.
    pub fn push(&mut self, ts_secs: i64, value: f64) {
        if !value.is_finite() {
            return;
        }
        if let Some(last) = self.samples.last_mut()
            && ts_secs.saturating_sub(last.ts_secs).abs() < self.min_bucket_secs
        {
            last.ts_secs = ts_secs;
            last.value = value;
            return;
        }
        self.samples.push(Sample { ts_secs, value });
        if self.samples.len() > self.max_len {
            let excess = self.samples.len() - self.max_len;
            self.samples.drain(0..excess);
        }
    }

    /// Replace all samples (e.g. from an API historical series), clamping to `max_len`.
    pub fn replace_values(&mut self, label: impl Into<String>, samples: Vec<Sample>) {
        self.label = label.into();
        self.samples = samples
            .into_iter()
            .filter(|s| s.value.is_finite())
            .collect();
        if self.samples.len() > self.max_len {
            let excess = self.samples.len() - self.max_len;
            self.samples.drain(0..excess);
        }
    }

    /// Extract raw numeric values for sparkline plotting.
    #[must_use]
    pub fn values(&self) -> Vec<f64> {
        self.samples.iter().map(|s| s.value).collect()
    }

    /// Percentage change from the oldest sample to the newest sample.
    #[must_use]
    pub fn change_pct(&self) -> Option<f64> {
        let first = self.samples.first()?.value;
        let last = self.samples.last()?.value;
        if self.samples.len() < 2 || first <= 0.0 || !first.is_finite() || !last.is_finite() {
            return None;
        }
        Some(((last - first) / first) * 100.0)
    }

    /// Serialize into a compact UTF-8 text payload suitable for `bmc_wasm_sdk::kv::set`.
    #[must_use]
    pub fn encode(&self) -> String {
        let mut out = String::new();
        // First line stores the subject label (sanitized to single line).
        let clean_label: String = self
            .label
            .chars()
            .filter(|c| *c != '\n' && *c != '\r')
            .collect();
        out.push_str(&clean_label);
        out.push('\n');
        for s in &self.samples {
            out.push_str(&format!("{}:{}\n", s.ts_secs, s.value));
        }
        out
    }

    /// Deserialize from bytes previously produced by [`Self::encode`].
    #[must_use]
    pub fn decode(raw: &str, max_len: usize, min_bucket_secs: i64) -> Option<Self> {
        let mut lines = raw.lines();
        let label = lines.next()?.to_owned();
        let mut series = Self::new(label, max_len, min_bucket_secs);
        for line in lines {
            let Some((ts_str, val_str)) = line.split_once(':') else {
                continue;
            };
            let (Ok(ts), Ok(val)) = (ts_str.parse::<i64>(), val_str.parse::<f64>()) else {
                continue;
            };
            if val.is_finite() {
                series.samples.push(Sample {
                    ts_secs: ts,
                    value: val,
                });
            }
        }
        if series.samples.len() > series.max_len {
            let excess = series.samples.len() - series.max_len;
            series.samples.drain(0..excess);
        }
        Some(series)
    }
}

#[cfg(test)]
mod tests {
    use super::HistorySeries;

    #[test]
    fn coalesces_within_bucket_and_caps_length() {
        let mut h = HistorySeries::new("model-a", 3, 600);
        h.push(1_000, 10.0);
        h.push(1_200, 12.0); // coalesced into first bucket
        assert_eq!(h.samples.len(), 1);
        assert_eq!(h.samples[0].value, 12.0);

        h.push(2_000, 15.0);
        h.push(3_000, 18.0);
        h.push(4_000, 24.0);
        assert_eq!(h.samples.len(), 3);
        assert_eq!(h.values(), vec![15.0, 18.0, 24.0]);
        assert!((h.change_pct().unwrap() - 60.0).abs() < 1e-6);
    }

    #[test]
    fn roundtrips_encode_and_decode() {
        let mut h = HistorySeries::new("deepseek/v4", 10, 300);
        h.push(100, 1.5e12);
        h.push(500, 2.0e12);
        let encoded = h.encode();
        let decoded = HistorySeries::decode(&encoded, 10, 300).unwrap();
        assert_eq!(decoded.label, "deepseek/v4");
        assert_eq!(decoded.samples.len(), 2);
        assert_eq!(decoded.samples[0].ts_secs, 100);
        assert!((decoded.samples[1].value - 2.0e12).abs() < 1.0);
    }
}
