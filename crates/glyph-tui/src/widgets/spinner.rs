//! Spinner widget for loading states.

use ratatui::{
    buffer::Buffer,
    layout::Rect,
    style::Style,
    widgets::Widget,
};
use crate::renderer;

pub struct Spinner<'a> {
    render_state: &'a renderer::RenderState,
}

impl<'a> Spinner<'a> {
    pub fn new(render_state: &'a renderer::RenderState) -> Self {
        Self { render_state }
    }
}

impl<'a> Widget for Spinner<'a> {
    fn render(self, area: Rect, buf: &mut Buffer) {
        if area.width == 0 || area.height == 0 {
            return;
        }
        let frame = crate::loading::spinner_frame(self.render_state.time_ms);
        let color = crate::loading::spinner_color(self.render_state.time_ms);
        if let Some(cell) = buf.cell_mut((area.left(), area.top())) {
            cell.set_char(frame);
            cell.set_style(Style::default().fg(color));
        }
    }
}
