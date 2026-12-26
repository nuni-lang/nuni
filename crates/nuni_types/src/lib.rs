//! Types over the HIR of one module: inference, exhaustiveness, the `main` checks, then
//! interface extraction, Elm's phases after canonicalization in its order (`Compile.hs:42`
//! `compile`: `:65` `typeCheck`, `:75` `nitpick`, `:85` `optimize`, whose `main` checks are
//! the only part nuni has; the interface as `Elm/Interface.hs:75` `fromModule`). Pure: no IO,
//! no syntax (the crate graph forbids `nuni_syntax`), and other modules are seen only through
//! their interfaces.
//!
//! [`check`] always produces an interface and a typed IR, even for a broken module:
//! erroneous parts carry the poison type, so dependents can keep checking (I6). Where Elm
//! stops at a phase's first failure, nuni runs each later phase over what is sound and lets
//! the driver's verdict pick.

mod elm_compat;
mod infer;
mod kinds;
mod marks;
mod messages;
mod mismatch;
mod patterns;

use std::sync::Arc;

use nuni_base::hash::FxHashMap as HashMap;
use nuni_base::{ByteRange, DiagKind, Diagnostic, FileId, Interner, ModuleId, Phase, Span, Symbol, codes};
use nuni_ir::builder::{TypeBuilder, tycon};
use nuni_ir::{
    CoreClass,
    Hir, IAlias, IBinop, IClass, ICtor, IInstance, IMethod, IUnion, IValue, Import, Interface, inside,
    ItemKind, ItemRef, Scheme, TypeId, TypeNode, TypeTable, TypeView, TypedIr, Visibility,
};

/// What [`check`] reads besides the HIR.
pub struct TypesInput<'a> {
    /// The module's session ID.
    pub module: ModuleId,
    /// Its file, for spans.
    pub file: FileId,
    /// The session interner (read-only).
    pub interner: &'a Interner,
    /// The module's canonical name.
    pub canonical: nuni_ir::ModuleName,
    /// Its imports, resolved, as canonicalization saw them.
    pub imports: &'a [Import<'a>],
    /// The interfaces of every module it depends on, directly or not: the instances it sees
    /// (`language.md`, *Type classes*: instances are global).
    pub deps: &'a [&'a Interface],
    /// The last phase to run: through `Names`, inference is skipped and every type is the
    /// poison type (the driver's `Options::through`, plan M3-D1).
    pub through: Phase,
    /// The session's field rank ([`field_rank`]): record fields unify in name order (I12).
    pub field_rank: &'a [u32],
}

/// What [`check`] produces.
#[derive(Debug)]
pub struct ModuleOutput {
    /// The interface importers see.
    pub interface: Arc<Interface>,
    /// The typed IR.
    pub typed: TypedIr,
    /// Canonicalization's diagnostics, then this crate's (Types, Patterns, Main).
    pub diagnostics: Vec<Diagnostic>,
}

/// Infers the types of a canonicalized module, checks its patterns and its `main`, and
/// extracts its interface. The diagnostics are canonicalization's (`canon`), then this
/// crate's; with an error among canonicalization's, a Patterns check that runs out of budget
/// ends without a `Limit`, which would hide that error's verdict.
pub fn check(hir: Hir, canon: Vec<Diagnostic>, input: &TypesInput<'_>) -> ModuleOutput {
    let ifaces = interfaces(input);
    let mut diagnostics = canon;
    let before = diagnostics.len();
    let kind_input =
        kinds::Input { hir: &hir, ifaces: &ifaces, interner: input.interner, file: input.file };
    let (kinds, kind_errors) = kinds::declarations(&kind_input);
    let typed = if input.through >= Phase::Types && !kind_errors.is_empty() {
        // Inference trusts every declared type to be well-kinded.
        diagnostics.extend(kind_errors);
        infer::untyped(hir)
    } else if input.through >= Phase::Types {
        let tycon = |hir: &Hir, g| tycon(hir, &ifaces, input.module, input.canonical, g);
        let home = infer::Home { file: input.file, canonical: input.canonical, tycon: &tycon };
        let (typed, type_diags) = infer::infer(
            hir,
            &kinds,
            home,
            input.interner,
            input.field_rank,
            &ifaces,
            input.imports,
        );
        // A method that does not even mention its class's variable was reported as that.
        let said: Vec<Span> = diagnostics
            .iter()
            .filter(|d| d.code == codes::CLASS_VARIABLE)
            .map(|d| d.primary)
            .collect();
        diagnostics.extend(
            type_diags
                .into_iter()
                .filter(|d| d.code != codes::CLASS_VARIABLE || !said.contains(&d.primary)),
        );
        typed
    } else {
        infer::untyped(hir)
    };
    if input.through >= Phase::Patterns {
        let tainted = tainted(&typed.types);
        let earlier_errors = diagnostics.iter().any(|d| d.kind == DiagKind::Error);
        diagnostics.extend(patterns::check(&patterns::Input {
            typed: &typed,
            file: input.file,
            interner: input.interner,
            imports: &ifaces,
            tainted: &tainted,
            earlier_errors,
        }));
        if input.through >= Phase::Main {
            diagnostics.extend(elm_compat::check_main(
                &typed,
                input.file,
                input.interner,
                &tainted,
                infer::core_class(&ifaces, CoreClass::Num),
                earlier_errors || !typed.hir.flagged.is_empty(),
            ));
        }
    }
    let mut own = diagnostics.split_off(before);
    let flagged = &typed.hir.flagged;
    own.retain(|d| !inside(flagged, ByteRange::new(d.primary.start, d.primary.end)));
    diagnostics.append(&mut own);
    let (interface, cut) = interface(input, &ifaces, &typed, &kinds);
    // The interface's builder cut a declared type at the depth: one `Limit`, unless inference
    // already reported the depth (the same type, seen through an annotation).
    let reported =
        diagnostics.iter().any(|d| d.phase == Phase::Types && d.code == codes::TYPE_DEPTH_LIMIT);
    if let Some(a) = cut
        && input.through >= Phase::Types
        && !reported
    {
        let span = typed.hir.ann_span[a].in_file(input.file);
        let msg = nuni_base::TYPE_DEPTH_MESSAGE;
        diagnostics.push(Diagnostic::limit(Phase::Types, codes::TYPE_DEPTH_LIMIT, span, msg));
    }
    ModuleOutput { interface: Arc::new(interface), typed, diagnostics }
}

/// Every symbol's position among the session's symbols ordered by their strings (bytewise, as
/// Elm orders record fields: its names are UTF-8 compared bytewise, `Data/Utf8.hs:266`),
/// indexed by symbol. Computed once per session, after the interner is complete.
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

/// The work allowed per node a phase counts; inference also adds it per node of an imported
/// type it converts.
pub(crate) const WORK_PER_NODE: u64 = 64;

/// A phase's work budget over the `nodes` it counts in the module (I5; Elm has none): a
/// constant per node, with a floor for the smallest modules. Inference counts expressions,
/// annotations and patterns; the pattern checker, expressions and patterns.
pub(crate) fn work_budget(nodes: usize) -> u64 {
    WORK_PER_NODE * nodes as u64 + 100_000
}

/// Per type of the module's table, whether the poison type is in it (a node's children
/// precede it).
pub(crate) fn tainted(types: &TypeTable) -> Vec<bool> {
    let mut bad: Vec<bool> = Vec::with_capacity(types.len());
    for i in 0..types.len() {
        let b = |t: &TypeId| bad[t.0 as usize];
        let v = match types.view(TypeId(i as u32)) {
            TypeView::Error => true,
            TypeView::Var { .. } | TypeView::Unit => false,
            TypeView::Fn(a, r) => b(&a) || b(&r),
            TypeView::App(_, xs) | TypeView::Tuple(xs) => xs.iter().any(b),
            TypeView::VarApp(f, xs) => b(&f) || xs.iter().any(b),
            TypeView::Record { fields, ext, .. } => {
                fields.iter().any(|(_, t)| b(t)) || ext.as_ref().is_some_and(b)
            }
            TypeView::Alias { args, actual, .. } => b(&actual) || args.iter().any(b),
        };
        bad.push(v);
    }
    bad
}

/// The interfaces of a module's imports and dependencies, by module.
fn interfaces<'a>(input: &TypesInput<'a>) -> HashMap<ModuleId, &'a Interface> {
    let imports = input.imports.iter().filter_map(|i| Some((i.module, i.interface?)));
    imports.chain(input.deps.iter().map(|&i| (i.module, i))).collect()
}

/// Copies the types `schemes` (the typed IR's) reach from the module's table, once each and
/// with sharing preserved, rewriting the schemes to the new IDs and their contexts to a pool of
/// their own: the start of the interface's table, its quantifiers and its predicates. Linear in
/// the types reached.
fn scheme_types<'s>(
    typed: &TypedIr,
    schemes: impl Iterator<Item = &'s mut Scheme>,
) -> (Vec<TypeNode>, Vec<TypeId>, Vec<nuni_ir::Pred>) {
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
            TypeView::VarApp(f, args) => {
                let f = copy(src, out, map, f);
                TypeNode::VarApp(f, args.iter().map(|&a| copy(src, out, map, a)).collect())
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
    let module = &typed.types;
    let mut out = Vec::new();
    let mut map = vec![None; module.len()];
    let (mut quants, mut preds) = (Vec::new(), Vec::new());
    for scheme in schemes {
        let s = *scheme;
        let quant = typed.quantifiers(s).iter().map(|&q| copy(module, &mut out, &mut map, q));
        let quant = nuni_base::Range::push(&mut quants, quant.collect::<Vec<_>>());
        let context = nuni_base::Range::push(&mut preds, typed.context(s).iter().copied());
        *scheme = Scheme { quant, context, ty: copy(module, &mut out, &mut map, s.ty) };
    }
    (out, quants, preds)
}

/// The interface: every value (exposed or not, so item indices are the home module's), the
/// unions, constructors, aliases, exposed operators, classes, methods and instances, with
/// their types in one table holding
/// only what they reach; `by_name` lists what importers may name. Also returned: the
/// annotation where the builder first cut at the depth, if any.
fn interface(
    input: &TypesInput<'_>,
    ifaces: &HashMap<ModuleId, &Interface>,
    typed: &TypedIr,
    kinds: &kinds::Kinds,
) -> (Interface, Option<nuni_ir::AnnId>) {
    let hir = &typed.hir;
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
    let mut methods = Vec::new();
    let classes: Vec<IClass> = hir
        .classes
        .iter()
        .enumerate()
        .map(|(c, d)| {
            let ids = d.methods.iter().map(|m| {
                let scheme = typed.method_scheme[methods.len()];
                let default = m.default.map(|d| d.0);
                methods.push(IMethod { name: m.name, class: c as u32, scheme, default });
                methods.len() as u32 - 1
            });
            IClass {
                name: d.name,
                var: d.var,
                kind: kinds.class(c),
                supers: d.supers.iter().map(|s| s.class).collect(),
                methods: ids.collect(),
                visibility: d.visibility,
            }
        })
        .collect();
    let schemes = values.iter_mut().map(|v| &mut v.scheme);
    let (nodes, quants, preds) =
        scheme_types(typed, schemes.chain(methods.iter_mut().map(|m| &mut m.scheme)));
    let mut b = TypeBuilder::with_table(
        hir,
        ifaces,
        input.module,
        input.canonical,
        TypeTable::from_distinct(nodes),
    );

    let mut ctors = Vec::new();
    let mut unions = Vec::new();
    for (u, d) in hir.unions.iter().enumerate() {
        let mut ids = Vec::new();
        for (tag, c) in d.ctors.iter().enumerate() {
            let args = hir.ids(c.args).map(|a| b.ann(a)).collect();
            ids.push(ctors.len() as u32);
            ctors.push(ICtor { name: c.name, union: u as u32, tag: tag as u32, args });
        }
        unions.push(IUnion {
            name: d.name,
            params: d.params.clone(),
            kinds: kinds.union(u),
            ctors: ids,
            visibility: d.visibility,
        });
    }
    let aliases: Vec<IAlias> = hir
        .aliases
        .iter()
        .enumerate()
        .map(|(i, a)| IAlias {
            name: a.name,
            params: a.params.clone(),
            kinds: kinds.alias(i),
            body: b.ann(a.body),
            record_fields: a.record_fields.clone(),
            exposed: a.exposed,
        })
        .collect();
    let instances: Vec<IInstance> = hir
        .instances
        .iter()
        .map(|i| IInstance {
            class: i.class,
            head: tycon(hir, ifaces, input.module, input.canonical, i.head),
            arity: i.vars.len() as u32,
            context: i
                .context
                .iter()
                .map(|c| (c.class, i.vars.iter().position(|&v| v == c.var).unwrap_or(0) as u32))
                .collect(),
            methods: i.methods.iter().map(|&(m, d)| (m, d.0)).collect(),
            derived: false,
        })
        .chain(typed.derived.iter().map(|d| {
            let item = ItemRef::new(ItemKind::Union, d.union);
            let head = nuni_ir::GlobalRef { module: input.module, item };
            IInstance {
                class: d.class,
                head: tycon(hir, ifaces, input.module, input.canonical, head),
                arity: hir.unions[d.union as usize].params.len() as u32,
                context: d.context.clone(),
                methods: Vec::new(),
                derived: true,
            }
        }))
        .collect();

    let mut binops: Vec<IBinop> = hir
        .binops
        .iter()
        .filter(|op| op.exposed)
        .filter_map(|op| {
            let value = hir.defs.iter().zip(0..).find_map(|(d, k)| {
                (d.owner == nuni_ir::Owner::Module && d.name == op.func)
                    .then(|| ItemRef::new(ItemKind::Value, k))
            });
            let method = || {
                let k = hir.methods().position(|m| m.name == op.func)?;
                Some(ItemRef::new(ItemKind::Method, k as u32))
            };
            let func = value.or_else(method)?;
            Some(IBinop { name: op.name, func, assoc: op.assoc, prec: op.prec })
        })
        .collect();
    binops.sort_by_key(|op| op.name);

    let by_name = importable(&values, &unions, &ctors, &aliases, &classes, &methods);
    let cut = b.cut();
    let interface = Interface {
        module: input.module,
        canonical: input.canonical,
        values,
        ctors,
        unions,
        aliases,
        binops,
        classes,
        methods,
        instances,
        by_name,
        types: Arc::new(b.into_table().freeze()),
        quants,
        preds,
    };
    (interface, cut)
}

/// What importers may name: the exposed values and aliases, the unions and classes not private
/// and the constructors and methods of the open ones, sorted by symbol for lookup (Elm
/// restricts by the exports: `Elm/Interface.hs:86` `restrict`, `:101` `restrictUnions`, `:119`
/// `restrictAliases`).
fn importable(
    values: &[IValue],
    unions: &[IUnion],
    ctors: &[ICtor],
    aliases: &[IAlias],
    classes: &[IClass],
    methods: &[IMethod],
) -> Vec<(Symbol, ItemRef)> {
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
    for (i, c) in classes.iter().enumerate() {
        if c.visibility != Visibility::Private {
            by_name.push((c.name, ItemRef::new(ItemKind::Class, i as u32)));
        }
        if c.visibility == Visibility::Open {
            for &m in &c.methods {
                by_name.push((methods[m as usize].name, ItemRef::new(ItemKind::Method, m)));
            }
        }
    }
    by_name.sort_by_key(|&(s, r)| (s, r.kind() as u8, r.index()));
    by_name.dedup();
    by_name
}
