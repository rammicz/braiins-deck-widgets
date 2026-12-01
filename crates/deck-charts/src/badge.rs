//! Shared crisp vector badges and circular avatar helper for Braiins Deck widgets.

use core::f32::consts::TAU;

use bmc_wasm_sdk::*;

/// Circular avatar clipped onto the black widget background with a subtle framing ring.
#[must_use]
pub fn circular_avatar(size: f32, bitmap: BitmapId, ring_color: Color) -> Node {
    let r = size * 0.5;
    let mask_radius = r * 1.26;
    let mask_width = r * 0.56;
    let ring_width = (size * 0.04).clamp(1.5, 3.0);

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
                ring_color,
                ArcSegments::Continuous,
                ArcCap::Butt,
            ),
        ],
    )
}

/// Crisp vector OpenRouter routing-fork badge on a rounded accent container.
#[must_use]
pub fn openrouter_badge(size: f32, bg: Color) -> Node {
    let s = size;
    let stroke = (s * 0.10).clamp(1.8, 5.0);
    let node_r = (s * 0.10).clamp(2.2, 6.0);

    let draws = vec![
        // Upper route branch
        path!(
            vec![(s * 0.22, s * 0.50), (s * 0.44, s * 0.50), (s * 0.62, s * 0.30), (s * 0.78, s * 0.30)],
            stroke: stroke,
            color: WHITE
        ),
        // Lower route branch
        path!(
            vec![(s * 0.44, s * 0.50), (s * 0.62, s * 0.70), (s * 0.78, s * 0.70)],
            stroke: stroke,
            color: WHITE
        ),
        Draw::circle(s * 0.22, s * 0.50, node_r, WHITE),
        Draw::circle(s * 0.78, s * 0.30, node_r, WHITE),
        Draw::circle(s * 0.78, s * 0.70, node_r, WHITE),
    ];

    col(
        props!(width: s, height: s, background: bg, border_radius: s * 0.24),
        [canvas(props!(width: s, height: s), draws)],
    )
}

/// Crisp vector GitHub open-issue badge (green circle with center dot) on dark container.
#[must_use]
pub fn github_badge(size: f32, accent: Color) -> Node {
    let s = size;
    let c = s * 0.5;
    let ring_r = s * 0.30;
    let ring_w = (s * 0.09).clamp(1.8, 5.0);
    let dot_r = (s * 0.10).clamp(2.0, 5.5);

    let draws = vec![
        Draw::arc(
            c,
            c,
            ring_r,
            0.0,
            TAU,
            ring_w,
            accent,
            ArcSegments::Continuous,
            ArcCap::Butt,
        ),
        Draw::circle(c, c, dot_r, accent),
    ];

    col(
        props!(
            width: s,
            height: s,
            background: accent.with_alpha(0.18),
            border_radius: s * 0.26,
        ),
        [canvas(props!(width: s, height: s), draws)],
    )
}
