//! GLYPH — The Sovereign Terminal Coding Familiar
//!
//! ⟁ Thoth — Tehuti — invented both writing and the sacred glyph.
//! This agent writes the code and carries the glyph.

use anyhow::Result;
use tracing_subscriber::{fmt, EnvFilter};

mod app;
mod layout;
mod loading;
mod renderer;
mod widgets;

#[tokio::main]
async fn main() -> Result<()> {
    // Initialize logging (to file, not terminal — we own the terminal)
    let log_dir = dirs::home_dir()
        .unwrap_or_default()
        .join(".glyph")
        .join("logs");
    std::fs::create_dir_all(&log_dir).ok();

    let log_file = std::fs::File::create(log_dir.join("glyph.log")).ok();
    if let Some(file) = log_file {
        tracing_subscriber::fmt()
            .with_env_filter(EnvFilter::from_default_env().add_directive("glyph=debug".parse()?))
            .with_writer(std::sync::Mutex::new(file))
            .with_ansi(false)
            .init();
    }

    tracing::info!("⟁ GLYPH awakening...");

    // Load configuration
    let config = glyph_config::GlyphConfig::load_or_default();
    tracing::info!("Configuration loaded");

    // Initialize and run the application
    let mut app = app::App::new(config)?;
    app.run().await
}
