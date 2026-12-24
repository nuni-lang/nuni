//! I7 on real typed IRs: what the driver infers passes recheck, and every kind of corruption
//! (a literal's, a local's, a use's, a lambda's, a call's, a pattern's, a body's type, a
//! dropped or an extra quantifier) fails it, each through the rule that owns it; and no walk
//! stops at a depth, so types that differ only past inference's depth limit still differ.

use elmx_driver::{ModuleSource, Options, Package, Project, Retain, check};
use elmx_ir::{ExprKind, PatKind, TyCon, TypeId, TypeNode, TypeView, TypedIr};

/// A stand-in elm/core: the default imports' modules, with `Basics` declaring the types the
/// tests name (so `Bool`, `Int` and `Float` have their real canonical names).
fn core() -> Package {
    let module = |name: &str, body: &str| ModuleSource {
        name: name.into(),
        bytes: format!("module {name} exposing (..)\n\n\n{body}").into_bytes(),
        in_source_dir: true,
    };
    let modules = vec![
        module(
            "Basics",
            "infix left 9 (>>) = composeR\n\n\ntype Int\n    = Int\n\n\ntype Float\n    = Float\n\n\ntype Bool\n    = True\n    | False\n\n\ncomposeR : (a -> b) -> (b -> c) -> a -> c\ncomposeR f g x =\n    g (f x)\n",
        ),
        module("Debug", "stub =\n    0\n"),
        module(
            "List",
            "infix right 5 (::) = cons\n\n\ncons : a -> List a -> List a\ncons x xs =\n    xs\n",
        ),
        module("Maybe", "type Maybe a\n    = Just a\n    | Nothing\n"),
        module("Result", "type Result error value\n    = Ok value\n    | Err error\n"),
        module("String", "type String\n    = String\n"),
        module("Char", "type Char\n    = Char\n"),
        module("Tuple", "stub =\n    0\n"),
        module("Platform", "type Program flags model msg\n    = Program\n"),
        module("Platform.Cmd", "type Cmd msg\n    = Cmd\n"),
        module("Platform.Sub", "type Sub msg\n    = Sub\n"),
    ];
    Package {
        name: "elm/core".into(),
        exposed: modules.iter().map(|m| m.name.clone()).collect(),
        modules,
        ..Package::default()
    }
}

fn typed(src: &str) -> (TypedIr, Vec<std::sync::Arc<elmx_ir::Interface>>) {
    typed_with(src, true)
}

/// As [`typed`]; with `strict` false, any diagnostic is allowed (an error expression).
fn typed_with(src: &str, strict: bool) -> (TypedIr, Vec<std::sync::Arc<elmx_ir::Interface>>) {
    let project = Project {
        packages: vec![
            Package {
                name: "app".into(),
                modules: vec![ModuleSource {
                    name: "Main".into(),
                    bytes: src.as_bytes().to_vec(),
                    in_source_dir: true,
                }],
                direct_deps: vec![1],
                ..Package::default()
            },
            core(),
        ],
        root: 0,
    };
    let r = check(&project, &Options { retain: Retain::TypedIr, ..Options::default() });
    let m = r.modules.into_iter().find(|m| m.package == 0).expect("Main");
    assert!(!strict || m.diagnostics.is_empty(), "{src}: {:?}", m.diagnostics);
    (m.typed.expect("analyzed"), r.interfaces)
}

const SOUND: &[&str] = &[
    "module Main exposing (..)\n\n\nid x =\n    x\n\n\nn =\n    id 1\n\n\ns =\n    id \"a\"\n",
    "module Main exposing (..)\n\n\napply f x =\n    f x\n\n\nk =\n    \\a b -> a\n\n\nv =\n    apply (k 1.5) 'c'\n",
    // Polymorphic recursion through another member of the group (a use of `f` in its own
    // body is at its rigid type: the next program, with no row).
    "module Main exposing (..)\n\n\nf : a -> a\nf x =\n    let\n        y =\n            h 1\n    in\n    x\n\n\nh : b -> b\nh z =\n    f z\n",
    "module Main exposing (..)\n\n\ng : a -> a\ng x =\n    g x\n\n\nu =\n    ()\n",
    // M4 CP2: `if`, `case`, lists, tuples, negation, the module's constructors.
    "module Main exposing (..)\n\n\ntype T a\n    = T a\n    | U\n\n\nf : Bool -> Int\nf b =\n    if b then\n        -1\n\n    else\n        2\n\n\ng n =\n    case n of\n        x ->\n            [ ( x, T 'c' ), ( -x, U ) ]\n",
    // M4 CP3: patterns, `let` generalization, destructuring, annotated `let`s and RTV.
    "module Main exposing (..)\n\n\ntype T a\n    = T a Int\n    | U\n\n\nf : a -> List a\nf x =\n    let\n        g : a -> List a\n        g y =\n            [ y, x ]\n    in\n    g x\n\n\nh z =\n    let\n        id a =\n            a\n\n        ( p, _ ) =\n            ( \\b -> b, z )\n\n        k =\n            z\n    in\n    case ( id 1, p 'c', k ) of\n        ( 1, c, _ ) ->\n            [ T c 2 ]\n\n        _ ->\n            case [ U ] of\n                ((T q 3) :: rest) as all ->\n                    all\n\n                [ _ ] ->\n                    []\n\n                _ ->\n                    []\n",
    // M4 CP4: records, access, accessors, updates, record patterns, record aliases.
    "module Main exposing (..)\n\n\ntype U\n    = U\n\n\ntype alias P a =\n    { x : a, y : U }\n\n\np : P U\np =\n    P U U\n\n\nf : { r | x : a } -> a\nf r =\n    r.x\n\n\ng r =\n    { r | y = U }\n\n\nh { x } =\n    x\n\n\nk =\n    ( f p, g p, ( h { x = U, z = () }, .y p, {} ) )\n",
];

#[test]
fn inferred_programs_pass() {
    elmx_base::on_big_stack(|| {
        for src in SOUND {
            let (t, deps) = typed(src);
            assert_eq!(elmx_recheck::recheck(&t, &deps), Ok(()), "{src}");
        }
    });
}

/// Recheck must fail, with a first error that mentions `rule`.
fn fails(t: &TypedIr, deps: &[std::sync::Arc<elmx_ir::Interface>], rule: &str) {
    let errs = elmx_recheck::recheck(t, deps).expect_err(rule);
    assert!(errs.iter().any(|e| e.message.contains(rule)), "{rule}: {errs:?}");
}

// regress: M4-CP3-R1-B2, M4-CP3-R1-B3
#[test]
fn every_corruption_fails() {
    elmx_base::on_big_stack(|| {
        let (base, deps) = typed(SOUND[0]);
        let first = |t: &TypedIr, pred: &dyn Fn(&ExprKind) -> bool| {
            t.hir.exprs.iter_enumerated().find(|(_, k)| pred(k)).map(|(e, _)| e).expect("found")
        };
        let string_of = |t: &mut TypedIr| t.types.intern(TypeNode::App(TyCon::STRING, Vec::new()));

        // A literal recorded with another literal's type.
        let mut t = base.clone();
        let e = first(&t, &|k| matches!(k, ExprKind::Literal(elmx_ir::Literal::Int(_))));
        t.expr_type[e] = string_of(&mut t);
        fails(&t, &deps, "literal");

        // A local used at a type other than its binder's.
        let mut t = base.clone();
        let e = first(&t, &|k| matches!(k, ExprKind::Local(_)));
        t.expr_type[e] = string_of(&mut t);
        fails(&t, &deps, "local");

        // A use of `id` recorded at a type its instantiation does not give.
        let mut t = base.clone();
        let e = first(&t, &|k| matches!(k, ExprKind::Global(_)));
        t.expr_type[e] = string_of(&mut t);
        fails(&t, &deps, "disagrees with its scheme");

        // An instantiation row of the wrong length.
        let mut t = base.clone();
        let (start, len) = (t.inst[0].1.start, t.inst[0].1.len);
        t.inst[0].1.len += 1;
        let extra = t.inst_args[start as usize];
        t.inst_args.insert((start + len) as usize, extra);
        fails(&t, &deps, "instantiation arguments");

        // A call whose result disagrees with the function's.
        let mut t = base.clone();
        let e = first(&t, &|k| matches!(k, ExprKind::Call { .. }));
        t.expr_type[e] = string_of(&mut t);
        fails(&t, &deps, "call result");

        // A pattern recorded at a type other than its local's.
        let mut t = base.clone();
        let p = t.hir.pats.iter_enumerated().find(|(_, k)| matches!(k, PatKind::Var(_))).unwrap().0;
        t.pat_type[p] = string_of(&mut t);
        fails(&t, &deps, "binds local");

        // A body whose type is not the scheme's (`n = id 1` recorded as String).
        let mut t = base.clone();
        let body = t.hir.defs[elmx_ir::DefIndex(1)].body;
        t.expr_type[body] = string_of(&mut t);
        fails(&t, &deps, "scheme result");

        // A dropped quantifier (`id`'s `a`), and an extra one.
        let mut t = base.clone();
        t.def_scheme[elmx_ir::DefIndex(0)].quant.len -= 1;
        fails(&t, &deps, "quantifiers");
        let mut t = base.clone();
        let q = t.types.push_var(u32::MAX - 1, None, None);
        let s = &mut t.def_scheme[elmx_ir::DefIndex(1)];
        s.quant = elmx_ir::Range::new(t.quants.len() as u32, 1);
        t.quants.push(q);
        fails(&t, &deps, "quantifiers");

        // A record extended by a record (not canonical), added past `intern`'s debug check.
        let mut t = base.clone();
        let mut nodes: Vec<TypeNode> =
            (0..t.types.len()).map(|i| t.types.view(elmx_ir::TypeId(i as u32)).to_node()).collect();
        let inner = elmx_ir::RecordType { fields: Vec::new(), ext: None, written_ext: false };
        nodes.push(TypeNode::Record(Box::new(inner)));
        let ext = Some(elmx_ir::TypeId(nodes.len() as u32 - 1));
        nodes.push(TypeNode::Record(Box::new(elmx_ir::RecordType {
            fields: Vec::new(),
            ext,
            written_ext: false,
        })));
        t.types = elmx_ir::TypeTable::from_distinct(nodes);
        fails(&t, &deps, "a record extended by");

        // A real type on an expression that must be the poison type (one that failed to
        // canonicalize, here an unbound name).
        let (base2, deps2) = typed_with("module Main exposing (..)\n\n\nr =\n    nowhere\n", false);
        let mut t = base2.clone();
        let e = first(&t, &|k| matches!(k, ExprKind::Error));
        t.expr_type[e] = string_of(&mut t);
        fails(&t, &deps2, "a form recheck does not check");

        // M4 CP2 forms: each corrupted, each caught by its rule.
        let (base, deps) = typed(SOUND[4]);
        let kind = |k: fn(&ExprKind) -> bool, t: &TypedIr| first(t, &|x| k(x));
        let mut t = base.clone();
        let e = kind(|k| matches!(k, ExprKind::If { .. }), &t);
        let ExprKind::If { otherwise, .. } = t.hir.exprs[e] else { unreachable!() };
        t.expr_type[otherwise] = string_of(&mut t);
        fails(&t, &deps, "`if`");
        let mut t = base.clone();
        let e = kind(|k| matches!(k, ExprKind::If { .. }), &t);
        let ExprKind::If { branches, .. } = t.hir.exprs[e] else { unreachable!() };
        let (cond, _) = t.hir.pairs(branches).next().expect("a branch");
        t.expr_type[cond] = string_of(&mut t);
        fails(&t, &deps, "`if` condition");
        let mut t = base.clone();
        let e = kind(|k| matches!(k, ExprKind::Case { .. }), &t);
        let ExprKind::Case { branches, .. } = t.hir.exprs[e] else { unreachable!() };
        let (pat, _) = t.hir.pairs(branches).next().expect("a branch");
        t.pat_type[pat] = string_of(&mut t);
        fails(&t, &deps, "`case` pattern");
        let mut t = base.clone();
        let e = kind(|k| matches!(k, ExprKind::List(_)), &t);
        let ExprKind::List(r) = t.hir.exprs[e] else { unreachable!() };
        let entry = t.hir.at(r, 0);
        t.expr_type[entry] = string_of(&mut t);
        fails(&t, &deps, "list entry");
        let mut t = base.clone();
        let e = kind(|k| matches!(k, ExprKind::Tuple(_)), &t);
        t.expr_type[e] = string_of(&mut t);
        fails(&t, &deps, "a tuple recorded as");
        let mut t = base.clone();
        let e = kind(|k| matches!(k, ExprKind::Negate(_)), &t);
        t.expr_type[e] = string_of(&mut t);
        fails(&t, &deps, "negation");
        let mut t = base.clone();
        let e = kind(
            |k| matches!(k, ExprKind::Global(g) if g.item.kind() == elmx_ir::ItemKind::Ctor),
            &t,
        );
        t.expr_type[e] = string_of(&mut t);
        fails(&t, &deps, "constructor");
        // A `case` branch's body, and a constructor's `inst` row (short, and wrong).
        let mut t = base.clone();
        let e = kind(|k| matches!(k, ExprKind::Case { .. }), &t);
        let ExprKind::Case { branches, .. } = t.hir.exprs[e] else { unreachable!() };
        let (_, body) = t.hir.pairs(branches).next().expect("a branch");
        t.expr_type[body] = string_of(&mut t);
        fails(&t, &deps, "`case` branch");
        let ctor = kind(
            |k| matches!(k, ExprKind::Global(g) if g.item.kind() == elmx_ir::ItemKind::Ctor),
            &base,
        );
        let row = base.inst.iter().position(|&(e, _)| e == ctor).expect("a constructor row");
        let mut t = base.clone();
        t.inst[row].1.len = 0;
        fails(&t, &deps, "union parameters");
        let mut t = base.clone();
        let s = string_of(&mut t);
        t.inst_args[t.inst[row].1.start as usize] = s;
        fails(&t, &deps, "constructor");
        // Poison in an accepted module: recheck lets `Error` equal anything, `poison_free` not.
        assert!(elmx_recheck::poison_free(&base).is_ok());
        let mut t = base.clone();
        t.expr_type[ctor] = t.types.intern(TypeNode::Error);
        assert!(elmx_recheck::poison_free(&t).is_err());

        // A class-named union parameter instantiated outside its class.
        let (base, deps) = typed(
            "module Main exposing (..)\n\n\ntype Box number\n    = Box number\n\n\nx =\n    Box 1\n",
        );
        let ctor = kind(
            |k| matches!(k, ExprKind::Global(g) if g.item.kind() == elmx_ir::ItemKind::Ctor),
            &base,
        );
        let row = base.inst.iter().position(|&(e, _)| e == ctor).expect("a constructor row");
        let mut t = base.clone();
        let s = string_of(&mut t);
        t.inst_args[t.inst[row].1.start as usize] = s;
        fails(&t, &deps, "instantiates a Number variable");

        // A lambda whose type does not match its body (in `k = \a b -> a`).
        let (base, deps) = typed(SOUND[1]);
        let mut t = base.clone();
        let e = first(&t, &|k| matches!(k, ExprKind::Lambda { .. }));
        let ExprKind::Lambda { body, .. } = t.hir.exprs[e] else { unreachable!() };
        t.expr_type[body] = string_of(&mut t);
        fails(&t, &deps, "lambda");

        // A parameter recorded at a type its function's type does not take: in a lambda
        // (`\a b -> a`), a top-level definition (`apply f x`) and a `let` function (`id a`).
        let mut t = base.clone();
        let ExprKind::Lambda { params, .. } = t.hir.exprs[e] else { unreachable!() };
        let a = t.hir.at(params, 0);
        t.pat_type[a] = string_of(&mut t);
        fails(&t, &deps, "lambda type");
        let mut t = base.clone();
        let apply = t.hir.defs.iter().find(|d| d.params.len == 2).expect("apply");
        let x = t.hir.at(apply.params, 1);
        t.pat_type[x] = string_of(&mut t);
        fails(&t, &deps, "does not take parameter");

        // M4 CP3 forms (SOUND[5]).
        let (base, deps) = typed(SOUND[5]);
        let defs: Vec<elmx_ir::LetDef> = base.hir.let_defs.iter().copied().collect();
        let local_def = |pred: &dyn Fn(&elmx_ir::LetDef) -> bool| {
            defs.iter().copied().find(|d| d.local.is_some() && pred(d)).expect("a let definition")
        };
        let g = local_def(&|d| d.annotation.is_some());
        let id = local_def(&|d| d.annotation.is_none() && d.params.len > 0);
        let k = local_def(&|d| d.annotation.is_none() && d.params.len == 0);
        let destructuring = defs.iter().find(|d| d.pattern.is_some()).expect("a destructuring");
        let mut t = base.clone();
        let a = t.hir.at(id.params, 0);
        t.pat_type[a] = string_of(&mut t);
        fails(&t, &deps, "local type");
        let (g, id, k) = (g.local.unwrap(), id.local.unwrap(), k.local.unwrap());
        assert!(base.local_quant[id].len == 1 && base.local_quant[g].len == 0);
        let use_of = |t: &TypedIr, l| {
            let e = first(t, &|x| matches!(x, ExprKind::Local(m) if *m == l));
            t.inst.iter().position(|&(u, _)| u == e).expect("a row")
        };
        // A generalized local's row: short, and wrong.
        let mut t = base.clone();
        let row = use_of(&t, id);
        t.inst[row].1.len = 0;
        fails(&t, &deps, "instantiation arguments for local");
        let mut t = base.clone();
        let row = use_of(&t, id);
        let s = string_of(&mut t);
        t.inst_args[t.inst[row].1.start as usize] = s;
        fails(&t, &deps, "used at");
        // Under-generalization: a quantifier dropped (the uses' rows no longer fit).
        let mut t = base.clone();
        t.local_quant[id].len = 0;
        fails(&t, &deps, "instantiation arguments for local");
        // Over-generalization: `k = z` quantified over `z`'s type, and (RTV) `g` quantified
        // over `f`'s `a`.
        for l in [k, g] {
            let mut t = base.clone();
            let v = t.local_type[l];
            let v = match t.types.view(v) {
                elmx_ir::TypeView::Fn(a, _) => a,
                _ => v,
            };
            t.local_quant[l] = elmx_ir::Range::new(t.quants.len() as u32, 1);
            t.quants.push(v);
            fails(&t, &deps, "which a binder in scope fixes");
        }
        // The `let`, a definition's body, a destructuring.
        let mut t = base.clone();
        let e = first(&t, &|x| matches!(x, ExprKind::Let { .. }));
        t.expr_type[e] = string_of(&mut t);
        fails(&t, &deps, "a `let` recorded as");
        let mut t = base.clone();
        let body = defs.iter().find(|d| d.local == Some(id)).unwrap().body;
        t.expr_type[body] = string_of(&mut t);
        fails(&t, &deps, "local type result");
        let mut t = base.clone();
        t.pat_type[destructuring.pattern.unwrap()] = string_of(&mut t);
        fails(&t, &deps, "a destructuring of");
        // Each pattern form.
        type Kind<'a> = &'a dyn Fn(&PatKind) -> bool;
        let kinds: [(Kind, &str); 6] = [
            (&|p| matches!(p, PatKind::Literal(_)), "literal"),
            (&|p| matches!(p, PatKind::Tuple(_)), "is a tuple"),
            (&|p| matches!(p, PatKind::Cons(..)), "is a `::`"),
            (&|p| matches!(p, PatKind::List(_)), "is a list"),
            (&|p| matches!(p, PatKind::Alias(..)), "binds local"),
            (&|p| matches!(p, PatKind::Ctor { .. }), "constructor's union"),
        ];
        for (pred, rule) in kinds {
            let mut t = base.clone();
            let p =
                t.hir.pats.iter_enumerated().find(|(_, k)| pred(k)).map(|(p, _)| p).expect(rule);
            t.pat_type[p] = string_of(&mut t);
            fails(&t, &deps, rule);
        }

        // Over-generalization over a variable of the enclosing top-level group: `k = g` in `f`,
        // where `g` is in `f`'s group and monomorphic in its body, quantified over `g`'s `y`.
        let (base, deps) = typed(
            "module Main exposing (..)\n\n\nf z =\n    let\n        k =\n            g\n    in\n    z\n\n\ng x y =\n    f x\n",
        );
        let k = base.hir.let_defs.iter().find_map(|d| d.local).expect("k");
        let g = elmx_ir::DefIndex(1);
        let y = base.hir.at(base.hir.defs[g].params, 1);
        let mut t = base.clone();
        t.local_quant[k] = elmx_ir::Range::new(t.quants.len() as u32, 1);
        let v = t.pat_type[y];
        t.quants.push(v);
        fails(&t, &deps, "which a binder in scope fixes");
        // Under-generalization of a local with no uses: no row can catch it, the scope does.
        let (base, deps) = typed(
            "module Main exposing (..)\n\n\nx =\n    let\n        id a =\n            a\n    in\n    0\n",
        );
        let id = base.hir.let_defs.iter().find_map(|d| d.local).expect("id");
        assert_eq!(base.local_quant[id].len, 1);
        let mut t = base.clone();
        t.local_quant[id].len = 0;
        fails(&t, &deps, "which no binder in scope fixes");

        // M4 CP4 record forms (SOUND[6]).
        let (base, deps) = typed(SOUND[6]);
        type ExprPred<'a> = &'a dyn Fn(&ExprKind) -> bool;
        let kinds: [(ExprPred, &str); 5] = [
            (&|k| matches!(k, ExprKind::Record(r) if r.len > 0), "a record recorded as"),
            (&|k| matches!(k, ExprKind::Access { .. }), "an access recorded as"),
            (&|k| matches!(k, ExprKind::Accessor(_)), "an accessor recorded as"),
            (&|k| matches!(k, ExprKind::Update { .. }), "an update recorded as"),
            (
                &|k| matches!(k, ExprKind::Global(g) if g.item.kind() == elmx_ir::ItemKind::Alias),
                "constructor",
            ),
        ];
        for (pred, rule) in kinds {
            let mut t = base.clone();
            let e =
                t.hir.exprs.iter_enumerated().find(|(_, k)| pred(k)).map(|(e, _)| e).expect(rule);
            t.expr_type[e] = string_of(&mut t);
            fails(&t, &deps, rule);
        }
        let mut t = base.clone();
        let p = t
            .hir
            .pats
            .iter_enumerated()
            .find(|(_, k)| matches!(k, PatKind::Record(_)))
            .map(|(p, _)| p)
            .unwrap();
        t.pat_type[p] = string_of(&mut t);
        fails(&t, &deps, "is a record of other fields");
        // A record alias constructor's row: short, and against its class-free parameter.
        let ctor = first(
            &base,
            &|k| matches!(k, ExprKind::Global(g) if g.item.kind() == elmx_ir::ItemKind::Alias),
        );
        let row = base.inst.iter().position(|&(e, _)| e == ctor).expect("a row");
        let mut t = base.clone();
        t.inst[row].1.len = 0;
        fails(&t, &deps, "alias parameters");
        let mut t = base.clone();
        let s = string_of(&mut t);
        t.inst_args[t.inst[row].1.start as usize] = s;
        fails(&t, &deps, "constructor");
    });
}

// ---- no depth: recheck walks any type to its leaves (plan E7, "Recheck without depth") ----

/// How many `List`s wrap the innermost non-list of `t`.
fn list_depth(t: &TypedIr, mut ty: TypeId) -> usize {
    let mut n = 0;
    while let TypeView::App(c, [x]) = t.types.view(t.types.unalias(ty))
        && c == TyCon::LIST
    {
        (n, ty) = (n + 1, *x);
    }
    n
}

#[test]
fn types_deeper_than_inference_builds_are_rechecked_whole() {
    // Freeze's module-wide memo shares a node frozen near one root wherever it recurs, so an
    // accepted program can hold a path deeper than `MAX_TYPE_DEPTH`: `w4096 x` is `x` under
    // 4,096 lists, `b` 12,288 deep, and the use `c = b` compares that whole path. (A `w8192`
    // spends inference's work budget.)
    let mut src = String::from("module Main exposing (..)\n\n\nw1 x =\n    [ x ]\n");
    for k in (1..=12).map(|i| 1 << i) {
        src.push_str(&format!("\n\nw{k} =\n    w{0} >> w{0}\n", k / 2));
    }
    src.push_str("\n\na =\n    w4096 (w4096 ())\n\n\nb =\n    w4096 a\n\n\nc =\n    b\n");
    elmx_base::on_big_stack(move || {
        let (t, deps) = typed(&src);
        let b = t.def_scheme[elmx_ir::DefIndex(14)].ty;
        assert_eq!(list_depth(&t, b), 12_288);
        assert!(list_depth(&t, b) > elmx_base::MAX_TYPE_DEPTH as usize);
        assert_eq!(elmx_recheck::recheck(&t, &deps), Ok(()));
    });
}

/// `leaf` under `MAX_TYPE_DEPTH + 1` lists: two of these differ only past the depth.
fn past_depth(t: &mut TypedIr, leaf: TypeNode) -> TypeId {
    let mut ty = t.types.intern(leaf);
    for _ in 0..=elmx_base::MAX_TYPE_DEPTH {
        ty = t.types.intern(TypeNode::App(TyCon::LIST, vec![ty]));
    }
    ty
}

/// The module `f x = x`, `v = f`, `w = f` (`f` annotated with `f_annotation`), typed.
fn identity(f_annotation: &str) -> (TypedIr, Vec<std::sync::Arc<elmx_ir::Interface>>) {
    typed(&format!(
        "module Main exposing (..)\n\n\n{f_annotation}f x =\n    x\n\n\nv =\n    f\n\n\nw =\n    f\n"
    ))
}

/// [`identity`] made monomorphic by hand: `f : param -> param`, its body `x` recorded as
/// `body`, and `v` and `w` (each a use of `f`, with no instantiation arguments) as `use_type`.
fn monomorphic(base: &TypedIr, param: TypeId, body: TypeId, use_type: TypeId) -> TypedIr {
    let mut t = base.clone();
    let f = elmx_ir::DefIndex(0);
    let p = t.hir.at(t.hir.defs[f].params, 0);
    let PatKind::Var(x) = t.hir.pats[p] else { panic!("`x` is a variable pattern") };
    t.pat_type[p] = param;
    t.local_type[x] = param;
    t.expr_type[t.hir.defs[f].body] = body;
    t.def_scheme[f] = elmx_ir::Scheme {
        quant: elmx_ir::Range::new(0, 0),
        ty: t.types.intern(TypeNode::Fn(param, param)),
    };
    for d in [elmx_ir::DefIndex(1), elmx_ir::DefIndex(2)] {
        let use_f = t.hir.defs[d].body;
        t.expr_type[use_f] = use_type;
        let row = t.inst.iter().position(|&(e, _)| e == use_f).expect("a use of `f`");
        t.inst[row].1.len = 0;
        t.def_scheme[d] = elmx_ir::Scheme { quant: elmx_ir::Range::new(0, 0), ty: use_type };
    }
    t
}

#[test]
fn module_types_that_differ_past_the_depth_differ() {
    // `x : List^10,001 ()` recorded as `List^10,001 String`: only `eq` sees it.
    elmx_base::on_big_stack(|| {
        let (base, deps) = identity("");
        let mut t = base.clone();
        let unit = past_depth(&mut t, TypeNode::Unit);
        let string = past_depth(&mut t, TypeNode::App(TyCon::STRING, Vec::new()));
        let v_type = t.types.intern(TypeNode::Fn(unit, unit));
        let t = monomorphic(&t, unit, string, v_type);
        fails(&t, &deps, "scheme result");
    });
}

#[test]
fn a_use_that_differs_from_its_scheme_past_the_depth_differs() {
    // `f : List^10,001 () -> List^10,001 ()` used as `… -> List^10,001 String`: only the scheme
    // walk sees it, at both uses (a failed walk remembers none of the pairs it began).
    elmx_base::on_big_stack(|| {
        let (base, deps) = identity("");
        let mut t = base.clone();
        let unit = past_depth(&mut t, TypeNode::Unit);
        let string = past_depth(&mut t, TypeNode::App(TyCon::STRING, Vec::new()));
        let v_type = t.types.intern(TypeNode::Fn(unit, string));
        let t = monomorphic(&t, unit, unit, v_type);
        let errs = elmx_recheck::recheck(&t, &deps).expect_err("two uses disagree");
        assert_eq!(
            errs.iter().filter(|e| e.message.contains("disagrees with its scheme")).count(),
            2
        );
    });
}

#[test]
fn a_class_that_rejects_a_type_past_the_depth_rejects_it() {
    // `f : comparable -> comparable` used at `List^10,001 (() -> ())`: a function is not
    // comparable, 10,002 levels down; only `admits` sees it.
    elmx_base::on_big_stack(|| {
        let (base, deps) = identity("f : comparable -> comparable\n");
        let mut t = base.clone();
        let unit = t.types.intern(TypeNode::Unit);
        let arg = past_depth(&mut t, TypeNode::Fn(unit, unit));
        let use_type = t.types.intern(TypeNode::Fn(arg, arg));
        let use_f = t.hir.defs[elmx_ir::DefIndex(1)].body;
        t.expr_type[use_f] = use_type;
        let row = t.inst.iter().position(|&(e, _)| e == use_f).expect("`v`'s use of `f`");
        t.inst_args[t.inst[row].1.start as usize] = arg;
        let v = &mut t.def_scheme[elmx_ir::DefIndex(1)];
        (v.ty, v.quant.len) = (use_type, 0);
        fails(&t, &deps, "instantiates a Comparable variable");
    });
}
