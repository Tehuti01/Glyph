//! Conversation pane widget.

use ratatui::{
    buffer::Buffer,
    layout::Rect,
    style::Style,
    widgets::{Paragraph, Widget},
};
use glyph_config::palette;
use crate::renderer;

pub struct ConversationPane<'a> {
    focused: bool,
    render_state: &'a renderer::RenderState,
}

impl<'a> ConversationPane<'a> {
    pub fn new(focused: bool, render_state: &'a renderer::RenderState) -> Self {
        Self { focused, render_state }
    }
}

impl<'a> Widget for ConversationPane<'a> {
    fn render(self, area: Rect, buf: &mut Buffer) {
        let bg = renderer::pane_bg(self.focused);
        renderer::fill_bg(buf, area, bg);
        renderer::render_gradient_border(buf, area, self.render_state, self.focused);

        if self.focused {
            renderer::render_glow_bleed(buf, area, self.render_state);
        }

        let inner = renderer::inner_area(area);
        buf.set_string(inner.left(), inner.top(), "Conversation", Style::default().fg(palette::ORANGE));
    }
}
