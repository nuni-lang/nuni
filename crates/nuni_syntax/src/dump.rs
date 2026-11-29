//! The trees as text: what `nuni dump tokens` and `nuni dump cst` print, and what the
//! self-snapshot records (one printer, so the two cannot drift).

use std::fmt::Write as _;

use crate::{SyntaxTree, TokenKind};

/// `dump tokens`: every token's kind, byte range and text, one per line or as JSON.
pub fn tokens(src: &[u8], tree: &SyntaxTree, json: bool) -> String {
    let mut out = String::new();
    if json {
        out.push('[');
    }
    for i in 0..tree.tokens.len() {
        let (s, e) = tree.tokens.range(i as u32);
        let text = String::from_utf8_lossy(&src[s as usize..e as usize]);
        if json {
            if i > 0 {
                out.push(',');
            }
            let _ = write!(
                out,
                "{{\"kind\":{},\"start\":{s},\"end\":{e},\"text\":{}}}",
                json_str(&kind_name(tree.tokens.kind[i])),
                json_str(&text)
            );
        } else {
            let _ = writeln!(out, "{:<14} {s}..{e} {:?}", kind_name(tree.tokens.kind[i]), text);
        }
    }
    if json {
        out.push_str("]\n");
    }
    out
}

/// `dump cst`: the tree's nodes, indented by depth, with their token ranges, or as JSON.
pub fn cst(tree: &SyntaxTree, json: bool) -> String {
    fn go(tree: &SyntaxTree, id: crate::NodeId, depth: usize, json: bool, out: &mut String) {
        let n = tree.node(id);
        let children = tree.children(id);
        if json {
            let _ = write!(
                out,
                "{{\"kind\":\"{:?}\",\"first_token\":{},\"end_token\":{},\"children\":[",
                n.kind, n.first_token, n.end_token
            );
            for (i, c) in children.iter().enumerate() {
                if i > 0 {
                    out.push(',');
                }
                go(tree, *c, depth + 1, json, out);
            }
            out.push_str("]}");
        } else {
            let _ = writeln!(
                out,
                "{}{:?} {}..{}",
                "  ".repeat(depth),
                n.kind,
                n.first_token,
                n.end_token
            );
            for c in children {
                go(tree, c, depth + 1, json, out);
            }
        }
    }
    let mut out = String::new();
    go(tree, tree.root(), 0, json, &mut out);
    if json {
        out.push('\n');
    }
    out
}

/// Escapes a string as a JSON string literal.
pub fn json_str(s: &str) -> String {
    let mut out = String::with_capacity(s.len() + 2);
    out.push('"');
    for c in s.chars() {
        match c {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            c if (c as u32) < 0x20 => {
                let _ = write!(out, "\\u{:04x}", c as u32);
            }
            c => out.push(c),
        }
    }
    out.push('"');
    out
}

fn kind_name(k: TokenKind) -> String {
    format!("{k:?}")
}
