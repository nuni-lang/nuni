//! The walk (`SyntaxTree::walk`) on what the suite's checks cannot order: an empty node.

use nuni_base::FileId;
use nuni_syntax::{Event, ParseOptions, SourceText, SyntaxKind, lex, parse};

/// A `Missing` (no tokens) is entered and exited before the token at its position.
#[test]
fn an_empty_node_comes_before_the_token_at_its_position() {
    let text = SourceText::new(b"f x\n".to_vec()).unwrap();
    let (t, _) = parse(lex(&text, FileId(0)), FileId(0), ParseOptions::default());
    let events: Vec<Event> = t.walk().collect();
    let enter = events
        .iter()
        .position(|e| matches!(e, Event::Enter(n) if t.node(*n).kind == SyntaxKind::Missing))
        .expect("a Missing body");
    let Event::Enter(missing) = events[enter] else { unreachable!() };
    let at = t.node(missing).first_token;
    assert_eq!(events[enter + 1], Event::Exit(missing));
    let token = events.iter().position(|e| *e == Event::Token(at)).expect("the token after it");
    assert!(enter < token, "{events:?}");
}
