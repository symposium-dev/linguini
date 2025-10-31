use color_eyre::Result;
use crossterm::event::{Event, EventStream, KeyCode, KeyEvent, KeyEventKind, KeyModifiers};
use ratatui::layout::{Constraint, Layout, Position, Rect};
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

/// A message in the conversation history
#[derive(Debug, Clone)]
enum Message {
    User(String),
    Agent(String),
}

/// Application state
struct App {
    /// Conversation history (user and agent messages in chronological order)
    messages: Vec<Message>,
    /// Scroll position in messages
    message_scroll: usize,

    /// Current agent message being built up (while turn is in progress)
    current_agent_message: String,
    /// Is agent currently thinking
    is_thinking: bool,

    /// Editor buffer
    editor_buffer: String,
    /// Cursor position in editor (character index, not byte)
    editor_cursor: usize,
    /// Scroll position in editor
    editor_scroll: usize,
    /// Show a tip about how to send a message
    show_enter_tip: bool,
}

impl App {
    fn new() -> Self {
        Self {
            messages: Vec::new(),
            message_scroll: 0,
            current_agent_message: String::new(),
            is_thinking: false,
            editor_buffer: String::new(),
            editor_cursor: 0,
            editor_scroll: 0,
            show_enter_tip: false,
        }
    }

    async fn run(mut self, mut terminal: DefaultTerminal) -> Result<()> {
        // Create mpsc channel for UI events
        let (tx, mut rx) = mpsc::unbounded_channel::<UiEvent>();

        // Spawn keyboard reader task
        tokio::spawn(Self::keyboard_task(tx.clone()));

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

                    // Temporary: simulate agent message for testing
                    if key.code == KeyCode::Char('r')
                        && key
                            .modifiers
                            .contains(crossterm::event::KeyModifiers::CONTROL)
                    {
                        self.simulate_agent_response(&tx);
                        continue;
                    }

                    if self.handle_key_code(key.code, key.modifiers) {
                        return Ok(());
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
                        self.messages
                            .push(Message::Agent(self.current_agent_message.clone()));
                        self.current_agent_message.clear();
                    }
                }
            }
        }

        Ok(())
    }

    /// returns true if the app should quit
    fn handle_key_code(&mut self, code: KeyCode, modifiers: KeyModifiers) -> bool {
        self.show_enter_tip = false;

        match code {
            KeyCode::Char('q') | KeyCode::Char('c')
                if modifiers.contains(crossterm::event::KeyModifiers::CONTROL) =>
            {
                return true;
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
                self.scroll_messages_up();
            }
            KeyCode::Down => {
                self.scroll_messages_down();
            }
            KeyCode::Enter => {
                if modifiers.contains(crossterm::event::KeyModifiers::SHIFT)
                    || modifiers.contains(crossterm::event::KeyModifiers::SUPER)
                    || modifiers.contains(crossterm::event::KeyModifiers::ALT)
                {
                    self.send_message();
                } else {
                    self.enter_char('\n');
                    self.show_enter_tip = true;
                }
            }
            _ => {}
        }
        false
    }

    async fn keyboard_task(tx: mpsc::UnboundedSender<UiEvent>) {
        let mut events = EventStream::new();
        while let Some(Ok(event)) = events.next().await {
            if let Event::Key(key) = event {
                if tx.send(UiEvent::KeyPress(key)).is_err() {
                    break;
                }
            }
        }
    }

    fn render(&self, frame: &mut Frame) {
        let layout = Layout::vertical([
            Constraint::Percentage(66), // Messages pane (2/3)
            Constraint::Percentage(34), // Editor pane (1/3)
        ]);
        let [messages_area, editor_area] = frame.area().layout(&layout);

        // Render message history
        let mut message_lines = Vec::new();
        for (i, msg) in self.messages.iter().enumerate() {
            let line = match msg {
                Message::User(text) => Line::from(Span::raw(format!("You: {}", text))),
                Message::Agent(text) => Line::from(Span::raw(format!("Agent: {}", text))),
            };
            message_lines.push(line);
            if i < self.messages.len() - 1 {
                message_lines.push(Line::from(""));
            }
        }

        // Add current agent state (if any)
        if !self.current_agent_message.is_empty() {
            if !message_lines.is_empty() {
                message_lines.push(Line::from(""));
            }
            message_lines.push(Line::from(Span::styled(
                format!("Agent: {}", self.current_agent_message),
                Style::default().fg(Color::Yellow),
            )));
        }

        if self.is_thinking {
            if !message_lines.is_empty() {
                message_lines.push(Line::from(""));
            }
            message_lines.push(Line::from(Span::styled(
                "Thinking...",
                Style::default().fg(Color::Gray),
            )));
        }

        let messages_paragraph = Paragraph::new(message_lines)
            .block(Block::bordered().title("Messages"))
            .scroll((self.message_scroll as u16, 0));
        frame.render_widget(messages_paragraph, messages_area);

        // Render editor
        let editor_paragraph = Paragraph::new(self.editor_buffer.as_str())
            .style(Style::default().fg(Color::Green))
            .block(Block::bordered().title("Editor"));
        frame.render_widget(editor_paragraph, editor_area);

        // Set cursor position
        #[expect(clippy::cast_possible_truncation)]
        let (cursor_x, cursor_y) = self.calculate_cursor_position();
        frame.set_cursor_position(Position::new(
            editor_area.x + cursor_x as u16 + 1,
            editor_area.y + cursor_y as u16 + 1,
        ));

        if self.show_enter_tip {
            let tip_text = "Alt- or opt-enter to send message";
            let tip_area = Rect {
                x: editor_area.x + 1,
                y: editor_area.y + editor_area.height - 1,
                width: tip_text.len() as u16,
                height: 1,
            };
            let tip_paragraph = Paragraph::new(tip_text).style(Style::default().fg(Color::Yellow));
            frame.render_widget(tip_paragraph, tip_area);
        }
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
        self.show_enter_tip = false;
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

    fn calculate_cursor_position(&self) -> (usize, usize) {
        let mut x = 0;
        let mut y = 0;
        for (i, c) in self.editor_buffer.chars().enumerate() {
            if i == self.editor_cursor {
                break;
            }
            if c == '\n' {
                y += 1;
                x = 0;
            } else {
                x += 1;
            }
        }
        (x, y)
    }

    // Message scrolling
    fn scroll_messages_up(&mut self) {
        self.message_scroll = self.message_scroll.saturating_sub(1);
    }

    fn scroll_messages_down(&mut self) {
        self.message_scroll = self.message_scroll.saturating_add(1);
    }

    // Send user message to message history
    fn send_message(&mut self) {
        self.show_enter_tip = false;
        if !self.editor_buffer.is_empty() {
            self.messages
                .push(Message::User(self.editor_buffer.clone()));
            self.editor_buffer.clear();
            self.editor_cursor = 0;
        }
    }

    // Test helper to simulate agent response
    fn simulate_agent_response(&mut self, tx: &mpsc::UnboundedSender<UiEvent>) {
        if !self.is_thinking {
            tx.send(UiEvent::AgentTurnBegin).expect("ui channel open");
        } else if self.current_agent_message.is_empty() {
            tx.send(UiEvent::AgentMessageChunk(
                "Simulated agent response".to_string(),
            ))
            .expect("ui channel open")
        } else {
            tx.send(UiEvent::AgentTurnEnd).expect("ui channel open")
        }
    }
}

#[cfg(test)]
mod app_tests;
