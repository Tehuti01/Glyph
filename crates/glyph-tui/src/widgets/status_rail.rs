//! Status rail widget — the bottom bar showing model, provider, mode, tokens, cost.
//!
//! ⟁ openrouter · ◆ deepseek:free · ○ think · 12.4k tok · $0.00 · main

use ratatui::{
    buffer::Buffer,
    layout::Rect,
    style::Style,
    text::{Line, Span},
    widgets::Widget,
};

use glyph_config::palette;

/// Data for the status rail display
#[derive(Debug, Clone)]
pub struct StatusRailData {
    pub provider: String,
    pub model_display: String,
    pub is_free: bool,
    pub thinking_glyph: String, // ○, ◑, or ●
    pub plan_mode: bool,
    pub total_tokens: usize,
    pub total_cost: f64,
    pub git_branch: Option<String>,
}

impl Default for StatusRailData {
    fn default() -> Self {
        Self {
            provider: "anthropic".into(),
            model_display: "claude-sonnet-4".into(),
            is_free: false,
            thinking_glyph: "○".into(),
            plan_mode: true,
            total_tokens: 0,
            total_cost: 0.0,
            git_branch: None,
        }
    }
}

/// The status rail widget
pub struct StatusRail<'a> {
    data: &'a StatusRailData,
}

impl<'a> StatusRail<'a> {
    pub fn new(data: &'a StatusRailData) -> Self {
        Self { data }
    }

    fn format_tokens(count: usize) -> String {
        if count >= 1_000_000 {
            format!("{:.1}M", count as f64 / 1_000_000.0)
        } else if count >= 1_000 {
            format!("{:.1}k", count as f64 / 1_000.0)
        } else {
            format!("{count}")
        }
    }
}

impl<'a> Widget for StatusRail<'a> {
    fn render(self, area: Rect, buf: &mut Buffer) {
        // Fill background
        for x in area.left()..area.right() {
            if let Some(cell) = buf.cell_mut((x, area.top())) {
                cell.set_style(Style::default().bg(palette::BG_RAISED));
            }
        }

        let mut spans = vec![
            Span::styled(" ⟁ ", Style::default().fg(palette::PURPLE).bg(palette::BG_RAISED)),
            Span::styled(
                &self.data.provider,
                Style::default().fg(palette::INK_DIM).bg(palette::BG_RAISED),
            ),
            Span::styled(
                " · ",
                Style::default().fg(palette::TITANIUM).bg(palette::BG_RAISED),
            ),
        ];

        // Model name with free badge
        if self.data.is_free {
            spans.push(Span::styled(
                "◆ ",
                Style::default().fg(palette::GREEN_OK).bg(palette::BG_RAISED),
            ));
        }
        spans.push(Span::styled(
            &self.data.model_display,
            Style::default().fg(palette::BLUE_MAIN).bg(palette::BG_RAISED),
        ));

        // Separator
        spans.push(Span::styled(
            " · ",
            Style::default().fg(palette::TITANIUM).bg(palette::BG_RAISED),
        ));

        // Thinking mode
        spans.push(Span::styled(
            &self.data.thinking_glyph,
            Style::default().fg(palette::PURPLE).bg(palette::BG_RAISED),
        ));
        spans.push(Span::styled(
            " think",
            Style::default().fg(palette::INK_DIM).bg(palette::BG_RAISED),
        ));

        // Plan mode indicator
        if self.data.plan_mode {
            spans.push(Span::styled(
                " · ",
                Style::default().fg(palette::TITANIUM).bg(palette::BG_RAISED),
            ));
            spans.push(Span::styled(
                "▸ plan",
                Style::default().fg(palette::ORANGE).bg(palette::BG_RAISED),
            ));
        }

        // Separator
        spans.push(Span::styled(
            " · ",
            Style::default().fg(palette::TITANIUM).bg(palette::BG_RAISED),
        ));

        // Token count (amber LCD style)
        spans.push(Span::styled(
            Self::format_tokens(self.data.total_tokens),
            Style::default().fg(palette::AMBER_LCD).bg(palette::BG_RAISED),
        ));
        spans.push(Span::styled(
            " tok",
            Style::default().fg(palette::INK_DIM).bg(palette::BG_RAISED),
        ));

        // Cost
        spans.push(Span::styled(
            " · ",
            Style::default().fg(palette::TITANIUM).bg(palette::BG_RAISED),
        ));
        spans.push(Span::styled(
            format!("${:.2}", self.data.total_cost),
            Style::default().fg(palette::AMBER_LCD).bg(palette::BG_RAISED),
        ));

        // Git branch
        if let Some(ref branch) = self.data.git_branch {
            spans.push(Span::styled(
                " · ",
                Style::default().fg(palette::TITANIUM).bg(palette::BG_RAISED),
            ));
            spans.push(Span::styled(
                " ",
                Style::default().fg(palette::ORANGE).bg(palette::BG_RAISED),
            ));
            spans.push(Span::styled(
                branch.as_str(),
                Style::default().fg(palette::INK_DIM).bg(palette::BG_RAISED),
            ));
        }

        let line = Line::from(spans);
        buf.set_line(area.x, area.y, &line, area.width);
    }
}
