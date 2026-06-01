//! Model palette modal.

use ratatui::{
    buffer::Buffer,
    layout::Rect,
    style::Style,
    widgets::{Block, Borders, Clear, Widget},
};
use glyph_config::palette;
use crate::renderer;

pub struct ModelPalette<'a> {
    render_state: &'a renderer::RenderState,
}

impl<'a> ModelPalette<'a> {
    pub fn new(render_state: &'a renderer::RenderState) -> Self {
        Self { render_state }
    }
}

impl<'a> Widget for ModelPalette<'a> {
    fn render(self, area: Rect, buf: &mut Buffer) {
        let width = 60.min(area.width);
        let height = 20.min(area.height);
        let x = area.left() + (area.width - width) / 2;
        let y = area.top() + (area.height - height) / 2;
        let modal_area = Rect::new(x, y, width, height);

        Clear.render(modal_area, buf);
        renderer::fill_bg(buf, modal_area, palette::BG_PANEL);
        renderer::render_gradient_border(buf, modal_area, self.render_state, true);

        buf.set_string(modal_area.left() + 2, modal_area.top() + 1, "Select Model", Style::default().fg(palette::ORANGE));
    }
}
