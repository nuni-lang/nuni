//! Width-free layout on the lossless tree. Each open node decides where its
//! direct parts start. Comments and literal bytes never pass through a printer.

mod layout;

use nuni_syntax::{Event, SyntaxKind, SyntaxTree, TokenKind as T};

/// Format the bytes parsed into this tree. Leave rejected input intact.
pub fn format(tree: &SyntaxTree, source: &[u8]) -> Vec<u8> {
    if !tree.diagnostics.is_empty() {
        return source.to_vec();
    }
    let mut out = Vec::with_capacity(source.len());
    let mut next = 0;
    layout::walk(tree, |token, mut gap| {
        // The gap belongs to the next token. A trailing comment stays on
        // its left, a freestanding one goes on a line before that token.
        let separation = gap.lines;
        let mut breaks = 0;
        let mut commented = false;
        for i in next..token {
            match tree.token_kind(i) {
                T::Newline => breaks += 1,
                T::LineComment | T::BlockComment => {
                    let comment = bytes(tree, source, i);
                    // A top-level heading separates two groups of declarations.
                    let heading = comment.starts_with(b"-- ")
                        && comment.iter().any(u8::is_ascii_uppercase)
                        && !comment.iter().any(u8::is_ascii_lowercase);
                    if gap.lines == 3 && breaks > 0 && heading {
                        gap.lines = 4;
                        gap.emit(&mut out);
                        gap.lines = 3;
                    } else if breaks > 0 {
                        gap.lines = if gap.lines == 3 && breaks >= 4 {
                            4
                        } else if gap.after_header && !commented {
                            2
                        } else {
                            gap.lines.max(breaks.min(2))
                        };
                        gap.emit(&mut out);
                        gap.lines = 1;
                    } else {
                        layout::Gap::space(0).emit(&mut out);
                    }
                    out.extend_from_slice(comment);
                    gap.tight = false;
                    commented = true;
                    breaks = 0;
                }
                _ => {}
            }
        }
        if token < tree.tokens.len() as u32 {
            if gap.keeps_blank && breaks > 1 {
                gap.lines = 2;
            } else if commented && breaks > 0 {
                // Preserve whether a top-level comment stands alone or
                // introduces the declaration immediately below it.
                gap.lines = gap.lines.max(if breaks > 1 { separation } else { 1 });
            }
            next = token + 1;
            gap.emit(&mut out);
            out.extend_from_slice(bytes(tree, source, token));
        }
    });
    if !out.is_empty() {
        out.push(b'\n');
    }
    out
}

fn bytes<'a>(tree: &SyntaxTree, source: &'a [u8], token: u32) -> &'a [u8] {
    let (a, b) = tree.tokens.range(token);
    &source[a as usize..b as usize]
}

#[derive(PartialEq)]
enum Part<'a> {
    Enter(SyntaxKind),
    Exit,
    Token(T, &'a [u8]),
}

fn parts<'a>(tree: &'a SyntaxTree, source: &'a [u8]) -> impl Iterator<Item = Part<'a>> {
    tree.walk().filter_map(move |event| match event {
        Event::Enter(id) => Some(Part::Enter(tree.node(id).kind)),
        Event::Exit(_) => Some(Part::Exit),
        Event::Token(i) => match tree.token_kind(i) {
            T::Whitespace | T::Newline => None,
            kind => Some(Part::Token(kind, bytes(tree, source, i))),
        },
    })
}

/// The same tree and token bytes, including comments, apart from whitespace.
pub fn equivalent(a: &SyntaxTree, before: &[u8], b: &SyntaxTree, after: &[u8]) -> bool {
    parts(a, before).eq(parts(b, after))
}
