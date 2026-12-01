//! Responsive Bitcoin-ticker-style sparkline UI for OpenRouter Top Agent
//! across Small, Medium, Large, Full, and Round viewports.

use bmc_wasm_sdk::*;
use deck_charts::{
    BarEntry, SparklineStyle, TREND_DOWN, TREND_UP, format_compact_u128, format_percent_delta,
    leaderboard_bars, openrouter_badge, sparkline_draws,
};
use openrouter::{AgentFilter, AppLeaderboard};

use crate::state::{FetchState, WidgetState};

const AGENT_CYAN: Color = Color::from_hex(0x06_B6_D4);
const HEADER_COLOR: Color = GRAY_20;
const MUTED_COLOR: Color = GRAY_60;

#[derive(Clone, Copy)]
struct Metrics {
    padding: f32,
    badge: f32,
    header_font: u32,
    pill_font: u32,
    title_font: u32,
    tokens_font: u32,
    sub_font: u32,
    bar_font: u32,
    bar_h: f32,
}

fn metrics_for(variant: SizeVariant) -> Metrics {
    match variant {
        SizeVariant::Small => Metrics {
            padding: 12.0,
            badge: 28.0,
            header_font: 17,
            pill_font: 16,
            title_font: 30,
            tokens_font: 52,
            sub_font: 15,
            bar_font: 14,
            bar_h: 6.0,
        },
        SizeVariant::Medium => Metrics {
            padding: 14.0,
            badge: 32.0,
            header_font: 20,
            pill_font: 18,
            title_font: 36,
            tokens_font: 62,
            sub_font: 16,
            bar_font: 15,
            bar_h: 7.0,
        },
        SizeVariant::Large => Metrics {
            padding: 20.0,
            badge: 38.0,
            header_font: 24,
            pill_font: 22,
            title_font: 46,
            tokens_font: 84,
            sub_font: 20,
            bar_font: 18,
            bar_h: 8.0,
        },
        SizeVariant::Full => Metrics {
            padding: 24.0,
            badge: 44.0,
            header_font: 28,
            pill_font: 24,
            title_font: 58,
            tokens_font: 112,
            sub_font: 22,
            bar_font: 20,
            bar_h: 9.0,
        },
    }
}

#[must_use]
pub fn build_ui(ws: WidgetSize, shape: ViewportShape, state: &WidgetState) -> Node {
    match shape {
        ViewportShape::Round => build_round(ws, state),
        ViewportShape::Rectangular => build_rectangular(ws, state),
    }
}

fn accent_for_trend(trend_pct: Option<f64>) -> Color {
    match trend_pct {
        Some(p) if p > 0.05 => TREND_UP,
        Some(p) if p < -0.05 => TREND_DOWN,
        _ => AGENT_CYAN,
    }
}

fn heading_label(filter: AgentFilter) -> &'static str {
    match filter {
        AgentFilter::AgentsOnly => "TOP AGENT",
        AgentFilter::AllApps => "TOP APP",
    }
}

fn build_rectangular(ws: WidgetSize, state: &WidgetState) -> Node {
    let m = metrics_for(ws.variant);
    let fit = ws.fit();
    let pad = m.padding * fit;
    let w = ws.width as f32;
    let h = ws.height as f32;
    let trend = state.trend_pct();
    let accent = accent_for_trend(trend);

    let header_h = (m.badge * fit).max(24.0);
    let header = build_header(m, fit, state, trend, accent);
    let body_h = (h - pad * 2.0 - header_h - 8.0 * fit).max(40.0);
    let inner_w = (w - pad * 2.0).max(40.0);

    match &state.fetch_state {
        FetchState::Loaded(lb) => {
            let show_list = state.config.show_runner_ups
                && matches!(ws.variant, SizeVariant::Large | SizeVariant::Full)
                && lb.top_apps.len() > 1;

            if ws.variant == SizeVariant::Full && show_list {
                let left_w = inner_w * 0.61;
                let right_w = inner_w - left_w - 28.0 * fit;
                let hero = build_chart_hero(left_w, body_h, m, fit, lb, state, accent);
                let bars = build_runner_up_bars(lb, right_w, scale_font(m.bar_font, fit), m.bar_h * fit, 14.0 * fit, accent, 5);
                let content = row(
                    props!(gap: 28.0 * fit, cross_align: CrossAlign::Center),
                    [hero, col(props!(width: right_w, justify_content: Justify::Center), [bars])],
                );
                col(
                    props!(background: BLACK, width: w, height: h, padding: pad, gap: 8.0 * fit),
                    [header, content],
                )
            } else if ws.variant == SizeVariant::Large && show_list {
                let hero_h = body_h * 0.56;
                let hero = build_chart_hero(inner_w, hero_h, m, fit, lb, state, accent);
                let bars = build_runner_up_bars(lb, inner_w, scale_font(m.bar_font, fit), m.bar_h * fit, 10.0 * fit, accent, 3);
                col(
                    props!(background: BLACK, width: w, height: h, padding: pad, gap: 10.0 * fit),
                    [header, hero, bars],
                )
            } else {
                let hero = build_chart_hero(inner_w, body_h, m, fit, lb, state, accent);
                col(
                    props!(background: BLACK, width: w, height: h, padding: pad, gap: 6.0 * fit),
                    [header, hero],
                )
            }
        }
        FetchState::Loading => status_view(w, h, pad, header, "LOADING...", "openrouter.ai/apps", m, fit),
        FetchState::Error => status_view(w, h, pad, header, "UNAVAILABLE", "Retrying OpenRouter...", m, fit),
    }
}

fn build_header(
    m: Metrics,
    fit: f32,
    state: &WidgetState,
    trend: Option<f64>,
    accent: Color,
) -> Node {
    let right_text = match trend {
        Some(pct) => format!("{}  {}", state.config.window.short_label(), format_percent_delta(pct)),
        None => state.config.window.short_label().to_owned(),
    };
    let right_color = if trend.is_some() { accent } else { MUTED_COLOR };

    row(
        props!(
            justify_content: Justify::SpaceBetween,
            cross_align: CrossAlign::Center,
            gap: 8.0 * fit,
        ),
        [
            row(
                props!(gap: 10.0 * fit, cross_align: CrossAlign::Center, flex: 1.0),
                [
                    openrouter_badge(m.badge * fit, AGENT_CYAN),
                    text(
                        heading_label(state.config.filter),
                        style!(
                            size: scale_font(m.header_font, fit),
                            weight: FontWeight::BOLD,
                            color: HEADER_COLOR,
                            text_overflow: TextOverflow::Ellipsis,
                        ),
                    ),
                ],
            ),
            text(
                right_text,
                style!(
                    size: scale_font(m.pill_font, fit),
                    weight: FontWeight::BOLD,
                    color: right_color,
                    family: FontFamily::DeckSans,
                ),
            ),
        ],
    )
}

fn build_chart_hero(
    w: f32,
    h: f32,
    m: Metrics,
    fit: f32,
    lb: &AppLeaderboard,
    state: &WidgetState,
    accent: Color,
) -> Node {
    let Some(leader) = lb.leader() else {
        return col(props!(width: w, height: h), []);
    };

    let mut draws = Vec::new();
    let values = state.chart_values();
    let chart_h = h * 0.62;
    let chart_y = h - chart_h;
    if values.len() >= 2 {
        let mut style = SparklineStyle::new(accent);
        style.stroke_width = (2.5 * fit).clamp(2.0, 3.5);
        draws.extend(sparkline_draws(&values, 0.0, chart_y, w, chart_h, style));
    }

    let title_font = scale_font(m.title_font, fit);
    let tokens_font = scale_font(m.tokens_font, fit);
    let sub_font = scale_font(m.sub_font, fit);

    let name_h = (title_font as f32 * 1.35).min(h * 0.30);
    let tokens_h = (tokens_font as f32 * 1.15).min(h * 0.44);
    let sub_h = (sub_font as f32 * 1.3).min(h * 0.20);
    let top_y = (h * 0.06).max(2.0);

    draws.push(Draw::autofit_text(
        0.0,
        top_y,
        w,
        name_h,
        leader.title.clone(),
        style!(
            size: title_font,
            weight: FontWeight::BOLD,
            color: WHITE,
            align: TextAlign::Center,
            valign: VerticalAlign::Center,
        ),
    ));

    draws.push(Draw::autofit_text(
        0.0,
        top_y + name_h + 2.0 * fit,
        w,
        tokens_h,
        format!("{} tok", format_compact_u128(leader.total_tokens)),
        style!(
            size: tokens_font,
            weight: FontWeight::BOLD,
            color: accent,
            family: FontFamily::DeckSans,
            align: TextAlign::Center,
            valign: VerticalAlign::Center,
        ),
    ));

    let cat = leader
        .categories
        .first()
        .map(String::as_str)
        .unwrap_or("openrouter");
    let caption = match leader.requests {
        Some(reqs) => format!("#1 • {} • {} reqs", cat, format_compact_u128(u128::from(reqs))),
        None => format!("#1 • {} • {}", cat, lb.window.short_label()),
    };
    draws.push(Draw::autofit_text(
        0.0,
        (h - sub_h - 2.0 * fit).max(top_y + name_h + tokens_h),
        w,
        sub_h,
        caption,
        style!(
            size: sub_font,
            weight: FontWeight::SEMIBOLD,
            color: MUTED_COLOR,
            align: TextAlign::Center,
            valign: VerticalAlign::Center,
        ),
    ));

    canvas(props!(width: w, height: h), draws)
}

fn build_runner_up_bars(
    lb: &AppLeaderboard,
    width: f32,
    font_size: u32,
    bar_h: f32,
    row_gap: f32,
    accent: Color,
    limit: usize,
) -> Node {
    let entries: Vec<BarEntry> = lb
        .top_apps
        .iter()
        .take(limit)
        .enumerate()
        .map(|(i, a)| BarEntry {
            label: a.title.clone(),
            value_label: format_compact_u128(a.total_tokens),
            value: a.total_tokens as f64,
            highlighted: i == 0,
        })
        .collect();
    leaderboard_bars(&entries, width, font_size, bar_h, row_gap, accent)
}

fn build_round(ws: WidgetSize, state: &WidgetState) -> Node {
    let scale = ws.round_scale();
    let w = ws.width as f32;
    let h = ws.height as f32;
    let trend = state.trend_pct();
    let accent = accent_for_trend(trend);

    let mut draws = Vec::new();
    if let FetchState::Loaded(lb) = &state.fetch_state {
        let vals = state.chart_values();
        if vals.len() >= 2 {
            let mut style = SparklineStyle::new(accent);
            style.stroke_width = 3.0 * scale;
            draws.extend(sparkline_draws(
                &vals,
                w * 0.08,
                h * 0.56,
                w * 0.84,
                h * 0.34,
                style,
            ));
        }

        if let Some(leader) = lb.leader() {
            draws.push(Draw::autofit_text(
                w * 0.14,
                h * 0.16,
                w * 0.72,
                34.0 * scale,
                format!("OPENROUTER #1 {}", heading_label(state.config.filter)),
                style!(
                    size: scale_font(18, scale),
                    weight: FontWeight::BOLD,
                    color: MUTED_COLOR,
                    align: TextAlign::Center,
                    valign: VerticalAlign::Center,
                ),
            ));
            draws.push(Draw::autofit_text(
                w * 0.10,
                h * 0.27,
                w * 0.80,
                56.0 * scale,
                leader.title.clone(),
                style!(
                    size: scale_font(40, scale),
                    weight: FontWeight::BOLD,
                    color: WHITE,
                    align: TextAlign::Center,
                    valign: VerticalAlign::Center,
                ),
            ));
            draws.push(Draw::autofit_text(
                w * 0.12,
                h * 0.41,
                w * 0.76,
                68.0 * scale,
                format!("{} tok", format_compact_u128(leader.total_tokens)),
                style!(
                    size: scale_font(54, scale),
                    weight: FontWeight::BOLD,
                    color: accent,
                    family: FontFamily::DeckSans,
                    align: TextAlign::Center,
                    valign: VerticalAlign::Center,
                ),
            ));
            let foot = match trend {
                Some(pct) => format!("{}  {}", lb.window.short_label(), format_percent_delta(pct)),
                None => lb.window.short_label().to_owned(),
            };
            draws.push(Draw::autofit_text(
                w * 0.20,
                h * 0.80,
                w * 0.60,
                30.0 * scale,
                foot,
                style!(
                    size: scale_font(22, scale),
                    weight: FontWeight::BOLD,
                    color: accent,
                    family: FontFamily::DeckSans,
                    align: TextAlign::Center,
                    valign: VerticalAlign::Center,
                ),
            ));
        }
    } else {
        let msg = match state.fetch_state {
            FetchState::Loading => "LOADING...",
            FetchState::Error => "UNAVAILABLE",
            FetchState::Loaded(_) => "",
        };
        draws.push(Draw::autofit_text(
            w * 0.12,
            h * 0.42,
            w * 0.76,
            48.0 * scale,
            msg.to_owned(),
            style!(
                size: scale_font(30, scale),
                weight: FontWeight::BOLD,
                color: MUTED_COLOR,
                align: TextAlign::Center,
                valign: VerticalAlign::Center,
            ),
        ));
    }

    col(
        props!(background: BLACK, width: w, height: h),
        [canvas(props!(width: w, height: h), draws)],
    )
}

fn status_view(
    w: f32,
    h: f32,
    pad: f32,
    header: Node,
    headline: &str,
    subtitle: &str,
    m: Metrics,
    fit: f32,
) -> Node {
    let body = center(
        props!(flex: 1.0),
        [col(
            props!(gap: 8.0 * fit, cross_align: CrossAlign::Center),
            [
                text(
                    headline,
                    style!(
                        size: scale_font(m.title_font, fit),
                        weight: FontWeight::BOLD,
                        color: HEADER_COLOR,
                    ),
                ),
                text(
                    subtitle,
                    style!(
                        size: scale_font(m.sub_font, fit),
                        weight: FontWeight::REGULAR,
                        color: MUTED_COLOR,
                    ),
                ),
            ],
        )],
    );
    col(
        props!(background: BLACK, width: w, height: h, padding: pad, gap: 6.0 * fit),
        [header, body],
    )
}
