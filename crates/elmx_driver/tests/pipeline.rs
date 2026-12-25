//! Inference through the whole module pipeline: each source goes through
//! [`Session::analyze`], the way `check` analyzes a module. Expected values come from Elm
//! 0.19.1's `compiler/src/Type/Unify.hs` (`unifyFlexSuper`, `combineRigidSupers`,
//! `atomMatchesSuper`), not from this crate.

use elmx_base::{DiagKind, Diagnostic, Phase, codes};
use elmx_driver::{Session, SessionOutput};
use elmx_ir::{GlobalRef, ItemKind, ItemRef, Visibility};

/// `src` analyzed through Main as module `module` (its header's name) of an application with
/// no dependencies: the output without its syntax diagnostics, and those.
fn analyze_src(src: &str, module: &str) -> (SessionOutput, Vec<Diagnostic>) {
    let session = Session::empty();
    let mut out = session.analyze(src.as_bytes().to_vec(), session.root(), Phase::Main);
    assert_eq!(out.name, module, "the module is named by its header");
    let syntax;
    (syntax, out.diagnostics) = out.diagnostics.into_iter().partition(|d| d.phase == Phase::Syntax);
    (out, syntax)
}

/// The typed IR of a module the session analyzed.
fn typed(out: &SessionOutput) -> &elmx_ir::TypedIr {
    out.typed.as_ref().expect("the module was analyzed")
}

#[test]
fn a_broken_item_is_bound_to_poison_and_adds_nothing() {
    // S3 (plan M5). Each broken item (a syntax error inside it) keeps its names; their
    // uses elsewhere add no diagnostic (plan M5, recovery).
    let src = "module M exposing (..)\n\n\ntype T\n    = A Int\n    | (\n\n\ntype alias R =\n    { f : \n\n\nb =\n    1 +\n\n\nb =\n    2\n\n\nuseCtor =\n    A 1 2 3\n\n\nuseType : T -> R\nuseType t =\n    t\n\n\nc =\n    1 +\n\n\nuseDef =\n    c \"s\" b\n\n\nreal =\n    nope\n";
    let (out, syntax) = analyze_src(src, "M");
    assert_eq!(syntax.len(), 4, "{syntax:?}");
    let found: Vec<_> = out.diagnostics.iter().map(|d| (d.code, d.phase)).collect();
    // Only `real`'s unknown name: no arity, clash, type or alias error from the broken
    // items or their uses.
    assert_eq!(found, [(codes::UNBOUND_VARIABLE, Phase::Names)], "{:?}", out.diagnostics);
}

#[test]
fn a_broken_port_declared_first_does_not_clash_with_a_clean_one() {
    // A port is a value like a definition: broken (its type does not parse), it leaves the
    // name to the clean port `p` after it, with no clash (cleanup M5: the rule had judged a
    // first owner broken only when it was a definition; definitions claim before ports).
    let src = "port module M exposing (..)\n\n\nport p : Int -> (\n\n\nport p : Int -> Int\n";
    let (out, syntax) = analyze_src(src, "M");
    assert!(!syntax.is_empty());
    let clashes: Vec<_> = out.diagnostics.iter().filter(|d| d.code == codes::NAME_CLASH).collect();
    assert!(clashes.is_empty(), "{clashes:?}");
}

#[test]
fn expression_literals_decode_as_patterns_spelled_alike_do() {
    // B1 plan, Literal pool: each `case` branch returns its pattern's spelling; an expression
    // literal's pool entry is the decoding of the pattern pool's text.
    use elmx_ir::{ExprKind, Literal, PatKind, PatLit};

    let spellings = [
        r#""\u{1F600}""#,
        r#""\u{D83D}\u{DE00}""#,
        r#""\u{D800}""#,
        r#""\u{FFFF}""#,
        r#""it's\t\"\\""#,
        r"'\''",
        r"'\u{00E9}'",
        "'\"'",
    ];
    let mut src = String::from("module Main exposing (..)\n\n\n");
    for (i, s) in spellings.iter().enumerate() {
        let branches = format!("        {s} ->\n            {s}\n\n        _ ->\n            {s}");
        src += &format!("f{i} s =\n    case s of\n{branches}\n\n\n");
    }
    src += "n =\n    [ 0x10, 9223372036854775808 ]\n\n\nx =\n    1.5e3\n";
    let (out, syntax) = analyze_src(&src, "Main");
    assert!(syntax.is_empty() && out.diagnostics.is_empty(), "{syntax:?} {:?}", out.diagnostics);
    let hir = &typed(&out).hir;

    let mut alike = 0;
    for kind in hir.exprs.iter() {
        let ExprKind::Case { branches, .. } = *kind else { continue };
        let (p, e) = hir.pairs(branches).next().expect("a first branch");
        let (id, lit) = match (hir.pats[p], hir.exprs[e]) {
            (PatKind::Literal(PatLit::Str(id)), ExprKind::Literal(Literal::String(lit))) => {
                (id, lit)
            }
            (PatKind::Literal(PatLit::Char(id)), ExprKind::Literal(Literal::Char(lit))) => {
                (id, lit)
            }
            other => panic!("a literal branch: {other:?}"),
        };
        let mut decoded = Vec::new();
        elmx_ir::literal::decode(hir.pat_texts.get(id), &mut decoded);
        assert_eq!(decoded, hir.lit_texts.get(lit), "{}", spellings[alike]);
        alike += 1;
    }
    assert_eq!(alike, spellings.len());

    let (mut ints, mut floats) = (Vec::new(), Vec::new());
    for kind in hir.exprs.iter() {
        match *kind {
            ExprKind::Literal(Literal::Int(id)) => ints.push(hir.lit_ints[id]),
            ExprKind::Literal(Literal::Float(id)) => floats.push(hir.lit_texts.get(id)),
            _ => {}
        }
    }
    assert_eq!(ints, [16, i64::MIN]);
    assert_eq!(floats, [b"1.5e3"]);
}

/// The Patterns diagnostics of `body` (declarations after a header and a union `T`),
/// as (code, line, message).
fn patterns(body: &str) -> Vec<(elmx_base::DiagCode, usize, String)> {
    let src =
        format!("module M exposing (..)\n\n\ntype T\n    = A\n    | B ()\n    | C\n\n\n{body}");
    let (out, syntax) = analyze_src(&src, "M");
    assert!(syntax.is_empty(), "{syntax:?}");
    let other: Vec<_> = out.diagnostics.iter().filter(|d| d.phase != Phase::Patterns).collect();
    assert!(other.is_empty(), "{other:?}");
    let line = |at: u32| src[..at as usize].matches('\n').count() + 1;
    out.diagnostics.iter().map(|d| (d.code, line(d.primary.start), d.message.clone())).collect()
}

#[test]
fn a_case_reports_its_missing_constructors_or_its_first_redundant_branch() {
    let missing = patterns("f t =\n    case t of\n        B _ ->\n            ()\n");
    assert_eq!(missing.len(), 1, "{missing:?}");
    assert_eq!(missing[0].0, codes::MISSING_PATTERNS);
    assert!(missing[0].2.ends_with("`A`, `C`"), "{missing:?}");
    let redundant = patterns(
        "f t =\n    case t of\n        A ->\n            ()\n\n        _ ->\n            ()\n\n        B () ->\n            ()\n\n        C ->\n            ()\n",
    );
    assert_eq!(redundant.len(), 1, "{redundant:?}");
    assert_eq!((redundant[0].0, redundant[0].1), (codes::REDUNDANT_PATTERN, 18));
    assert!(redundant[0].2.starts_with("the 3rd pattern"), "{redundant:?}");
    assert!(patterns("f t =\n    case t of\n        A ->\n            ()\n\n        B () ->\n            ()\n\n        C ->\n            ()\n").is_empty());
}

#[test]
fn parameters_and_destructurings_must_match_every_value() {
    let arg = patterns("f (B x) =\n    x\n");
    assert_eq!(arg.len(), 1, "{arg:?}");
    assert_eq!((arg[0].0, arg[0].1), (codes::UNSAFE_PATTERN, 10));
    assert!(arg[0].2.ends_with("`A`, `C`"), "{arg:?}");
    let destruct = patterns("f t =\n    let\n        (B x) =\n            t\n    in\n    x\n");
    assert_eq!(destruct.iter().map(|d| d.0).collect::<Vec<_>>(), [codes::UNSAFE_PATTERN]);
    let lambda = patterns("f =\n    \\(B x) -> x\n");
    assert_eq!(lambda.iter().map(|d| d.0).collect::<Vec<_>>(), [codes::UNSAFE_PATTERN]);
    assert!(patterns("f ( x, () ) { y } =\n    x\n").is_empty());
}

#[test]
fn missing_values_print_as_elm_prints_them() {
    let one = |body: &str| {
        let d = patterns(body);
        assert_eq!(d.len(), 1, "{d:?}");
        d[0].2.split_once(": ").map(|(_, w)| w.to_owned()).unwrap()
    };
    // Lists: `::` chains; a finite list's entries in reverse, as Elm prints them.
    assert_eq!(
        one(
            "f l =\n    case l of\n        [] ->\n            ()\n\n        [ _ ] ->\n            ()\n"
        ),
        "`_ :: _ :: _`"
    );
    assert_eq!(one("f l =\n    case l of\n        _ :: _ ->\n            ()\n"), "`[]`");
    assert_eq!(
        one(
            "f l =\n    case l of\n        [] ->\n            ()\n\n        [ A, _ ] ->\n            ()\n\n        _ :: _ :: _ :: _ ->\n            ()\n\n        [ _ ] ->\n            ()\n"
        ),
        "`[_,B _]`, `[_,C]`"
    );
    // A missing constructor's arguments are anything; a present one is not explored.
    assert_eq!(
        one("f t =\n    case ( t, t ) of\n        ( A, B () ) ->\n            ()\n"),
        "`( B _, _ )`, `( C, _ )`"
    );
    // Literals: only anything is missing.
    assert_eq!(one("f n =\n    case n of\n        1 ->\n            ()\n"), "`_`");
    assert_eq!(
        one("f s =\n    case ( s, A ) of\n        ( \"a\", _ ) ->\n            ()\n"),
        "`( _, _ )`"
    );
    // At most four, then an ellipsis.
    let many = one(
        "f t =\n    case ( t, t ) of\n        ( A, A ) ->\n            ()\n\n        ( B _, A ) ->\n            ()\n\n        ( C, A ) ->\n            ()\n",
    );
    assert_eq!(many, "`( A, B _ )`, `( A, C )`, `( B _, B _ )`, `( B _, C )`, …");
}

#[test]
fn literals_are_equal_when_elms_are() {
    let redundant = |a: &str, b: &str| {
        let body = format!(
            "f x =\n    case x of\n        {a} ->\n            ()\n\n        {b} ->\n            ()\n\n        _ ->\n            ()\n"
        );
        patterns(&body).iter().any(|d| d.0 == codes::REDUNDANT_PATTERN)
    };
    assert!(redundant("16", "0x10"));
    assert!(redundant("\"it's\"", "\"it\\'s\""));
    assert!(redundant("'\"'", "'\\\"'"));
    assert!(!redundant("'A'", "'B'"));
    assert!(!redundant("\"a\"", "\"b\""));
}

#[test]
fn an_ill_typed_or_poisoned_group_is_skipped() {
    // Each group reports a Patterns error unless its skip holds (plan M5-D4, I6): an
    // unknown constructor (an error pattern), a constructor of a union with an erroneous
    // declaration (the poison family) or of one in a broken item, a pattern whose type
    // holds the poison type, and a column whose patterns disagree on their family.
    let head = "module M exposing (..)\n\n\ntype T\n    = A\n    | B\n\n\n";
    let cases = [
        "f t =\n    case t of\n        Nope ->\n            ()\n\n        A ->\n            ()\n",
        "type U\n    = X Nope\n    | Y\n\n\nf u =\n    case u of\n        Y ->\n            ()\n",
        "type V\n    = P\n    | Q (\n\n\nf v =\n    case v of\n        P ->\n            ()\n\n        _ ->\n            ()\n",
        "type W a\n    = W1 a\n    | W2\n\n\nf : W Nope -> ()\nf (W1 _) =\n    ()\n",
        "f t =\n    case t of\n        A ->\n            ()\n\n        () ->\n            ()\n",
    ];
    for body in cases {
        let (out, syntax) = analyze_src(&format!("{head}{body}"), "M");
        let patterns: Vec<_> =
            out.diagnostics.iter().filter(|d| d.phase == Phase::Patterns).collect();
        assert!(patterns.is_empty(), "{body}\n{patterns:?}");
        let errors = syntax.iter().chain(&out.diagnostics);
        assert!(errors.clone().any(|d| d.kind == DiagKind::Error), "{body}\n{:?}", out.diagnostics);
    }
}

#[test]
fn a_long_wrong_main_type_is_shown_within_the_message_bounds() {
    // E6-D5: `main`'s wrong type prints within the bounds of every printed type (60 nodes,
    // 400 bytes), not whole: here 400 variables, over 2,000 bytes unbounded.
    let params: Vec<String> = (0..400).map(|i| format!("x{i}")).collect();
    let src = format!("module M exposing (..)\n\n\nmain =\n    \\{} -> ()\n", params.join(" "));
    let (out, _) = analyze_src(&src, "M");
    let main: Vec<_> = out.diagnostics.iter().filter(|d| d.phase == Phase::Main).collect();
    assert_eq!(main.len(), 1, "{:?}", out.diagnostics);
    assert_eq!(main[0].code, codes::BAD_MAIN_TYPE);
    let prefix = "`main` must be a `Task String ()` or a `String`, not `";
    let shown = main[0].message.strip_prefix(prefix).and_then(|m| m.strip_suffix('`'));
    let shown = shown.unwrap_or_else(|| panic!("{}", main[0].message));
    assert!(shown.starts_with("a -> b -> c -> "), "{shown}");
    assert!(shown.ends_with('…'), "{shown}");
    // At most 400 bytes and the `…`.
    assert!(shown.len() <= 400 + '…'.len_utf8(), "{} bytes: {shown}", shown.len());
}

#[test]
fn main_is_checked_for_its_type_and_its_recursion() {
    // The fixture has no elm/core, so a `Program` is the conformance tests' (chapter 04).
    let main = |module: &str, body: &str| {
        let src = format!("module {module} exposing (..)\n\n\n{body}");
        let (out, _) = analyze_src(&src, module);
        let errors: Vec<_> = out.diagnostics.iter().filter(|d| d.kind == DiagKind::Error).collect();
        let main: Vec<_> =
            errors.iter().filter(|d| d.phase == Phase::Main).map(|d| d.code).collect();
        (main, errors.len())
    };
    // A `Node` is `elm/virtual-dom`'s, not one of the module's own.
    let own_node = "type Node a\n    = Node a\n\n\nmain : Node ()\nmain =\n    Node ()\n";
    assert_eq!(main("VirtualDom", own_node), (vec![codes::BAD_MAIN_TYPE], 1));
    assert_eq!(main("M", "main =\n    ()\n"), (vec![codes::BAD_MAIN_TYPE], 1));
    // In a group with another definition, or alone but referring to itself.
    let pair =
        "main =\n    f ()\n\n\nf x =\n    let\n        _ =\n            main\n    in\n    x\n";
    assert_eq!(main("M", pair), (vec![codes::BAD_MAIN], 1));
    let alone = "main =\n    (\\_ -> main) ()\n";
    assert_eq!(main("M", alone), (vec![codes::BAD_MAIN], 1));
    // A type holding the poison type passes; only its own error is reported.
    assert_eq!(main("M", "main =\n    nope\n"), (vec![], 1));
    // A clean `main` after a broken one (S3) is checked, the broken one passes
    // (regress: M5-CP4-R1-N3).
    let broken_first = "main : Int\nmain =\n    (\n\n\nmain =\n    ()\n";
    assert_eq!(main("M", broken_first).0, vec![codes::BAD_MAIN_TYPE]);
    // Another name is not checked.
    assert_eq!(main("M", "mains =\n    ()\n"), (vec![], 0));
}

#[test]
fn mismatch_messages_stay_small_however_large_the_types() {
    // regress: M5-CP6-R1-B2: each message printed its whole type, so n uses of an
    // n-field record's function gave n² bytes of messages (I5).
    let n = 2000;
    let fields: Vec<String> = (0..n).map(|i| format!("f{i} : ()")).collect();
    let uses: String = (0..n).map(|i| format!("\n\n\nx{i} =\n    g ()\n")).collect();
    let src = format!(
        "module M exposing (..)\n\n\ntype alias R =\n    {{ {} }}\n\n\ng : R -> ()\ng _ =\n    ()\n{uses}",
        fields.join(", ")
    );
    // And with one field whose name is 20,000 characters long (review round 2).
    let long = format!("f{}", "x".repeat(20_000));
    let uses: String = (0..500).map(|i| format!("\n\n\ny{i} =\n    g ()\n")).collect();
    let long_src = format!(
        "module M exposing (..)\n\n\ntype alias R =\n    {{ {long} : () }}\n\n\ng : R -> ()\ng _ =\n    ()\n{uses}"
    );
    for src in [src, long_src] {
        let (out, _) = analyze_src(&src, "M");
        let mismatches: Vec<_> =
            out.diagnostics.iter().filter(|d| d.code == codes::TYPE_MISMATCH).collect();
        assert!(!mismatches.is_empty());
        let longest = mismatches.iter().map(|d| d.message.len()).max().unwrap_or(0);
        assert!(longest < 2_000, "a message of {longest} bytes");
        let total: usize = out.diagnostics.iter().map(|d| d.message.len()).sum();
        assert!(total < 64 * src.len(), "{total} bytes of messages for {} of source", src.len());
    }
}

#[test]
fn a_column_missing_constructors_is_checked_in_linear_time() {
    // regress: M5 guard B1. n constructors present of n + 1, then n rows of anything: each
    // was copied into every constructor's matrix (n² cells, a `Limit` from n = 400 where
    // Elm accepts); the reach copies a row only up to each matrix's last relevant row.
    let n = 2000;
    let union = |t: &str, c: &str, k: usize| {
        let ctors: Vec<_> = (0..k).map(|i| format!("{c}{i}")).collect();
        format!("type {t}\n    = {}\n\n\n", ctors.join("\n    | "))
    };
    let rows: String = (0..n)
        .map(|i| format!("        ( C{i}, D0 ) ->\n            ()\n\n"))
        .chain((0..n).map(|j| format!("        ( _, D{j} ) ->\n            ()\n\n")))
        .collect();
    let src = format!(
        "module M exposing (..)\n\n\n{}{}f u v =\n    case ( u, v ) of\n{rows}",
        union("U", "C", n + 1),
        union("V", "D", n)
    );
    let (out, _) = analyze_src(&src, "M");
    assert!(out.diagnostics.is_empty(), "{:?}", out.diagnostics);
    // A row of anything still shadows what follows it where it is relevant.
    let redundant = patterns(
        "type V\n    = X\n    | Y\n\n\nf t v =\n    case ( t, v ) of\n        ( _, X ) ->\n            ()\n\n        ( A, X ) ->\n            ()\n\n        _ ->\n            ()\n",
    );
    assert_eq!(redundant.len(), 1, "{redundant:?}");
    assert_eq!(redundant[0].0, codes::REDUNDANT_PATTERN);
}

#[test]
fn a_spent_budget_is_a_limit_unless_an_earlier_error_decides() {
    // With every constructor present (no default matrix), every row of anything is
    // relevant in each constructor's matrix: n constructors and n rows of anything cost
    // about n² cells, past the budget of about 64 per node (inherent: Elm's `isExhaustive`
    // and rustc's usefulness check pay it too; with a constructor missing, the reach
    // stops at each matrix's last relevant row and this shape is linear).
    let n = 1000;
    let union = |t: &str, c: &str, k: usize| {
        let ctors: Vec<_> = (0..k).map(|i| format!("{c}{i}")).collect();
        format!("type {t}\n    = {}\n\n\n", ctors.join("\n    | "))
    };
    let rows: String = (0..n)
        .map(|i| format!("        ( C{i}, D0 ) ->\n            ()\n\n"))
        .chain((0..n).map(|j| format!("        ( _, D{j} ) ->\n            ()\n\n")))
        .collect();
    let src = format!(
        "module M exposing (..)\n\n\n{}{}f u v =\n    case ( u, v ) of\n{rows}",
        union("U", "C", n),
        union("V", "D", n)
    );
    let limit = |src: &str| {
        let (out, _) = analyze_src(src, "M");
        let limits = out.diagnostics.iter().filter(|d| d.kind == DiagKind::Limit);
        limits
            .inspect(|d| assert_eq!((d.phase, d.code), (Phase::Patterns, codes::WORK_LIMIT)))
            .count()
    };
    assert_eq!(limit(&src), 1);
    assert_eq!(limit(&format!("{src}\ng =\n    nope\n")), 0);
    // The groups are checked in the HIR's order: definitions' parameters, `let`
    // definitions, then expressions in source order, so with two groups each over the
    // budget, the `Limit` is at the first `case` (cleanup M5; the walk had gone group by
    // group in dependency order).
    let second = format!("{src}\ng u v =\n    case ( u, v ) of\n{rows}");
    let (out, _) = analyze_src(&second, "M");
    let at = second.find("g u v =").expect("g") as u32;
    let limits: Vec<_> = out.diagnostics.iter().filter(|d| d.kind == DiagKind::Limit).collect();
    assert_eq!(limits.len(), 1, "{limits:?}");
    assert!(limits[0].primary.start < at, "the Limit is in `g`: {limits:?}");
}

#[test]
fn every_pattern_group_reports_its_own_error() {
    // A parameter, a `case` in a scrutinee, the `case` around it, and one in a branch.
    let mut found: Vec<(elmx_base::DiagCode, usize)> = patterns(
        "f (B x) t =\n    case (case t of\n        A ->\n            A\n    ) of\n        A ->\n            case x of\n                () ->\n                    ()\n\n                _ ->\n                    ()\n",
    )
    .iter()
    .map(|d| (d.0, d.1))
    .collect();
    found.sort();
    use codes::{MISSING_PATTERNS as M, REDUNDANT_PATTERN as R, UNSAFE_PATTERN as U};
    assert_eq!(found, [(R, 20), (M, 11), (M, 11), (U, 10)], "{found:?}");
}

/// Every definition's displayed type, and the diagnostics.
fn infer(src: &str) -> (Vec<String>, Vec<elmx_base::Diagnostic>) {
    let (out, mut diags) = analyze_src(src, "Main");
    let interner = &out.interner;
    diags.extend(out.diagnostics.iter().cloned());
    let t = typed(&out);
    let types = t
        .hir
        .defs
        .iter_enumerated()
        .map(|(i, d)| {
            format!(
                "{} : {}",
                interner.resolve(d.name),
                elmx_ir::display_type(&t.types, t.def_scheme[i].ty, interner)
            )
        })
        .collect();
    (types, diags)
}

fn type_errors(d: &[elmx_base::Diagnostic]) -> usize {
    d.iter().filter(|d| d.phase == Phase::Types && d.kind == DiagKind::Error).count()
}

use elmx_base::on_big_stack;

#[test]
fn by_name_lists_only_exposed_values() {
    let src = "module M exposing (shown)\n\n\nshown =\n    1\n\n\nhidden =\n    2\n";
    let (out, _) = analyze_src(src, "M");
    let interner = &out.interner;
    let iface = out.interface;
    let names: Vec<&str> = iface.by_name.iter().map(|(s, _)| interner.resolve(*s)).collect();
    assert_eq!(names, ["shown"]);
    assert_eq!(iface.values.len(), 2, "every definition keeps its value index");
    assert_eq!(iface.by_name[0].1, elmx_ir::ItemRef::new(elmx_ir::ItemKind::Value, 0));
}

/// The fields (by name, with their types) and the extension, if any, of the record the
/// alias `name` stands for, as the module's interface holds it (built by `TypeBuilder`).
fn alias_record(src: &str, name: &str) -> (Vec<(String, String)>, Option<String>) {
    let (out, _) = analyze_src(src, "Main");
    let interner = &out.interner;
    let iface = &out.interface;
    let alias = iface.aliases.iter().find(|a| interner.resolve(a.name) == name);
    let mut a = alias.expect("the alias exists").body;
    while let elmx_ir::TypeView::Alias { actual, .. } = iface.types.view(a) {
        a = actual;
    }
    let elmx_ir::TypeView::Record { fields, ext, .. } = iface.types.view(a) else {
        panic!("a record")
    };
    let show = |ty| elmx_ir::display_type(&iface.types, ty, interner);
    let mut fs: Vec<(String, String)> =
        fields.iter().map(|&(f, ty)| (interner.resolve(f).to_owned(), show(ty))).collect();
    fs.sort();
    (fs, ext.map(show))
}

#[test]
fn an_if_recovery_leaves_short_does_not_panic() {
    // From `analyze_no_panic` (M4 CP2): recovery left an `if` with a condition and no
    // branches; its (condition, branch) pairs were odd and inference indexed past them.
    let src = " (..)\n\n--    a - b\n\n\ncount n =\n    if n <= - 1)\n\n\nisEven n =\n    if  log \"xain exp";
    on_big_stack(move || {
        let (out, syntax) = analyze_src(src, "Main");
        assert!(!syntax.is_empty(), "the source has a syntax error");
        assert!(out.diagnostics.iter().all(|d| d.kind != DiagKind::Internal));
    });
}

#[test]
fn an_extensible_alias_applied_to_a_record_flattens() {
    // `Type.hs` `variableToCanType`: the extension's fields merge in and win on a repeat.
    let alias =
        "type A\n    = A\n\n\ntype B\n    = B\n\n\ntype alias E r =\n    { r | x : A }\n\n\n";
    let f = |arg: &str| format!("{alias}type alias P =\n    E {arg}\n");
    let pair = |a: &str, b: &str| (a.to_owned(), b.to_owned());
    on_big_stack(move || {
        assert_eq!(
            alias_record(&f("{ y : B }"), "P"),
            (vec![pair("x", "A"), pair("y", "B")], None)
        );
        assert_eq!(
            alias_record(&f("{ x : B }"), "P"),
            (vec![pair("x", "B")], None),
            "the extension's field wins"
        );
        let (fields, ext) = alias_record(&f("{ s | y : B }"), "P");
        assert_eq!(fields, vec![pair("x", "A"), pair("y", "B")]);
        assert_eq!(ext.as_deref(), Some("s"), "the inner extension remains");
    });
}

#[test]
fn the_interface_table_holds_only_the_schemes_types() {
    let src = "id x =\n    x\n\na =\n    id 1\n\nb =\n    (\\p q -> q) \"s\" 1.5\n";
    let (out, _) = analyze_src(src, "Main");
    let interner = &out.interner;
    let (iface, typed) = (&out.interface, typed(&out));
    assert!(
        iface.types.len() < typed.types.len(),
        "{} vs {}",
        iface.types.len(),
        typed.types.len()
    );
    for (i, v) in iface.values.iter().enumerate() {
        let module_ty = elmx_ir::display_type(
            &typed.types,
            typed.def_scheme[elmx_ir::DefIndex(i as u32)].ty,
            interner,
        );
        assert_eq!(elmx_ir::display_type(&iface.types, v.scheme.ty, interner), module_ty);
        // The same quantifiers, in the same order, copied into the interface's pool.
        let show = |table, qs: &[elmx_ir::TypeId]| -> Vec<String> {
            qs.iter().map(|&q| elmx_ir::display_type(table, q, interner)).collect()
        };
        let module_scheme = typed.def_scheme[elmx_ir::DefIndex(i as u32)];
        assert_eq!(
            show(&iface.types, iface.quantifiers(v.scheme)),
            show(&typed.types, typed.quantifiers(module_scheme))
        );
    }
}

#[test]
fn elms_hidden_classes_are_names_like_any_other() {
    let (t, d) = infer("f : number -> comparable -> number\nf x _ =\n    x\n\ng =\n    f \"s\" 1\n");
    assert_eq!(t, ["f : number -> comparable -> number", "g : String"]);
    assert!(d.is_empty(), "{d:?}");
}

#[test]
fn a_rigid_variable_does_not_accept_a_literal() {
    assert_eq!(type_errors(&infer("x : a\nx =\n    1\n").1), 1);
}

#[test]
fn errors_do_not_cascade_into_types() {
    // The unbound name is a Names error; its poison type unifies silently.
    let (_, d) = infer("f =\n    nowhere 1\n\ng =\n    f \"s\" 2\n");
    assert_eq!(type_errors(&d), 0, "{d:?}");
    assert!(d.iter().any(|d| d.code == codes::UNBOUND_VARIABLE));
}

#[test]
fn no_form_cascades_a_poisoned_child() {
    // I6 per form (M4 CP2): an unbound name is a Names error, and its poison type is
    // absorbed by `if`, `case`, lists, tuples, negation and constructor application.
    let union = "type U\n    = U\n\n\ntype T\n    = T U U\n\n\n";
    for body in [
        "x =\n    if nowhere then\n        1\n\n    else\n        nowhere\n",
        "x =\n    case nowhere of\n        y ->\n            y\n",
        "x =\n    [ nowhere, 1, nowhere ]\n",
        "x =\n    ( nowhere, 1 )\n",
        "x =\n    -nowhere\n",
        "x =\n    T nowhere U\n",
        "x =\n    let\n        y =\n            nowhere\n    in\n    [ y, 1, y ]\n",
        "x =\n    case nowhere of\n        ( a, 1 ) ->\n            a\n\n        _ ->\n            nowhere\n",
        "x =\n    case nowhere of\n        (T a U) :: rest ->\n            a\n\n        _ ->\n            nowhere\n",
        "x =\n    case nowhere of\n        [ a, U ] ->\n            a\n\n        _ ->\n            nowhere\n",
        "x =\n    case nowhere of\n        (( b, _ ) as c) :: _ ->\n            c\n\n        _ ->\n            nowhere\n",
        "x =\n    let\n        ( a, b ) =\n            nowhere\n    in\n    [ a, b, U ]\n",
        "x =\n    let\n        f : U -> U\n        f y =\n            nowhere y\n    in\n    f U\n",
        "x =\n    { a = nowhere, b = U }.a\n",
        "x =\n    let\n        r =\n            nowhere\n    in\n    { r | a = U }\n",
        "x =\n    case nowhere of\n        { a } ->\n            [ a, U ]\n",
        "x =\n    .a nowhere\n",
    ] {
        let src = format!("{union}{body}");
        let (_, d) = infer(&src);
        assert_eq!(type_errors(&d), 0, "{src}: {d:?}");
        assert!(d.iter().any(|d| d.code == codes::UNBOUND_VARIABLE), "{src}");
    }
}

#[test]
fn a_record_extension_filled_by_a_non_record_is_an_error() {
    // Elm crashes on this (`Type/Type.hs:413`); elmx reports it at the annotation.
    let src = "type alias E r =\n    { r | x : U }\n\n\ntype U\n    = U\n\n\nf : E U -> U\nf e =\n    e.x\n";
    let (_, d) = infer(src);
    assert!(d.iter().any(|d| d.code == codes::BAD_EXTENSION), "{d:?}");
    // A record fills it: the fields together.
    let src = "type alias E r =\n    { r | x : U }\n\n\ntype U\n    = U\n\n\nf : E { y : U } -> U\nf e =\n    e.y\n";
    let (t, d) = infer(src);
    assert!(d.is_empty(), "{d:?}");
    assert_eq!(t, ["f : { x : U, y : U } -> U"]);
}

#[test]
fn a_misused_ground_type_stays_intact() {
    // `R` is one shared node: the first misuse must not poison it, so the second definition
    // still reports its own mismatch and the third is typed.
    let src = "type U\n    = U\n\n\ntype V\n    = V\n\n\ntype alias R =\n    { a : U }\n\n\nr : R\nr =\n    { a = V }\n\n\ns : R\ns =\n    { a = V }\n\n\nt : R\nt =\n    { a = U }\n";
    let (types, d) = infer(src);
    assert_eq!(type_errors(&d), 2, "{d:?}");
    assert_eq!(types[2], "t : { a : U }");
}

// regress: M4-CP4-R1-B1
#[test]
fn an_alias_expansion_does_not_leak_between_definitions() {
    // `Fun` reaches an expression through `P`'s constructor: the use's failure must not
    // poison `b`'s annotation (review M4 CP4 B1). Elm reports both errors.
    let src = "type U\n    = U\n\n\ntype V\n    = V\n\n\ntype alias Fun =\n    U -> U\n\n\ntype alias P =\n    { f : Fun }\n\n\na k =\n    ( P k, k V )\n\n\nb : Fun\nb =\n    V\n";
    let (types, d) = infer(src);
    assert_eq!(type_errors(&d), 2, "{d:?}");
    assert_eq!(types[1], "b : U -> U");
}

// regress: M4-CP4-R1-B2
#[test]
fn a_failure_against_a_ground_row_does_not_cascade() {
    // `q` fails against `r`'s (ground) row below its top: `q`'s own row becomes the poison
    // type, so the second `-q.a` reports nothing (review M4 CP4 B2). Elm reports one error.
    let src = "r =\n    { a = \"x\", b = \"y\" }\n\n\nf q =\n    ( -q.a, [ q, r ], -q.a )\n";
    let (_, d) = infer(src);
    assert_eq!(type_errors(&d), 1, "{d:?}");
}

#[test]
fn rows_sharing_a_tail_end_at_the_depth_limit() {
    // `{ a | x }` against `{ a | y }` over one `a` has no finite solution: Elm 0.19.1
    // loops forever; elmx stops at the type-depth limit.
    on_big_stack(|| {
        let src = "type U\n    = U\n\n\nf : { a | x : U } -> { a | y : U } -> U\nf p q =\n    U\n\n\ng r =\n    f r r\n";
        let (_, d) = infer(src);
        assert!(d.iter().any(|d| d.code == codes::TYPE_DEPTH_LIMIT), "{d:?}");
    });
}

#[test]
fn a_let_annotation_variable_may_not_escape() {
    // `a` would stand for `y`'s type, which is fixed outside `g` (Elm crashes here).
    let src = "f y =\n    let\n        g : a -> a\n        g x =\n            y\n    in\n    g\n";
    let (_, d) = infer(src);
    assert!(d.iter().any(|d| d.code == codes::ESCAPED_TYPE_VARIABLE), "{d:?}");
    // Through a recursive sibling, checked first (Elm's order), so the escape is seen.
    let src = "f y =\n    let\n        g : a -> a\n        g x =\n            h x\n\n        h z =\n            (\\_ -> y) (g z)\n    in\n    g\n";
    let (_, d) = infer(src);
    assert!(d.iter().any(|d| d.code == codes::ESCAPED_TYPE_VARIABLE), "{d:?}");
    // A variable an enclosing annotation binds is that variable (RTV), not an escape.
    let src = "f : b -> b\nf y =\n    let\n        g : b -> b\n        g x =\n            y\n    in\n    g y\n";
    let (t, d) = infer(src);
    assert!(d.is_empty(), "{d:?}");
    assert_eq!(t, ["f : b -> b"]);
    // A polymorphic one used at its own variable is fine.
    let (_, d) = infer(
        "f y =\n    let\n        g : a -> a\n        g x =\n            x\n    in\n    g y\n",
    );
    assert!(d.is_empty(), "{d:?}");
}

#[test]
fn a_let_generalizes_only_what_is_its_own() {
    // `k` is `z`'s type, fixed by the enclosing parameter: `k` is not polymorphic.
    let (_, d) =
        infer("h z =\n    let\n        k =\n            z\n    in\n    ( k 1, k \"a\" )\n");
    assert_eq!(type_errors(&d), 1, "{d:?}");
    let (t, d) =
        infer("h z =\n    let\n        id a =\n            a\n    in\n    ( id z, id 1 )\n");
    assert!(d.is_empty(), "{d:?}");
    assert_eq!(t, ["h : a -> ( a, Int )"]);
}

#[test]
fn an_annotation_permits_polymorphic_recursion_through_another_definition() {
    // regress: M4-ACC-F1. Its own body uses `f` at its rigid type, as Elm does.
    let (_, d) = infer("f : a -> a\nf x =\n    (\\_ -> x) (f 1)\n");
    assert_eq!(d.len(), 1, "{d:?}");
    let (t, d) = infer("f : a -> a\nf x =\n    (\\_ -> x) (h 1)\n\n\nh : b -> b\nh y =\n    f y\n");
    assert_eq!(t, ["f : a -> a", "h : b -> b"]);
    assert!(d.is_empty(), "{d:?}");
    // Without the annotation, the recursive use fixes the parameter's type.
    let (t, d) = infer("g x =\n    (\\_ -> x) (g 1)\n");
    assert_eq!(t, ["g : Int -> Int"]);
    assert!(d.is_empty(), "{d:?}");
}

#[test]
fn a_very_deep_type_hits_the_depth_limit() {
    on_big_stack(|| {
        let params: Vec<String> = (0..20_000).map(|i| format!("a{i}")).collect();
        let src = format!("x =\n    \\{} -> a0\n", params.join(" "));
        let (_, d) = infer(&src);
        assert!(
            d.iter().any(|d| d.kind == DiagKind::Limit && d.code == codes::TYPE_DEPTH_LIMIT),
            "{:?}",
            d.first()
        );
    });
}

#[test]
fn an_interface_carries_classes_and_their_methods() {
    // No core library: no `Bool` or `String`.
    let src = "module M exposing (Eq, Show(..))\n\n\nclass Eq a where\n    eq : a -> a -> ()\n\n\nclass Eq a => Show a where\n    show : a -> ()\n\n    showWith : b -> List a -> ()\n    showWith _ xs =\n        ()\n\n\ntype P a\n    = P a\n\n\ninstance Eq a => Eq (P a) where\n    eq _ _ =\n        ()\n";
    let (out, syntax) = analyze_src(src, "M");
    assert!(syntax.is_empty(), "{syntax:?}");
    assert!(out.diagnostics.is_empty(), "{:?}", out.diagnostics);
    let (interner, iface) = (&out.interner, &out.interface);
    let text = |s| interner.resolve(s);
    let classes: Vec<(&str, &str, Visibility)> =
        iface.classes.iter().map(|c| (text(c.name), text(c.var), c.visibility)).collect();
    assert_eq!(classes, [("Eq", "a", Visibility::Closed), ("Show", "a", Visibility::Open)]);
    let eq = GlobalRef { module: iface.module, item: ItemRef::new(ItemKind::Class, 0) };
    assert_eq!(iface.classes[1].supers, [eq]);
    // Each method's scheme: the class's variable first, then the others.
    let methods: Vec<(&str, u32, Vec<&str>)> = iface
        .methods
        .iter()
        .map(|m| {
            let quants = iface.quantifiers(m.scheme).iter().map(|&q| match iface.types.view(q) {
                elmx_ir::TypeView::Var { name: Some(n), .. } => text(n),
                v => panic!("a quantifier is a named variable, not {v:?}"),
            });
            (text(m.name), m.class, quants.collect())
        })
        .collect();
    assert_eq!(
        methods,
        [("eq", 0, vec!["a"]), ("show", 1, vec!["a"]), ("showWith", 1, vec!["a", "b"])]
    );
    assert_eq!(iface.classes[1].methods, [1, 2]);
    // A closed class is importable without its methods; an open one with them.
    let mut names: Vec<(&str, ItemKind)> =
        iface.by_name.iter().map(|&(s, r)| (text(s), r.kind())).collect();
    names.sort_unstable_by_key(|n| n.0);
    assert_eq!(
        names,
        [
            ("Eq", ItemKind::Class),
            ("Show", ItemKind::Class),
            ("show", ItemKind::Method),
            ("showWith", ItemKind::Method)
        ]
    );
    // A default and an instance's method are definitions of the module, never named by it.
    let value = |name| iface.values.iter().position(|v| text(v.name) == name).unwrap() as u32;
    assert_eq!(iface.methods[2].default, Some(value("showWith")));
    assert!(iface.values.iter().all(|v| !v.exposed));
    let [instance] = &iface.instances[..] else { panic!("one instance") };
    assert_eq!((instance.class, text(instance.head.name), instance.arity), (eq, "P", 1));
    assert_eq!(instance.context, [(eq, 0)]);
    let method = GlobalRef { module: iface.module, item: ItemRef::new(ItemKind::Method, 0) };
    assert_eq!(instance.methods, [(method, value("eq"))]);
}

#[test]
fn a_method_defined_without_its_annotation_keeps_its_name() {
    // regress: a class method the parser read without an annotation was named by nothing, and
    // printing its name panicked (the invariants' conformance run).
    let src = "module Main exposing (..)\n\n\nclass Ord a where\n    lt x y =\n        ()\n";
    let (out, syntax) = analyze_src(src, "Main");
    assert!(!syntax.is_empty(), "a definition without an annotation is a syntax error");
    let names: Vec<&str> =
        out.interface.methods.iter().map(|m| out.interner.resolve(m.name)).collect();
    assert_eq!(names, ["lt"]);
}
