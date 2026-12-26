//! CST shapes per construct (milestone 2, checkpoint 4). Expected trees are written by hand
//! from the grammar chapter (`docs/spec/03-grammar.md`) and `SyntaxKind`'s docs: each line is
//! a node's kind, indented two spaces per level; tokens are not shown.

use nuni_base::FileId;
use nuni_syntax::{Event, ParseOptions, SourceText, lex, parse};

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

/// The first syntax diagnostic of an application module, with the text it spans.
fn first_error(src: &str) -> (String, String) {
    let text = SourceText::new(src.as_bytes().to_vec()).unwrap();
    let (tree, _) = parse(lex(&text, FileId(0)), FileId(0), ParseOptions::default());
    let d = tree.diagnostics.first().unwrap_or_else(|| panic!("{src:?} has an error"));
    (d.message.clone(), src[d.primary.start as usize..d.primary.end as usize].to_owned())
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
fn the_lines_of_a_do() {
    let src = "x =\n    do\n        A b 1 <- c\n        let d = 1\n        let e = 2 in f\n        g < -1\n";
    assert_eq!(
        app(src),
        "ValueDecl\n  EDo\n    DoBind\n      PCtor\n        PVar\n        PLiteral\n      EVar\n\
         \x20   DoLet\n      ValueDecl\n        ELiteral\n    ELet\n      ValueDecl\n        ELiteral\n      EVar\n\
         \x20   EBinOps\n      EVar\n      Operator\n      ENegate\n        ELiteral\n\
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

#[test]
fn contexts_stand_in_front_of_annotations() {
    // `grammar.type.context`: one constraint bare, several in parentheses.
    assert_eq!(
        app("member : Eq a => a -> List a -> Bool\nmember x xs =\n    x\n"),
        "ValueDecl\n  Annotation\n    Context\n      Constraint\n        TVar\n    TArrow\n      TVar\n      TCon\n        TVar\n      TCon\n  PVar\n  PVar\n  EVar\nEof\n"
    );
    assert_eq!(
        app("f : (Eq a, Functor (Result e)) => a\nf =\n    x\n"),
        "ValueDecl\n  Annotation\n    Context\n      Constraint\n        TVar\n      Constraint\n        TParen\n          TCon\n            TVar\n    TVar\n  EVar\nEof\n"
    );
    // In a `let` too, and a `=>` inside brackets is no context.
    assert_eq!(
        app("x =\n    let\n        y : Show a => a\n        y = z\n    in\n    y\n"),
        "ValueDecl\n  ELet\n    ValueDecl\n      Annotation\n        Context\n          Constraint\n            TVar\n        TVar\n      EVar\n    EVar\nEof\n"
    );
}

#[test]
fn a_type_variable_takes_arguments() {
    // `grammar.type.application`: `f a` where a type may be applied, never as an argument.
    assert_eq!(
        app("f : (a -> b) -> f a -> f (m b)\nf =\n    x\n"),
        "ValueDecl\n  Annotation\n    TArrow\n      TParen\n        TArrow\n          TVar\n          TVar\n      TApp\n        TVar\n      TApp\n        TParen\n          TApp\n            TVar\n  EVar\nEof\n"
    );
    assert_eq!(
        app("type T f a\n    = T (f a) a\n"),
        "CustomType\n  Variant\n    TParen\n      TApp\n        TVar\n    TVar\nEof\n"
    );
}

#[test]
fn a_broken_context_says_why() {
    let one = "a single constraint is written without parentheses: `Eq a =>`";
    assert_eq!(first_error("f : (Eq a) => a\nf = x\n"), (one.to_owned(), "(".to_owned()));
    let arrow = "expected `=>` after the constraint";
    assert_eq!(first_error("f : Eq a b => a\nf = x\n"), (arrow.to_owned(), "b".to_owned()));
    let class = "expected a class name, such as `Eq`";
    assert_eq!(first_error("f : a => a\nf = x\n"), (class.to_owned(), "a".to_owned()));
    // `=>` is punctuation, never an operator.
    let stuck = "I got stuck here: this does not continue the declaration";
    assert_eq!(first_error("x =\n    a => b\n").0, stuck);
}

#[test]
fn classes_declare_methods_with_optional_defaults() {
    // `grammar.decl.class`: a method is an annotation, its default definition aligned after it.
    let src = "class Eq a => Ord a where\n    compare : a -> a -> Order\n\n    lt : a -> a -> Bool\n    lt x y =\n        x\n";
    assert_eq!(
        app(src),
        "ClassDecl\n  Context\n    Constraint\n      TVar\n  Annotation\n    TArrow\n      TVar\n      TVar\n      TCon\n\
         \x20 ValueDecl\n    Annotation\n      TArrow\n        TVar\n        TVar\n        TCon\n    PVar\n    PVar\n    EVar\n\
         Eof\n"
    );
    // Without methods, `where` is left out; several superclasses take parentheses.
    assert_eq!(
        app("class (Eq a, Show a) => Key a\n"),
        "ClassDecl\n  Context\n    Constraint\n      TVar\n    Constraint\n      TVar\nEof\n"
    );
}

#[test]
fn instances_define_methods_for_a_head() {
    // `grammar.decl.instance`: a class applied to a type, partially applied heads included.
    let src = "instance (Eq e, Eq a) => Eq (Result e a) where\n    eq x y =\n        x\n";
    assert_eq!(
        app(src),
        "InstanceDecl\n  Context\n    Constraint\n      TVar\n    Constraint\n      TVar\n  Constraint\n    TParen\n      TCon\n        TVar\n        TVar\n\
         \x20 ValueDecl\n    PVar\n    PVar\n    EVar\n\
         Eof\n"
    );
    assert_eq!(
        app("instance Functor (Result e) where\n    map f r = r\n\n\ninstance Show Int\n"),
        "InstanceDecl\n  Constraint\n    TParen\n      TCon\n        TVar\n  ValueDecl\n    PVar\n    PVar\n    EVar\n\
         InstanceDecl\n  Constraint\n    TCon\n\
         Eof\n"
    );
}

#[test]
fn a_broken_class_or_instance_says_why() {
    let error = |src: &str| first_error(src).0;
    assert_eq!(
        error("class Ord a where\nx = 1\n"),
        "expected a method after `where`; a class without methods leaves out `where`"
    );
    assert_eq!(
        error("instance Show Int where\n\n\nx = 1\n"),
        "expected a definition after `where`; an instance that defines nothing leaves out `where`"
    );
    assert_eq!(
        first_error("class Ord a where\n    lt x y = x\n"),
        (
            "a class method starts with its type annotation; a default definition follows it"
                .to_owned(),
            "lt".to_owned()
        )
    );
    assert_eq!(
        first_error("instance Eq Int where\n    eq : Int -> Int -> Bool\n    eq x y = x\n"),
        (
            "an instance method has no type annotation: its type comes from the class".to_owned(),
            "eq".to_owned()
        )
    );
    assert_eq!(error("class a where\n"), "expected a class name, such as `Eq`");
    assert_eq!(error("class Eq where\n"), "expected the class's type variable, such as `a`");
    assert_eq!(
        error("class Eq a where\n    Foo\n"),
        "expected a method: its type annotation, such as `eq : a -> a -> Bool`"
    );
    // A method's lines continue the block's: one left of the first method ends the class.
    assert_eq!(
        error("class Eq a where\n    eq : a -> a -> Bool\n  ne : a -> a -> Bool\n"),
        "I got stuck here: this does not continue the declaration"
    );
}

#[test]
fn a_deriving_clause_ends_a_custom_type() {
    // `grammar.decl.deriving`: it continues the declaration, on its own line or not.
    let tree = "CustomType\n  Variant\n  Variant\n    TVar\n  Deriving\nEof\n";
    assert_eq!(app("type T a\n    = A\n    | B a\n    deriving (Eq, Basics.Ord, Show)\n"), tree);
    assert_eq!(app("type T a = A | B a deriving (Eq)\n"), tree);
    let error = |src: &str| first_error(src).0;
    assert_eq!(
        error("type T = A deriving Eq\n"),
        "expected `(` and the derived classes: `deriving (Ord)`"
    );
    assert_eq!(error("type T = A deriving ()\n"), "expected a class name, such as `Eq`");
    assert_eq!(
        error("type T = A deriving (Eq Ord)\n"),
        "expected `)` to close the derived classes"
    );
    // At column 1 it is no part of the type.
    assert_eq!(error("type T = A\nderiving (Eq)\n"), "`deriving` belongs to the `type` before it: indent it");
}
