//! OpenRouter Top Model widget for Braiins Deck.
//!
//! Displays the #1 most used LLM model on OpenRouter with a Bitcoin-ticker-style
//! sparkline chart. Works out-of-the-box without an API key, and upgrades automatically
//! to multi-day daily history via the official OpenRouter Data API when an optional key is set.

pub mod config;
pub mod render;
pub mod state;

#[cfg(target_arch = "wasm32")]
mod runtime;
