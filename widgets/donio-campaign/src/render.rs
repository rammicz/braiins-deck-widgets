//! Responsive OLED UI rendering for Donio Campaign across all Braiins Deck viewports
//! (Small 317×238, Medium 638×238, Large 638×480, Full 1280×480, Round 480×480).

use bmc_wasm_sdk::*;

use crate::donio::{format_currency_amount, format_grouped_u64};
use crate::state::{CampaignStats, FetchState, WidgetState};

const DONIO_ORANGE: Color = Color::from_hex(0xE6_6D_45);
const FUNDED_GREEN: Color = Color::from_hex(0x22_C5_5E);
const INK_PRIMARY: Color = WHITE;
const INK_SECONDARY: Color = Color::from_hex(0xA8_AF_BA);
const INK_MUTED: Color = Color::from_hex(0x7C_83_8F);
const TRACK_BG: Color = Color::from_hex(0x2A_2D_34);
const PILL_BG: Color = Color::from_hex(0x18_14_13);

/// Cover photos are decoded and drawn at this aspect ratio (width / height).
const COVER_ASPECT: f32 = 16.0 / 9.0;

#[derive(Clone, Copy)]
struct Metrics {
    pad: f32,
    thumb_h: f32,
    name_font: u32,
    tagline_font: u32,
    amount_font: u32,
    sub_font: u32,
    meta_font: u32,
    bar_h: f32,
}

fn metrics_for(variant: SizeVariant) -> Metrics {
    match variant {
        SizeVariant::Small => Metrics {
            pad: 14.0,
            thumb_h: 40.0,
            name_font: 19,
            tagline_font: 0, // no room: name only
            amount_font: 52,
            sub_font: 18,
            meta_font: 14,
            bar_h: 14.0,
        },
        SizeVariant::Medium => Metrics {
            pad: 18.0,
            thumb_h: 52.0,
            name_font: 26,
            tagline_font: 17,
            amount_font: 68,
            sub_font: 24,
            meta_font: 17,
            bar_h: 18.0,
        },
        SizeVariant::Large => Metrics {
            pad: 24.0,
            thumb_h: 72.0,
            name_font: 34,
            tagline_font: 20,
            amount_font: 88,
            sub_font: 28,
            meta_font: 19,
            bar_h: 20.0,
        },
        SizeVariant::Full => Metrics {
            pad: 32.0,
            thumb_h: 0.0,
            name_font: 46,
            tagline_font: 24,
            amount_font: 124,
            sub_font: 34,
            meta_font: 22,
            bar_h: 26.0,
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
    let frame = Frame {
        w: ws.width as f32,
        h: ws.height as f32,
        pad: m.pad * fit,
        fit,
        m,
    };

    match &state.fetch_state {
        FetchState::Loaded(stats) => match ws.variant {
            SizeVariant::Small => build_compact(&frame, state, stats, false),
            SizeVariant::Medium => build_compact(&frame, state, stats, true),
            SizeVariant::Large => build_large(&frame, state, stats),
            SizeVariant::Full => build_full(&frame, state, stats),
        },
        FetchState::Loading => status_view(&frame, "LOADING...", &state.config.target.url, state),
        FetchState::Error => status_view(
            &frame,
            "UNAVAILABLE",
            &format!("Retrying {}", state.config.target.url),
            state,
        ),
    }
}

struct Frame {
    w: f32,
    h: f32,
    pad: f32,
    fit: f32,
    m: Metrics,
}

impl Frame {
    fn inner_w(&self) -> f32 {
        (self.w - self.pad * 2.0).max(40.0)
    }

    fn inner_h(&self) -> f32 {
        (self.h - self.pad * 2.0).max(40.0)
    }

    fn root(&self, children: Vec<Node>) -> Node {
        col(
            props!(
                background: BLACK,
                width: self.w,
                height: self.h,
                padding: self.pad,
                justify_content: Justify::SpaceBetween,
            ),
            children,
        )
    }
}

/// Small and Medium: identity, amount, bar, meta.
fn build_compact(f: &Frame, state: &WidgetState, stats: &CampaignStats, wide: bool) -> Node {
    let width = f.inner_w();
    let mut meta = format_meta_string(stats);
    if wide
        && state.config.show_milestones
        && let Some(missing) = missing_to_next_milestone(stats)
    {
        meta = format!(
            "{meta} · {} to next milestone",
            format_currency_amount(missing, stats.currency)
        );
    }

    let amount_h = f.m.amount_font as f32 * f.fit * 1.05;
    f.root(vec![
        header_row(f, state, stats, width),
        col(
            props!(gap: 2.0 * f.fit),
            [
                amount_line(width, amount_h, stats, f),
                goal_line(stats, scale_font(f.m.sub_font, f.fit), f.fit),
            ],
        ),
        col(
            props!(gap: 8.0 * f.fit),
            [
                progress_bar_node(
                    stats,
                    width,
                    f.m.bar_h * f.fit,
                    state.config.show_milestones,
                    f.fit,
                ),
                meta_line(meta, scale_font(f.m.meta_font, f.fit)),
            ],
        ),
    ])
}

fn build_large(f: &Frame, state: &WidgetState, stats: &CampaignStats) -> Node {
    let width = f.inner_w();
    let hero = col(
        props!(gap: 4.0 * f.fit),
        [
            amount_line(width, 92.0 * f.fit, stats, f),
            goal_line(stats, scale_font(f.m.sub_font, f.fit), f.fit),
        ],
    );
    let progress = col(
        props!(gap: 10.0 * f.fit),
        [
            progress_bar_node(
                stats,
                width,
                f.m.bar_h * f.fit,
                state.config.show_milestones,
                f.fit,
            ),
            meta_line(format_meta_string(stats), scale_font(f.m.meta_font, f.fit)),
        ],
    );

    let mut children = vec![header_row(f, state, stats, width), hero, progress];
    if state.config.show_milestones && !stats.milestones.is_empty() {
        children.push(milestones_panel(
            stats,
            width,
            scale_font(19, f.fit),
            3,
            f.fit,
        ));
    }
    f.root(children)
}

/// Full: numbers on the left, cover photo and milestones on the right.
fn build_full(f: &Frame, state: &WidgetState, stats: &CampaignStats) -> Node {
    let gap = 44.0 * f.fit;
    let cover = active_cover(state);
    let milestones = state.config.show_milestones && !stats.milestones.is_empty();
    let has_right = cover.is_some() || milestones;
    let right_w = 480.0 * f.fit;
    let left_w = if has_right {
        (f.inner_w() - right_w - gap).max(320.0)
    } else {
        f.inner_w()
    };

    let left = col(
        props!(width: left_w, height: f.inner_h(), justify_content: Justify::SpaceBetween),
        [
            title_block(f, stats, left_w),
            col(
                props!(gap: 4.0 * f.fit),
                [
                    amount_line(left_w, 128.0 * f.fit, stats, f),
                    goal_line(stats, scale_font(f.m.sub_font, f.fit), f.fit),
                ],
            ),
            col(
                props!(gap: 14.0 * f.fit),
                [
                    progress_bar_node(
                        stats,
                        left_w,
                        f.m.bar_h * f.fit,
                        state.config.show_milestones,
                        f.fit,
                    ),
                    meta_line(
                        format!(
                            "{} · donio.{}/{}",
                            format_meta_string(stats),
                            state.config.target.host.tld(),
                            stats.slug
                        ),
                        scale_font(f.m.meta_font, f.fit),
                    ),
                ],
            ),
        ],
    );

    if !has_right {
        return f.root(vec![left]);
    }

    let mut right = Vec::with_capacity(2);
    if let Some(bitmap) = cover {
        right.push(cover_node(right_w, bitmap));
    }
    if milestones {
        right.push(milestones_panel(
            stats,
            right_w,
            scale_font(19, f.fit),
            3,
            f.fit,
        ));
    }

    col(
        props!(background: BLACK, width: f.w, height: f.h, padding: f.pad),
        [row(
            props!(gap: gap),
            [
                left,
                col(
                    props!(width: right_w, height: f.inner_h(), justify_content: Justify::SpaceBetween),
                    right,
                ),
            ],
        )],
    )
}

fn build_round(ws: WidgetSize, state: &WidgetState) -> Node {
    let scale = ws.width.min(ws.height) as f32 / 480.0;
    let (title, amount_str, goal, meta, bar) = match &state.fetch_state {
        FetchState::Loaded(stats) => (
            split_title(&stats.title).0.to_owned(),
            format_currency_amount(stats.current_amount_cents, stats.currency),
            goal_line(stats, scale_font(23, scale), scale),
            format_meta_string(stats),
            progress_bar_node(
                stats,
                330.0 * scale,
                18.0 * scale,
                state.config.show_milestones,
                scale,
            ),
        ),
        FetchState::Loading | FetchState::Error => {
            let loading = matches!(state.fetch_state, FetchState::Loading);
            (
                state.config.target.slug.clone(),
                "--".to_owned(),
                meta_line(
                    if loading { "LOADING..." } else { "UNAVAILABLE" }.to_owned(),
                    scale_font(23, scale),
                ),
                if loading { "donio" } else { "Retrying..." }.to_owned(),
                spacer(0.0),
            )
        }
    };

    let image = match active_cover(state) {
        Some(bitmap) => cover_node(144.0 * scale, bitmap),
        None => donio_badge(56.0 * scale, DONIO_ORANGE),
    };

    col(
        props!(background: BLACK),
        [center(
            props!(flex: 1.0),
            [col(
                props!(gap: 12.0 * scale, cross_align: CrossAlign::Center),
                [
                    image,
                    autofit_line(
                        330.0 * scale,
                        32.0 * scale,
                        &title,
                        scale_font(27, scale),
                        INK_PRIMARY,
                        FontFamily::Sans,
                        TextAlign::Center,
                    ),
                    autofit_line(
                        360.0 * scale,
                        68.0 * scale,
                        &amount_str,
                        scale_font(64, scale),
                        INK_PRIMARY,
                        FontFamily::DeckSans,
                        TextAlign::Center,
                    ),
                    goal,
                    bar,
                    meta_line(meta, scale_font(17, scale)),
                ],
            )],
        )],
    )
}

/// Split a long campaign title into a short name and a tagline
/// (`"NeoMarvin: komunitní neocloud"` → `("NeoMarvin", Some("komunitní neocloud"))`).
fn split_title(title: &str) -> (&str, Option<&str>) {
    const MAX_NAME_CHARS: usize = 32;
    [": ", " – ", " — ", " - ", " | ", ". "]
        .iter()
        .filter_map(|sep| title.split_once(sep))
        .min_by_key(|(name, _)| name.len())
        .map(|(name, rest)| (name.trim(), rest.trim()))
        .filter(|(name, rest)| {
            (3..=MAX_NAME_CHARS).contains(&name.chars().count()) && !rest.is_empty()
        })
        .map_or((title, None), |(name, rest)| (name, Some(rest)))
}

/// Name in bold, tagline underneath; an unsplittable title wraps into the same box.
fn title_block(f: &Frame, stats: &CampaignStats, width: f32) -> Node {
    let name_px = scale_font(f.m.name_font, f.fit);
    let tagline_px = if f.m.tagline_font == 0 {
        0
    } else {
        scale_font(f.m.tagline_font, f.fit)
    };
    let (name, tagline) = split_title(&stats.title);
    let name_h = name_px as f32 * 1.2;
    let tagline_h = tagline_px as f32 * 1.35;

    let Some(tagline) = tagline else {
        return autofit_line(
            width,
            f.m.thumb_h.max(56.0) * f.fit,
            name,
            name_px,
            INK_PRIMARY,
            FontFamily::Sans,
            TextAlign::Left,
        );
    };
    if tagline_px == 0 {
        return autofit_line(
            width,
            name_h,
            name,
            name_px,
            INK_PRIMARY,
            FontFamily::Sans,
            TextAlign::Left,
        );
    }

    col(
        props!(width: width),
        [
            autofit_line(
                width,
                name_h,
                name,
                name_px,
                INK_PRIMARY,
                FontFamily::Sans,
                TextAlign::Left,
            ),
            autofit_line(
                width,
                tagline_h,
                tagline,
                tagline_px,
                INK_SECONDARY,
                FontFamily::Sans,
                TextAlign::Left,
            ),
        ],
    )
}

fn header_row(f: &Frame, state: &WidgetState, stats: &CampaignStats, width: f32) -> Node {
    let thumb_h = f.m.thumb_h * f.fit;
    let gap = 12.0 * f.fit;
    let (image, image_w) = match active_cover(state) {
        Some(bitmap) => (
            cover_node(thumb_h * COVER_ASPECT, bitmap),
            thumb_h * COVER_ASPECT,
        ),
        None => (donio_badge(thumb_h, DONIO_ORANGE), thumb_h),
    };

    row(
        props!(width: width, gap: gap, cross_align: CrossAlign::Center),
        [
            image,
            title_block(f, stats, (width - image_w - gap).max(60.0)),
        ],
    )
}

fn cover_node(width: f32, bitmap: BitmapId) -> Node {
    let height = width / COVER_ASPECT;
    canvas(
        props!(width: width, height: height),
        vec![Draw::bitmap_id(0.0, 0.0, width, height, Some(bitmap))],
    )
}

fn amount_line(width: f32, height: f32, stats: &CampaignStats, f: &Frame) -> Node {
    autofit_line(
        width,
        height,
        &format_currency_amount(stats.current_amount_cents, stats.currency),
        scale_font(f.m.amount_font, f.fit),
        INK_PRIMARY,
        FontFamily::DeckSans,
        TextAlign::Left,
    )
}

/// `21% of 350 000 Kč`, the percentage in accent colour.
fn goal_line(stats: &CampaignStats, font_size: u32, fit: f32) -> Node {
    let target = stats
        .effective_goal_cents()
        .map(|g| format!("of {}", format_currency_amount(g, stats.currency)))
        .unwrap_or_else(|| "Open campaign".to_owned());

    let mut items = Vec::with_capacity(2);
    if let Some(pct) = stats.percent_label() {
        items.push(text(
            pct,
            style!(size: font_size, weight: FontWeight::BOLD, color: accent_for_stats(stats), family: FontFamily::DeckSans),
        ));
    }
    items.push(text(
        target,
        style!(size: font_size, weight: FontWeight::REGULAR, color: INK_SECONDARY, family: FontFamily::DeckSans),
    ));

    row(
        props!(gap: 8.0 * fit, cross_align: CrossAlign::Center),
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

fn progress_bar_node(
    stats: &CampaignStats,
    width: f32,
    bar_h: f32,
    show_milestones: bool,
    fit: f32,
) -> Node {
    let accent = accent_for_stats(stats);
    let r = bar_h * 0.5;
    let mut draws: Vec<Draw> = Vec::with_capacity(12);

    // Track pill
    draw_pill(&mut draws, width, bar_h, TRACK_BG);

    // Fill pill
    let fraction = stats
        .progress_fraction()
        .unwrap_or(if stats.current_amount_cents > 0 {
            1.0
        } else {
            0.0
        });
    if fraction > 0.0 {
        let fill_w = (width * fraction).max(bar_h).min(width);
        draw_pill(&mut draws, fill_w, bar_h, accent);
    }

    // Milestones split the bar into segments.
    if show_milestones && let Some(goal) = stats.effective_goal_cents() {
        let gap = (4.0 * fit).max(3.0);
        for m in &stats.milestones {
            let ratio = (m.amount_cents as f64 / goal as f64) as f32;
            if ratio > 0.03 && ratio < 0.97 {
                let mx = (width * ratio).clamp(r, width - r);
                draws.push(Draw::rect(mx - gap * 0.5, 0.0, gap, bar_h, BLACK));
            }
        }
    }

    canvas(props!(width: width, height: bar_h), draws)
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

/// Amount still needed to reach the first milestone not yet funded.
fn missing_to_next_milestone(stats: &CampaignStats) -> Option<u64> {
    stats
        .milestones
        .iter()
        .find(|m| m.amount_cents > stats.current_amount_cents)
        .map(|m| m.amount_cents - stats.current_amount_cents)
}

/// Milestone list: funded ones in accent, the next one in white, later ones dimmed.
fn milestones_panel(
    stats: &CampaignStats,
    width: f32,
    font_size: u32,
    max_items: usize,
    fit: f32,
) -> Node {
    let accent = accent_for_stats(stats);
    let heading = missing_to_next_milestone(stats).map_or_else(
        || "All milestones reached".to_owned(),
        |missing| {
            format!(
                "{} to next milestone",
                format_currency_amount(missing, stats.currency)
            )
        },
    );
    let mut rows = vec![text(
        heading,
        style!(size: font_size, weight: FontWeight::BOLD, color: accent, family: FontFamily::DeckSans),
    )];

    // Keep the next milestone visible when the list is longer than the panel.
    let next = stats
        .milestones
        .iter()
        .position(|m| m.amount_cents > stats.current_amount_cents);
    let first = next
        .unwrap_or(stats.milestones.len())
        .saturating_sub(1)
        .min(stats.milestones.len().saturating_sub(max_items));
    let amount_w = font_size as f32 * 6.2;

    for (idx, m) in stats
        .milestones
        .iter()
        .enumerate()
        .skip(first)
        .take(max_items)
    {
        let reached = stats.current_amount_cents >= m.amount_cents;
        let (amount_color, text_color) = if reached {
            (accent, INK_MUTED)
        } else if next == Some(idx) {
            (INK_PRIMARY, INK_PRIMARY)
        } else {
            (INK_SECONDARY, INK_MUTED)
        };
        let desc = if m.text.is_empty() {
            format!("Milestone {}", idx + 1)
        } else {
            m.text.clone()
        };

        rows.push(row(
            props!(width: width, gap: 12.0 * fit, cross_align: CrossAlign::Center),
            [
                col(
                    props!(width: amount_w, cross_align: CrossAlign::End),
                    [text(
                        format_currency_amount(m.amount_cents, stats.currency),
                        style!(size: font_size, weight: FontWeight::BOLD, color: amount_color, family: FontFamily::DeckSans),
                    )],
                ),
                row(
                    props!(flex: 1.0),
                    [text(
                        desc,
                        style!(
                            size: font_size,
                            weight: FontWeight::REGULAR,
                            color: text_color,
                            max_width: (width - amount_w - 12.0 * fit) as u32,
                            text_overflow: TextOverflow::Ellipsis,
                        ),
                    )],
                ),
            ],
        ));
    }

    col(props!(width: width, gap: 8.0 * fit), rows)
}

fn meta_line(content: String, font_size: u32) -> Node {
    text(
        content,
        style!(
            size: font_size,
            weight: FontWeight::REGULAR,
            color: INK_SECONDARY,
            text_overflow: TextOverflow::Ellipsis,
        ),
    )
}

fn format_meta_string(stats: &CampaignStats) -> String {
    format!(
        "{} donors · {}",
        format_grouped_u64(stats.donations_count),
        status_or_days_label(stats)
    )
}

fn status_or_days_label(stats: &CampaignStats) -> String {
    if stats.status != "active" && !stats.status.is_empty() {
        return stats.status.clone();
    }
    match stats.days_left {
        Some(0) => "Ends today".to_owned(),
        Some(1) => "1 day left".to_owned(),
        Some(d) => format!("{d} days left"),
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

fn status_view(f: &Frame, headline: &str, subline: &str, state: &WidgetState) -> Node {
    let Frame { w, h, pad, fit, m } = *f;
    let header = row(
        props!(gap: 10.0 * fit, cross_align: CrossAlign::Center),
        [
            donio_badge(40.0 * fit, DONIO_ORANGE),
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
                            size: scale_font(m.sub_font, fit),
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
    fn splits_long_titles_into_name_and_tagline() {
        assert_eq!(
            super::split_title("NeoMarvin: komunitní neocloud z Česka. Postavme si"),
            ("NeoMarvin", Some("komunitní neocloud z Česka. Postavme si"))
        );
        assert_eq!(
            super::split_title("Pomozte Vilímkovi"),
            ("Pomozte Vilímkovi", None)
        );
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
