use color_eyre::Result;
use crossterm::event::{Event, EventStream, KeyCode, KeyEvent, KeyEventKind};
use ratatui::layout::{Constraint, Layout, Position};
use ratatui::style::{Color, Style};
use ratatui::text::{Line, Span};
use ratatui::widgets::{Block, Paragraph};
use ratatui::{DefaultTerminal, Frame};
use tokio::sync::mpsc;
use tokio_stream::StreamExt;

#[tokio::main]
async fn main() -> Result<()> {
    color_eyre::install()?;
    let terminal = ratatui::init();
    let app_result = App::new().run(terminal).await;
    ratatui::restore();
    app_result
}

/// UI events that can occur
#[derive(Debug)]
enum UiEvent {
    KeyPress(KeyEvent),
    AgentTurnBegin,
    AgentMessageChunk(String),
    AgentTurnEnd,
}

/// Application state
struct App {
    /// Agent messages history
    agent_messages: Vec<String>,
    /// Current agent message being built up from chunks
    current_agent_message: String,
    /// Is agent currently thinking
    is_thinking: bool,
    /// Scroll position in agent messages
    agent_scroll: usize,

    /// Editor buffer
    editor_buffer: String,
    /// Cursor position in editor (character index, not byte)
    editor_cursor: usize,
    /// Scroll position in editor
    editor_scroll: usize,
}

impl App {
    fn new() -> Self {
        Self {
            agent_messages: Vec::new(),
            current_agent_message: String::new(),
            is_thinking: false,
            agent_scroll: 0,
            editor_buffer: String::new(),
            editor_cursor: 0,
            editor_scroll: 0,
        }
    }

    async fn run(mut self, mut terminal: DefaultTerminal) -> Result<()> {
        // Create mpsc channel for UI events
        let (tx, mut rx) = mpsc::unbounded_channel::<UiEvent>();

        // Spawn keyboard reader task
        let keyboard_tx = tx.clone();
        tokio::spawn(async move {
            let mut events = EventStream::new();
            while let Some(Ok(event)) = events.next().await {
                if let Event::Key(key) = event {
                    if keyboard_tx.send(UiEvent::KeyPress(key)).is_err() {
                        break;
                    }
                }
            }
        });

        // Main actor loop: render, then receive events and update state
        loop {
            // Render current state
            terminal.draw(|frame| self.render(frame))?;

            // Wait for next event
            let Some(event) = rx.recv().await else {
                break;
            };

            match event {
                UiEvent::KeyPress(key) => {
                    if key.kind != KeyEventKind::Press {
                        continue;
                    }

                    match key.code {
                        KeyCode::Char('q') | KeyCode::Char('c')
                            if key
                                .modifiers
                                .contains(crossterm::event::KeyModifiers::CONTROL) =>
                        {
                            return Ok(());
                        }
                        // Temporary: simulate agent message for testing
                        KeyCode::Char('r')
                            if key
                                .modifiers
                                .contains(crossterm::event::KeyModifiers::CONTROL) =>
                        {
                            self.simulate_agent_response();
                        }
                        KeyCode::Char(c) => {
                            self.enter_char(c);
                        }
                        KeyCode::Backspace => {
                            self.delete_char();
                        }
                        KeyCode::Left => {
                            self.move_cursor_left();
                        }
                        KeyCode::Right => {
                            self.move_cursor_right();
                        }
                        KeyCode::Up => {
                            self.scroll_agent_up();
                        }
                        KeyCode::Down => {
                            self.scroll_agent_down();
                        }
                        KeyCode::Enter => {
                            self.send_message();
                        }
                        _ => {}
                    }
                }
                UiEvent::AgentTurnBegin => {
                    self.is_thinking = true;
                }
                UiEvent::AgentMessageChunk(chunk) => {
                    self.current_agent_message.push_str(&chunk);
                }
                UiEvent::AgentTurnEnd => {
                    self.is_thinking = false;
                    if !self.current_agent_message.is_empty() {
                        self.agent_messages
                            .push(format!("Agent: {}", self.current_agent_message));
                        self.current_agent_message.clear();
                    }
                }
            }
        }

        Ok(())
    }

    fn render(&self, frame: &mut Frame) {
        let layout = Layout::vertical([
            Constraint::Percentage(66), // Agent messages pane (2/3)
            Constraint::Percentage(34), // Editor pane (1/3)
        ]);
        let [agent_area, editor_area] = frame.area().layout(&layout);

        // Render agent messages
        let mut message_lines = Vec::new();
        for (i, msg) in self.agent_messages.iter().enumerate() {
            message_lines.push(Line::from(Span::raw(msg)));
            if i < self.agent_messages.len() - 1 {
                message_lines.push(Line::from(""));
            }
        }

        // Add current message being streamed
        if !self.current_agent_message.is_empty() {
            if !message_lines.is_empty() {
                message_lines.push(Line::from(""));
            }
            message_lines.push(Line::from(Span::styled(
                &self.current_agent_message,
                Style::default().fg(Color::Yellow),
            )));
        }

        // Add thinking indicator
        if self.is_thinking {
            if !message_lines.is_empty() {
                message_lines.push(Line::from(""));
            }
            message_lines.push(Line::from(Span::styled(
                "Thinking...",
                Style::default().fg(Color::Gray),
            )));
        }

        let agent_paragraph = Paragraph::new(message_lines)
            .block(Block::bordered().title("Agent Messages"))
            .scroll((self.agent_scroll as u16, 0));
        frame.render_widget(agent_paragraph, agent_area);

        // Render editor
        let editor_paragraph = Paragraph::new(self.editor_buffer.as_str())
            .style(Style::default().fg(Color::Green))
            .block(Block::bordered().title("Editor"));
        frame.render_widget(editor_paragraph, editor_area);

        // Set cursor position
        #[expect(clippy::cast_possible_truncation)]
        frame.set_cursor_position(Position::new(
            editor_area.x + self.editor_cursor as u16 + 1,
            editor_area.y + 1,
        ));
    }

    // Editor methods (adapted from user-input example)
    fn move_cursor_left(&mut self) {
        let cursor_moved_left = self.editor_cursor.saturating_sub(1);
        self.editor_cursor = self.clamp_cursor(cursor_moved_left);
    }

    fn move_cursor_right(&mut self) {
        let cursor_moved_right = self.editor_cursor.saturating_add(1);
        self.editor_cursor = self.clamp_cursor(cursor_moved_right);
    }

    fn enter_char(&mut self, new_char: char) {
        let index = self.byte_index();
        self.editor_buffer.insert(index, new_char);
        self.move_cursor_right();
    }

    fn byte_index(&self) -> usize {
        self.editor_buffer
            .char_indices()
            .map(|(i, _)| i)
            .nth(self.editor_cursor)
            .unwrap_or(self.editor_buffer.len())
    }

    fn delete_char(&mut self) {
        let is_not_cursor_leftmost = self.editor_cursor != 0;
        if is_not_cursor_leftmost {
            let current_index = self.editor_cursor;
            let from_left_to_current_index = current_index - 1;

            let before_char_to_delete = self.editor_buffer.chars().take(from_left_to_current_index);
            let after_char_to_delete = self.editor_buffer.chars().skip(current_index);

            self.editor_buffer = before_char_to_delete.chain(after_char_to_delete).collect();
            self.move_cursor_left();
        }
    }

    fn clamp_cursor(&self, new_cursor_pos: usize) -> usize {
        new_cursor_pos.clamp(0, self.editor_buffer.chars().count())
    }

    // Agent message scrolling
    fn scroll_agent_up(&mut self) {
        self.agent_scroll = self.agent_scroll.saturating_sub(1);
    }

    fn scroll_agent_down(&mut self) {
        self.agent_scroll = self.agent_scroll.saturating_add(1);
    }

    // Send user message to agent messages pane
    fn send_message(&mut self) {
        if !self.editor_buffer.is_empty() {
            self.agent_messages
                .push(format!("You: {}", self.editor_buffer));
            self.editor_buffer.clear();
            self.editor_cursor = 0;
        }
    }

    // Test helper to simulate agent response
    fn simulate_agent_response(&mut self) {
        if self.is_thinking {
            // End thinking, complete message
            self.is_thinking = false;
            if !self.current_agent_message.is_empty() {
                self.agent_messages.push(self.current_agent_message.clone());
                self.current_agent_message.clear();
            }
        } else {
            // Start thinking and begin new message
            self.is_thinking = true;
            self.current_agent_message = "This is a simulated agent response".to_string();
        }
    }
}
