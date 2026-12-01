//! Minimalist Swiss-editorial UI for GitHub Trending Issue.
//!
//! Pure OLED black canvas, strict monochrome typographic hierarchy, 1px hairline
//! structure, crisp custom vector icons, `Draw::autofit_text` headline scaling,
//! and a single restrained GitHub open-issue emerald signal accent.

use core::f32::consts::TAU;

use bmc_wasm_sdk::*;
use deck_charts::{circular_avatar, format_compact_u128};

use crate::config::IssueSort;
use crate::state::{FetchState, TrendingIssue, WidgetState};

/// Touch key for tapping the hero card to cycle through the Top 5 trending issues.
pub const CYCLE_TOUCH_KEY: &str = "cycle_issue";

// Stark monochrome palette + single signal accent.
const INK_PRIMARY: Color = WHITE;
const INK_SECONDARY: Color = Color::from_hex(0x9C_A3_AF);
const INK_QUIET: Color = Color::from_hex(0x52_52_5B);
const HAIRLINE: Color = Color::from_hex(0x1E_20_25);
const PILL_BG: Color = Color::from_hex(0x14_16_1A);
const SIGNAL_GREEN: Color = Color::from_hex(0x3F_B9_50);

#[derive(Clone, Copy)]
struct Metrics {
    pad: f32,
    icon: f32,
    repo_font: u32,
    meta_font: u32,
    title_max_font: u32,
    stat_font: u32,
    stat_icon: f32,
    list_repo_font: u32,
    list_title_font: u32,
    list_stat_font: u32,
}

fn metrics_for(variant: SizeVariant) -> Metrics {
    match variant {
        SizeVariant::Small => Metrics {
            pad: 14.0,
            icon: 20.0,
            repo_font: 16,
            meta_font: 14,
            title_max_font: 34,
            stat_font: 22,
            stat_icon: 14.0,
            list_repo_font: 13,
            list_title_font: 15,
            list_stat_font: 14,
        },
        SizeVariant::Medium => Metrics {
            pad: 18.0,
            icon: 24.0,
            repo_font: 19,
            meta_font: 16,
            title_max_font: 44,
            stat_font: 26,
            stat_icon: 16.0,
            list_repo_font: 14,
            list_title_font: 16,
            list_stat_font: 15,
        },
        SizeVariant::Large => Metrics {
            pad: 24.0,
            icon: 28.0,
            repo_font: 22,
            meta_font: 18,
            title_max_font: 56,
            stat_font: 30,
            stat_icon: 18.0,
            list_repo_font: 15,
            list_title_font: 19,
            list_stat_font: 18,
        },
        SizeVariant::Full => Metrics {
            pad: 28.0,
            icon: 32.0,
            repo_font: 24,
            meta_font: 20,
            title_max_font: 74,
            stat_font: 34,
            stat_icon: 20.0,
            list_repo_font: 16,
            list_title_font: 22,
            list_stat_font: 20,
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

fn active_avatar(state: &WidgetState) -> Option<BitmapId> {
    state
        .config
        .show_avatar
        .then_some(state.avatar_bitmap)
        .flatten()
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
        FetchState::Loaded(issues) if !issues.is_empty() => {
            let lead = state.active_issue().unwrap_or(&issues[0]);

            if ws.variant == SizeVariant::Full && issues.len() > 1 {
                let gap = 32.0 * fit;
                let left_w = inner_w * 0.60;
                let right_w = (inner_w - left_w - gap - 1.0).max(120.0);

                let hero = build_editorial_card(left_w, inner_h, m, fit, lead, issues.len(), state);
                let divider = col(props!(width: 1.0, height: inner_h, background: HAIRLINE), []);
                let queue = build_editorial_queue(
                    issues,
                    state.selected_index,
                    state.config.sort,
                    right_w,
                    m,
                    fit,
                    4,
                );

                col(
                    props!(background: BLACK, width: w, height: h, padding: pad),
                    [row(
                        props!(gap: gap * 0.5, cross_align: CrossAlign::Center),
                        [
                            hero,
                            divider,
                            col(props!(width: right_w, justify_content: Justify::Center), [queue]),
                        ],
                    )],
                )
            } else if ws.variant == SizeVariant::Large && issues.len() > 1 {
                let hero_h = inner_h * 0.58;
                let hero = build_editorial_card(inner_w, hero_h, m, fit, lead, issues.len(), state);
                let divider = col(props!(width: inner_w, height: 1.0, background: HAIRLINE), []);
                let queue = build_editorial_queue(
                    issues,
                    state.selected_index,
                    state.config.sort,
                    inner_w,
                    m,
                    fit,
                    2,
                );

                col(
                    props!(background: BLACK, width: w, height: h, padding: pad, gap: 14.0 * fit),
                    [hero, divider, queue],
                )
            } else {
                let hero = build_editorial_card(inner_w, inner_h, m, fit, lead, issues.len(), state);
                col(
                    props!(background: BLACK, width: w, height: h, padding: pad),
                    [hero],
                )
            }
        }
        FetchState::Empty => status_view(w, h, pad, m, fit, "No open issues", "Adjust window or filter"),
        FetchState::Error => status_view(w, h, pad, m, fit, "Unavailable", "GitHub API unreachable"),
        _ => status_view(w, h, pad, m, fit, "Loading...", "api.github.com"),
    }
}

/// Core Swiss-editorial card: quiet top strip + generous autofit headline + hairline telemetry footer.
fn build_editorial_card(
    w: f32,
    h: f32,
    m: Metrics,
    fit: f32,
    issue: &TrendingIssue,
    total_count: usize,
    state: &WidgetState,
) -> Node {
    let icon_sz = m.icon * fit;
    let top_h = (icon_sz + 4.0 * fit).max(22.0);
    let footer_h = (scale_font(m.stat_font, fit) as f32 + 10.0 * fit).max(26.0);
    let v_gap = 10.0 * fit;
    let title_h = (h - top_h - footer_h - v_gap * 2.0 - 1.0).max(36.0);

    // 1. Quiet Top Strip: open-issue mark + owner/repo + #num  <-->  dots + window
    let badge = match active_avatar(state) {
        Some(bitmap) => circular_avatar(icon_sz, bitmap, HAIRLINE),
        None => open_issue_icon(icon_sz),
    };

    let repo_label = row(
        props!(gap: 6.0 * fit, cross_align: CrossAlign::Center, flex: 1.0),
        [
            text(
                issue.repo.clone(),
                style!(
                    size: scale_font(m.repo_font, fit),
                    weight: FontWeight::SEMIBOLD,
                    color: INK_SECONDARY,
                    text_overflow: TextOverflow::Ellipsis,
                ),
            ),
            text(
                format!("#{}", issue.number),
                style!(
                    size: scale_font(m.meta_font, fit),
                    weight: FontWeight::REGULAR,
                    color: INK_QUIET,
                    family: FontFamily::DeckSans,
                ),
            ),
        ],
    );

    let right_meta = row(
        props!(gap: 8.0 * fit, cross_align: CrossAlign::Center),
        [
            pagination_dots(total_count, state.selected_index, fit),
            text(
                state.config.window.short_label(),
                style!(
                    size: scale_font(m.meta_font, fit),
                    weight: FontWeight::SEMIBOLD,
                    color: INK_QUIET,
                    family: FontFamily::DeckSans,
                ),
            ),
        ],
    );

    let top_bar = row(
        props!(
            width: w,
            height: top_h,
            justify_content: Justify::SpaceBetween,
            cross_align: CrossAlign::Center,
            gap: 10.0 * fit,
        ),
        [
            row(
                props!(gap: 9.0 * fit, cross_align: CrossAlign::Center, flex: 1.0),
                [badge, repo_label],
            ),
            right_meta,
        ],
    );

    // 2. Hero Headline: autofits cleanly inside its exact box, tap cycles Top 5.
    let title_canvas = touchable(
        CYCLE_TOUCH_KEY,
        props!(width: w, height: title_h),
        vec![Draw::autofit_text(
            0.0,
            0.0,
            w,
            title_h,
            issue.title.clone(),
            style!(
                size: scale_font(m.title_max_font, fit),
                weight: FontWeight::BOLD,
                color: INK_PRIMARY,
                align: TextAlign::Left,
                valign: VerticalAlign::Center,
                line_height: 1.15,
            ),
        )],
    );

    // 3. Hairline + Telemetry Footer: crisp vector upvote & comment icons + @author (+ label pill on wide viewports).
    let hairline = col(props!(width: w, height: 1.0, background: HAIRLINE), []);

    let reactions_active = state.config.sort == IssueSort::Reactions;
    let stat_sz = scale_font(m.stat_font, fit);
    let icon_px = m.stat_icon * fit;

    let reactions_metric = row(
        props!(gap: 6.0 * fit, cross_align: CrossAlign::Center),
        [
            upvote_icon(icon_px, if reactions_active { SIGNAL_GREEN } else { INK_QUIET }),
            text(
                format_compact_u128(u128::from(issue.reactions)),
                style!(
                    size: stat_sz,
                    weight: FontWeight::BOLD,
                    color: if reactions_active { INK_PRIMARY } else { INK_SECONDARY },
                    family: FontFamily::DeckSans,
                ),
            ),
        ],
    );

    let comments_metric = row(
        props!(gap: 6.0 * fit, cross_align: CrossAlign::Center),
        [
            comment_icon(icon_px, if !reactions_active { SIGNAL_GREEN } else { INK_QUIET }),
            text(
                format_compact_u128(u128::from(issue.comments)),
                style!(
                    size: stat_sz,
                    weight: if !reactions_active { FontWeight::BOLD } else { FontWeight::SEMIBOLD },
                    color: if !reactions_active { INK_PRIMARY } else { INK_SECONDARY },
                    family: FontFamily::DeckSans,
                ),
            ),
        ],
    );

    let mut right_footer: Vec<Node> = Vec::new();
    if w >= 420.0
        && let Some(lbl) = &issue.label
    {
        right_footer.push(row(
            props!(
                background: PILL_BG,
                border_radius: 6.0 * fit,
                padding: 4.0 * fit,
            ),
            [text(
                format!(" {} ", lbl),
                style!(
                    size: scale_font(m.meta_font.saturating_sub(2).max(12), fit),
                    weight: FontWeight::SEMIBOLD,
                    color: INK_SECONDARY,
                    text_overflow: TextOverflow::Ellipsis,
                ),
            )],
        ));
    }
    right_footer.push(text(
        format!("@{}", issue.author),
        style!(
            size: scale_font(m.meta_font, fit),
            weight: FontWeight::REGULAR,
            color: INK_QUIET,
            text_overflow: TextOverflow::Ellipsis,
        ),
    ));

    let footer = row(
        props!(
            width: w,
            height: footer_h,
            justify_content: Justify::SpaceBetween,
            cross_align: CrossAlign::Center,
            gap: 10.0 * fit,
        ),
        [
            row(
                props!(gap: 16.0 * fit, cross_align: CrossAlign::Center),
                [reactions_metric, comments_metric],
            ),
            row(
                props!(gap: 10.0 * fit, cross_align: CrossAlign::Center),
                right_footer,
            ),
        ],
    );

    col(
        props!(width: w, height: h, gap: v_gap * 0.65),
        [top_bar, title_canvas, hairline, footer],
    )
}

/// Whisper-quiet typographic runner-up list (replaces noisy progress bars).
fn build_editorial_queue(
    issues: &[TrendingIssue],
    active_idx: usize,
    sort: IssueSort,
    width: f32,
    m: Metrics,
    fit: f32,
    limit: usize,
) -> Node {
    let mut rows: Vec<Node> = Vec::new();
    let mut shown = 0usize;

    for (idx, issue) in issues.iter().enumerate() {
        if idx == active_idx {
            continue;
        }
        if shown >= limit {
            break;
        }
        if shown > 0 {
            rows.push(col(props!(width: width, height: 1.0, background: HAIRLINE), []));
        }
        shown += 1;

        let rank_num = format!("{:02}", idx + 1);
        let metric = format_compact_u128(u128::from(issue.primary_metric(sort)));

        let left_col = col(
            props!(flex: 1.0, gap: 2.0 * fit),
            [
                text(
                    format!("{}  #{}", short_repo(&issue.repo), issue.number),
                    style!(
                        size: scale_font(m.list_repo_font, fit),
                        weight: FontWeight::SEMIBOLD,
                        color: INK_QUIET,
                        text_overflow: TextOverflow::Ellipsis,
                    ),
                ),
                text(
                    issue.title.clone(),
                    style!(
                        size: scale_font(m.list_title_font, fit),
                        weight: FontWeight::SEMIBOLD,
                        color: INK_SECONDARY,
                        text_overflow: TextOverflow::Ellipsis,
                    ),
                ),
            ],
        );

        rows.push(row(
            props!(
                width: width,
                gap: 12.0 * fit,
                cross_align: CrossAlign::Center,
            ),
            [
                text(
                    rank_num,
                    style!(
                        size: scale_font(m.list_stat_font, fit),
                        weight: FontWeight::BOLD,
                        color: INK_QUIET,
                        family: FontFamily::DeckSans,
                    ),
                ),
                left_col,
                text(
                    metric,
                    style!(
                        size: scale_font(m.list_stat_font, fit),
                        weight: FontWeight::BOLD,
                        color: INK_PRIMARY,
                        family: FontFamily::DeckSans,
                    ),
                ),
            ],
        ));
    }

    col(props!(width: width, gap: 6.0 * fit), rows)
}

fn short_repo(full: &str) -> &str {
    full.split('/').nth(1).unwrap_or(full)
}

fn build_round(ws: WidgetSize, state: &WidgetState) -> Node {
    let scale = ws.round_scale();
    let w = ws.width as f32;
    let h = ws.height as f32;

    let body = match &state.fetch_state {
        FetchState::Loaded(issues) if !issues.is_empty() => {
            let issue = state.active_issue().unwrap_or(&issues[0]);
            let badge = match active_avatar(state) {
                Some(bitmap) => circular_avatar(44.0 * scale, bitmap, HAIRLINE),
                None => open_issue_icon(40.0 * scale),
            };
            let title_box_w = w * 0.78;
            let title_box_h = h * 0.34;
            let reactions_active = state.config.sort == IssueSort::Reactions;

            col(
                props!(gap: 12.0 * scale, cross_align: CrossAlign::Center),
                [
                    badge,
                    text(
                        format!("{} #{}", issue.repo, issue.number),
                        style!(
                            size: scale_font(18, scale),
                            weight: FontWeight::SEMIBOLD,
                            color: INK_SECONDARY,
                            max_width: scale_font(310, scale),
                            align: TextAlign::Center,
                            text_overflow: TextOverflow::Ellipsis,
                        ),
                    ),
                    touchable(
                        CYCLE_TOUCH_KEY,
                        props!(width: title_box_w, height: title_box_h),
                        vec![Draw::autofit_text(
                            0.0,
                            0.0,
                            title_box_w,
                            title_box_h,
                            issue.title.clone(),
                            style!(
                                size: scale_font(42, scale),
                                weight: FontWeight::BOLD,
                                color: INK_PRIMARY,
                                align: TextAlign::Center,
                                valign: VerticalAlign::Center,
                                line_height: 1.15,
                            ),
                        )],
                    ),
                    row(
                        props!(gap: 18.0 * scale, cross_align: CrossAlign::Center),
                        [
                            row(
                                props!(gap: 6.0 * scale, cross_align: CrossAlign::Center),
                                [
                                    upvote_icon(16.0 * scale, if reactions_active { SIGNAL_GREEN } else { INK_QUIET }),
                                    text(
                                        format_compact_u128(u128::from(issue.reactions)),
                                        style!(
                                            size: scale_font(26, scale),
                                            weight: FontWeight::BOLD,
                                            color: if reactions_active { INK_PRIMARY } else { INK_SECONDARY },
                                            family: FontFamily::DeckSans,
                                        ),
                                    ),
                                ],
                            ),
                            row(
                                props!(gap: 6.0 * scale, cross_align: CrossAlign::Center),
                                [
                                    comment_icon(16.0 * scale, if !reactions_active { SIGNAL_GREEN } else { INK_QUIET }),
                                    text(
                                        format_compact_u128(u128::from(issue.comments)),
                                        style!(
                                            size: scale_font(26, scale),
                                            weight: FontWeight::SEMIBOLD,
                                            color: if !reactions_active { INK_PRIMARY } else { INK_SECONDARY },
                                            family: FontFamily::DeckSans,
                                        ),
                                    ),
                                ],
                            ),
                        ],
                    ),
                    pagination_dots(issues.len(), state.selected_index, scale),
                ],
            )
        }
        FetchState::Empty => text(
            "No open issues",
            style!(size: scale_font(24, scale), weight: FontWeight::SEMIBOLD, color: INK_SECONDARY),
        ),
        FetchState::Error => text(
            "Unavailable",
            style!(size: scale_font(24, scale), weight: FontWeight::SEMIBOLD, color: INK_SECONDARY),
        ),
        _ => text(
            "Loading...",
            style!(size: scale_font(24, scale), weight: FontWeight::SEMIBOLD, color: INK_SECONDARY),
        ),
    };

    col(
        props!(background: BLACK, width: w, height: h),
        [center(props!(flex: 1.0), [body])],
    )
}

fn status_view(
    w: f32,
    h: f32,
    pad: f32,
    m: Metrics,
    fit: f32,
    headline: &str,
    subtitle: &str,
) -> Node {
    col(
        props!(background: BLACK, width: w, height: h, padding: pad),
        [center(
            props!(flex: 1.0),
            [col(
                props!(gap: 8.0 * fit, cross_align: CrossAlign::Center),
                [
                    open_issue_icon((m.icon * 1.3) * fit),
                    text(
                        headline,
                        style!(
                            size: scale_font(m.stat_font, fit),
                            weight: FontWeight::BOLD,
                            color: INK_PRIMARY,
                        ),
                    ),
                    text(
                        subtitle,
                        style!(
                            size: scale_font(m.meta_font, fit),
                            weight: FontWeight::REGULAR,
                            color: INK_QUIET,
                        ),
                    ),
                ],
            )],
        )],
    )
}

// ── Precision vector micro-icons ─────────────────────────────────────────────

/// Minimal GitHub open-issue ring + center dot (no heavy filled box behind it).
fn open_issue_icon(size: f32) -> Node {
    let c = size * 0.5;
    let ring_w = (size * 0.11).clamp(1.8, 3.6);
    let ring_r = (size * 0.40).max(3.0);
    let dot_r = (size * 0.13).clamp(1.6, 4.2);

    canvas(
        props!(width: size, height: size),
        vec![
            Draw::arc(
                c,
                c,
                ring_r,
                0.0,
                TAU,
                ring_w,
                SIGNAL_GREEN,
                ArcSegments::Continuous,
                ArcCap::Butt,
            ),
            Draw::circle(c, c, dot_r, SIGNAL_GREEN),
        ],
    )
}

/// Crisp upward reaction triangle icon.
fn upvote_icon(size: f32, color: Color) -> Node {
    let s = size;
    canvas(
        props!(width: s, height: s),
        vec![Draw::fill_path(
            vec![(s * 0.50, s * 0.16), (s * 0.88, s * 0.78), (s * 0.12, s * 0.78)],
            color,
            false,
        )],
    )
}

/// Minimal speech-bubble outline icon for comment count.
fn comment_icon(size: f32, color: Color) -> Node {
    let s = size;
    let stroke = (s * 0.12).clamp(1.4, 2.6);
    canvas(
        props!(width: s, height: s),
        vec![path!(
            vec![
                (s * 0.16, s * 0.22),
                (s * 0.84, s * 0.22),
                (s * 0.84, s * 0.68),
                (s * 0.44, s * 0.68),
                (s * 0.24, s * 0.86),
                (s * 0.24, s * 0.68),
                (s * 0.16, s * 0.68),
                (s * 0.16, s * 0.22),
            ],
            stroke: stroke,
            color: color
        )],
    )
}

/// Whisper-quiet 1..5 issue indicator dots (`● ○ ○ ○ ○`).
fn pagination_dots(count: usize, active: usize, scale: f32) -> Node {
    if count <= 1 {
        return row(props!(), []);
    }
    let n = count.min(5);
    let r = (2.6 * scale).clamp(2.0, 4.0);
    let gap = r * 3.4;
    let total_w = r * 2.0 + gap * (n - 1) as f32;
    let total_h = r * 2.0 + 2.0;
    let cy = total_h * 0.5;

    let draws: Vec<Draw> = (0..n)
        .map(|i| {
            let cx = r + i as f32 * gap;
            let color = if i == active { SIGNAL_GREEN } else { HAIRLINE };
            Draw::circle(cx, cy, r, color)
        })
        .collect();

    canvas(props!(width: total_w, height: total_h), draws)
}
