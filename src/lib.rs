//! Berry — 100% pure-Rust liquid glass Cherry Grove Minecraft launcher.
//!
//! Built on Aether's framework-agnostic `core` and `api` layers, rendered
//! natively on GPU with `eframe`/`egui` + custom multi-pass `wgpu` WGSL shaders.

pub mod api;
pub mod appearance;
pub mod core;
pub mod error;
pub mod events;
pub mod gpu;
pub mod services;
pub mod state;
pub mod ui;

/// Sent on every HTTP request so Modrinth/Mojang can identify the launcher.
pub const USER_AGENT: &str = concat!(
    "BerryLauncher/",
    env!("CARGO_PKG_VERSION"),
    " (https://github.com/RyanGamin/berry-launcher)"
);

pub const MINECRAFT_DISCLAIMER: &str =
    "NOT AN OFFICIAL MINECRAFT PRODUCT. NOT APPROVED BY OR ASSOCIATED WITH MOJANG OR MICROSOFT.";

pub use state::AppState;
