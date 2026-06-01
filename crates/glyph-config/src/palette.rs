//! GLYPH 5D color palette.
//!
//! Defines the canonical color tokens, sacred timing constants, and
//! color-manipulation utilities used across the entire TUI.

use ratatui::style::Color;

// ── Color Tokens ────────────────────────────────────────────────────────────

/// Deepest background — the void behind everything. `#0A0B14`
pub const BG_VOID: Color = Color::Rgb(0x0A, 0x0B, 0x14);

/// Panel background. `#11131F`
pub const BG_PANEL: Color = Color::Rgb(0x11, 0x13, 0x1F);

/// Raised surface (cards, popups). `#181B2C`
pub const BG_RAISED: Color = Color::Rgb(0x18, 0x1B, 0x2C);

/// Primary text ink. `#C7D2F0`
pub const INK: Color = Color::Rgb(0xC7, 0xD2, 0xF0);

/// Dimmed / secondary text ink. `#6B7494`
pub const INK_DIM: Color = Color::Rgb(0x6B, 0x74, 0x94);

/// Primary blue accent. `#4A9EFF`
pub const BLUE_MAIN: Color = Color::Rgb(0x4A, 0x9E, 0xFF);

/// Deep blue accent. `#2C5FD6`
pub const BLUE_DEEP: Color = Color::Rgb(0x2C, 0x5F, 0xD6);

/// Purple accent. `#A66EFF`
pub const PURPLE: Color = Color::Rgb(0xA6, 0x6E, 0xFF);

/// Orange accent. `#FF8C42`
pub const ORANGE: Color = Color::Rgb(0xFF, 0x8C, 0x42);

/// Amber LCD readout. `#FFB000`
pub const AMBER_LCD: Color = Color::Rgb(0xFF, 0xB0, 0x00);

/// Success / OK green. `#4ADE80`
pub const GREEN_OK: Color = Color::Rgb(0x4A, 0xDE, 0x80);

/// Error / alert red. `#FF5470`
pub const RED_ALERT: Color = Color::Rgb(0xFF, 0x54, 0x70);

/// Neutral titanium border / divider. `#2A2E40`
pub const TITANIUM: Color = Color::Rgb(0x2A, 0x2E, 0x40);

// ── Constants ───────────────────────────────────────────────────────────────

/// Sacred frequency timing constant — 963 ms.
pub const FREQ_963_MS: u64 = 963;

/// The golden ratio φ.
pub const PHI: f64 = 1.618_033_988_749_895;

// ── Color Utilities ─────────────────────────────────────────────────────────

/// Extracts the `(r, g, b)` components from a [`Color`].
///
/// Returns `(0, 0, 0)` for non-RGB variants.
#[inline]
fn rgb_parts(color: Color) -> (u8, u8, u8) {
    match color {
        Color::Rgb(r, g, b) => (r, g, b),
        _ => (0, 0, 0),
    }
}

/// Dims an RGB color by `factor` (0.0 = black, 1.0 = original).
///
/// Non-RGB colors are returned unchanged.
pub fn dim_color(color: Color, factor: f64) -> Color {
    let factor = factor.clamp(0.0, 1.0);
    let (r, g, b) = rgb_parts(color);
    Color::Rgb(
        (r as f64 * factor) as u8,
        (g as f64 * factor) as u8,
        (b as f64 * factor) as u8,
    )
}

/// Linearly interpolates between colors `a` and `b` at position `t`
/// (0.0 = `a`, 1.0 = `b`).
pub fn lerp_color(a: Color, b: Color, t: f64) -> Color {
    let t = t.clamp(0.0, 1.0);
    let (ar, ag, ab) = rgb_parts(a);
    let (br, bg, bb) = rgb_parts(b);
    Color::Rgb(
        (ar as f64 + (br as f64 - ar as f64) * t) as u8,
        (ag as f64 + (bg as f64 - ag as f64) * t) as u8,
        (ab as f64 + (bb as f64 - ab as f64) * t) as u8,
    )
}

/// Returns a color from the **orange → purple → blue** gradient at
/// position `t` (0.0 = [`ORANGE`], 0.5 = [`PURPLE`], 1.0 = [`BLUE_MAIN`]).
pub fn spectrum_color(t: f64) -> Color {
    let t = t.clamp(0.0, 1.0);
    if t < 0.5 {
        lerp_color(ORANGE, PURPLE, t * 2.0)
    } else {
        lerp_color(PURPLE, BLUE_MAIN, (t - 0.5) * 2.0)
    }
}

/// Reduces the saturation of an RGB color by `factor`
/// (0.0 = fully desaturated / gray, 1.0 = original).
///
/// Uses the luminance-preserving formula (ITU BT.709 coefficients).
pub fn desaturate(color: Color, factor: f64) -> Color {
    let factor = factor.clamp(0.0, 1.0);
    let (r, g, b) = rgb_parts(color);
    let lum = 0.2126 * r as f64 + 0.7152 * g as f64 + 0.0722 * b as f64;
    Color::Rgb(
        (lum + (r as f64 - lum) * factor) as u8,
        (lum + (g as f64 - lum) * factor) as u8,
        (lum + (b as f64 - lum) * factor) as u8,
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn dim_black_is_black() {
        assert_eq!(dim_color(Color::Rgb(100, 200, 50), 0.0), Color::Rgb(0, 0, 0));
    }

    #[test]
    fn dim_full_is_identity() {
        let c = Color::Rgb(100, 200, 50);
        assert_eq!(dim_color(c, 1.0), c);
    }

    #[test]
    fn lerp_endpoints() {
        let a = Color::Rgb(0, 0, 0);
        let b = Color::Rgb(255, 255, 255);
        assert_eq!(lerp_color(a, b, 0.0), a);
        assert_eq!(lerp_color(a, b, 1.0), b);
    }

    #[test]
    fn spectrum_endpoints() {
        assert_eq!(spectrum_color(0.0), ORANGE);
        assert_eq!(spectrum_color(1.0), BLUE_MAIN);
    }

    #[test]
    fn desaturate_full_is_identity() {
        let c = Color::Rgb(100, 150, 200);
        assert_eq!(desaturate(c, 1.0), c);
    }
}
