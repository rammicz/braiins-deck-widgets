//! Responsive OLED UI rendering for Donio Campaign across all Braiins Deck viewports
//! (Small 317×238, Medium 638×238, Large 638×480, Full 1280×480, Round 480×480).

use bmc_wasm_sdk::*;
use deck_charts::circular_avatar;

use crate::donio::{format_currency_amount, format_grouped_u64};
use crate::state::{CampaignStats, FetchState, Milestone, WidgetState};

const DONIO_ORANGE: Color = Color::from_hex(0xE6_6D_45);
const FUNDED_GREEN: Color = Color::from_hex(0x22_C5_5E);
const INK_PRIMARY: Color = WHITE;
const INK_SECONDARY: Color = Color::from_hex(0x9C_A3_AF);
const INK_MUTED: Color = Color::from_hex(0x6B_72_80);
const TRACK_BG: Color = Color::from_hex(0x1E_20_25);
const HAIRLINE: Color = Color::from_hex(0x1E_20_25);
const PILL_BG: Color = Color::from_hex(0x18_14_13);

#[derive(Clone, Copy)]
struct Metrics {
    pad: f32,
    badge: f32,
    title_max_font: u32,
    amount_max_font: u32,
    pct_font: u32,
    sub_font: u32,
    meta_font: u32,
    bar_h: f32,
    list_font: u32,
}

fn metrics_for(variant: SizeVariant) -> Metrics {
    match variant {
        SizeVariant::Small => Metrics {
            pad: 12.0,
            badge: 34.0,
            title_max_font: 20,
            amount_max_font: 46,
            pct_font: 19,
            sub_font: 15,
            meta_font: 14,
            bar_h: 12.0,
            list_font: 14,
        },
        SizeVariant::Medium => Metrics {
            pad: 16.0,
            badge: 42.0,
            title_max_font: 24,
            amount_max_font: 56,
            pct_font: 24,
            sub_font: 18,
            meta_font: 16,
            bar_h: 14.0,
            list_font: 15,
        },
        SizeVariant::Large => Metrics {
            pad: 22.0,
            badge: 50.0,
            title_max_font: 28,
            amount_max_font: 76,
            pct_font: 30,
            sub_font: 21,
            meta_font: 18,
            bar_h: 16.0,
            list_font: 17,
        },
        SizeVariant::Full => Metrics {
            pad: 28.0,
            badge: 58.0,
            title_max_font: 34,
            amount_max_font: 108,
            pct_font: 36,
            sub_font: 24,
            meta_font: 20,
            bar_h: 20.0,
            list_font: 19,
        },
    }
}

/// Build the root UI tree for the active viewport and widget state.
#[must_use]
pub fn build_ui(ws: WidgetSize, shape: ViewportShape, state: &WidgetState) -> Node {
    match shape {
        ViewportShape::Round => build_round(ws, state),
        ViewportShape::Rectangular => build_rectangular(ws, state),
    }
}

fn active_cover(state: &WidgetState) -> Option<BitmapId> {
    state
        .config
        .show_cover_image
        .then_some(state.cover_bitmap)
        .flatten()
}

fn accent_for_stats(stats: &CampaignStats) -> Color {
    if stats.is_goal_reached() {
        FUNDED_GREEN
    } else {
        DONIO_ORANGE
    }
}

fn build_rectangular(ws: WidgetSize, state: &WidgetState) -> Node {
    let m = metrics_for(ws.variant);
    let fit = ws.fit();
    let pad = m.pad * fit;
    let w = ws.width as f32;
    let h = ws.height as f32;
    let inner_w = (w - pad * 2.0).max(40.0);
    let inner_h = (h - pad * 2.0).max(40.0);

    match &state.fetch_state {
        FetchState::Loaded(stats) => match ws.variant {
            SizeVariant::Small => build_small(w, h, pad, inner_w, inner_h, m, fit, state, stats),
            SizeVariant::Medium => build_medium(w, h, pad, inner_w, inner_h, m, fit, state, stats),
            SizeVariant::Large => build_large(w, h, pad, inner_w, inner_h, m, fit, state, stats),
            SizeVariant::Full => build_full(w, h, pad, inner_w, inner_h, m, fit, state, stats),
        },
        FetchState::Loading => status_view(
            w,
            h,
            pad,
            m,
            fit,
            "LOADING...",
            &state.config.target.url,
            state,
        ),
        FetchState::Error => status_view(
            w,
            h,
            pad,
            m,
            fit,
            "UNAVAILABLE",
            &format!("Retrying {}", state.config.target.url),
            state,
        ),
    }
}

#[expect(clippy::too_many_arguments)]
fn build_small(
    w: f32,
    h: f32,
    pad: f32,
    inner_w: f32,
    inner_h: f32,
    m: Metrics,
    fit: f32,
    state: &WidgetState,
    stats: &CampaignStats,
) -> Node {
    let accent = accent_for_stats(stats);
    let badge_sz = m.badge * fit;
    let header_h = (badge_sz + 12.0 * fit).max(42.0);
    let title_w = (inner_w - badge_sz - 10.0 * fit).max(60.0);
    let header = header_row(
        state,
        stats,
        badge_sz,
        title_w,
        header_h,
        scale_font(m.title_max_font, fit),
        None,
        accent,
        fit,
    );

    let bar_node = progress_bar_node(stats, inner_w, m.bar_h * fit, state.config.show_milestones, fit);
    let amount_str = format_currency_amount(stats.current_amount_cents, stats.currency);
    let amount_h = (inner_h - header_h - 68.0 * fit).clamp(36.0, 62.0);
    let amount_node = autofit_line(
        inner_w,
        amount_h,
        &amount_str,
        scale_font(m.amount_max_font, fit),
        INK_PRIMARY,
        FontFamily::DeckSans,
        TextAlign::Left,
    );

    let sub_row = target_and_percent_row(stats, inner_w, m, fit, accent);
    let footer = footer_meta_node(stats, scale_font(m.meta_font, fit), false);

    col(
        props!(background: BLACK, width: w, height: h, padding: pad, justify_content: Justify::SpaceBetween),
        [
            header,
            col(props!(gap: 4.0 * fit), [amount_node, sub_row]),
            col(props!(gap: 6.0 * fit), [bar_node, footer]),
        ],
    )
}

#[expect(clippy::too_many_arguments)]
fn build_medium(
    w: f32,
    h: f32,
    pad: f32,
    inner_w: f32,
    inner_h: f32,
    m: Metrics,
    fit: f32,
    state: &WidgetState,
    stats: &CampaignStats,
) -> Node {
    let accent = accent_for_stats(stats);
    let badge_sz = m.badge * fit;
    let header_h = (badge_sz + 8.0 * fit).max(46.0);
    let pct_pill = stats.percent_label().map(|lbl| percent_pill(&lbl, scale_font(m.pct_font, fit), accent, fit));
    let pill_reserve = if pct_pill.is_some() { 96.0 * fit } else { 0.0 };
    let title_w = (inner_w - badge_sz - pill_reserve - 20.0 * fit).max(120.0);

    let header = header_row(
        state,
        stats,
        badge_sz,
        title_w,
        header_h,
        scale_font(m.title_max_font, fit),
        pct_pill,
        accent,
        fit,
    );

    let amount_str = format_currency_amount(stats.current_amount_cents, stats.currency);
    let amount_h = (inner_h - header_h - 62.0 * fit).clamp(44.0, 74.0);
    let amount_w = (inner_w * 0.56).max(180.0);
    let amount_node = autofit_line(
        amount_w,
        amount_h,
        &amount_str,
        scale_font(m.amount_max_font, fit),
        INK_PRIMARY,
        FontFamily::DeckSans,
        TextAlign::Left,
    );

    let target_text = stats
        .effective_goal_cents()
        .map(|g| format!("of {}", format_currency_amount(g, stats.currency)))
        .unwrap_or_else(|| "Open campaign".to_owned());

    let right_col = col(
        props!(cross_align: CrossAlign::End, gap: 3.0 * fit),
        [
            text(
                target_text,
                style!(
                    size: scale_font(m.sub_font, fit),
                    weight: FontWeight::SEMIBOLD,
                    color: INK_SECONDARY,
                    family: FontFamily::DeckSans,
                ),
            ),
            footer_meta_node(stats, scale_font(m.meta_font, fit), false),
        ],
    );

    let hero = row(
        props!(
            width: inner_w,
            justify_content: Justify::SpaceBetween,
            cross_align: CrossAlign::Center,
            gap: 12.0 * fit,
        ),
        [amount_node, right_col],
    );

    let bar_node = progress_bar_node(stats, inner_w, m.bar_h * fit, state.config.show_milestones, fit);

    col(
        props!(background: BLACK, width: w, height: h, padding: pad, justify_content: Justify::SpaceBetween),
        [header, hero, bar_node],
    )
}

#[expect(clippy::too_many_arguments)]
fn build_large(
    w: f32,
    h: f32,
    pad: f32,
    inner_w: f32,
    _inner_h: f32,
    m: Metrics,
    fit: f32,
    state: &WidgetState,
    stats: &CampaignStats,
) -> Node {
    let accent = accent_for_stats(stats);
    let badge_sz = m.badge * fit;
    let header_h = (badge_sz + 10.0 * fit).max(56.0);
    let pct_pill = stats.percent_label().map(|lbl| percent_pill(&lbl, scale_font(m.pct_font, fit), accent, fit));
    let pill_reserve = if pct_pill.is_some() { 112.0 * fit } else { 0.0 };
    let title_w = (inner_w - badge_sz - pill_reserve - 24.0 * fit).max(160.0);

    let header = header_row(
        state,
        stats,
        badge_sz,
        title_w,
        header_h,
        scale_font(m.title_max_font, fit),
        pct_pill,
        accent,
        fit,
    );

    let amount_str = format_currency_amount(stats.current_amount_cents, stats.currency);
    let amount_node = autofit_line(
        inner_w,
        82.0 * fit,
        &amount_str,
        scale_font(m.amount_max_font, fit),
        INK_PRIMARY,
        FontFamily::DeckSans,
        TextAlign::Left,
    );

    let sub_row = row(
        props!(
            width: inner_w,
            justify_content: Justify::SpaceBetween,
            cross_align: CrossAlign::Center,
        ),
        [
            text(
                stats
                    .effective_goal_cents()
                    .map(|g| format!("of {}", format_currency_amount(g, stats.currency)))
                    .unwrap_or_else(|| "Open campaign".to_owned()),
                style!(
                    size: scale_font(m.sub_font, fit),
                    weight: FontWeight::SEMIBOLD,
                    color: INK_SECONDARY,
                    family: FontFamily::DeckSans,
                ),
            ),
            footer_meta_node(stats, scale_font(m.meta_font, fit), true),
        ],
    );

    let bar_node = progress_bar_node(stats, inner_w, m.bar_h * fit, state.config.show_milestones, fit);

    let mut children = vec![
        header,
        col(props!(gap: 6.0 * fit), [amount_node, sub_row]),
        bar_node,
    ];

    if state.config.show_milestones && !stats.milestones.is_empty() {
        children.push(col(props!(width: inner_w, height: 1.0, background: HAIRLINE), []));
        children.push(milestones_panel(stats, inner_w, scale_font(m.list_font, fit), accent, 3, fit));
    } else {
        children.push(col(props!(width: inner_w, height: 1.0, background: HAIRLINE), []));
        children.push(summary_strip(stats, inner_w, scale_font(m.list_font, fit), accent));
    }

    col(
        props!(
            background: BLACK,
            width: w,
            height: h,
            padding: pad,
            justify_content: Justify::SpaceBetween,
        ),
        children,
    )
}

#[expect(clippy::too_many_arguments)]
fn build_full(
    w: f32,
    h: f32,
    pad: f32,
    inner_w: f32,
    inner_h: f32,
    m: Metrics,
    fit: f32,
    state: &WidgetState,
    stats: &CampaignStats,
) -> Node {
    let accent = accent_for_stats(stats);
    let gap = 32.0 * fit;
    let has_right = state.config.show_milestones || !stats.milestones.is_empty();
    let left_w = if has_right {
        (inner_w * 0.60).max(320.0)
    } else {
        inner_w
    };
    let right_w = (inner_w - left_w - gap - 1.0).max(160.0);

    let badge_sz = m.badge * fit;
    let header_h = (badge_sz + 14.0 * fit).max(66.0);
    let title_w = (left_w - badge_sz - 16.0 * fit).max(180.0);
    let header = header_row(
        state,
        stats,
        badge_sz,
        title_w,
        header_h,
        scale_font(m.title_max_font, fit),
        None,
        accent,
        fit,
    );

    let amount_str = format_currency_amount(stats.current_amount_cents, stats.currency);
    let amount_node = autofit_line(
        left_w,
        118.0 * fit,
        &amount_str,
        scale_font(m.amount_max_font, fit),
        INK_PRIMARY,
        FontFamily::DeckSans,
        TextAlign::Left,
    );

    let pct_node = stats
        .percent_label()
        .map(|lbl| percent_pill(&lbl, scale_font(m.pct_font, fit), accent, fit))
        .unwrap_or_else(|| spacer(0.0));

    let sub_row = row(
        props!(
            width: left_w,
            justify_content: Justify::SpaceBetween,
            cross_align: CrossAlign::Center,
        ),
        [
            text(
                stats
                    .effective_goal_cents()
                    .map(|g| format!("of {}", format_currency_amount(g, stats.currency)))
                    .unwrap_or_else(|| "Open campaign".to_owned()),
                style!(
                    size: scale_font(m.sub_font, fit),
                    weight: FontWeight::SEMIBOLD,
                    color: INK_SECONDARY,
                    family: FontFamily::DeckSans,
                ),
            ),
            pct_node,
        ],
    );

    let bar_node = progress_bar_node(stats, left_w, m.bar_h * fit, state.config.show_milestones, fit);
    let footer = row(
        props!(
            width: left_w,
            justify_content: Justify::SpaceBetween,
            cross_align: CrossAlign::Center,
        ),
        [
            footer_meta_node(stats, scale_font(m.meta_font, fit), true),
            text(
                format!("donio.cz/{}", stats.slug),
                style!(
                    size: scale_font(m.meta_font, fit),
                    weight: FontWeight::REGULAR,
                    color: INK_MUTED,
                    text_overflow: TextOverflow::Ellipsis,
                ),
            ),
        ],
    );

    let left_col = col(
        props!(
            width: left_w,
            height: inner_h,
            justify_content: Justify::SpaceBetween,
        ),
        [
            header,
            col(props!(gap: 8.0 * fit), [amount_node, sub_row]),
            col(props!(gap: 12.0 * fit), [bar_node, footer]),
        ],
    );

    if !has_right {
        return col(
            props!(background: BLACK, width: w, height: h, padding: pad),
            [left_col],
        );
    }

    let divider = col(props!(width: 1.0, height: inner_h, background: HAIRLINE), []);
    let right_body = if !stats.milestones.is_empty() && state.config.show_milestones {
        milestones_panel(stats, right_w, scale_font(m.list_font, fit), accent, 4, fit)
    } else {
        summary_column(stats, right_w, scale_font(m.list_font, fit), accent, fit)
    };

    let right_col = col(
        props!(width: right_w, height: inner_h, justify_content: Justify::Center),
        [right_body],
    );

    col(
        props!(background: BLACK, width: w, height: h, padding: pad),
        [row(
            props!(gap: gap * 0.5, cross_align: CrossAlign::Center),
            [left_col, divider, right_col],
        )],
    )
}

fn build_round(ws: WidgetSize, state: &WidgetState) -> Node {
    let scale = ws.width.min(ws.height) as f32 / 480.0;

    let (title, amount_str, pct_opt, target_line, meta_line, bar_node, accent) =
        match &state.fetch_state {
            FetchState::Loaded(stats) => {
                let accent = accent_for_stats(stats);
                let amt = format_currency_amount(stats.current_amount_cents, stats.currency);
                let target = stats
                    .effective_goal_cents()
                    .map(|g| format!("of {}", format_currency_amount(g, stats.currency)))
                    .unwrap_or_else(|| "Open campaign".to_owned());
                let meta = format_meta_string(stats, false);
                let bar = progress_bar_node(
                    stats,
                    330.0 * scale,
                    14.0 * scale,
                    state.config.show_milestones,
                    scale,
                );
                (
                    stats.title.clone(),
                    amt,
                    stats.percent_label(),
                    target,
                    meta,
                    bar,
                    accent,
                )
            }
            FetchState::Loading => (
                state.config.target.slug.clone(),
                "--".to_owned(),
                None,
                "LOADING...".to_owned(),
                "donio.cz".to_owned(),
                spacer(0.0),
                DONIO_ORANGE,
            ),
            FetchState::Error => (
                state.config.target.slug.clone(),
                "--".to_owned(),
                None,
                "UNAVAILABLE".to_owned(),
                "Retrying...".to_owned(),
                spacer(0.0),
                DONIO_ORANGE,
            ),
        };

    let badge = match active_cover(state) {
        Some(bitmap) => circular_avatar(56.0 * scale, bitmap, accent.with_alpha(0.7)),
        None => donio_badge(50.0 * scale, DONIO_ORANGE),
    };

    let title_node = autofit_line(
        320.0 * scale,
        54.0 * scale,
        &title,
        scale_font(23, scale),
        INK_PRIMARY,
        FontFamily::Sans,
        TextAlign::Center,
    );

    let amount_node = autofit_line(
        360.0 * scale,
        68.0 * scale,
        &amount_str,
        scale_font(62, scale),
        INK_PRIMARY,
        FontFamily::DeckSans,
        TextAlign::Center,
    );

    let sub_node = match pct_opt {
        Some(pct) => row(
            props!(gap: 10.0 * scale, cross_align: CrossAlign::Center),
            [
                text(
                    pct,
                    style!(
                        size: scale_font(22, scale),
                        weight: FontWeight::BOLD,
                        color: accent,
                        family: FontFamily::DeckSans,
                    ),
                ),
                text(
                    target_line,
                    style!(
                        size: scale_font(19, scale),
                        weight: FontWeight::SEMIBOLD,
                        color: INK_SECONDARY,
                        family: FontFamily::DeckSans,
                    ),
                ),
            ],
        ),
        None => text(
            target_line,
            style!(
                size: scale_font(19, scale),
                weight: FontWeight::SEMIBOLD,
                color: INK_SECONDARY,
                family: FontFamily::DeckSans,
            ),
        ),
    };

    let footer = text(
        meta_line,
        style!(
            size: scale_font(17, scale),
            weight: FontWeight::REGULAR,
            color: INK_MUTED,
            max_width: scale_font(300, scale),
            align: TextAlign::Center,
            text_overflow: TextOverflow::Ellipsis,
        ),
    );

    col(
        props!(background: BLACK),
        [center(
            props!(flex: 1.0),
            [col(
                props!(gap: 10.0 * scale, cross_align: CrossAlign::Center),
                [badge, title_node, amount_node, bar_node, sub_node, footer],
            )],
        )],
    )
}

#[expect(clippy::too_many_arguments)]
fn header_row(
    state: &WidgetState,
    stats: &CampaignStats,
    badge_sz: f32,
    title_w: f32,
    title_h: f32,
    title_font: u32,
    right_node: Option<Node>,
    accent: Color,
    fit: f32,
) -> Node {
    let icon = match active_cover(state) {
        Some(bitmap) => circular_avatar(badge_sz, bitmap, accent.with_alpha(0.65)),
        None => donio_badge(badge_sz, DONIO_ORANGE),
    };

    let title_box = canvas(
        props!(width: title_w, height: title_h),
        vec![Draw::autofit_text(
            0.0,
            0.0,
            title_w,
            title_h,
            stats.title.clone(),
            style!(
                size: title_font,
                weight: FontWeight::BOLD,
                color: INK_PRIMARY,
                align: TextAlign::Left,
                valign: VerticalAlign::Center,
                line_height: 1.12,
            ),
        )],
    );

    let mut items = vec![row(
        props!(gap: 10.0 * fit, cross_align: CrossAlign::Center, flex: 1.0),
        [icon, title_box],
    )];
    if let Some(rn) = right_node {
        items.push(rn);
    }

    row(
        props!(
            justify_content: Justify::SpaceBetween,
            cross_align: CrossAlign::Center,
            gap: 8.0 * fit,
        ),
        items,
    )
}

fn autofit_line(
    width: f32,
    height: f32,
    content: &str,
    max_font: u32,
    color: Color,
    family: FontFamily,
    align: TextAlign,
) -> Node {
    canvas(
        props!(width: width, height: height),
        vec![Draw::autofit_text(
            0.0,
            0.0,
            width,
            height,
            content.to_owned(),
            style!(
                size: max_font,
                weight: FontWeight::BOLD,
                color: color,
                family: family,
                align: align,
                valign: VerticalAlign::Center,
                line_height: 1.05,
            ),
        )],
    )
}

fn percent_pill(label: &str, font_size: u32, accent: Color, fit: f32) -> Node {
    row(
        props!(
            background: accent.with_alpha(0.16),
            border_radius: 8.0 * fit,
            padding: 6.0 * fit,
        ),
        [text(
            format!(" {label} "),
            style!(
                size: font_size,
                weight: FontWeight::BOLD,
                color: accent,
                family: FontFamily::DeckSans,
            ),
        )],
    )
}

fn target_and_percent_row(
    stats: &CampaignStats,
    width: f32,
    m: Metrics,
    fit: f32,
    accent: Color,
) -> Node {
    let target_text = stats
        .effective_goal_cents()
        .map(|g| format!("of {}", format_currency_amount(g, stats.currency)))
        .unwrap_or_else(|| "Open campaign".to_owned());

    let pct_text = stats.percent_label().unwrap_or_default();

    row(
        props!(
            width: width,
            justify_content: Justify::SpaceBetween,
            cross_align: CrossAlign::Center,
        ),
        [
            text(
                target_text,
                style!(
                    size: scale_font(m.sub_font, fit),
                    weight: FontWeight::SEMIBOLD,
                    color: INK_SECONDARY,
                    family: FontFamily::DeckSans,
                ),
            ),
            text(
                pct_text,
                style!(
                    size: scale_font(m.pct_font, fit),
                    weight: FontWeight::BOLD,
                    color: accent,
                    family: FontFamily::DeckSans,
                ),
            ),
        ],
    )
}

fn progress_bar_node(
    stats: &CampaignStats,
    width: f32,
    bar_h: f32,
    show_milestones: bool,
    fit: f32,
) -> Node {
    let accent = accent_for_stats(stats);
    let r = bar_h * 0.5;
    let mut draws: Vec<Draw> = Vec::with_capacity(16);

    // Track pill
    draw_pill(&mut draws, width, bar_h, TRACK_BG);

    // Fill pill
    let fraction = stats
        .progress_fraction()
        .unwrap_or(if stats.current_amount_cents > 0 { 1.0 } else { 0.0 });
    if fraction > 0.0 {
        let fill_w = (width * fraction).max(bar_h).min(width);
        draw_pill(&mut draws, fill_w, bar_h, accent);
    }

    // Milestone divider ticks + indicator dots below the bar
    let mut total_h = bar_h;
    if show_milestones && let Some(goal) = stats.effective_goal_cents() {
        let inner_markers: Vec<&Milestone> = stats
            .milestones
            .iter()
            .filter(|m| {
                let ratio = m.amount_cents as f64 / goal as f64;
                ratio > 0.03 && ratio < 0.97
            })
            .collect();

        if !inner_markers.is_empty() {
            let dot_y = bar_h + 6.0 * fit;
            let dot_r = (2.8 * fit).clamp(2.0, 4.0);
            total_h = dot_y + dot_r + 1.0;

            for m in inner_markers {
                let ratio = (m.amount_cents as f64 / goal as f64) as f32;
                let mx = (width * ratio).clamp(r, width - r);
                draws.push(Draw::rect(mx - 1.0, 0.0, 2.0, bar_h, BLACK));
                let dot_color = if stats.current_amount_cents >= m.amount_cents {
                    accent
                } else {
                    INK_MUTED
                };
                draws.push(Draw::circle(mx, dot_y, dot_r, dot_color));
            }
        }
    }

    canvas(props!(width: width, height: total_h), draws)
}

fn draw_pill(draws: &mut Vec<Draw>, width: f32, height: f32, color: Color) {
    let r = height * 0.5;
    if width <= height + 0.5 {
        draws.push(Draw::circle(r, r, r, color));
        return;
    }
    draws.push(Draw::circle(r, r, r, color));
    draws.push(Draw::rect(r, 0.0, width - height, height, color));
    draws.push(Draw::circle(width - r, r, r, color));
}

fn milestones_panel(
    stats: &CampaignStats,
    width: f32,
    font_size: u32,
    accent: Color,
    max_items: usize,
    fit: f32,
) -> Node {
    let header = text(
        "MILESTONES",
        style!(
            size: font_size.saturating_sub(3).max(12),
            weight: FontWeight::BOLD,
            color: INK_MUTED,
        ),
    );

    let mut rows = Vec::with_capacity(max_items + 1);
    rows.push(header);

    for (idx, m) in stats.milestones.iter().take(max_items).enumerate() {
        let reached = stats.current_amount_cents >= m.amount_cents;
        let dot_sz = (10.0 * fit).clamp(8.0, 14.0);
        let dot = col(
            props!(
                width: dot_sz,
                height: dot_sz,
                border_radius: dot_sz * 0.5,
                background: if reached { accent } else { TRACK_BG },
            ),
            [],
        );

        let amt = format_currency_amount(m.amount_cents, stats.currency);
        let desc = if m.text.is_empty() {
            format!("Milestone {}", idx + 1)
        } else {
            m.text.clone()
        };

        rows.push(row(
            props!(
                width: width,
                gap: 8.0 * fit,
                cross_align: CrossAlign::Center,
            ),
            [
                dot,
                text(
                    amt,
                    style!(
                        size: font_size,
                        weight: FontWeight::BOLD,
                        color: if reached { accent } else { INK_PRIMARY },
                        family: FontFamily::DeckSans,
                    ),
                ),
                row(
                    props!(flex: 1.0),
                    [text(
                        desc,
                        style!(
                            size: font_size.saturating_sub(1).max(12),
                            weight: FontWeight::REGULAR,
                            color: if reached { INK_SECONDARY } else { INK_MUTED },
                            text_overflow: TextOverflow::Ellipsis,
                        ),
                    )],
                ),
            ],
        ));
    }

    col(props!(width: width, gap: 8.0 * fit), rows)
}

fn summary_strip(stats: &CampaignStats, width: f32, font_size: u32, accent: Color) -> Node {
    let left = text(
        format!("{} donors", format_grouped_u64(stats.donations_count)),
        style!(
            size: font_size,
            weight: FontWeight::SEMIBOLD,
            color: INK_SECONDARY,
            family: FontFamily::DeckSans,
        ),
    );
    let right = text(
        status_or_days_label(stats),
        style!(
            size: font_size,
            weight: FontWeight::SEMIBOLD,
            color: if stats.is_goal_reached() { accent } else { INK_MUTED },
            family: FontFamily::DeckSans,
        ),
    );
    row(
        props!(width: width, justify_content: Justify::SpaceBetween, cross_align: CrossAlign::Center),
        [left, right],
    )
}

fn summary_column(
    stats: &CampaignStats,
    width: f32,
    font_size: u32,
    accent: Color,
    fit: f32,
) -> Node {
    let mut rows = vec![
        text(
            "CAMPAIGN DETAILS",
            style!(
                size: font_size.saturating_sub(3).max(12),
                weight: FontWeight::BOLD,
                color: INK_MUTED,
            ),
        ),
        detail_kv_row(
            "Donors",
            &format_grouped_u64(stats.donations_count),
            width,
            font_size,
            INK_PRIMARY,
        ),
    ];

    if let Some(goal) = stats.effective_goal_cents() {
        let remaining = goal.saturating_sub(stats.current_amount_cents);
        let rem_str = if remaining == 0 {
            "Goal reached".to_owned()
        } else {
            format_currency_amount(remaining, stats.currency)
        };
        rows.push(detail_kv_row(
            "Remaining",
            &rem_str,
            width,
            font_size,
            if remaining == 0 { accent } else { INK_PRIMARY },
        ));
    }

    rows.push(detail_kv_row(
        "Timeline",
        &status_or_days_label(stats),
        width,
        font_size,
        INK_SECONDARY,
    ));

    col(props!(width: width, gap: 12.0 * fit), rows)
}

fn detail_kv_row(label: &str, value: &str, width: f32, font_size: u32, value_color: Color) -> Node {
    row(
        props!(width: width, justify_content: Justify::SpaceBetween, cross_align: CrossAlign::Center),
        [
            text(
                label,
                style!(size: font_size, weight: FontWeight::REGULAR, color: INK_MUTED),
            ),
            text(
                value,
                style!(
                    size: font_size,
                    weight: FontWeight::BOLD,
                    color: value_color,
                    family: FontFamily::DeckSans,
                ),
            ),
        ],
    )
}

fn footer_meta_node(stats: &CampaignStats, font_size: u32, include_author: bool) -> Node {
    text(
        format_meta_string(stats, include_author),
        style!(
            size: font_size,
            weight: FontWeight::REGULAR,
            color: INK_MUTED,
            text_overflow: TextOverflow::Ellipsis,
        ),
    )
}

fn format_meta_string(stats: &CampaignStats, include_author: bool) -> String {
    let donors = format!("{} donors", format_grouped_u64(stats.donations_count));
    let tail = status_or_days_label(stats);
    let mut s = format!("{donors} · {tail}");
    if include_author && let Some(author) = &stats.author {
        s.push_str(" · ");
        s.push_str(author);
    }
    s
}

fn status_or_days_label(stats: &CampaignStats) -> String {
    if stats.status != "active" && !stats.status.is_empty() {
        return stats.status.clone();
    }
    match stats.days_left {
        Some(0) => "Ends today".to_owned(),
        Some(1) => "1 day left".to_owned(),
        Some(d) => format!("{d}d left"),
        None => "Active".to_owned(),
    }
}

/// Crisp vector Donio "D" badge on a coral-orange rounded container.
fn donio_badge(size: f32, bg: Color) -> Node {
    let s = size;
    let stroke = (s * 0.14).clamp(2.5, 8.0);
    let cx = s * 0.44;
    let cy = s * 0.50;
    let r = s * 0.25;

    let draws = vec![
        // Vertical stem of 'D'
        path!(
            vec![(s * 0.30, s * 0.25), (s * 0.30, s * 0.75)],
            stroke: stroke,
            color: WHITE
        ),
        // Curved bowl of 'D'
        Draw::arc(
            cx,
            cy,
            r,
            -core::f32::consts::FRAC_PI_2,
            core::f32::consts::FRAC_PI_2,
            stroke,
            WHITE,
            ArcSegments::Continuous,
            ArcCap::Round,
        ),
    ];

    col(
        props!(width: s, height: s, background: bg, border_radius: s * 0.24),
        [canvas(props!(width: s, height: s), draws)],
    )
}

#[expect(clippy::too_many_arguments)]
fn status_view(
    w: f32,
    h: f32,
    pad: f32,
    m: Metrics,
    fit: f32,
    headline: &str,
    subline: &str,
    state: &WidgetState,
) -> Node {
    let header = row(
        props!(gap: 10.0 * fit, cross_align: CrossAlign::Center),
        [
            donio_badge(m.badge * fit, DONIO_ORANGE),
            text(
                state.config.target.slug.clone(),
                style!(
                    size: scale_font(m.sub_font, fit),
                    weight: FontWeight::BOLD,
                    color: INK_PRIMARY,
                    text_overflow: TextOverflow::Ellipsis,
                ),
            ),
        ],
    );

    let body = center(
        props!(flex: 1.0),
        [col(
            props!(gap: 8.0 * fit, cross_align: CrossAlign::Center),
            [
                row(
                    props!(
                        background: PILL_BG,
                        border_radius: 8.0 * fit,
                        padding: 8.0 * fit,
                    ),
                    [text(
                        headline,
                        style!(
                            size: scale_font(m.pct_font, fit),
                            weight: FontWeight::BOLD,
                            color: DONIO_ORANGE,
                            family: FontFamily::DeckSans,
                        ),
                    )],
                ),
                text(
                    subline,
                    style!(
                        size: scale_font(m.meta_font, fit),
                        weight: FontWeight::REGULAR,
                        color: INK_MUTED,
                        align: TextAlign::Center,
                        text_overflow: TextOverflow::Ellipsis,
                    ),
                ),
            ],
        )],
    );

    col(
        props!(background: BLACK, width: w, height: h, padding: pad),
        [header, body],
    )
}

#[cfg(test)]
mod tests {
    use bmc_wasm_sdk::{SizeVariant, ViewportShape, WidgetSize};

    use super::build_ui;
    use crate::config::WidgetConfig;
    use crate::state::{CampaignStats, Milestone, WidgetState};

    fn all_viewports() -> [(WidgetSize, ViewportShape); 5] {
        [
            (
                WidgetSize {
                    width: 317,
                    height: 238,
                    variant: SizeVariant::Small,
                },
                ViewportShape::Rectangular,
            ),
            (
                WidgetSize {
                    width: 638,
                    height: 238,
                    variant: SizeVariant::Medium,
                },
                ViewportShape::Rectangular,
            ),
            (
                WidgetSize {
                    width: 638,
                    height: 480,
                    variant: SizeVariant::Large,
                },
                ViewportShape::Rectangular,
            ),
            (
                WidgetSize {
                    width: 1280,
                    height: 480,
                    variant: SizeVariant::Full,
                },
                ViewportShape::Rectangular,
            ),
            (
                WidgetSize {
                    width: 480,
                    height: 480,
                    variant: SizeVariant::Large,
                },
                ViewportShape::Round,
            ),
        ]
    }

    #[test]
    fn renders_all_viewports_across_loading_loaded_and_error() {
        let mut state = WidgetState::new(WidgetConfig::default());
        for (ws, shape) in all_viewports() {
            let _ = build_ui(ws, shape, &state);
        }

        state.on_failure();
        for (ws, shape) in all_viewports() {
            let _ = build_ui(ws, shape, &state);
        }

        state.on_stats(CampaignStats {
            slug: "ceska-ai".to_owned(),
            title: "NeoMarvin: komunitní neocloud z Česka. Postavme si vlastní AI server"
                .to_owned(),
            author: Some("Abago holding s.r.o.".to_owned()),
            currency: "Kč",
            current_amount_cents: 5_950_000,
            target_amount_cents: Some(35_000_000),
            donations_count: 27,
            status: "active".to_owned(),
            days_left: Some(86),
            cover_image_url: None,
            milestones: vec![
                Milestone {
                    amount_cents: 8_750_000,
                    text: "Objednáme první Mac Studio".to_owned(),
                },
                Milestone {
                    amount_cents: 17_500_000,
                    text: "Rozšíření a stabilní provoz".to_owned(),
                },
                Milestone {
                    amount_cents: 35_000_000,
                    text: "Celý plán: 2× Mac Studio".to_owned(),
                },
            ],
        });
        for (ws, shape) in all_viewports() {
            let _ = build_ui(ws, shape, &state);
        }
    }
}
