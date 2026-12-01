//! Bitcoin-ticker-style sparkline chart renderer (`path!` + vertical gradient `fill!`).

use bmc_wasm_sdk::*;

/// Positive trend green matching Braiins Deck's ticker palette.
pub const TREND_UP: Color = Color::from_hex(0x22_C5_5E);
/// Negative trend coral-red matching Braiins Deck's ticker palette.
pub const TREND_DOWN: Color = Color::from_hex(0xEF_44_44);
/// Neutral accent (indigo/violet) when trend direction is unavailable or flat.
pub const TREND_NEUTRAL: Color = Color::from_hex(0x63_66_F1);

/// Visual configuration for a sparkline chart band.
#[derive(Clone, Copy, Debug)]
pub struct SparklineStyle {
    pub color: Color,
    pub stroke_width: f32,
    pub inset: f32,
    pub fill_top_alpha: f32,
    pub fill_bottom_alpha: f32,
    pub show_end_dot: bool,
}

impl SparklineStyle {
    /// Standard Bitcoin-ticker-inspired sparkline style in the given accent color.
    #[must_use]
    pub const fn new(color: Color) -> Self {
        Self {
            color,
            stroke_width: 2.5,
            inset: 4.0,
            fill_top_alpha: 0.34,
            fill_bottom_alpha: 0.02,
            show_end_dot: true,
        }
    }
}

/// Convert a numeric series into `(x, y)` coordinates inside `(0..width, 0..height)`.
///
/// Mirrors the geometry of Braiins Deck's built-in `ticker-single` sparkline:
/// - Horizontally spans `0.0..=width` evenly across samples.
/// - Vertically fits `[min, max]` inside `[inset, height - inset]`; flat series sit centered.
#[must_use]
pub fn sparkline_points(values: &[f64], width: f32, height: f32, inset: f32) -> Vec<(f32, f32)> {
    if values.len() < 2 || width <= 0.0 || height <= 0.0 {
        return Vec::new();
    }

    let mut min_v = f64::INFINITY;
    let mut max_v = f64::NEG_INFINITY;
    for &v in values {
        if v.is_finite() {
            min_v = min_v.min(v);
            max_v = max_v.max(v);
        }
    }
    if !min_v.is_finite() || !max_v.is_finite() {
        return Vec::new();
    }

    let clamped_inset = inset.min(height * 0.45);
    let usable_h = (height - clamped_inset * 2.0).max(1.0);
    let span = max_v - min_v;
    let denom = (values.len() - 1) as f32;

    values
        .iter()
        .enumerate()
        .map(|(i, &v)| {
            let x = (i as f32 / denom) * width;
            let norm = if span.abs() < f64::EPSILON {
                0.5
            } else {
                ((v - min_v) / span).clamp(0.0, 1.0)
            };
            let y = clamped_inset + (1.0 - norm as f32) * usable_h;
            (x, y)
        })
        .collect()
}

/// Build canvas [`Draw`] commands for a bottom-anchored area sparkline inside `(x0, y0, width, height)`.
#[must_use]
pub fn sparkline_draws(
    values: &[f64],
    x0: f32,
    y0: f32,
    width: f32,
    height: f32,
    style: SparklineStyle,
) -> Vec<Draw> {
    let raw = sparkline_points(values, width, height, style.inset);
    if raw.len() < 2 {
        return Vec::new();
    }

    let line: Vec<(f32, f32)> = raw.into_iter().map(|(x, y)| (x + x0, y + y0)).collect();
    let bottom_y = y0 + height;

    let mut area = Vec::with_capacity(line.len() + 2);
    area.extend_from_slice(&line);
    area.push((x0 + width, bottom_y));
    area.push((x0, bottom_y));

    let mut draws = Vec::with_capacity(4);
    draws.push(fill!(
        area,
        linear: (
            style.color.with_alpha(style.fill_top_alpha),
            style.color.with_alpha(style.fill_bottom_alpha)
        )
    ));
    draws.push(path!(
        line.clone(),
        stroke: style.stroke_width,
        color: style.color
    ));

    if style.show_end_dot
        && let Some(&(ex, ey)) = line.last()
    {
        let r = (style.stroke_width * 1.6).clamp(3.0, 6.0);
        draws.push(Draw::circle(ex, ey, r * 1.7, style.color.with_alpha(0.28)));
        draws.push(Draw::circle(ex, ey, r, style.color));
    }

    draws
}

#[cfg(test)]
mod tests {
    use super::{SparklineStyle, TREND_UP, sparkline_draws, sparkline_points};

    #[test]
    fn maps_rising_series_from_bottom_to_top() {
        let pts = sparkline_points(&[10.0, 20.0, 30.0], 200.0, 100.0, 10.0);
        assert_eq!(pts.len(), 3);
        assert!((pts[0].0 - 0.0).abs() < 1e-4);
        assert!((pts[0].1 - 90.0).abs() < 1e-4);
        assert!((pts[1].0 - 100.0).abs() < 1e-4);
        assert!((pts[1].1 - 50.0).abs() < 1e-4);
        assert!((pts[2].0 - 200.0).abs() < 1e-4);
        assert!((pts[2].1 - 10.0).abs() < 1e-4);
    }

    #[test]
    fn centers_flat_series() {
        let pts = sparkline_points(&[42.0, 42.0, 42.0], 100.0, 80.0, 10.0);
        assert_eq!(pts.len(), 3);
        assert!((pts[0].1 - 40.0).abs() < 1e-4);
        assert!((pts[2].1 - 40.0).abs() < 1e-4);
    }

    #[test]
    fn emits_fill_stroke_and_end_dot() {
        let draws = sparkline_draws(
            &[1.0, 2.0, 1.5, 3.0],
            0.0,
            20.0,
            300.0,
            100.0,
            SparklineStyle::new(TREND_UP),
        );
        assert_eq!(draws.len(), 4);
    }
}
