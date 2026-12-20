//! Donio Campaign widget for Braiins Deck.
//!
//! Displays a Donio crowdfunding campaign's title, raised amount, target,
//! progress bar, and milestones across all Braiins Deck viewports.

pub mod config;
pub mod donio;
pub mod render;
pub mod state;

#[cfg(target_arch = "wasm32")]
mod runtime;
