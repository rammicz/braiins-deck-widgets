//! GitHub Trending Issue widget for Braiins Deck.
//!
//! Queries GitHub's public Search Issues API for the most trending open issue
//! ranked by reactions or comments, with optional repository/language filters
//! and circular author avatar rendering.

pub mod config;
pub mod github;
pub mod render;
pub mod state;

#[cfg(target_arch = "wasm32")]
mod runtime;
