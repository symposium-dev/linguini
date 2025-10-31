use super::*;
use crossterm::event::{KeyCode, KeyModifiers};
use expect_test::{Expect, expect};
use ratatui::{Terminal, backend::TestBackend};

#[test]
fn test_enter_char() {
    let mut app = App::new();
    app.enter_char('a');
    assert_eq!(app.editor_buffer, "a");
    assert_eq!(app.editor_cursor, 1);
}

fn check(app: &App, expected: Expect) {
    let backend = TestBackend::new(50, 10);
    let mut terminal = Terminal::new(backend).unwrap();
    terminal.draw(|frame| app.render(frame)).unwrap();
    expected.assert_eq(&terminal.backend().to_string());
}

#[test]
fn test_render_empty_app() {
    let app = App::new();
    check(
        &app,
        expect![[r#"
            "┌Messages────────────────────────────────────────┐"
            "│                                                │"
            "│                                                │"
            "│                                                │"
            "│                                                │"
            "│                                                │"
            "└────────────────────────────────────────────────┘"
            "┌Editor──────────────────────────────────────────┐"
            "│                                                │"
            "└────────────────────────────────────────────────┘"
        "#]],
    );
}

#[test]
fn test_enter_key_behavior() {
    let mut app = App::new();

    // Test that Enter inserts a newline
    app.enter_char('\n');
    assert_eq!(app.editor_buffer, "\n");
    assert_eq!(app.editor_cursor, 1);

    // Test that Shift-Enter sends the message
    app.editor_buffer = "Hello".to_string();
    app.editor_cursor = 5;
    app.send_message();
    assert_eq!(app.editor_buffer, "");
    assert_eq!(app.editor_cursor, 0);
    assert_eq!(app.messages.len(), 1);
    assert!(matches!(app.messages[0], Message::User(ref text) if text == "Hello"));
}

#[test]
fn test_cursor_position_with_newlines() {
    let mut app = App::new();
    app.enter_char('a');
    app.enter_char('\n');
    app.enter_char('b');

    let (x, y) = app.calculate_cursor_position();
    assert_eq!(x, 1);
    assert_eq!(y, 1);
}

#[test]
fn test_enter_tip_visibility() {
    let mut app = App::new();

    // Initially, the tip is not shown
    assert!(!app.show_enter_tip);

    // Pressing Enter shows the tip
    app.handle_key_code(KeyCode::Enter, KeyModifiers::NONE);
    assert!(app.show_enter_tip);

    // Typing a character hides the tip
    app.handle_key_code(KeyCode::Char('a'), KeyModifiers::NONE);
    assert!(!app.show_enter_tip);

    // Pressing Enter again shows the tip
    app.handle_key_code(KeyCode::Enter, KeyModifiers::NONE);
    assert!(app.show_enter_tip);

    // Deleting a character hides the tip
    app.handle_key_code(KeyCode::Backspace, KeyModifiers::NONE);
    assert!(!app.show_enter_tip);

    // Pressing Enter again shows the tip
    app.handle_key_code(KeyCode::Enter, KeyModifiers::NONE);
    assert!(app.show_enter_tip);

    // Sending a message hides the tip
    app.handle_key_code(KeyCode::Enter, KeyModifiers::SHIFT);
    assert!(!app.show_enter_tip);
}

#[test]
fn test_render_enter_tip() {
    let mut app = App::new();
    app.handle_key_code(KeyCode::Enter, KeyModifiers::NONE);
    check(
        &app,
        expect![[r#"
            "┌Messages────────────────────────────────────────┐"
            "│                                                │"
            "│                                                │"
            "│                                                │"
            "│                                                │"
            "│                                                │"
            "└────────────────────────────────────────────────┘"
            "┌Editor──────────────────────────────────────────┐"
            "│                                                │"
            "└Alt- or opt-enter to send message───────────────┘"
        "#]],
    );
}
