//! The shape table (`nuni_syntax::shape`) on clean and recovered trees: recovery conforms
//! leniently, but only inside an item the parser flagged.

use nuni_base::FileId;
use nuni_syntax::shape::{Elem, conforms, elements_rev};
use nuni_syntax::{Node, ParseOptions, SourceText, SyntaxKind, SyntaxTree, lex, parse};

fn tree(src: &str) -> SyntaxTree {
    let text = SourceText::new(src.as_bytes().to_vec()).unwrap();
    parse(lex(&text, FileId(0)), FileId(0), ParseOptions::default()).0
}

/// The recovered trees the parser builds (plan E4, Accessors): each has an error and
/// conforms. The ones with a `Missing` or an `Error` node stop conforming once the flag is
/// cleared, because neither may exist outside an errored item.
#[test]
fn recovered_trees_conform_only_inside_errored_items() {
    let cases = [
        // `ValueDecl [Annotation, Error]`: something after the annotation's type.
        ("f : Int )\nf = 1\n", true),
        // `f x` with no `=`, `\x` with no `->`, a branch with no `->`: a `Missing` body.
        ("f x\n", true),
        ("f = \\x\n", true),
        ("f = case x of\n    A\n", true),
        // An exposing list stopped early, an empty `let`.
        ("module M exposing (,)\nx = 1\n", true),
        ("f = let in 1\n", true),
        // A field access without its field: absent, with nothing in its place.
        ("f = r.\n", false),
    ];
    for (src, has_recovery_node) in cases {
        let mut t = tree(src);
        assert!(!t.diagnostics.is_empty(), "{src:?} has an error");
        assert_eq!(conforms(&t), Ok(()), "{src:?}");
        let recovery =
            t.nodes.iter().any(|n| matches!(n.kind, SyntaxKind::Missing | SyntaxKind::Error));
        assert_eq!(recovery, has_recovery_node, "{src:?}");
        for n in &mut t.nodes {
            n.flags &= !Node::ERRORED;
        }
        if has_recovery_node {
            let e = conforms(&t).expect_err(src);
            assert!(e.contains("outside an errored item"), "{src:?}: {e}");
        } else {
            let e = conforms(&t).expect_err(src);
            assert!(e.contains("does not match its shape"), "{src:?}: {e}");
        }
    }
}

/// A node's elements come last first: own tokens between children, trivia skipped.
#[test]
fn elements_come_last_first_without_trivia() {
    let t = tree("x = ( a , -- c\n  b )\n");
    let tuple = (0..t.nodes.len())
        .map(|i| nuni_syntax::NodeId(i as u32))
        .find(|&id| t.node(id).kind == SyntaxKind::ETuple)
        .unwrap();
    let got: Vec<String> = elements_rev(&t, tuple)
        .map(|e| match e {
            Elem::Token(i) => format!("{:?}", t.tokens.kind[i as usize]),
            Elem::Node(c) => format!("{:?}", t.node(c).kind),
        })
        .collect();
    assert_eq!(got, ["RParen", "EVar", "Comma", "EVar", "LParen"]);
}

/// The lenient match still checks kinds: an errored item's node holding a child its kind never
/// takes does not conform (an `EVar` where the exposing list's `Missing` was).
#[test]
fn the_lenient_match_rejects_a_child_its_kind_never_takes() {
    let mut t = tree("module M exposing (,)\nx = 1\n");
    assert_eq!(conforms(&t), Ok(()));
    let missing = t.nodes.iter().position(|n| n.kind == SyntaxKind::Missing).unwrap();
    t.nodes[missing].kind = SyntaxKind::EVar;
    let e = conforms(&t).expect_err("an EVar in an exposing list");
    assert!(e.starts_with("Exposing") && e.contains("its child EVar"), "{e}");
}
