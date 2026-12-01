//! OpenRouter Top Agent widget for Braiins Deck.
//!
//! Displays the #1 most used AI agent (or app) on OpenRouter with a Bitcoin-ticker-style
//! sparkline chart and daily pace trend. Works without an API key out-of-the-box, and
//! optionally uses the official OpenRouter Data API when an API key is provided.

pub mod config;
pub mod render;
pub mod state;

#[cfg(target_arch = "wasm32")]
mod runtime;
