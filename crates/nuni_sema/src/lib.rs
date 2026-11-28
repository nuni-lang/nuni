//! Semantic analysis of one module: canonicalization, type inference and interface
//! extraction. Pure: no IO, and other modules are seen only through their interfaces.
//!
//! [`analyze`] always produces an interface and a typed IR, even for a broken module:
//! erroneous parts carry the poison type, so dependents can keep checking (I6).

pub mod canon;
pub mod infer;
mod types;

use std::sync::Arc;

use nuni_base::hash::FxHashMap as HashMap;
use nuni_base::{Diagnostic, FileId, Interner, ModuleId, Phase, Symbol};
use nuni_ir::{
    IAlias, IBinop, ICtor, IUnion, IValue, Interface, ItemKind, ItemRef, Scheme, TypeId, TypeNode,
    TypeTable, TypeView, TypedIr, Visibility,
};
use nuni_syntax::SyntaxTree;

/// One import of a module, in the driver's order: the default imports, then the written ones
/// in source order.
#[derive(Clone, Copy, Debug)]
pub struct Import<'a> {
    /// The imported module.
    pub module: ModuleId,
    /// Its interface; `None` for a kernel module (`Elm.Kernel.X`), which brings no names.
    pub interface: Option<&'a Interface>,
}

/// What [`analyze`] reads.
pub struct ModuleInput<'a> {
    /// The module's session ID.
    pub module: ModuleId,
    /// Its file, for spans.
    pub file: FileId,
    /// The source bytes the tree spans.
    pub source: &'a [u8],
    /// The parsed tree, with name symbols remapped to session IDs.
    pub tree: &'a SyntaxTree,
    /// The session interner (read-only).
    pub interner: &'a Interner,
    /// The module's canonical name (an application's package is `author/project`, as Elm's).
    pub canonical: nuni_ir::ModuleName,
    /// Whether its package is a kernel package (it may refer to `Elm.Kernel.*`).
    pub kernel: bool,
    /// The default imports it gets ([`default_imports`], or none without elm/core).
    pub defaults: &'a [ImportSpec],
    /// Its imports, resolved: one per default import, then one per written `import`. A
    /// shorter list (a module whose imports were not resolved) leaves the rest out.
    pub imports: &'a [Import<'a>],
    /// The last phase to run: through `Names`, inference is skipped and every type is the
    /// poison type (the driver's `Options::through`, plan M3-D1).
    pub through: Phase,
    /// The session's field rank ([`field_rank`]): record fields unify in name order (I12).
    pub field_rank: &'a [u32],
}

/// Every symbol's position among the session's symbols ordered by their strings (bytewise, as
/// Elm orders record fields), indexed by symbol. Computed once per session, after the interner
/// is complete.
pub fn field_rank(interner: &Interner) -> Vec<u32> {
    let n = interner.len();
    let mut order: Vec<u32> = (0..n as u32).collect();
    order.sort_unstable_by(|&a, &b| {
        interner
            .resolve(Symbol::from_raw(a))
            .as_bytes()
            .cmp(interner.resolve(Symbol::from_raw(b)).as_bytes())
    });
    let mut rank = vec![0; n];
    for (i, &s) in order.iter().enumerate() {
        rank[s as usize] = i as u32;
    }
    rank
}

/// What [`analyze`] produces.
#[derive(Debug)]
pub struct ModuleOutput {
    /// The interface importers see.
    pub interface: Arc<Interface>,
    /// The typed IR.
    pub typed: TypedIr,
    /// Names and Types diagnostics (and Syntax ones Elm reports late, such as annotation
    /// name mismatches).
    pub diagnostics: Vec<Diagnostic>,
}

/// An import Elm adds to every module outside elm/core (`Elm/Compiler/Imports.hs`), before
/// the module's own imports.
#[derive(Clone, Copy, Debug)]
pub struct ImportSpec {
    /// The imported module.
    pub module: &'static str,
    /// Its alias.
    pub alias: Option<&'static str>,
    /// `exposing (..)`.
    pub open: bool,
    /// Exposed types, each with whether its constructors come too (`Maybe(..)`).
    pub types: &'static [(&'static str, bool)],
    /// Exposed operators.
    pub operators: &'static [&'static str],
}

const fn spec(
    module: &'static str,
    alias: Option<&'static str>,
    types: &'static [(&'static str, bool)],
) -> ImportSpec {
    ImportSpec { module, alias, open: false, types, operators: &[] }
}

const DEFAULT_IMPORTS: [ImportSpec; 11] = [
    ImportSpec { open: true, ..spec("Basics", None, &[]) },
    spec("Debug", None, &[]),
    ImportSpec { operators: &["::"], ..spec("List", None, &[]) },
    spec("Maybe", None, &[("Maybe", true)]),
    spec("Result", None, &[("Result", true)]),
    spec("String", None, &[("String", false)]),
    spec("Char", None, &[("Char", false)]),
    spec("Tuple", None, &[]),
    spec("Platform", None, &[("Program", false)]),
    spec("Platform.Cmd", Some("Cmd"), &[("Cmd", false)]),
    spec("Platform.Sub", Some("Sub"), &[("Sub", false)]),
];

/// The imports every module of `package` gets implicitly: none in elm/core
/// (`Parse/Module.hs:80`), Elm's eleven defaults elsewhere. The driver builds the import graph
/// from them and canonicalization resolves names with them, so the two agree.
pub fn default_imports(package: &str) -> &'static [ImportSpec] {
    if package == "elm/core" { &[] } else { &DEFAULT_IMPORTS }
}

/// Canonicalizes, infers and extracts the interface of one module.
pub fn analyze(input: &ModuleInput<'_>) -> ModuleOutput {
    let (hir, mut diagnostics) = canon::canonicalize(input);
    let typed = if input.through >= Phase::Types {
        let (typed, type_diags) = infer::infer(
            hir,
            input.file,
            input.interner,
            input.field_rank,
            interfaces(input),
            &tycons(input),
        );
        diagnostics.extend(type_diags);
        typed
    } else {
        infer::untyped(hir)
    };
    let interface = interface(input, &typed);
    ModuleOutput { interface: Arc::new(interface), typed, diagnostics }
}

/// The interfaces of a module's imports, by module.
fn interfaces<'a>(input: &ModuleInput<'a>) -> HashMap<ModuleId, &'a Interface> {
    input.imports.iter().filter_map(|i| Some((i.module, i.interface?))).collect()
}

/// Resolves type heads to canonical names, for inference.
fn tycons<'a>(
    input: &'a ModuleInput<'a>,
) -> impl Fn(&nuni_ir::Hir, nuni_ir::GlobalRef) -> nuni_ir::TyCon + 'a {
    let ifaces = interfaces(input);
    move |hir, g| types::tycon(hir, &ifaces, input.module, input.canonical, g)
}

/// Copies the types the schemes of `values` reach from the module's table, once each and
/// with sharing preserved, rewriting the schemes to the new IDs: the start of the interface's
/// table. Linear in the types reached.
fn scheme_types(
    module: &TypeTable,
    module_quants: &[TypeId],
    values: &mut [IValue],
) -> (Vec<TypeNode>, Vec<TypeId>) {
    fn copy(
        src: &TypeTable,
        out: &mut Vec<TypeNode>,
        map: &mut [Option<TypeId>],
        id: TypeId,
    ) -> TypeId {
        if let Some(t) = map[id.0 as usize] {
            return t;
        }
        let node = match src.view(id) {
            TypeView::App(c, args) => {
                TypeNode::App(c, args.iter().map(|&a| copy(src, out, map, a)).collect())
            }
            TypeView::Tuple(xs) => {
                TypeNode::Tuple(xs.iter().map(|&a| copy(src, out, map, a)).collect())
            }
            TypeView::Record { fields, ext, written_ext } => {
                TypeNode::Record(Box::new(nuni_ir::RecordType {
                    fields: fields.iter().map(|&(f, t)| (f, copy(src, out, map, t))).collect(),
                    ext: ext.map(|e| copy(src, out, map, e)),
                    written_ext,
                }))
            }
            TypeView::Alias { con, args, actual } => {
                TypeNode::Alias(Box::new(nuni_ir::AliasType {
                    con,
                    args: args.iter().map(|&x| copy(src, out, map, x)).collect(),
                    actual: copy(src, out, map, actual),
                }))
            }
            TypeView::Fn(a, b) => {
                let a = copy(src, out, map, a);
                TypeNode::Fn(a, copy(src, out, map, b))
            }
            leaf @ (TypeView::Var { .. } | TypeView::Unit | TypeView::Error) => leaf.to_node(),
        };
        // Distinct source nodes map to distinct copies, so no dedup is needed.
        let t = TypeId(out.len() as u32);
        out.push(node);
        map[id.0 as usize] = Some(t);
        t
    }
    let mut out = Vec::new();
    let mut map = vec![None; module.len()];
    let mut quants = Vec::new();
    for v in values {
        let s = v.scheme;
        let start = quants.len() as u32;
        for &q in &module_quants[s.quant.as_usize()] {
            quants.push(copy(module, &mut out, &mut map, q));
        }
        v.scheme = Scheme {
            quant: nuni_ir::Range { start, len: s.quant.len },
            ty: copy(module, &mut out, &mut map, s.ty),
        };
    }
    (out, quants)
}

/// The interface: every value (exposed or not, so item indices are the home module's), the
/// unions, constructors, aliases and exposed operators, with their types in one table holding
/// only what they reach; `by_name` lists what importers may name.
fn interface(input: &ModuleInput<'_>, typed: &TypedIr) -> Interface {
    let hir = &typed.hir;
    let ifaces = interfaces(input);
    // The values' schemes first, by a plain copy: their nodes come from the module's
    // hash-consed table, so they are distinct and need no hashing. Declared types are interned
    // into the same table after them (only a module that declares types pays for the index).
    let mut values: Vec<IValue> = Vec::with_capacity(hir.defs.len() + hir.other_values.len());
    for (i, d) in hir.defs.iter_enumerated() {
        values.push(IValue { name: d.name, scheme: typed.def_scheme[i], exposed: d.exposed });
    }
    // Then ports and effect functions (value `defs.len() + k`).
    for (o, &scheme) in hir.other_values.iter().zip(&typed.other_scheme) {
        values.push(IValue { name: o.name, scheme, exposed: o.exposed });
    }
    let (nodes, quants) = scheme_types(&typed.types, &typed.quants, &mut values);
    let mut b = types::TypeBuilder::with_table(
        hir,
        &ifaces,
        input.module,
        input.interner,
        input.canonical,
        TypeTable::from_distinct(nodes),
    );

    let mut ctors = Vec::new();
    let mut unions = Vec::new();
    for (u, d) in hir.unions.iter().enumerate() {
        let mut ids = Vec::new();
        for (tag, c) in d.ctors.iter().enumerate() {
            let args = hir.extra(c.args).iter().map(|&a| b.ann(nuni_ir::AnnId(a))).collect();
            ids.push(ctors.len() as u32);
            ctors.push(ICtor { name: c.name, union: u as u32, tag: tag as u32, args });
        }
        unions.push(IUnion {
            name: d.name,
            params: d.params.clone(),
            ctors: ids,
            visibility: d.visibility,
        });
    }
    let aliases: Vec<IAlias> = hir
        .aliases
        .iter()
        .map(|a| IAlias {
            name: a.name,
            params: a.params.clone(),
            body: b.ann(a.body),
            record_fields: a.record_fields.clone(),
            exposed: a.exposed,
        })
        .collect();

    let mut binops: Vec<IBinop> = hir
        .binops
        .iter()
        .filter(|op| op.exposed)
        .filter_map(|op| {
            let func = hir.defs.iter().position(|d| d.name == op.func)? as u32;
            Some(IBinop { name: op.name, func, assoc: op.assoc, prec: op.prec })
        })
        .collect();
    binops.sort_by_key(|op| op.name);

    // What importers may name.
    let mut by_name: Vec<(Symbol, ItemRef)> = Vec::new();
    for (i, v) in values.iter().enumerate() {
        if v.exposed {
            by_name.push((v.name, ItemRef::new(ItemKind::Value, i as u32)));
        }
    }
    for (i, u) in unions.iter().enumerate() {
        if u.visibility != Visibility::Private {
            by_name.push((u.name, ItemRef::new(ItemKind::Union, i as u32)));
        }
        if u.visibility == Visibility::Open {
            for &c in &u.ctors {
                by_name.push((ctors[c as usize].name, ItemRef::new(ItemKind::Ctor, c)));
            }
        }
    }
    for (i, a) in aliases.iter().enumerate() {
        if a.exposed {
            by_name.push((a.name, ItemRef::new(ItemKind::Alias, i as u32)));
        }
    }
    by_name.sort_by_key(|&(s, r)| (s, r.kind() as u8, r.index()));
    by_name.dedup();
    Interface {
        module: input.module,
        canonical: input.canonical,
        values,
        ctors,
        unions,
        aliases,
        binops,
        by_name,
        types: Arc::new(b.into_table().freeze()),
        quants,
    }
}

#[cfg(test)]
mod tests {
    //! Inference through the whole module pipeline. Expected values come from Elm 0.19.1's
    //! `compiler/src/Type/Unify.hs` (`unifyFlexSuper`, `combineRigidSupers`,
    //! `atomMatchesSuper`), not from this crate.

    use nuni_base::{DiagKind, FileId, Interner, ModuleId, Phase, codes};

    /// `src` parsed and analyzed through Main as module `module`, with no imports: the output,
    /// the interner and the parser's diagnostics.
    fn analyze_src(
        src: &str,
        module: &str,
    ) -> (crate::ModuleOutput, Interner, Vec<nuni_base::Diagnostic>) {
        let text = nuni_syntax::SourceText::new(src.as_bytes().to_vec()).unwrap();
        let (mut tree, local) = nuni_syntax::parse(
            nuni_syntax::lex(&text, FileId(0)),
            FileId(0),
            nuni_syntax::ParseOptions::default(),
        );
        let mut interner = Interner::new();
        tree.name_syms.remap(&interner.merge(&local));
        let canonical = nuni_ir::ModuleName {
            author: interner.intern("author"),
            project: interner.intern("project"),
            module: interner.intern(module),
        };
        let input = crate::ModuleInput {
            module: ModuleId(0),
            file: FileId(0),
            tree: &tree,
            interner: &interner,
            canonical,
            through: Phase::Main,
            source: src.as_bytes(),
            kernel: false,
            defaults: &[],
            imports: &[],
            field_rank: &crate::field_rank(&interner),
        };
        let out = crate::analyze(&input);
        (out, interner, tree.diagnostics)
    }

    /// Every definition's displayed type, and the diagnostics.
    fn infer(src: &str) -> (Vec<String>, Vec<nuni_base::Diagnostic>) {
        let (out, interner, mut diags) = analyze_src(src, "Main");
        diags.extend(out.diagnostics);
        let t = &out.typed;
        let types = t
            .hir
            .defs
            .iter_enumerated()
            .map(|(i, d)| {
                format!(
                    "{} : {}",
                    interner.resolve(d.name),
                    nuni_ir::display_type(&t.types, t.def_scheme[i].ty, &interner)
                )
            })
            .collect();
        (types, diags)
    }

    fn type_errors(d: &[nuni_base::Diagnostic]) -> usize {
        d.iter().filter(|d| d.phase == Phase::Types && d.kind == DiagKind::Error).count()
    }

    use nuni_base::on_big_stack;

    #[test]
    fn by_name_lists_only_exposed_values() {
        let src = "module M exposing (shown)\n\n\nshown =\n    1\n\n\nhidden =\n    2\n";
        let (out, interner, _) = analyze_src(src, "M");
        let iface = out.interface;
        let names: Vec<&str> = iface.by_name.iter().map(|(s, _)| interner.resolve(*s)).collect();
        assert_eq!(names, ["shown"]);
        assert_eq!(iface.values.len(), 2, "every definition keeps its value index");
        assert_eq!(iface.by_name[0].1, nuni_ir::ItemRef::new(nuni_ir::ItemKind::Value, 0));
    }

    /// The fields (by name, with their types) and the extension, if any, of the record the
    /// alias `name` stands for, as the module's interface holds it (built by `TypeBuilder`).
    fn alias_record(src: &str, name: &str) -> (Vec<(String, String)>, Option<String>) {
        let (out, interner, _) = analyze_src(src, "Main");
        let iface = &out.interface;
        let alias = iface.aliases.iter().find(|a| interner.resolve(a.name) == name);
        let mut a = alias.expect("the alias exists").body;
        while let nuni_ir::TypeView::Alias { actual, .. } = iface.types.view(a) {
            a = actual;
        }
        let nuni_ir::TypeView::Record { fields, ext, .. } = iface.types.view(a) else {
            panic!("a record")
        };
        let show = |ty| nuni_ir::display_type(&iface.types, ty, &interner);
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
            let (out, _, syntax) = analyze_src(src, "Main");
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
        let (out, interner, _) = analyze_src(src, "Main");
        let (iface, typed) = (&out.interface, &out.typed);
        assert!(
            iface.types.len() < typed.types.len(),
            "{} vs {}",
            iface.types.len(),
            typed.types.len()
        );
        for (i, v) in iface.values.iter().enumerate() {
            let module_ty = nuni_ir::display_type(
                &typed.types,
                typed.def_scheme[nuni_ir::DefIndex(i as u32)].ty,
                &interner,
            );
            assert_eq!(nuni_ir::display_type(&iface.types, v.scheme.ty, &interner), module_ty);
            // The same quantifiers, in the same order, copied into the interface's pool.
            let show = |table, qs: &[nuni_ir::TypeId]| -> Vec<String> {
                qs.iter().map(|&q| nuni_ir::display_type(table, q, &interner)).collect()
            };
            let module_scheme = typed.def_scheme[nuni_ir::DefIndex(i as u32)];
            assert_eq!(
                show(&iface.types, iface.quantifiers(v.scheme)),
                show(&typed.types, typed.quantifiers(module_scheme))
            );
        }
    }

    #[test]
    fn number_meets_comparable_as_number() {
        let (t, d) = infer("f : comparable -> comparable\nf x =\n    x\n\ng =\n    f 1\n");
        assert_eq!(t, ["f : comparable -> comparable", "g : number"]);
        assert!(d.is_empty(), "{d:?}");
    }

    #[test]
    fn appendable_admits_string() {
        let (t, d) = infer("f : appendable -> appendable\nf x =\n    x\n\ng =\n    f \"s\"\n");
        assert_eq!(t[1], "g : String");
        assert!(d.is_empty(), "{d:?}");
    }

    #[test]
    fn comparable_meets_appendable_as_compappend() {
        let src = "f : comparable -> comparable\nf x =\n    x\n\nh : appendable -> appendable\nh x =\n    x\n\nk x =\n    f (h x)\n";
        let (t, d) = infer(src);
        assert_eq!(t[2], "k : compappend -> compappend");
        assert!(d.is_empty(), "{d:?}");
    }

    #[test]
    fn number_and_appendable_do_not_meet() {
        let src = "f : number -> number\nf x =\n    x\n\nh : appendable -> appendable\nh x =\n    x\n\nk x =\n    f (h x)\n";
        let (_, d) = infer(src);
        assert_eq!(type_errors(&d), 1, "{d:?}");
        assert!(d.iter().any(|d| d.code == codes::TYPE_MISMATCH));
    }

    #[test]
    fn a_rigid_compappend_satisfies_comparable() {
        let src = "g : comparable -> comparable\ng x =\n    x\n\nf : compappend -> compappend\nf x =\n    g x\n";
        let (t, d) = infer(src);
        assert_eq!(t[1], "f : compappend -> compappend");
        assert!(d.is_empty(), "{d:?}");
    }

    #[test]
    fn a_rigid_number_does_not_satisfy_appendable() {
        let src =
            "h : appendable -> appendable\nh x =\n    x\n\nf : number -> number\nf x =\n    h x\n";
        assert_eq!(type_errors(&infer(src).1), 1);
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
        // Elm crashes on this (`Type/Type.hs:413`); nuni reports it at the annotation.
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
        // loops forever; nuni stops at the type-depth limit.
        on_big_stack(|| {
            let src = "type U\n    = U\n\n\nf : { a | x : U } -> { a | y : U } -> U\nf p q =\n    U\n\n\ng r =\n    f r r\n";
            let (_, d) = infer(src);
            assert!(d.iter().any(|d| d.code == codes::TYPE_DEPTH_LIMIT), "{d:?}");
        });
    }

    #[test]
    fn a_let_annotation_variable_may_not_escape() {
        // `a` would stand for `y`'s type, which is fixed outside `g` (Elm crashes here).
        let src =
            "f y =\n    let\n        g : a -> a\n        g x =\n            y\n    in\n    g\n";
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
        assert_eq!(t, ["h : a -> ( a, number )"]);
    }

    #[test]
    fn an_annotation_permits_polymorphic_recursion_through_another_definition() {
        // regress: M4-ACC-F1. Its own body uses `f` at its rigid type, as Elm does.
        let (_, d) = infer("f : a -> a\nf x =\n    (\\_ -> x) (f 1)\n");
        assert_eq!(d.len(), 1, "{d:?}");
        let (t, d) =
            infer("f : a -> a\nf x =\n    (\\_ -> x) (h 1)\n\n\nh : b -> b\nh y =\n    f y\n");
        assert_eq!(t, ["f : a -> a", "h : b -> b"]);
        assert!(d.is_empty(), "{d:?}");
        // Without the annotation, the recursive use fixes the parameter's type.
        let (t, d) = infer("g x =\n    (\\_ -> x) (g 1)\n");
        assert_eq!(t, ["g : number -> number"]);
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
}
