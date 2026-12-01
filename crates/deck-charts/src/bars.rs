//! Compact horizontal comparison bars for ranked Top-N breakdowns.

use bmc_wasm_sdk::*;

/// One ranked bar item in a horizontal comparison chart.
#[derive(Clone, Debug, PartialEq)]
pub struct BarEntry {
    pub label: String,
    pub value_label: String,
    pub value: f64,
    pub highlighted: bool,
}

/// Build a vertical stack of proportional horizontal bars scaled to `max(entries)`.
#[must_use]
pub fn leaderboard_bars(
    entries: &[BarEntry],
    width: f32,
    font_size: u32,
    bar_height: f32,
    row_gap: f32,
    accent: Color,
) -> Node {
    let max_val = entries
        .iter()
        .map(|e| e.value)
        .fold(0.0_f64, f64::max)
        .max(1.0);

    let rows: Vec<Node> = entries
        .iter()
        .enumerate()
        .map(|(idx, entry)| {
            let ratio = (entry.value / max_val).clamp(0.06, 1.0) as f32;
            let bar_w = (width * ratio).max(bar_height);
            let bar_color = if entry.highlighted {
                accent
            } else {
                GRAY_60.with_alpha(0.55)
            };
            let label_color = if entry.highlighted { WHITE } else { GRAY_20 };
            let rank_label = format!("#{} {}", idx + 1, entry.label);

            let top_line = row(
                props!(
                    width: width,
                    justify_content: Justify::SpaceBetween,
                    cross_align: CrossAlign::Center,
                    gap: 8.0,
                ),
                [
                    row(
                        props!(flex: 1.0),
                        [text(
                            rank_label,
                            style!(
                                size: font_size,
                                weight: if entry.highlighted { FontWeight::BOLD } else { FontWeight::SEMIBOLD },
                                color: label_color,
                                text_overflow: TextOverflow::Ellipsis,
                            ),
                        )],
                    ),
                    text(
                        entry.value_label.clone(),
                        style!(
                            size: font_size,
                            weight: FontWeight::SEMIBOLD,
                            color: if entry.highlighted { accent } else { GRAY_40 },
                            family: FontFamily::DeckSans,
                        ),
                    ),
                ],
            );

            let radius = bar_height * 0.5;
            let track = row(
                props!(
                    width: width,
                    height: bar_height,
                    background: GRAY_80.with_alpha(0.6),
                    border_radius: radius,
                ),
                [col(
                    props!(
                        width: bar_w,
                        height: bar_height,
                        background: bar_color,
                        border_radius: radius,
                    ),
                    [],
                )],
            );

            col(props!(gap: 3.0), [top_line, track])
        })
        .collect();

    col(props!(gap: row_gap), rows)
}
