//! Context pane widget — file tree, git status, project info.
//!
//! The left panel showing project structure and VCS state.

use ratatui::{
    buffer::Buffer,
    layout::Rect,
    style::Style,
    text::{Line, Span},
    widgets::{Block, Borders, Paragraph, Widget},
};

use glyph_config::palette;
use crate::renderer;

/// Data for the context pane
#[derive(Debug, Clone)]
pub struct ContextPaneData {
    pub files: Vec<FileEntry>,
    pub git_branch: Option<String>,
    pub git_changes: usize,
    pub project_name: Option<String>,
}

#[derive(Debug, Clone)]
pub struct FileEntry {
    pub name: String,
    pub is_dir: bool,
    pub depth: usize,
    pub modified: bool,
}

impl Default for ContextPaneData {
    fn default() -> Self {
        Self {
            files: vec![],
            git_branch: None,
            git_changes: 0,
            project_name: None,
        }
    }
}

/// Context pane widget
pub struct ContextPane<'a> {
    data: &'a ContextPaneData,
    focused: bool,
    render_state: &'a renderer::RenderState,
}

impl<'a> ContextPane<'a> {
    pub fn new(
        data: &'a ContextPaneData,
        focused: bool,
        render_state: &'a renderer::RenderState,
    ) -> Self {
        Self {
            data,
            focused,
            render_state,
        }
    }

    fn file_icon(entry: &FileEntry) -> &'static str {
        if entry.is_dir {
            " "
        } else {
            let ext = entry.name.rsplit('.').next().unwrap_or("");
            match ext {
                "rs" => " ",
                "js" | "jsx" => " ",
                "ts" | "tsx" => " ",
                "py" => " ",
                "go" => " ",
                "toml" | "json" | "yaml" | "yml" => " ",
                "md" => " ",
                "lock" => " ",
                _ => " ",
            }
        }
    }
}

impl<'a> Widget for ContextPane<'a> {
    fn render(self, area: Rect, buf: &mut Buffer) {
        let bg = renderer::pane_bg(self.focused);
        let fg = renderer::pane_fg(self.focused);

        // Fill background
        renderer::fill_bg(buf, area, bg);

        // Render gradient border
        renderer::render_gradient_border(buf, area, self.render_state, self.focused);

        // Glow bleed on focus
        if self.focused {
            renderer::render_glow_bleed(buf, area, self.render_state);
        }

        let inner = renderer::inner_area(area);
        if inner.width < 2 || inner.height < 2 {
            return;
        }

        let mut lines: Vec<Line> = vec![];

        // Project name header
        if let Some(ref name) = self.data.project_name {
            lines.push(Line::from(vec![
                Span::styled(" ", Style::default().fg(palette::ORANGE)),
                Span::styled(name.as_str(), Style::default().fg(fg)),
            ]));
            lines.push(Line::from(""));
        }

        // Git info
        if let Some(ref branch) = self.data.git_branch {
            let changes_str = if self.data.git_changes > 0 {
                format!(" ±{}", self.data.git_changes)
            } else {
                String::new()
            };
            lines.push(Line::from(vec![
                Span::styled(" ", Style::default().fg(palette::ORANGE)),
                Span::styled(branch.as_str(), Style::default().fg(palette::BLUE_MAIN)),
                Span::styled(changes_str, Style::default().fg(palette::INK_DIM)),
            ]));
            lines.push(Line::from(""));
        }

        // File tree
        for entry in &self.data.files {
            let indent = "  ".repeat(entry.depth);
            let icon = Self::file_icon(entry);
            let name_color = if entry.modified {
                palette::ORANGE
            } else if entry.is_dir {
                palette::BLUE_MAIN
            } else {
                fg
            };

            lines.push(Line::from(vec![
                Span::styled(indent, Style::default().fg(fg)),
                Span::styled(icon, Style::default().fg(name_color)),
                Span::styled(&entry.name, Style::default().fg(name_color)),
            ]));
        }

        let paragraph = Paragraph::new(lines);
        paragraph.render(inner, buf);
    }
}
