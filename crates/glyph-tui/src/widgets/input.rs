//! Input widget for user interaction.

use ratatui::{
    buffer::Buffer,
    layout::Rect,
    style::Style,
    widgets::{Paragraph, Widget},
};
use glyph_config::palette;
use crate::renderer;

pub struct InputWidget<'a> {
    text: &'a str,
    cursor_pos: usize,
    focused: bool,
}

impl<'a> InputWidget<'a> {
    pub fn new(text: &'a str, cursor_pos: usize, focused: bool) -> Self {
        Self { text, cursor_pos, focused }
    }
}

impl<'a> Widget for InputWidget<'a> {
    fn render(self, area: Rect, buf: &mut Buffer) {
        let bg = renderer::pane_bg(self.focused);
        let fg = renderer::pane_fg(self.focused);
        renderer::fill_bg(buf, area, bg);

        let prefix = " > ";
        buf.set_string(area.left(), area.top(), prefix, Style::default().fg(palette::PURPLE));

        let text_area = Rect {
            x: area.x + prefix.len() as u16,
            y: area.y,
            width: area.width.saturating_sub(prefix.len() as u16),
            height: area.height,
        };

        Paragraph::new(self.text).style(Style::default().fg(fg)).render(text_area, buf);

        if self.focused {
            let cx = text_area.left() + self.cursor_pos as u16;
            if let Some(cell) = buf.cell_mut((cx, text_area.top())) {
                cell.set_style(Style::default().bg(palette::BLUE_MAIN).fg(palette::BG_VOID));
            }
        }
    }
}
