//! The typed views (`ast`): kinds are checked, children come in source order without indexed
//! access, every named item of every construct has an accessor, and on recovered trees the
//! accessors answer by the shape table's binding rule.

use elmx_base::FileId;
use elmx_syntax::ast;
use elmx_syntax::shape::{Elem, elements_rev};
use elmx_syntax::{NodeId, ParseOptions, SourceText, SyntaxKind, SyntaxTree, lex, parse};

fn parsed(src: &str, opts: ParseOptions) -> SyntaxTree {
    let text = SourceText::new(src.as_bytes().to_vec()).unwrap();
    parse(lex(&text, FileId(0)), FileId(0), opts).0
}

fn tree(src: &str) -> SyntaxTree {
    parsed(src, ParseOptions::default())
}

fn kinds(t: &SyntaxTree, ids: &[NodeId]) -> Vec<SyntaxKind> {
    ids.iter().map(|&i| t.node(i).kind).collect()
}

#[test]
fn a_definition_exposes_its_annotation_parameters_and_body() {
    let t = tree("f : a -> a\nf x _ =\n    x\n");
    let d = ast::ValueDecl::cast(&t, find(&t, SyntaxKind::ValueDecl)).unwrap();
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
fn a_definition_is_named_on_its_definition_line() {
    let name_at = |src: &str| {
        let t = tree(src);
        let d = ast::ValueDecl::cast(&t, find(&t, SyntaxKind::ValueDecl)).unwrap();
        let at = |k: Option<u32>| t.tokens.start[k.unwrap() as usize];
        (at(d.name_token()), at(d.name()), at(d.binder()))
    };
    // The top level names a definition on its definition line, a `let` on its annotation.
    assert_eq!(name_at("f : a -> a\nf x =\n    x\n"), (11, 11, 0));
    assert_eq!(name_at("f x =\n    x\n"), (0, 0, 0));
}

#[test]
fn a_definition_without_a_body_has_none() {
    let t = tree("f x =\n");
    let d = ast::ValueDecl::cast(&t, find(&t, SyntaxKind::ValueDecl)).unwrap();
    // Recovery puts a `Missing` where the body belongs: it is the body, not a parameter.
    assert_eq!(d.body().map(|b| t.node(b).kind), Some(SyntaxKind::Missing));
}

#[test]
fn children_come_in_source_order_on_a_long_application() {
    let n = 100_000;
    let src = format!("x =\n    f{}\n", " a".repeat(n));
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
    // The oracle: the raw element walk, independent of the accessor's binding.
    let mut children: Vec<NodeId> = elements_rev(&t, call)
        .filter_map(|e| match e {
            Elem::Node(id) => Some(id),
            Elem::Token(_) => None,
        })
        .collect();
    children.reverse();
    assert_eq!(parts, children, "every child, in order");
}

/// Which top-level items are flagged as broken (plan M5, recovery): by kind, in order.
fn flagged(src: &str) -> Vec<(SyntaxKind, bool)> {
    let t = tree(src);
    let mut items: Vec<_> = ast::Module::of(&t).items_rev().collect();
    items.reverse();
    items
        .into_iter()
        .map(|c| (t.node(c).kind, t.node(c).errored()))
        .filter(|(k, _)| *k != SyntaxKind::Eof)
        .collect()
}

#[test]
fn an_item_with_a_syntax_error_is_flagged_and_its_neighbours_are_not() {
    use SyntaxKind::*;
    // A parser error (an operator with no right operand, reported at the next item's first
    // token), a lexer error (`4x`), and leftovers wrapped in an `Error` node.
    let src = "module M exposing (..)\n\n\na =\n    1 +\n\n\nb =\n    2\n\n\nc =\n    4x\n\n\nd =\n    3 ) 4\n\n\ne =\n    5\n";
    assert_eq!(
        flagged(src),
        [
            (ModuleHeader, false),
            (ValueDecl, true),
            (ValueDecl, false),
            (ValueDecl, true),
            (ValueDecl, true),
            (Error, true),
            (ValueDecl, false),
        ]
    );
    assert!(tree(src).analyzable());
    // An indented first token: its leftovers are flagged too (regress: M5-CP2-R1-N4).
    assert_eq!(flagged("  x\n\n\ny =\n    1\n"), [(Error, true), (ValueDecl, false)]);
    // A broken import makes the module not analyzable; a broken header too.
    assert!(!tree("module M exposing (..)\n\nimport A as\n\n\nx =\n    1\n").analyzable());
    assert!(!tree("module M exposing (\n\n\nx =\n    1\n").analyzable());
    assert!(tree("module M exposing (..)\n\nimport A\n\n\nx =\n    1\n").analyzable());
}

// ---- every named item, per construct (plan E4, Accessors) ----

/// The first node of `kind`, by index (in postorder: the first one finished).
fn find(t: &SyntaxTree, kind: SyntaxKind) -> NodeId {
    (0..t.nodes.len())
        .map(|i| NodeId(i as u32))
        .find(|&i| t.node(i).kind == kind)
        .unwrap_or_else(|| panic!("no {kind:?}"))
}

fn text<'s>(src: &'s str, t: &SyntaxTree, tok: Option<u32>) -> &'s str {
    let (s, e) = t.tokens.range(tok.expect("a token"));
    &src[s as usize..e as usize]
}

fn texts<'s>(src: &'s str, t: &SyntaxTree, toks: &[u32]) -> Vec<&'s str> {
    toks.iter().map(|&k| text(src, t, Some(k))).collect()
}

fn kind_of(t: &SyntaxTree, id: Option<NodeId>) -> SyntaxKind {
    t.node(id.expect("a node")).kind
}

#[test]
fn a_header_and_imports_expose_every_item() {
    use SyntaxKind::*;
    let src = "port module M.N exposing (a, B(..), (+))\n\n{-| doc -}\n\nimport A.B as C exposing (..)\nimport D\n\n\nx = 1\n";
    let t = tree(src);
    let h = ast::ModuleHeader::cast(&t, find(&t, ModuleHeader)).unwrap();
    assert_eq!(text(src, &t, h.name().unwrap().name()), "M.N");
    assert!(h.manager().is_none());
    assert_eq!(text(src, &t, h.doc()), "{-| doc -}");
    let mut items = Vec::new();
    h.exposing().unwrap().items_into(&mut items);
    assert_eq!(kinds(&t, &items), [ExposedName, ExposedName, ExposedOperator]);
    let a = ast::ExposedName::cast(&t, items[0]).unwrap();
    let b = ast::ExposedName::cast(&t, items[1]).unwrap();
    assert_eq!((text(src, &t, a.name()), a.all()), ("a", None));
    assert_eq!((text(src, &t, b.name()), text(src, &t, b.all())), ("B", "("));
    let mut ops = Vec::new();
    ast::ExposedOperator::cast(&t, items[2]).unwrap().ops_into(&mut ops);
    assert_eq!(texts(src, &t, &ops), ["+"]);
    let mut imports: Vec<_> =
        ast::Module::of(&t).items_rev().filter_map(|c| ast::Import::cast(&t, c)).collect();
    imports.reverse();
    let (ab, d) = (imports[0], imports[1]);
    assert_eq!(text(src, &t, ab.name().unwrap().name()), "A.B");
    assert_eq!(text(src, &t, ab.alias().unwrap().name()), "C");
    assert!(ab.exposing().unwrap().exposes_all());
    assert_eq!(text(src, &t, d.name().unwrap().name()), "D");
    assert!(d.alias().is_none() && d.exposing().is_none());
}

#[test]
fn an_effect_manager_and_an_infix_declaration_expose_every_item() {
    let kernel = ParseOptions { kernel: true, package: true };
    let src =
        "effect module M where { command = MyCmd } exposing (..)\n\ninfix left  6 (+) = add\n";
    let t = parsed(src, kernel);
    let h = ast::ModuleHeader::cast(&t, find(&t, SyntaxKind::ModuleHeader)).unwrap();
    let mut fields = Vec::new();
    h.manager().unwrap().fields_into(&mut fields);
    let f = ast::ManagerField::cast(&t, fields[0]).unwrap();
    assert_eq!((text(src, &t, f.name()), text(src, &t, f.tipe())), ("command", "MyCmd"));
    let i = ast::InfixDecl::cast(&t, find(&t, SyntaxKind::InfixDecl)).unwrap();
    assert_eq!(text(src, &t, i.associativity()), "left");
    assert_eq!(text(src, &t, i.precedence()), "6");
    let mut ops = Vec::new();
    i.ops_into(&mut ops);
    assert_eq!(texts(src, &t, &ops), ["+"]);
    assert_eq!(text(src, &t, i.function()), "add");
}

#[test]
fn declarations_expose_every_item() {
    use SyntaxKind::*;
    let src = "module M exposing (..)\n\n{-| m -}\n\n\n{-| d -}\nf : Int\nf x _ =\n    x\n\n\ntype alias A a =\n    List a\n\n\ntype T a b\n    = C a\n    | D\n\n\nport p : Int\n";
    let t = tree(src);
    let v = ast::ValueDecl::cast(&t, find(&t, ValueDecl)).unwrap();
    assert_eq!(text(src, &t, v.doc()), "{-| d -}");
    let ann = v.annotation().unwrap();
    assert_eq!((text(src, &t, ann.name()), kind_of(&t, ann.tipe())), ("f", TCon));
    let mut ps = Vec::new();
    v.params_into(&mut ps);
    assert_eq!(kinds(&t, &ps), [PVar, PAnything]);
    assert_eq!(kind_of(&t, v.body()), EVar);
    let a = ast::TypeAlias::cast(&t, find(&t, TypeAlias)).unwrap();
    let mut vars = Vec::new();
    a.vars_into(&mut vars);
    assert_eq!((text(src, &t, a.name()), texts(src, &t, &vars)), ("A", vec!["a"]));
    assert!(a.doc().is_none());
    let con = ast::TCon::cast(&t, a.tipe().unwrap()).unwrap();
    let mut args = Vec::new();
    con.args_into(&mut args);
    assert_eq!((text(src, &t, con.name()), kinds(&t, &args)), ("List", vec![TVar]));
    assert!(con.has_args());
    let c = ast::CustomType::cast(&t, find(&t, CustomType)).unwrap();
    c.vars_into(&mut vars);
    assert_eq!((text(src, &t, c.name()), texts(src, &t, &vars)), ("T", vec!["a", "b"]));
    let mut variants = Vec::new();
    c.variants_into(&mut variants);
    let (vc, vd) = (
        ast::Variant::cast(&t, variants[0]).unwrap(),
        ast::Variant::cast(&t, variants[1]).unwrap(),
    );
    vc.args_into(&mut args);
    assert_eq!((text(src, &t, vc.name()), kinds(&t, &args)), ("C", vec![TVar]));
    vd.args_into(&mut args);
    assert_eq!((text(src, &t, vd.name()), args.len()), ("D", 0));
    let p = ast::PortDecl::cast(&t, find(&t, PortDecl)).unwrap();
    assert_eq!((text(src, &t, p.name()), kind_of(&t, p.tipe())), ("p", TCon));
}

#[test]
fn patterns_expose_every_item() {
    use SyntaxKind::*;
    let src = "f (A.B x 1) ( y, _ ) [ z ] (h :: t as l) { r, s } () =\n    0\n";
    let t = tree(src);
    let ctor = ast::PCtor::cast(&t, find(&t, PCtor)).unwrap();
    let mut out = Vec::new();
    ctor.args_into(&mut out);
    assert_eq!((text(src, &t, ctor.name()), kinds(&t, &out)), ("A.B", vec![PVar, PLiteral]));
    assert_eq!(text(src, &t, ast::PVar::cast(&t, out[0]).unwrap().name()), "x");
    assert_eq!(text(src, &t, ast::PLiteral::cast(&t, out[1]).unwrap().literal()), "1");
    ast::PTuple::cast(&t, find(&t, PTuple)).unwrap().parts_into(&mut out);
    assert_eq!(kinds(&t, &out), [PVar, PAnything]);
    ast::PList::cast(&t, find(&t, PList)).unwrap().items_into(&mut out);
    assert_eq!(kinds(&t, &out), [PVar]);
    let pas = ast::PAs::cast(&t, find(&t, PAs)).unwrap();
    assert_eq!((kind_of(&t, pas.inner()), text(src, &t, pas.name())), (PCons, "l"));
    ast::PCons::cast(&t, find(&t, PCons)).unwrap().parts_into(&mut out);
    assert_eq!(kinds(&t, &out), [PVar, PVar]);
    let paren = (0..t.nodes.len()).map(|i| NodeId(i as u32)).filter(|&i| t.node(i).kind == PParen);
    let inners: Vec<_> =
        paren.map(|p| kind_of(&t, ast::PParen::cast(&t, p).unwrap().inner())).collect();
    assert_eq!(inners, [PCtor, PAs]);
    let mut fields = Vec::new();
    ast::PRecord::cast(&t, find(&t, PRecord)).unwrap().fields_into(&mut fields);
    assert_eq!(texts(src, &t, &fields), ["r", "s"]);
    assert!(ast::PUnit::cast(&t, find(&t, PUnit)).is_some());
}

#[test]
fn expressions_expose_every_item() {
    use SyntaxKind::*;
    let one = |body: &str| {
        let src = format!("x =\n    {body}\n");
        (tree(&src), src)
    };
    let mut out = Vec::new();

    let (t, _) = one("\\a b -> a");
    let l = ast::ELambda::cast(&t, find(&t, ELambda)).unwrap();
    l.params_into(&mut out);
    assert_eq!((kinds(&t, &out), kind_of(&t, l.body())), (vec![PVar, PVar], EVar));

    let (t, src) = one("f -x (g).h .k");
    let call = ast::ECall::cast(&t, find(&t, ECall)).unwrap();
    call.args_into(&mut out);
    assert_eq!(kinds(&t, &out), [ENegate, EAccess, EAccessor]);
    assert_eq!(text(&src, &t, ast::EVar::cast(&t, call.callee().unwrap()).unwrap().name()), "f");
    assert_eq!(kind_of(&t, ast::ENegate::cast(&t, out[0]).unwrap().inner()), EVar);
    let access = ast::EAccess::cast(&t, out[1]).unwrap();
    assert_eq!((kind_of(&t, access.record()), text(&src, &t, access.field())), (EParen, "h"));
    assert_eq!(kind_of(&t, ast::EParen::cast(&t, access.record().unwrap()).unwrap().inner()), EVar);
    assert_eq!(text(&src, &t, ast::EAccessor::cast(&t, out[2]).unwrap().field()), "k");

    let (t, src) = one("[ 1, 2 ]");
    ast::EList::cast(&t, find(&t, EList)).unwrap().items_into(&mut out);
    assert_eq!(text(&src, &t, ast::ELiteral::cast(&t, out[1]).unwrap().literal()), "2");

    let (t, _) = one("( u, v )");
    ast::ETuple::cast(&t, find(&t, ETuple)).unwrap().parts_into(&mut out);
    assert_eq!(kinds(&t, &out), [EVar, EVar]);

    let (t, src) = one("{ w | p = 1 }");
    let u = ast::ERecordUpdate::cast(&t, find(&t, ERecordUpdate)).unwrap();
    u.fields_into(&mut out);
    let f = ast::EField::cast(&t, out[0]).unwrap();
    assert_eq!(text(&src, &t, u.record()), "w");
    assert_eq!((text(&src, &t, f.name()), kind_of(&t, f.value())), ("p", ELiteral));

    let (t, _) = one("{ q = 2, r = 3 }");
    ast::ERecord::cast(&t, find(&t, ERecord)).unwrap().fields_into(&mut out);
    assert_eq!(kinds(&t, &out), [EField, EField]);

    let (t, src) = one("(+)");
    let mut ops = Vec::new();
    ast::EOperatorRef::cast(&t, find(&t, EOperatorRef)).unwrap().ops_into(&mut ops);
    assert_eq!(texts(&src, &t, &ops), ["+"]);

    let (t, _) = one("if c then 1 else if d then 2 else 3");
    let i = ast::EIf::cast(&t, find(&t, EIf)).unwrap();
    i.conditions_into(&mut out);
    assert_eq!(kinds(&t, &out), [EVar, EVar]);
    i.thens_into(&mut out);
    assert_eq!(kinds(&t, &out), [ELiteral, ELiteral]);
    assert_eq!(kind_of(&t, i.otherwise()), ELiteral);

    let (t, _) = one("case y of\n        Just z ->\n            z\n\n        _ ->\n            0");
    let c = ast::ECase::cast(&t, find(&t, ECase)).unwrap();
    assert_eq!(kind_of(&t, c.scrutinee()), EVar);
    c.branches_into(&mut out);
    let b = ast::CaseBranch::cast(&t, out[0]).unwrap();
    assert_eq!((out.len(), kind_of(&t, b.pattern()), kind_of(&t, b.body())), (2, PCtor, EVar));

    let (t, _) = one("let\n        m = 1\n\n        (n) = 2\n    in\n    m");
    let l = ast::LetExpr::cast(&t, find(&t, ELet)).unwrap();
    l.defs_into(&mut out);
    assert_eq!((kinds(&t, &out), kind_of(&t, l.body())), (vec![ValueDecl, LetDestructure], EVar));
    let d = ast::LetDestructure::cast(&t, out[1]).unwrap();
    assert_eq!((kind_of(&t, d.pattern()), kind_of(&t, d.body())), (PParen, ELiteral));

    let (t, src) = one("a + b * c");
    let ops_chain = ast::EBinOps::cast(&t, find(&t, EBinOps)).unwrap();
    ops_chain.operands_into(&mut out);
    assert_eq!(out.len(), 3);
    ops_chain.ops_into(&mut out);
    let mut chars = Vec::new();
    ast::Operator::cast(&t, out[1]).unwrap().ops_into(&mut chars);
    assert_eq!(texts(&src, &t, &chars), ["*"]);
}

#[test]
fn types_expose_every_item() {
    use SyntaxKind::*;
    let src = "t : a -> { r | f : Int } -> ( Int, b ) -> (List a) -> ()\nt =\n    t\n";
    let t = tree(src);
    let mut out = Vec::new();
    ast::TArrow::cast(&t, find(&t, TArrow)).unwrap().parts_into(&mut out);
    assert_eq!(kinds(&t, &out), [TVar, TRecord, TTuple, TParen, TUnit]);
    assert_eq!(text(src, &t, ast::TVar::cast(&t, out[0]).unwrap().name()), "a");
    let r = ast::TRecord::cast(&t, out[1]).unwrap();
    let mut fields = Vec::new();
    r.fields_into(&mut fields);
    let f = ast::TField::cast(&t, fields[0]).unwrap();
    assert_eq!(text(src, &t, r.extends()), "r");
    assert_eq!((text(src, &t, f.name()), kind_of(&t, f.tipe())), ("f", TCon));
    ast::TTuple::cast(&t, out[2]).unwrap().parts_into(&mut fields);
    assert_eq!(kinds(&t, &fields), [TCon, TVar]);
    assert_eq!(kind_of(&t, ast::TParen::cast(&t, out[3]).unwrap().inner()), TCon);
}

/// Recovered definitions answer by the item rule (plan E5, Errored items: the E4 fallbacks
/// went once the self-snapshot admitted every difference they made).
#[test]
fn recovered_definitions_answer_by_their_items() {
    use SyntaxKind::*;
    fn decl(t: &SyntaxTree) -> ast::ValueDecl<'_> {
        ast::ValueDecl::cast(t, find(t, SyntaxKind::ValueDecl)).unwrap()
    }
    // `[Annotation, Error]`: no body and no name of its own, so the annotation's name; the
    // same once the diagnostics are moved out, as the driver does (the tree's own flags tell
    // the accessors it is recovered).
    let src = "f : Int )\ng = 1\n";
    let mut t = tree(src);
    let mut params = Vec::new();
    for _ in 0..2 {
        assert_eq!(decl(&t).body(), None);
        decl(&t).params_into(&mut params);
        assert!(params.is_empty());
        t.diagnostics.clear();
    }
    assert_eq!(text(src, &t, decl(&t).name_token()), "f");
    assert_eq!(t.tokens.start[decl(&t).name_token().unwrap() as usize], 0);
    // The same broken annotation, then its definition: the definition's body and name.
    let src = "f : Int )\nf = 1\n";
    let t = tree(src);
    assert_eq!(kind_of(&t, decl(&t).body()), ELiteral);
    assert_eq!(t.tokens.start[decl(&t).name_token().unwrap() as usize], 10);
    // `f x` with no `=`: the parameter, and a `Missing` body.
    let t = tree("f x\n");
    let mut ps = Vec::new();
    decl(&t).params_into(&mut ps);
    assert_eq!((kinds(&t, &ps), kind_of(&t, decl(&t).body())), (vec![PVar], Missing));
    // `\x` with no `->`, and a branch with no `->`: a `Missing` body.
    let t = tree("f = \\x\n");
    let l = ast::ELambda::cast(&t, find(&t, ELambda)).unwrap();
    l.params_into(&mut ps);
    assert_eq!((kinds(&t, &ps), kind_of(&t, l.body())), (vec![PVar], Missing));
    let t = tree("f = case x of\n    A\n");
    let b = ast::CaseBranch::cast(&t, find(&t, CaseBranch)).unwrap();
    assert_eq!((kind_of(&t, b.pattern()), kind_of(&t, b.body())), (PCtor, Missing));
}

/// Where the item rule answers otherwise than CP3's child rules, inside errored items only
/// (plan E4, Amendments): the binding rule's answers, pinned.
#[test]
fn recovered_nodes_answer_by_the_binding_rule() {
    use SyntaxKind::*;
    let mut out = Vec::new();
    // `\` alone: its one `Missing` stands for the required parameter (CP3: the body).
    let t = tree("f = \\\n");
    let l = ast::ELambda::cast(&t, find(&t, ELambda)).unwrap();
    l.params_into(&mut out);
    assert_eq!((kinds(&t, &out), l.body()), (vec![Missing], None));
    // `(` alone, in a type: the inner type is the first `Missing` (CP3: the one for `)`).
    let t = tree("f : (\n");
    let p = ast::TParen::cast(&t, find(&t, TParen)).unwrap();
    let missing: Vec<_> = (0..t.nodes.len())
        .map(|i| NodeId(i as u32))
        .filter(|&i| t.node(i).kind == Missing)
        .collect();
    assert_eq!(p.inner(), missing.first().copied());
    // Parentheses left open around a lambda: each one's inner is the next one in (CP3: its
    // trailing `Missing`).
    let t = tree("f =\n    ((\\x -> x\n");
    let outer =
        (0..t.nodes.len()).map(|i| NodeId(i as u32)).rfind(|&i| t.node(i).kind == EParen).unwrap();
    let inner = ast::EParen::cast(&t, outer).unwrap().inner();
    assert_eq!(kind_of(&t, inner), EParen);
    assert_eq!(kind_of(&t, ast::EParen::cast(&t, inner.unwrap()).unwrap().inner()), ELambda);
}

/// In a module with an error elsewhere, a node too long to keep its bindings while it is
/// checked (more than 16 elements) is matched again: the same answers.
#[test]
fn a_long_node_in_a_broken_module_binds_in_full() {
    let args: String = (0..20).map(|i| format!(" a{i}")).collect();
    let src = format!("x =\n    f{args}\n\n\ny = )\n");
    let t = tree(&src);
    assert!(!t.diagnostics.is_empty());
    let call = ast::ECall::cast(&t, find(&t, SyntaxKind::ECall)).unwrap();
    let mut out = Vec::new();
    call.args_into(&mut out);
    let names: Vec<_> =
        out.iter().map(|&a| text(&src, &t, ast::EVar::cast(&t, a).unwrap().name())).collect();
    assert_eq!(names, (0..20).map(|i| format!("a{i}")).collect::<Vec<_>>());
    assert_eq!(text(&src, &t, ast::EVar::cast(&t, call.callee().unwrap()).unwrap().name()), "f");
}

#[test]
fn a_context_exposes_its_constraints() {
    let src = "f : (Eq a, Functor.Functor (Result e)) => f a b -> a\nf = x\n";
    let t = tree(src);
    let ann = ast::Annotation::cast(&t, find(&t, SyntaxKind::Annotation)).unwrap();
    let mut cs = Vec::new();
    ann.context().unwrap().constraints_into(&mut cs);
    let constraints: Vec<_> = cs.iter().map(|&c| ast::Constraint::cast(&t, c).unwrap()).collect();
    let classes: Vec<_> = constraints.iter().map(|c| text(src, &t, c.class())).collect();
    assert_eq!(classes, ["Eq", "Functor.Functor"]);
    assert_eq!(kind_of(&t, constraints[1].arg()), SyntaxKind::TParen);
    assert_eq!(kind_of(&t, ann.tipe()), SyntaxKind::TArrow);
    let app = ast::TApp::cast(&t, find(&t, SyntaxKind::TApp)).unwrap();
    let mut args = Vec::new();
    app.args_into(&mut args);
    assert_eq!((text(src, &t, app.head()), kinds(&t, &args)), ("f", vec![SyntaxKind::TVar; 2]));
}

#[test]
fn classes_and_instances_expose_every_item() {
    let src = "{-| d -}\nclass Eq a => Ord a where\n    compare : a -> a -> Order\n    lt : a -> a -> Bool\n    lt x y = x\n\n\ninstance Eq a => Ord (List a) where\n    compare x y = x\n";
    let t = tree(src);
    let class = ast::ClassDecl::cast(&t, find(&t, SyntaxKind::ClassDecl)).unwrap();
    assert_eq!(text(src, &t, class.doc()), "{-| d -}");
    assert_eq!((text(src, &t, class.name()), text(src, &t, class.var())), ("Ord", "a"));
    assert!(class.context().is_some());
    let mut methods = Vec::new();
    class.methods_into(&mut methods);
    assert_eq!(kinds(&t, &methods), [SyntaxKind::Annotation, SyntaxKind::ValueDecl]);
    let instance = ast::InstanceDecl::cast(&t, find(&t, SyntaxKind::InstanceDecl)).unwrap();
    let head = instance.head().unwrap();
    assert_eq!((text(src, &t, head.class()), kind_of(&t, head.arg())), ("Ord", SyntaxKind::TParen));
    assert!(instance.context().is_some() && instance.doc().is_none());
    instance.methods_into(&mut methods);
    assert_eq!(kinds(&t, &methods), [SyntaxKind::ValueDecl]);
}

#[test]
fn a_deriving_clause_exposes_its_classes() {
    let src = "type T = A deriving (Eq, Basics.Show)\n";
    let t = tree(src);
    let union = ast::CustomType::cast(&t, find(&t, SyntaxKind::CustomType)).unwrap();
    let mut classes = Vec::new();
    union.deriving().unwrap().classes_into(&mut classes);
    assert_eq!(texts(src, &t, &classes), ["Eq", "Basics.Show"]);
}
