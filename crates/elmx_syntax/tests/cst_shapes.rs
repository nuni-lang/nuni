//! CST shapes per construct (milestone 2, checkpoint 4). Expected trees are written by hand
//! from the grammar chapter (`docs/spec/03-grammar.md`) and `SyntaxKind`'s docs: each line is
//! a node's kind, indented two spaces per level; tokens are not shown.

use elmx_base::FileId;
use elmx_syntax::{Event, ParseOptions, SourceText, lex, parse};

fn shape(src: &str, opts: ParseOptions) -> String {
    let text = SourceText::new(src.as_bytes().to_vec()).unwrap();
    let (tree, _) = parse(lex(&text, FileId(0)), FileId(0), opts);
    assert!(tree.diagnostics.is_empty(), "{src:?}: {:?}", tree.diagnostics);
    // Every node but the root, indented by its depth below the root.
    let (mut out, mut depth) = (String::new(), 0usize);
    for event in tree.walk() {
        match event {
            Event::Enter(id) => {
                if depth > 0 {
                    out.push_str(&format!("{}{:?}\n", "  ".repeat(depth - 1), tree.node(id).kind));
                }
                depth += 1;
            }
            Event::Exit(_) => depth -= 1,
            Event::Token(_) => {}
        }
    }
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

#[test]
fn operator_chains_are_flat_and_applications_take_negated_arguments() {
    let src = "x =\n    f a -b + g (-c) .d * r.e.f\n";
    assert_eq!(
        app(src),
        "ValueDecl\n  EBinOps\n    ECall\n      EVar\n      EVar\n      ENegate\n        EVar\n    Operator\n    ECall\n      EVar\n      EParen\n        ENegate\n          EVar\n      EAccessor\n    Operator\n    EAccess\n      EAccess\n        EVar\n\
         Eof\n"
    );
}

#[test]
fn records_tuples_lists_and_operator_references() {
    let src = "x =\n    ( { a = 1 }, { r | b = [ 1, 2 ] }, (+), () )\n";
    assert_eq!(
        app(src),
        "ValueDecl\n  ETuple\n    ERecord\n      EField\n        ELiteral\n    ERecordUpdate\n      EField\n        EList\n          ELiteral\n          ELiteral\n    EOperatorRef\n    EUnit\n\
         Eof\n"
    );
}

#[test]
fn if_case_and_let_blocks() {
    let src = "x =\n    let\n        a = 1\n        ( b, c ) = t\n    in\n    case a of\n        0 -> if b then 1 else if c then 2 else 3\n        _ -> \\y -> y\n";
    assert_eq!(
        app(src),
        "ValueDecl\n  ELet\n    ValueDecl\n      ELiteral\n    LetDestructure\n      PTuple\n        PVar\n        PVar\n      EVar\n\
         \x20   ECase\n      EVar\n      CaseBranch\n        PLiteral\n        EIf\n          EVar\n          ELiteral\n          EVar\n          ELiteral\n          ELiteral\n\
         \x20     CaseBranch\n        PAnything\n        ELambda\n          PVar\n          EVar\n\
         Eof\n"
    );
}

#[test]
fn a_negated_argument_is_decided_by_position() {
    // regress: 649ffa6
    // `\r` does not move Elm's position: `f -\r1` passes `-1`, `f\r-1` subtracts.
    assert_eq!(
        app("x =\n    f -\r1\n"),
        "ValueDecl\n  ECall\n    EVar\n    ENegate\n      ELiteral\nEof\n"
    );
    assert_eq!(
        app("x =\n    f\r-1\n"),
        "ValueDecl\n  EBinOps\n    EVar\n    Operator\n    ELiteral\nEof\n"
    );
}

#[test]
fn access_needs_byte_adjacency() {
    // A `\r` between the record and the `.` makes `.a` an accessor argument (Elm: `r\r.a` is a
    // call; the oracle rejects it in Types, which conformance cannot reach yet).
    assert_eq!(app("x =\n    r\r.a\n"), "ValueDecl\n  ECall\n    EVar\n    EAccessor\nEof\n");
    assert_eq!(app("x =\n    r.a\n"), "ValueDecl\n  EAccess\n    EVar\nEof\n");
    assert_eq!(app("x =\n    (+).a\n"), "ValueDecl\n  EAccess\n    EOperatorRef\nEof\n");
}
