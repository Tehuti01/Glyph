//! Golden-ratio (φ) layout engine for GLYPH's three-pane interface.
//!
//! The layout obeys the golden ratio: Context(1) : Conversation(φ) : Inspector(1)
//! Responsive breakpoints collapse panes on smaller terminals.

use ratatui::layout::{Constraint, Direction, Layout, Rect};

/// The golden ratio constant — φ = 1.618033988749895
pub const PHI: f64 = 1.618_033_988_749_895;

/// Minimum terminal width for full 3-pane layout
const THREE_PANE_MIN_WIDTH: u16 = 120;

/// Minimum terminal width for 2-pane layout
const TWO_PANE_MIN_WIDTH: u16 = 80;

/// Height of the status rail at the bottom
pub const STATUS_RAIL_HEIGHT: u16 = 1;

/// Height of the header/title bar
pub const HEADER_HEIGHT: u16 = 1;

/// Which panes are visible based on terminal size
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PaneLayout {
    /// Full 3-pane: Context | Conversation | Inspector
    ThreePane,
    /// 2-pane: Conversation | Inspector
    TwoPane,
    /// Single pane: Conversation only
    SinglePane,
}

/// The computed layout areas for each region of the UI
#[derive(Debug, Clone)]
pub struct GlyphLayout {
    pub pane_layout: PaneLayout,
    pub header: Rect,
    pub context_pane: Option<Rect>,
    pub conversation_pane: Rect,
    pub inspector_pane: Option<Rect>,
    pub status_rail: Rect,
    pub input_area: Rect,
}

impl GlyphLayout {
    /// Compute the layout for a given terminal area.
    ///
    /// The three-pane split uses golden ratio proportions:
    /// - Context: 1 unit
    /// - Conversation: φ units (1.618...)
    /// - Inspector: 1 unit
    ///
    /// Total = 1 + φ + 1 = 3.618
    pub fn compute(area: Rect) -> Self {
        let pane_layout = if area.width >= THREE_PANE_MIN_WIDTH {
            PaneLayout::ThreePane
        } else if area.width >= TWO_PANE_MIN_WIDTH {
            PaneLayout::TwoPane
        } else {
            PaneLayout::SinglePane
        };

        // Vertical split: header | main content | input | status rail
        let vertical = Layout::default()
            .direction(Direction::Vertical)
            .constraints([
                Constraint::Length(HEADER_HEIGHT),
                Constraint::Min(10),
                Constraint::Length(3), // input area
                Constraint::Length(STATUS_RAIL_HEIGHT),
            ])
            .split(area);

        let header = vertical[0];
        let main_area = vertical[1];
        let input_area = vertical[2];
        let status_rail = vertical[3];

        // Horizontal split of main area based on pane layout
        let (context_pane, conversation_pane, inspector_pane) = match pane_layout {
            PaneLayout::ThreePane => {
                let total_units = 1.0 + PHI + 1.0; // 3.618
                let context_pct = (1.0 / total_units * 100.0) as u16;
                let convo_pct = (PHI / total_units * 100.0) as u16;
                // Inspector gets the remainder

                let horizontal = Layout::default()
                    .direction(Direction::Horizontal)
                    .constraints([
                        Constraint::Percentage(context_pct),
                        Constraint::Percentage(convo_pct),
                        Constraint::Min(0),
                    ])
                    .split(main_area);

                (Some(horizontal[0]), horizontal[1], Some(horizontal[2]))
            }
            PaneLayout::TwoPane => {
                let total_units = PHI + 1.0; // 2.618
                let convo_pct = (PHI / total_units * 100.0) as u16;

                let horizontal = Layout::default()
                    .direction(Direction::Horizontal)
                    .constraints([Constraint::Percentage(convo_pct), Constraint::Min(0)])
                    .split(main_area);

                (None, horizontal[0], Some(horizontal[1]))
            }
            PaneLayout::SinglePane => (None, main_area, None),
        };

        Self {
            pane_layout,
            header,
            context_pane,
            conversation_pane,
            inspector_pane,
            status_rail,
            input_area,
        }
    }

    /// Returns whether the context pane is visible
    pub fn has_context_pane(&self) -> bool {
        self.context_pane.is_some()
    }

    /// Returns whether the inspector pane is visible
    pub fn has_inspector_pane(&self) -> bool {
        self.inspector_pane.is_some()
    }
}
