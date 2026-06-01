//! App state and event loop.

use anyhow::Result;
use crossterm::event::{self, Event, KeyCode, KeyEventKind};
use ratatui::DefaultTerminal;
use std::time::Duration;
use tokio::time::Instant;

use glyph_config::GlyphConfig;
use glyph_kernel::AgentKernel;

use crate::{
    layout::GlyphLayout,
    renderer::RenderState,
    widgets::{
        context_pane::{ContextPane, ContextPaneData},
        conversation_pane::ConversationPane,
        input::InputWidget,
        inspector_pane::InspectorPane,
        model_palette::ModelPalette,
        status_rail::{StatusRail, StatusRailData},
    },
};

pub struct App {
    pub config: GlyphConfig,
    pub kernel: AgentKernel,
    pub render_state: RenderState,
    pub status_data: StatusRailData,
    pub context_data: ContextPaneData,
    pub input_text: String,
    pub show_palette: bool,
    pub should_quit: bool,
}

impl App {
    pub fn new(config: GlyphConfig) -> Result<Self> {
        let kernel = AgentKernel::new(config.clone())?;
        Ok(Self {
            config,
            kernel,
            render_state: RenderState::new(),
            status_data: StatusRailData::default(),
            context_data: ContextPaneData::default(),
            input_text: String::new(),
            show_palette: false,
            should_quit: false,
        })
    }

    pub async fn run(&mut self) -> Result<()> {
        let mut terminal = ratatui::init();
        let tick_rate = Duration::from_millis(16); // ~60fps for smooth 5D animations
        let mut last_tick = Instant::now();

        while !self.should_quit {
            self.render_state.time_ms =
                std::time::SystemTime::now()
                    .duration_since(std::time::UNIX_EPOCH)
                    .unwrap_or_default()
                    .as_millis() as u64;

            terminal.draw(|frame| {
                let layout = GlyphLayout::compute(frame.area());

                // Modals
                if self.show_palette {
                    self.render_state.modal_open = true;
                    self.render_state.modal_opacity = 1.0;
                } else {
                    self.render_state.modal_open = false;
                    self.render_state.modal_opacity = 0.0;
                }

                // Draw panes
                if layout.has_context_pane() {
                    let ctx_pane = ContextPane::new(&self.context_data, self.render_state.focused_pane == 0, &self.render_state);
                    frame.render_widget(ctx_pane, layout.context_pane.unwrap());
                }

                let convo_pane = ConversationPane::new(self.render_state.focused_pane == 1, &self.render_state);
                frame.render_widget(convo_pane, layout.conversation_pane);

                if layout.has_inspector_pane() {
                    let ins_pane = InspectorPane::new(self.render_state.focused_pane == 2, &self.render_state);
                    frame.render_widget(ins_pane, layout.inspector_pane.unwrap());
                }

                // Draw input and status
                let input = InputWidget::new(&self.input_text, self.input_text.len(), true);
                frame.render_widget(input, layout.input_area);

                let status = StatusRail::new(&self.status_data);
                frame.render_widget(status, layout.status_rail);

                // Dimming for modal
                if self.show_palette {
                    crate::renderer::apply_parallax_dimming(frame.buffer_mut(), frame.area(), 1.0);
                    let palette = ModelPalette::new(&self.render_state);
                    frame.render_widget(palette, frame.area());
                }
            })?;

            let timeout = tick_rate
                .checked_sub(last_tick.elapsed())
                .unwrap_or_else(|| Duration::from_secs(0));

            if crossterm::event::poll(timeout)? {
                if let Event::Key(key) = event::read()? {
                    if key.kind == KeyEventKind::Press {
                        match key.code {
                            KeyCode::Esc => self.should_quit = true,
                            KeyCode::Char('m') if key.modifiers.contains(event::KeyModifiers::CONTROL) => {
                                self.show_palette = !self.show_palette;
                            }
                            KeyCode::Char('c') if key.modifiers.contains(event::KeyModifiers::CONTROL) => {
                                self.should_quit = true;
                            }
                            KeyCode::Char(c) if !key.modifiers.contains(event::KeyModifiers::CONTROL) => {
                                if !self.show_palette {
                                    self.input_text.push(c);
                                }
                            }
                            KeyCode::Backspace => {
                                self.input_text.pop();
                            }
                            KeyCode::Enter => {
                                self.input_text.clear();
                            }
                            KeyCode::Tab => {
                                self.render_state.focused_pane = (self.render_state.focused_pane + 1) % 3;
                            }
                            _ => {}
                        }
                    }
                }
            }

            if last_tick.elapsed() >= tick_rate {
                last_tick = Instant::now();
            }
        }

        ratatui::restore();
        Ok(())
    }
}
