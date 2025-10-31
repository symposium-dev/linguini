use super::*;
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
