//! The typed views (`ast`): kinds are checked, children come in source order without indexed
//! access, and fixed children are found from the node's end.

use nuni_base::FileId;
use nuni_syntax::ast::{self, Syntax};
use nuni_syntax::{NodeId, ParseOptions, SourceText, SyntaxKind, SyntaxTree, lex, parse};

fn tree(src: &str) -> SyntaxTree {
    let text = SourceText::new(src.as_bytes().to_vec()).unwrap();
    parse(lex(&text, FileId(0)), FileId(0), ParseOptions::default()).0
}

fn kinds(t: &SyntaxTree, ids: &[NodeId]) -> Vec<SyntaxKind> {
    ids.iter().map(|&i| t.node(i).kind).collect()
}

#[test]
fn a_definition_exposes_its_annotation_parameters_and_body() {
    let t = tree("f : a -> a\nf x _ =\n    x\n");
    let decl = Syntax::root(&t).children_rev().find(|&c| t.node(c).kind == SyntaxKind::ValueDecl);
    let d = ast::ValueDecl::cast(&t, decl.unwrap()).unwrap();
    let ann = d.annotation().unwrap();
    assert_eq!(t.node(ann.tipe().unwrap()).kind, SyntaxKind::TArrow);
    let mut ps = Vec::new();
    d.params_into(&mut ps);
    assert_eq!(kinds(&t, &ps), [SyntaxKind::PVar, SyntaxKind::PAnything]);
    assert_eq!(t.node(d.body().unwrap()).kind, SyntaxKind::EVar);
    // A cast checks the kind.
    assert!(ast::ELambda::cast(&t, d.syntax().id()).is_none());
    assert!(ast::ValueDecl::cast(&t, ann.syntax().id()).is_none());
}

#[test]
fn a_definition_without_a_body_has_none() {
    let t = tree("f x =\n");
    let decl = Syntax::root(&t).children_rev().find(|&c| t.node(c).kind == SyntaxKind::ValueDecl);
    let d = ast::ValueDecl::cast(&t, decl.unwrap()).unwrap();
    // Recovery puts a `Missing` where the body belongs: it is the body, not a parameter.
    assert_eq!(d.body().map(|b| t.node(b).kind), Some(SyntaxKind::Missing));
}

#[test]
fn children_come_in_source_order_on_a_long_application() {
    let n = 100_000;
    // One argument per line: a line past 65,536 columns would wrap (layout.column.wrap).
    let src = format!("x =\n    f{}\n", "\n        a".repeat(n));
    let t = tree(&src);
    assert!(t.diagnostics.is_empty());
    let call = (0..t.nodes.len())
        .map(|i| NodeId(i as u32))
        .find(|&i| t.node(i).kind == SyntaxKind::ECall)
        .unwrap();
    let c = ast::ECall::cast(&t, call).unwrap();
    let mut parts = Vec::new();
    c.parts_into(&mut parts);
    assert_eq!(parts.len(), n + 1);
    assert!(parts.windows(2).all(|w| w[0].0 < w[1].0), "source order");
    assert_eq!(parts, t.children(call));
    assert_eq!(c.syntax().children_rev().count(), n + 1);
    assert_eq!(c.syntax().last_child(), parts.last().copied());
}
