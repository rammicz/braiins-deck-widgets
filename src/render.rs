//! Responsive UI rendering for all Braiins Deck viewports (Small, Medium, Large, Full, Round).

use core::f32::consts::TAU;

use bmc_wasm_sdk::*;

use crate::state::{FetchState, WidgetState};

const YOUTUBE_RED: Color = Color::from_hex(0xFF_00_33);
const SUBSCRIBER_COLOR: Color = WHITE;
const HEADER_COLOR: Color = GRAY_20;
const MUTED_COLOR: Color = GRAY_60;
const AVATAR_RING_COLOR: Color = GRAY_80;

const NOT_AVAILABLE: &str = "--";

#[derive(Clone, Copy)]
struct SizeMetrics {
    badge_w: f32,
    badge_h: f32,
    avatar_size: f32,
    caption_badge_w: f32,
    caption_badge_h: f32,
    header_font: u32,
    number_font: u32,
    caption_font: u32,
    footer_font: u32,
    padding: f32,
    header_gap: f32,
    hero_gap: f32,
}

const SMALL: SizeMetrics = SizeMetrics {
    badge_w: 44.0,
    badge_h: 31.0,
    avatar_size: 46.0,
    caption_badge_w: 20.0,
    caption_badge_h: 14.0,
    header_font: 28,
    number_font: 76,
    caption_font: 16,
    footer_font: 18,
    padding: 12.0,
    header_gap: 12.0,
    hero_gap: 4.0,
};

const MEDIUM: SizeMetrics = SizeMetrics {
    badge_w: 52.0,
    badge_h: 36.0,
    avatar_size: 56.0,
    caption_badge_w: 22.0,
    caption_badge_h: 15.0,
    header_font: 36,
    number_font: 96,
    caption_font: 18,
    footer_font: 20,
    padding: 14.0,
    header_gap: 14.0,
    hero_gap: 4.0,
};

const LARGE: SizeMetrics = SizeMetrics {
    badge_w: 78.0,
    badge_h: 54.0,
    avatar_size: 88.0,
    caption_badge_w: 28.0,
    caption_badge_h: 20.0,
    header_font: 46,
    number_font: 152,
    caption_font: 26,
    footer_font: 28,
    padding: 24.0,
    header_gap: 18.0,
    hero_gap: 10.0,
};

const FULL: SizeMetrics = SizeMetrics {
    badge_w: 92.0,
    badge_h: 64.0,
    avatar_size: 104.0,
    caption_badge_w: 36.0,
    caption_badge_h: 25.0,
    header_font: 56,
    number_font: 210,
    caption_font: 32,
    footer_font: 34,
    padding: 28.0,
    header_gap: 22.0,
    hero_gap: 10.0,
};

fn metrics_for(variant: SizeVariant) -> SizeMetrics {
    match variant {
        SizeVariant::Small => SMALL,
        SizeVariant::Medium => MEDIUM,
        SizeVariant::Large => LARGE,
        SizeVariant::Full => FULL,
    }
}

/// Build the root UI tree for the active viewport and state.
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
        .show_channel_logo
        .then_some(state.avatar_bitmap)
        .flatten()
}

fn build_rectangular(ws: WidgetSize, state: &WidgetState) -> Node {
    let m = metrics_for(ws.variant);
    let fit = ws.fit();
    let header_font = scale_font(m.header_font, fit);
    let number_font = scale_font(m.number_font, fit);
    let caption_font = scale_font(m.caption_font, fit);
    let footer_font = scale_font(m.footer_font, fit);

    let (title_text, count_text, caption_text, footer_text) = display_strings(state);
    let avatar = active_avatar(state);

    let header_icon = match avatar {
        Some(bitmap) => channel_avatar(m.avatar_size * fit, bitmap),
        None => youtube_badge(m.badge_w * fit, m.badge_h * fit),
    };

    let header = row(
        props!(
            gap: m.header_gap * fit,
            cross_align: CrossAlign::Center,
        ),
        [
            header_icon,
            row(
                props!(flex: 1.0),
                [text(
                    title_text,
                    style!(
                        size: header_font,
                        weight: FontWeight::BOLD,
                        color: HEADER_COLOR,
                        text_overflow: TextOverflow::Ellipsis,
                    ),
                )],
            ),
        ],
    );

    let caption_row = if avatar.is_some() {
        row(
            props!(
                gap: 6.0 * fit,
                cross_align: CrossAlign::Center,
            ),
            [
                youtube_badge(m.caption_badge_w * fit, m.caption_badge_h * fit),
                text(
                    caption_text,
                    style!(
                        size: caption_font,
                        weight: FontWeight::SEMIBOLD,
                        color: MUTED_COLOR,
                        line_height: 1.0,
                    ),
                ),
            ],
        )
    } else {
        text(
            caption_text,
            style!(
                size: caption_font,
                weight: FontWeight::SEMIBOLD,
                color: MUTED_COLOR,
                line_height: 1.0,
            ),
        )
    };

    let hero = center(
        props!(flex: 1.0),
        [col(
            props!(
                gap: m.hero_gap * fit,
                cross_align: CrossAlign::Center,
            ),
            [
                text(
                    count_text,
                    style!(
                        size: number_font,
                        weight: FontWeight::BOLD,
                        color: SUBSCRIBER_COLOR,
                        family: FontFamily::DeckSans,
                        line_height: 0.85,
                    ),
                ),
                caption_row,
            ],
        )],
    );

    let footer = row(
        props!(justify_content: Justify::Center),
        [text(
            footer_text,
            style!(
                size: footer_font,
                weight: FontWeight::REGULAR,
                color: MUTED_COLOR,
                align: TextAlign::Center,
                text_overflow: TextOverflow::Ellipsis,
            ),
        )],
    );

    col(
        props!(
            background: BLACK,
            padding: m.padding * fit,
        ),
        [header, hero, footer],
    )
}

fn build_round(ws: WidgetSize, state: &WidgetState) -> Node {
    let scale = ws.width.min(ws.height) as f32 / 480.0;
    let (title_text, count_text, caption_text, footer_text) = display_strings(state);
    let avatar = active_avatar(state);

    let header_icon = match avatar {
        Some(bitmap) => channel_avatar(68.0 * scale, bitmap),
        None => youtube_badge(52.0 * scale, 36.0 * scale),
    };

    let header = row(
        props!(
            gap: 14.0 * scale,
            cross_align: CrossAlign::Center,
        ),
        [
            header_icon,
            text(
                title_text,
                style!(
                    size: scale_font(34, scale),
                    weight: FontWeight::BOLD,
                    color: HEADER_COLOR,
                    max_width: scale_font(270, scale),
                    text_overflow: TextOverflow::Ellipsis,
                ),
            ),
        ],
    );

    let count = text(
        count_text,
        style!(
            size: scale_font(104, scale),
            weight: FontWeight::BOLD,
            color: SUBSCRIBER_COLOR,
            family: FontFamily::DeckSans,
            line_height: 0.85,
        ),
    );

    let caption = if avatar.is_some() {
        row(
            props!(gap: 6.0 * scale, cross_align: CrossAlign::Center),
            [
                youtube_badge(24.0 * scale, 17.0 * scale),
                text(
                    caption_text,
                    style!(
                        size: scale_font(20, scale),
                        weight: FontWeight::SEMIBOLD,
                        color: MUTED_COLOR,
                        line_height: 1.0,
                    ),
                ),
            ],
        )
    } else {
        text(
            caption_text,
            style!(
                size: scale_font(20, scale),
                weight: FontWeight::SEMIBOLD,
                color: MUTED_COLOR,
                line_height: 1.0,
            ),
        )
    };

    let footer = text(
        footer_text,
        style!(
            size: scale_font(20, scale),
            weight: FontWeight::REGULAR,
            color: MUTED_COLOR,
            max_width: scale_font(320, scale),
            align: TextAlign::Center,
            text_overflow: TextOverflow::Ellipsis,
        ),
    );

    col(
        props!(background: BLACK),
        [center(
            props!(flex: 1.0),
            [col(
                props!(gap: 14.0 * scale, cross_align: CrossAlign::Center),
                [header, count, caption, footer],
            )],
        )],
    )
}

/// Circular channel avatar clipped cleanly onto the black widget background.
fn channel_avatar(size: f32, bitmap: BitmapId) -> Node {
    let r = size * 0.5;
    // A thick black circular stroke covers the square bitmap corners (out to r*sqrt(2))
    // so the avatar renders as a crisp circle with a subtle framing ring.
    let mask_radius = r * 1.26;
    let mask_width = r * 0.56;
    let ring_width = (size * 0.035).clamp(1.5, 3.0);

    canvas(
        props!(width: size, height: size),
        vec![
            Draw::bitmap_id(0.0, 0.0, size, size, Some(bitmap)),
            Draw::arc(
                r,
                r,
                mask_radius,
                0.0,
                TAU,
                mask_width,
                BLACK,
                ArcSegments::Continuous,
                ArcCap::Butt,
            ),
            Draw::arc(
                r,
                r,
                (r - ring_width * 0.5).max(1.0),
                0.0,
                TAU,
                ring_width,
                AVATAR_RING_COLOR,
                ArcSegments::Continuous,
                ArcCap::Butt,
            ),
        ],
    )
}

/// Crisp vector YouTube play badge rendered directly on a rounded red container.
fn youtube_badge(w: f32, h: f32) -> Node {
    let tri_left = w * 0.39;
    let tri_right = w * 0.69;
    let tri_top = h * 0.25;
    let tri_bottom = h * 0.75;
    let tri_mid_y = h * 0.50;

    let triangle = Draw::fill_path(
        vec![
            (tri_left, tri_top),
            (tri_right, tri_mid_y),
            (tri_left, tri_bottom),
        ],
        WHITE,
        false,
    );

    col(
        props!(
            width: w,
            height: h,
            background: YOUTUBE_RED,
            border_radius: h * 0.28,
        ),
        [canvas(props!(width: w, height: h), vec![triangle])],
    )
}

fn display_strings(state: &WidgetState) -> (String, String, &'static str, String) {
    match &state.fetch_state {
        FetchState::Loaded(stats) => {
            let title = if state.config.show_channel_name {
                stats.title.clone()
            } else {
                "YouTube".to_owned()
            };
            let footer = match (&stats.videos, state.config.show_video_count) {
                (Some(videos), true) => {
                    let mut s = String::with_capacity(stats.handle.len() + videos.len() + 3);
                    s.push_str(&stats.handle);
                    s.push_str(" • ");
                    s.push_str(videos);
                    s
                }
                _ => stats.handle.clone(),
            };
            (title, stats.subscribers.clone(), "SUBSCRIBERS", footer)
        }
        FetchState::Loading => (
            "YouTube".to_owned(),
            NOT_AVAILABLE.to_owned(),
            "LOADING...",
            state.config.handle.clone(),
        ),
        FetchState::Error => (
            "YouTube".to_owned(),
            NOT_AVAILABLE.to_owned(),
            "UNAVAILABLE",
            state.config.handle.clone(),
        ),
    }
}
