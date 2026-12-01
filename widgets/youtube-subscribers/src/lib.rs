//! YouTube Subscribers widget for Braiins Deck.
//!
//! Displays a YouTube channel's live subscriber count resolved by `@handle`
//! (default `@jirkahernik`) across all Braiins Deck rectangular and round viewports.

pub mod config;
pub mod render;
pub mod state;
pub mod youtube;

#[cfg(target_arch = "wasm32")]
mod runtime;
