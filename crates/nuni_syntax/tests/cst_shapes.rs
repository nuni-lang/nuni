//! CST shapes per construct (milestone 2, checkpoint 4). Expected trees are written by hand
//! from the grammar chapter (`docs/spec/03-grammar.md`) and `SyntaxKind`'s docs: each line is
//! a node's kind, indented two spaces per level; tokens are not shown.

use nuni_base::FileId;
use nuni_syntax::{NodeId, ParseOptions, SourceText, SyntaxTree, lex, parse};

fn shape(src: &str, opts: ParseOptions) -> String {
    let text = SourceText::new(src.as_bytes().to_vec()).unwrap();
    let (tree, _) = parse(lex(&text, FileId(0)), FileId(0), opts);
    assert!(tree.diagnostics.is_empty(), "{src:?}: {:?}", tree.diagnostics);
    fn go(t: &SyntaxTree, id: NodeId, depth: usize, out: &mut String) {
        if depth > 0 {
            out.push_str(&format!("{}{:?}\n", "  ".repeat(depth - 1), t.node(id).kind));
        }
        for c in t.children(id) {
            go(t, c, depth + 1, out);
        }
    }
    let mut out = String::new();
    go(&tree, tree.root(), 0, &mut out);
    out
}

fn app(src: &str) -> String {
    shape(src, ParseOptions::default())
}

#[test]
fn header_imports_and_module_doc() {
    let src = "module A.B exposing (x, T(..), U)\n\n{-| docs -}\n\nimport C.D as E exposing (..)\nimport F\n\n\nx =\n    1\n";
    assert_eq!(
        app(src),
        "ModuleHeader\n  ModuleName\n  Exposing\n    ExposedName\n    ExposedName\n    ExposedName\n\
         Import\n  ModuleName\n  ImportAlias\n  Exposing\n    ExposeAll\n\
         Import\n  ModuleName\n\
         ValueDecl\n  ELiteral\n\
         Eof\n"
    );
}

#[test]
fn port_and_effect_headers() {
    let port = "port module M exposing (..)\n\n\nport p : Int -> Cmd msg\n";
    assert_eq!(
        app(port),
        "ModuleHeader\n  ModuleName\n  Exposing\n    ExposeAll\n\
         PortDecl\n  TArrow\n    TCon\n    TCon\n      TVar\n\
         Eof\n"
    );
    let effect =
        "effect module M where { command = C, subscription = S } exposing (..)\n\n\nx =\n    1\n";
    let kernel = ParseOptions { kernel: true, package: true };
    assert_eq!(
        shape(effect, kernel),
        "ModuleHeader\n  ModuleName\n  EffectManager\n    ManagerField\n    ManagerField\n  Exposing\n    ExposeAll\n\
         ValueDecl\n  ELiteral\n\
         Eof\n"
    );
}

#[test]
fn type_declarations() {
    let src = "type alias R a =\n    { a | f : Int, g : ( Int, () ) }\n\n\ntype T a\n    = A\n    | B a (List a)\n";
    assert_eq!(
        app(src),
        "TypeAlias\n  TRecord\n    TField\n      TCon\n    TField\n      TTuple\n        TCon\n        TUnit\n\
         CustomType\n  Variant\n  Variant\n    TVar\n    TParen\n      TCon\n        TVar\n\
         Eof\n"
    );
}

#[test]
fn annotated_definition_with_patterns() {
    let src = "f : a -> b -> a\nf (x :: xs as all) _ ( ) { p } (Just 1) =\n    x\n";
    assert_eq!(
        app(src),
        "ValueDecl\n  Annotation\n    TArrow\n      TVar\n      TVar\n      TVar\n\
         \x20 PParen\n    PAs\n      PCons\n        PVar\n        PVar\n\
         \x20 PAnything\n  PUnit\n  PRecord\n  PParen\n    PCtor\n      PLiteral\n\
         \x20 EVar\n\
         Eof\n"
    );
}

#[test]
fn infix_declarations_in_kernel_packages() {
    let src = "module M exposing ((+++))\n\n\ninfix left 6 (+++) = plus\n\n\nplus a b =\n    a\n";
    let kernel = ParseOptions { kernel: true, package: true };
    assert_eq!(
        shape(src, kernel),
        "ModuleHeader\n  ModuleName\n  Exposing\n    ExposedOperator\nInfixDecl\nValueDecl\n  PVar\n  PVar\n  EVar\nEof\n"
    );
}
