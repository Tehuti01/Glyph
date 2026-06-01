//! 5D rendering pipeline for GLYPH.
//!
//! The five dimensions of depth in a 2D terminal:
//! 1. Z-depth via brightness — focused pane brightens, background dims
//! 2. Glow bleed — active border halo using half-block Unicode glyphs
//! 3. Gradient borders — per-cell orange→purple→blue interpolation
//! 4. Parallax dimming — modal overlays dim + desaturate background
//! 5. φ framing — golden-ratio padding within panels
//!
//! Animation timing derives from 963 Hz — the sacred frequency.

use ratatui::{
    buffer::Buffer,
    layout::Rect,
    style::{Color, Style},
};

use glyph_config::palette;

/// Animation state tracked per frame
#[derive(Debug, Clone)]
pub struct RenderState {
    /// Current time in milliseconds (monotonic)
    pub time_ms: u64,
    /// Which pane index is focused (0=context, 1=conversation, 2=inspector)
    pub focused_pane: usize,
    /// Whether a modal is currently open (triggers parallax dimming)
    pub modal_open: bool,
    /// Opacity of the modal overlay (0.0 = transparent, 1.0 = fully dimmed)
    pub modal_opacity: f64,
}

impl RenderState {
    pub fn new() -> Self {
        Self {
            time_ms: 0,
            focused_pane: 1, // conversation focused by default
            modal_open: false,
            modal_opacity: 0.0,
        }
    }

    /// Get the 963 Hz pulse value — a sine wave completing one cycle every 963ms.
    /// Returns a value between 0.0 and 1.0.
    pub fn pulse_963(&self) -> f64 {
        let phase = (self.time_ms % palette::FREQ_963_MS) as f64 / palette::FREQ_963_MS as f64;
        (phase * std::f64::consts::TAU).sin() * 0.5 + 0.5
    }

    /// Get the spectrum gradient position — completes one full rotation every 963ms.
    /// Returns a value between 0.0 and 1.0.
    pub fn spectrum_phase(&self) -> f64 {
        (self.time_ms % palette::FREQ_963_MS) as f64 / palette::FREQ_963_MS as f64
    }
}

/// Render a gradient border around a rect.
/// The gradient interpolates orange → purple → blue along the perimeter.
pub fn render_gradient_border(buf: &mut Buffer, area: Rect, state: &RenderState, active: bool) {
    if area.width < 2 || area.height < 2 {
        return;
    }

    let perimeter = 2 * (area.width as usize + area.height as usize) - 4;
    if perimeter == 0 {
        return;
    }

    let phase_offset = if active { state.spectrum_phase() } else { 0.0 };

    // Walk the perimeter clockwise: top → right → bottom → left
    let mut idx = 0usize;

    // Top edge
    for x in area.left()..area.right() {
        let t = ((idx as f64 / perimeter as f64) + phase_offset) % 1.0;
        let color = if active {
            palette::spectrum_color(t)
        } else {
            palette::TITANIUM
        };
        if let Some(cell) = buf.cell_mut((x, area.top())) {
            let ch = if x == area.left() {
                '┌'
            } else if x == area.right() - 1 {
                '┐'
            } else {
                '─'
            };
            cell.set_char(ch);
            cell.set_style(Style::default().fg(color));
        }
        idx += 1;
    }

    // Right edge (excluding corners)
    for y in (area.top() + 1)..area.bottom().saturating_sub(1) {
        let t = ((idx as f64 / perimeter as f64) + phase_offset) % 1.0;
        let color = if active {
            palette::spectrum_color(t)
        } else {
            palette::TITANIUM
        };
        if let Some(cell) = buf.cell_mut((area.right() - 1, y)) {
            cell.set_char('│');
            cell.set_style(Style::default().fg(color));
        }
        idx += 1;
    }

    // Bottom edge (reversed)
    for x in (area.left()..area.right()).rev() {
        let t = ((idx as f64 / perimeter as f64) + phase_offset) % 1.0;
        let color = if active {
            palette::spectrum_color(t)
        } else {
            palette::TITANIUM
        };
        if let Some(cell) = buf.cell_mut((x, area.bottom() - 1)) {
            let ch = if x == area.left() {
                '└'
            } else if x == area.right() - 1 {
                '┘'
            } else {
                '─'
            };
            cell.set_char(ch);
            cell.set_style(Style::default().fg(color));
        }
        idx += 1;
    }

    // Left edge (excluding corners, reversed)
    for y in ((area.top() + 1)..area.bottom().saturating_sub(1)).rev() {
        let t = ((idx as f64 / perimeter as f64) + phase_offset) % 1.0;
        let color = if active {
            palette::spectrum_color(t)
        } else {
            palette::TITANIUM
        };
        if let Some(cell) = buf.cell_mut((area.left(), y)) {
            cell.set_char('│');
            cell.set_style(Style::default().fg(color));
        }
        idx += 1;
    }
}

/// Render glow bleed around a focused panel — a 1-cell halo of dimmed accent color.
/// Uses half-block glyphs (▔▁▏▕) for the soft outer glow.
pub fn render_glow_bleed(buf: &mut Buffer, area: Rect, state: &RenderState) {
    let pulse = state.pulse_963();
    let glow_intensity = 0.2 + pulse * 0.2; // 0.2 to 0.4 opacity
    let glow_color = palette::dim_color(palette::BLUE_DEEP, glow_intensity);

    // Top glow (one row above the panel, if space)
    if area.top() > 0 {
        let y = area.top() - 1;
        for x in area.left().saturating_sub(1)..=(area.right()).min(buf.area.right() - 1) {
            if let Some(cell) = buf.cell_mut((x, y)) {
                cell.set_char('▁');
                cell.set_style(Style::default().fg(glow_color));
            }
        }
    }

    // Bottom glow (one row below)
    if area.bottom() < buf.area.bottom() {
        let y = area.bottom();
        for x in area.left().saturating_sub(1)..=(area.right()).min(buf.area.right() - 1) {
            if let Some(cell) = buf.cell_mut((x, y)) {
                cell.set_char('▔');
                cell.set_style(Style::default().fg(glow_color));
            }
        }
    }

    // Left glow (one col left)
    if area.left() > 0 {
        let x = area.left() - 1;
        for y in area.top()..area.bottom() {
            if let Some(cell) = buf.cell_mut((x, y)) {
                cell.set_char('▕');
                cell.set_style(Style::default().fg(glow_color));
            }
        }
    }

    // Right glow (one col right)
    if area.right() < buf.area.right() {
        let x = area.right();
        for y in area.top()..area.bottom() {
            if let Some(cell) = buf.cell_mut((x, y)) {
                cell.set_char('▏');
                cell.set_style(Style::default().fg(glow_color));
            }
        }
    }
}

/// Apply parallax dimming to a region — dims to the given opacity and desaturates.
/// Used when a modal overlay is active.
pub fn apply_parallax_dimming(buf: &mut Buffer, area: Rect, opacity: f64) {
    let dim_factor = 1.0 - opacity * 0.45; // dim to 55% at full opacity
    let desat_factor = opacity * 0.6; // 60% desaturation at full opacity

    for y in area.top()..area.bottom() {
        for x in area.left()..area.right() {
            if let Some(cell) = buf.cell_mut((x, y)) {
                let style = cell.style();

                let new_fg = if let Color::Rgb(r, g, b) = style.fg.unwrap_or(palette::INK) {
                    let dimmed = palette::dim_color(Color::Rgb(r, g, b), dim_factor);
                    palette::desaturate(dimmed, desat_factor)
                } else {
                    style.fg.unwrap_or(palette::INK)
                };

                let new_bg = if let Color::Rgb(r, g, b) =
                    style.bg.unwrap_or(palette::BG_PANEL)
                {
                    let dimmed = palette::dim_color(Color::Rgb(r, g, b), dim_factor);
                    palette::desaturate(dimmed, desat_factor)
                } else {
                    style.bg.unwrap_or(palette::BG_PANEL)
                };

                cell.set_style(Style::default().fg(new_fg).bg(new_bg));
            }
        }
    }
}

/// Get the background color for a pane based on focus state.
/// Focused panes use BG_PANEL, unfocused use BG_VOID (dimmed).
pub fn pane_bg(focused: bool) -> Color {
    if focused {
        palette::BG_PANEL
    } else {
        palette::BG_VOID
    }
}

/// Get the text color for a pane based on focus state.
/// Focused panes use INK, unfocused use INK_DIM.
pub fn pane_fg(focused: bool) -> Color {
    if focused {
        palette::INK
    } else {
        palette::INK_DIM
    }
}

/// Fill a rect with a solid background color.
pub fn fill_bg(buf: &mut Buffer, area: Rect, color: Color) {
    for y in area.top()..area.bottom() {
        for x in area.left()..area.right() {
            if let Some(cell) = buf.cell_mut((x, y)) {
                cell.set_style(Style::default().bg(color));
            }
        }
    }
}

/// Get the inner area of a bordered rect (shrink by 1 on each side).
pub fn inner_area(area: Rect) -> Rect {
    if area.width < 2 || area.height < 2 {
        return area;
    }
    Rect {
        x: area.x + 1,
        y: area.y + 1,
        width: area.width.saturating_sub(2),
        height: area.height.saturating_sub(2),
    }
}
