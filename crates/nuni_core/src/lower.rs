//! Lowering: the checked program's typed IRs to [`Core`].
//!
//! A desugaring, node by node. `if` and saturated `&&` and `||` become switches on `Bool`, so the
//! right operand runs only when needed (an unsaturated `(&&)` stays a strict call); operators are
//! already calls; `-x` calls the `Basics.negate` primitive; list literals become chains of `::`,
//! tuples and `()` constructors of the built-in unions; a constructor applied to all its fields is
//! a [`Expr::Con`], and one applied to fewer is eta-expanded; `List.cons` (`::`) given both
//! operands is a `Con` too, so a recursive call under it is under a constructor (TRMC); a
//! record's values and an update's record and values are bound by `let`s in evaluation order;
//! an accessor `.f` is a function, and so is a record alias's constructor given too few fields;
//! `case`, parameter and destructuring patterns become decision trees ([`crate::matchcomp`]); `let` groups keep the
//! HIR's order, a recursive one becoming a [`Expr::LetRec`]. Types are converted once per source
//! table, through a memo indexed by the source `TypeId`; uses of polymorphic binders keep the
//! frontend's instantiations.
//!
//! Lowering never fails and never reports. What the backend cannot run yet becomes an
//! [`Expr::Unsupported`] node, reported by [`crate::reach`] only if a root reaches it; a
//! definition with an error or a poisoned type (a trusted dependency's) becomes one such node
//! at its first error; a `case` that is not total gets [`Expr::Fail`] leaves.
//!
//! Calls are lowered from an explicit stack, since operator chains have no nesting limit;
//! every other expression recurses within the CST's nesting limit, so lowering runs on a big
//! stack of its own (patterns compile without recursion, [`crate::matchcomp`]).

use std::sync::Arc;

use nuni_base::hash::{FxHashMap as HashMap, FxHashSet as HashSet};
use nuni_base::{ByteRange, FileId, IndexVec, Interner, NO_NAME, Range, Symbol};
use nuni_ir::{
    self as ir, ExprKind, GlobalRef, Interface, ItemKind, ItemRef, LetDefId, Literal,
    LocalId, PatId, PatKind, TyCon, TypeView, TypedIr,
};

use crate::codec;
use crate::class::{self, ClassId, Head as InstanceHead, Instance, Method, MethodId};
use crate::float;
use crate::ir::{
    Arm, Body, Core, Def, DefId, Expr, ExprId, Known, PrimitiveRef, Reason, Site, StrId, Test,
    VarId,
};
use crate::matchcomp::{self, Clause};
use crate::types::{Type, TypeId, Types, Union, UnionId};

/// A module of the checked program: its typed IR and its file, which diagnostics name.
#[derive(Clone, Copy, Debug)]
pub struct Module<'a> {
    /// The typed IR.
    pub typed: &'a TypedIr,
    /// Its file.
    pub file: FileId,
}

/// `True`'s tag: `type Bool = True | False` (`Basics`).
pub const TRUE: u32 = 0;
/// `False`'s tag.
pub const FALSE: u32 = 1;
/// `LT`'s tag: `type Order = LT | EQ | GT` (`Basics`).
pub const LT: u32 = 0;
/// `EQ`'s tag.
pub const EQ: u32 = 1;
/// `GT`'s tag.
pub const GT: u32 = 2;
/// `Just`'s tag: `type Maybe a = Just a | Nothing` (`Maybe`).
pub const JUST: u32 = 0;
/// `Nothing`'s tag.
pub const NOTHING: u32 = 1;
/// `[]`'s tag ([`UnionId::LIST`]).
pub const NIL: u32 = 0;
/// `::`'s tag: its fields are the head and the tail.
pub const CONS: u32 = 1;

/// Lowers every module of a checked program (modules the frontend accepted), in any order.
/// `interfaces` are indexed by `ModuleId` and include the modules' own; `names` resolves
/// their symbols. Debug builds check the result (B-I1).
pub fn lower(modules: &[Module<'_>], interfaces: &[Arc<Interface>], names: &Interner) -> Core {
    let core = nuni_base::on_big_stack(|| {
        let mut program = Program::new(modules, interfaces, names);
        for m in modules {
            program.module(m);
        }
        program.codec(modules);
        program.rank_defs();
        program.rank_fields();
        program.core
    });
    #[cfg(debug_assertions)]
    if let Err(e) = crate::check(&core) {
        panic!("lowering broke B-I1: {:?}", &e[..e.len().min(3)]);
    }
    core
}

/// The program being lowered: its Core so far, and how source names map into it.
struct Program<'a> {
    core: Core,
    interfaces: &'a [Arc<Interface>],
    names: &'a Interner,
    /// Unions by canonical name.
    unions: HashMap<TyCon, UnionId>,
    /// Per `ModuleId`, the ID of its interface's first union.
    first_union: Vec<UnionId>,
    /// Per `ModuleId`, its definitions, if lowering was given the module.
    defs: Vec<Option<(DefId, u32)>>,
    /// The tuple of each arity met so far.
    tuples: HashMap<usize, UnionId>,
    primitives: HashMap<String, PrimitiveRef>,
    /// `Basics.and` and `Basics.or`, which short-circuit when saturated.
    and: Option<GlobalRef>,
    or: Option<GlobalRef>,
    /// `List.cons`, a constructor when saturated.
    cons: Option<GlobalRef>,
    /// Per `ModuleId`, the ID of its interface's first method.
    first_method: Vec<MethodId>,
    /// `Codec`'s classes, and the unions that derive them, with their modules.
    encode: Option<ClassId>,
    decode: Option<ClassId>,
    derived: Vec<(ClassId, UnionId, nuni_base::ModuleId)>,
}

impl<'a> Program<'a> {
    /// The built-in unions, every interface's unions, and the definitions' IDs.
    fn new(modules: &[Module<'_>], interfaces: &'a [Arc<Interface>], names: &'a Interner) -> Self {
        let mut core = Core::with_builtins();

        // Every union's ID first, its fields filled in later, so fields can name unions of any
        // module and tuples can be added as they are met.
        let mut unions = HashMap::default();
        let mut first_union = Vec::with_capacity(interfaces.len());
        for iface in interfaces {
            first_union.push(core.unions.next_index());
            let n = iface.canonical;
            for u in &iface.unions {
                let con =
                    TyCon { author: n.author, project: n.project, module: n.module, name: u.name };
                let id =
                    core.unions.push(Union { name: Some(u.name), params: vec![], ctors: vec![] });
                unions.insert(con, id);
            }
        }

        let mut defs = vec![None; interfaces.len()];
        let mut next = 0;
        for m in modules {
            let n = m.typed.hir.defs.len() as u32;
            defs[m.typed.hir.module.0 as usize] = Some((DefId(next), n));
            next += n;
        }
        core.first_def = defs.iter().map(|d| d.map(|(first, _)| first)).collect();

        let mut p = Program {
            core,
            interfaces,
            names,
            unions,
            first_union,
            defs,
            tuples: HashMap::default(),
            primitives: HashMap::default(),
            and: None,
            or: None,
            cons: None,
            first_method: Vec::with_capacity(interfaces.len()),
            encode: None,
            decode: None,
            derived: Vec::new(),
        };
        p.and = p.core_value(Symbol::BASICS, "and");
        p.or = p.core_value(Symbol::BASICS, "or");
        p.cons = p.core_value(Symbol::LIST, "cons");
        // `Order` lives beside `Bool`, in the core library's `Basics`.
        let order = names.get("Order").map(|name| TyCon { name, ..TyCon::BOOL });
        let library_type = |name: &str| {
            let name = names.get(name)?;
            p.unions.get(&TyCon { module: name, name, ..TyCon::BOOL }).copied()
        };
        p.core.known = Known {
            dict: library_type("Dict"),
            set: library_type("Set"),
            bool: p.unions.get(&TyCon::BOOL).copied(),
            order: order.and_then(|o| p.unions.get(&o).copied()),
            maybe: p.unions.get(&TyCon::MAYBE).copied(),
            list_sort_by_rank: None,
            list_append: p.core_value(Symbol::LIST, "append").and_then(|g| p.def_of(g).ok()),
            ..Known::default() // The classes', below.
        };
        for iface in interfaces {
            p.union_fields(iface);
        }
        p.classes();
        p
    }

    /// Every interface's methods and classes, then their instances: [`Core::methods`],
    /// [`Core::classes`] and [`Core::instances`]. An instance of a module not given to
    /// lowering has no definitions, so it is left out: what needs it does not resolve.
    fn classes(&mut self) {
        let interfaces = self.interfaces;
        let mut first_class = Vec::with_capacity(interfaces.len());
        for iface in interfaces {
            self.first_method.push(self.core.methods.next_index());
            first_class.push(self.core.classes.next_index());
            if iface.classes.is_empty() {
                continue;
            }
            let types = self.convert(&iface.types, |t, _| t.var());
            // Methods are numbered by class, then position: the order this walk adds them in.
            for c in &iface.classes {
                let class = self.core.classes.next_index();
                let mut defaults = Vec::with_capacity(c.methods.len());
                for (index, &k) in c.methods.iter().enumerate() {
                    let m = &iface.methods[k as usize];
                    self.core.methods.push(Method {
                        name: m.name,
                        class,
                        index: index as u32,
                        quant: iface.quantifiers(m.scheme).iter().map(|&q| types[q]).collect(),
                        ty: types[m.scheme.ty],
                    });
                    defaults.push(m.default.and_then(|v| self.def_of(Self::value(iface, v)).ok()));
                }
                self.core.classes.push(class::Class { name: c.name, defaults });
            }
        }
        for iface in interfaces {
            for (k, c) in iface.classes.iter().enumerate() {
                let g = GlobalRef {
                    module: iface.module,
                    item: ItemRef::new(ItemKind::Class, k as u32),
                };
                let class = ClassId(first_class[g.module.0 as usize].0 + k as u32);
                let method = |name: &str| {
                    let name = self.names.get(name)?;
                    let (id, _) = self.core.methods.iter_enumerated()
                        .find(|(_, m)| m.class == class && m.name == name)?;
                    Some(id)
                };
                match ir::CoreClass::of(iface.canonical, c.name) {
                    Some(ir::CoreClass::Eq) => self.core.known.eq = Some(class),
                    Some(ir::CoreClass::Ord) => self.core.known.ord = Some(class),
                    Some(ir::CoreClass::Num) => {
                        (self.core.known.from_int, self.core.known.negate) =
                            (method("fromInt"), method("neg"));
                    }
                    Some(ir::CoreClass::Encode) => self.encode = Some(class),
                    Some(ir::CoreClass::Decode) => self.decode = Some(class),
                    None => {}
                }
            }
        }
        for iface in interfaces {
            for i in &iface.instances {
                let Some(head) = self.instance_head(i.head) else { continue };
                let class =
                    ClassId(first_class[i.class.module.0 as usize].0 + i.class.item.index());
                if i.derived
                    && [self.encode, self.decode].contains(&Some(class))
                    && let InstanceHead::Union(u) = head
                {
                    self.derived.push((class, u, iface.module));
                    continue;
                }
                let mut methods = vec![None; self.core.classes[class].defaults.len()];
                let defs = i.methods.iter().map(|&(m, value)| {
                    let index = self.core.methods[self.method(m)].index as usize;
                    Some((index, self.def_of(Self::value(iface, value)).ok()?))
                });
                let Some(defs) = defs.collect::<Option<Vec<_>>>() else { continue };
                for (index, d) in defs {
                    methods[index] = Some(d);
                }
                self.core.instances.insert((class, head), Instance { methods });
            }
        }
    }

    /// Value `k` of `iface`, as a reference.
    fn value(iface: &Interface, k: u32) -> GlobalRef {
        GlobalRef { module: iface.module, item: ItemRef::new(ItemKind::Value, k) }
    }

    /// Method `g`'s ID.
    fn method(&self, g: GlobalRef) -> MethodId {
        MethodId(self.first_method[g.module.0 as usize].0 + g.item.index())
    }

    /// The head of an instance for type constructor `con`, if the program has it.
    fn instance_head(&self, con: TyCon) -> Option<InstanceHead> {
        Some(match con {
            TyCon::INT => InstanceHead::Int,
            TyCon::FLOAT => InstanceHead::Float,
            TyCon::CHAR => InstanceHead::Char,
            TyCon::STRING => InstanceHead::String,
            TyCon::LIST => InstanceHead::Union(UnionId::LIST),
            _ => InstanceHead::Union(*self.unions.get(&con)?),
        })
    }

    /// The tuple of `arity` parts, added when first met.
    fn tuple(&mut self, arity: usize) -> UnionId {
        if let Some(&u) = self.tuples.get(&arity) {
            return u;
        }
        let params = (0..arity).map(|_| self.core.types.var()).collect();
        let u = self.core.unions.push(Union::tuple(params));
        self.tuples.insert(arity, u);
        u
    }

    /// The core library's value `module.name`, if the program has it.
    fn core_value(&self, module: Symbol, name: &str) -> Option<GlobalRef> {
        let name = self.names.get(name)?;
        self.interfaces.iter().find_map(|iface| {
            let c = iface.canonical;
            if (c.author, c.project, c.module) != (Symbol::NUNI, Symbol::CORE, module) {
                return None;
            }
            let k = iface.values.iter().position(|v| v.name == name)?;
            Some(GlobalRef { module: iface.module, item: ItemRef::new(ItemKind::Value, k as u32) })
        })
    }

    /// The parameters and constructor fields of `iface`'s unions. In an interface's table a
    /// union's parameters are variables named as the parameters.
    fn union_fields(&mut self, iface: &Interface) {
        if iface.unions.is_empty() {
            return;
        }
        let mut by_name: HashMap<Symbol, TypeId> = HashMap::default();
        let types = self.convert(&iface.types, |t, name| match name {
            Some(n) => *by_name.entry(n).or_insert_with(|| t.var()),
            None => t.var(),
        });
        for (k, u) in iface.unions.iter().enumerate() {
            // A parameter no constructor mentions has no node: it gets a variable of its own.
            let params = u
                .params
                .iter()
                .map(|p| *by_name.entry(*p).or_insert_with(|| self.core.types.var()))
                .collect();
            let fields =
                |k: &u32| iface.ctors[*k as usize].args.iter().map(|&a| types[a]).collect();
            let ctors = u.ctors.iter().map(fields).collect();
            let first = self.first_union[iface.module.0 as usize];
            let id = UnionId(first.0 + k as u32);
            let names = u
                .ctors
                .iter()
                .map(|&i| self.names.resolve(iface.ctors[i as usize].name).to_owned())
                .collect();
            self.core.ctor_names.insert(id, names);
            let union = &mut self.core.unions[id];
            (union.params, union.ctors) = (params, ctors);
        }
    }

    /// Every node of `table` as a Core type, in index order (a node's children precede it):
    /// the memo indexed by source `TypeId`. Variables are `var`'s; aliases are expanded.
    fn convert(
        &mut self,
        table: &ir::TypeTable,
        mut var: impl FnMut(&mut Types, Option<Symbol>) -> TypeId,
    ) -> IndexVec<ir::TypeId, TypeId> {
        let mut out: IndexVec<ir::TypeId, TypeId> = IndexVec::with_capacity(table.len());
        for i in 0..table.len() as u32 {
            let node = match table.view(ir::TypeId(i)) {
                TypeView::Var { name, .. } => {
                    out.push(var(&mut self.core.types, name));
                    continue;
                }
                TypeView::Alias { actual, .. } => {
                    out.push(out[actual]);
                    continue;
                }
                TypeView::App(con, args) => {
                    let args = args.iter().map(|&a| out[a]).collect();
                    match con {
                        TyCon::INT => Type::Int,
                        TyCon::FLOAT => Type::Float,
                        TyCon::CHAR => Type::Char,
                        TyCon::STRING => Type::String,
                        TyCon::LIST => Type::Union(UnionId::LIST, args),
                        _ => match self.unions.get(&con) {
                            Some(&u) => Type::Union(u, args),
                            None => Type::Error,
                        },
                    }
                }
                TypeView::VarApp(f, args) => {
                    Type::VarApp(std::iter::once(f).chain(args.iter().copied()).map(|a| out[a]).collect())
                }
                TypeView::Fn(a, b) => Type::Fn([out[a], out[b]]),
                TypeView::Unit => Type::Union(UnionId::UNIT, [].into()),
                TypeView::Tuple(xs) => {
                    Type::Union(self.tuple(xs.len()), xs.iter().map(|&x| out[x]).collect())
                }
                TypeView::Record { fields, ext, .. } => Type::Record(
                    fields.iter().map(|&(f, _)| f).collect(),
                    fields.iter().map(|&(_, t)| out[t]).chain(ext.map(|e| out[e])).collect(),
                ),
                TypeView::Error => Type::Error,
            };
            out.push(self.core.types.intern(node));
        }
        out
    }

    /// Lowers `m`'s definitions.
    fn module(&mut self, m: &Module<'_>) {
        let typed = m.typed;
        let hir = &typed.hir;
        let mut types = self.convert(&typed.types, |t, _| t.var());
        let open = self.settle(typed, &mut types);
        let home = self.interfaces[hir.module.0 as usize].canonical;
        let mut locals = hir.locals.iter().map(|_| None).collect();
        for (d, def) in hir.defs.iter_enumerated() {
            let scheme = typed.def_scheme[d];
            let ty = types[scheme.ty];
            let mut lw = Lowering {
                p: self,
                m,
                types: &types,
                open: &open,
                locals: &mut locals,
                body: Body::default(),
                poison: None,
                once: None,
            };
            let root = lw.function(def.params, def.body, ty, def.name_span);
            let body = lw.finish(root, ty);
            let site = Site { name: def.name, home, file: m.file, span: def.name_span };
            let quant: Vec<TypeId> = typed.quantifiers(scheme).iter().map(|&q| types[q]).collect();
            let constrained = !typed.context(scheme).is_empty();
            self.core.defs.push(Def { site, rank: 0, quant, constrained, ty, body });
        }
    }

    /// Has each quantifier of what a destructuring binds stand for the one type its uses have, or for the
    /// default if there is none, so that the value taken apart has that type as well. The quantifiers
    /// left are those of several uses: per such local, whether each of its own is.
    fn settle(
        &mut self,
        typed: &TypedIr,
        types: &mut IndexVec<ir::TypeId, TypeId>,
    ) -> HashMap<LocalId, Vec<bool>> {
        let hir = &typed.hir;
        let quants = |l: LocalId| &typed.quants[typed.local_quant[l].as_usize()];
        let parts: Vec<LocalId> = hir
            .let_defs
            .iter()
            .filter_map(|def| def.pattern)
            .flat_map(|p| pattern_locals(hir, p))
            .filter(|&l| !quants(l).is_empty())
            .collect();
        if parts.is_empty() {
            return HashMap::default();
        }
        // What each quantifier's uses have it stand for.
        let mut images: HashMap<TypeId, Vec<TypeId>> = HashMap::default();
        for &q in parts.iter().flat_map(|&l| quants(l)) {
            images.entry(types[q]).or_default();
        }
        for &(e, inst) in &typed.inst {
            let ExprKind::Local(l) = hir.exprs[e] else { continue };
            for (&q, &t) in quants(l).iter().zip(&typed.inst_args[inst.as_usize()]) {
                if let Some(of) = images.get_mut(&types[q])
                    && !of.contains(&types[t])
                {
                    of.push(types[t]);
                }
            }
        }
        // A type with another `let`'s quantifier means nothing outside of that `let`.
        let inner: HashSet<TypeId> =
            hir.locals.iter_enumerated().flat_map(|(l, _)| quants(l)).map(|&q| types[q]).collect();
        let unit = self.core.types.intern(Type::Union(UnionId::UNIT, [].into()));
        let mut settled: HashMap<TypeId, TypeId> = HashMap::default();
        // One may stand for a type with the next.
        loop {
            let known: Vec<(TypeId, TypeId)> = settled.iter().map(|(&q, &t)| (q, t)).collect();
            for (&q, of) in &images {
                let image = match of[..] {
                    [] => unit,
                    [t] => self.core.types.subst(t, &known),
                    _ => continue,
                };
                if !settled.contains_key(&q) && !self.core.types.holds(image, &inner) {
                    settled.insert(q, image);
                }
            }
            if settled.len() == known.len() {
                break;
            }
        }
        let open = parts
            .iter()
            .map(|&l| (l, quants(l).iter().map(|&q| !settled.contains_key(&types[q])).collect()))
            .collect();
        let settled: Vec<(TypeId, TypeId)> = settled.into_iter().collect();
        for t in types.iter_mut() {
            *t = self.core.types.subst(*t, &settled);
        }
        open
    }

    /// The instances of `Encode` and `Decode` the compiler writes ([`crate::codec`]), if the
    /// program uses the classes: something other than `Codec` and `Json` does.
    fn codec(&mut self, modules: &[Module<'_>]) {
        let (Some(encode), Some(decode)) = (self.encode, self.decode) else { return };
        let names = self.names;
        let formats = ["Codec", "Json"];
        let of_format = |s: Site| {
            (s.home.author, s.home.project) == (Symbol::NUNI, Symbol::CORE)
                && formats.contains(&names.resolve(s.home.module))
        };
        let core = &self.core;
        let used = core.defs.iter().filter(|d| !of_format(d.site)).any(|d| {
            d.body.exprs.iter().any(|x| match *x {
                Expr::Global(g, _) => of_format(core.defs[g].site),
                Expr::Method(m, _) => [encode, decode].contains(&core.methods[m].class),
                _ => false,
            })
        });
        if !used {
            return;
        }
        let functions = codec::FUNCTIONS.iter().map(|&name| {
            let g = self.core_value(Symbol::CODEC, name)?;
            Some((name, self.def_of(g).ok()?))
        });
        let Some(functions) = functions.collect::<Option<HashMap<_, _>>>() else { return };
        let site = |module: nuni_base::ModuleId, name: Symbol| {
            let m = modules.iter().find(|m| m.typed.hir.module == module)?;
            let home = self.interfaces[module.0 as usize].canonical;
            Some(Site { name, home, file: m.file, span: ByteRange::new(0, 0) })
        };
        let home = self.core.defs[functions["field"]].site;
        let derived = std::mem::take(&mut self.derived);
        let derived = derived.into_iter().filter_map(|(c, u, m)| Some((c, u, site(m, home.name)?)));
        let derived = derived.collect();
        let tuples = [self.tuple(2), self.tuple(3)];
        let text = |s: Symbol| names.resolve(s);
        let parts =
            codec::Parts { encode, decode, home, functions, tuples, derived, text: &text };
        codec::add(&mut self.core, &parts);
    }

    /// Ranks every definition in the order of globals: by name, then module name, then
    /// package, bytewise with a prefix first.
    fn rank_defs(&mut self) {
        let names = self.names;
        let key = |d: &Def| {
            let Site { name, home: h, .. } = d.site;
            [name, h.module, h.author, h.project].map(|s| names.resolve(s).as_bytes())
        };
        let mut order: Vec<DefId> = self.core.defs.iter_enumerated().map(|(d, _)| d).collect();
        order.sort_by(|&x, &y| key(&self.core.defs[x]).cmp(&key(&self.core.defs[y])));
        for (rank, d) in order.into_iter().enumerate() {
            self.core.defs[d].rank = rank as u32;
        }
        self.core.known.list_sort_by_rank = self.core_value(Symbol::LIST, "sortBy")
            .and_then(|g| self.def_of(g).ok())
            .map(|d| self.core.defs[d].rank);
    }

    /// Ranks every record field name of the program by its text ([`Core::field_ranks`]).
    fn rank_fields(&mut self) {
        let mut fields: Vec<Symbol> = (self.core.types.iter())
            .flat_map(|t| match t {
                Type::Record(names, _) => &names[..],
                _ => &[],
            })
            .copied()
            .collect();
        fields.sort_unstable();
        fields.dedup();
        fields.sort_unstable_by_key(|&f| self.names.resolve(f));
        self.core.field_names =
            fields.iter().map(|&f| (f, self.names.resolve(f).to_owned())).collect();
        self.core.field_ranks = fields.into_iter().zip(0..).collect();
    }

    /// The Core definition of top-level value `g`, or why it has none: its module was not
    /// given to lowering.
    fn def_of(&self, g: GlobalRef) -> Result<DefId, Reason> {
        match self.defs[g.module.0 as usize] {
            None => Err(Reason::Missing),
            Some((first, _)) => Ok(DefId(first.0 + g.item.index())),
        }
    }

    /// The primitive `<module>.<name>`, interned.
    fn primitive(&mut self, name: String) -> PrimitiveRef {
        *self
            .primitives
            .entry(name)
            .or_insert_with_key(|name| self.core.primitives.push(name.clone()))
    }
}

/// What a call's function is, which decides what the call lowers to.
#[derive(Clone, Copy)]
enum Head {
    /// Any function: an application.
    Func,
    /// A constructor given all its fields.
    Con(u32),
    /// Saturated `&&`.
    And,
    /// Saturated `||`.
    Or,
    /// A record alias's constructor given all its fields.
    Record(GlobalRef),
}

/// One definition being lowered into its body.
pub(crate) struct Lowering<'p, 'a, 'm> {
    p: &'p mut Program<'a>,
    m: &'m Module<'m>,
    /// The module's types, by source `TypeId`.
    types: &'p IndexVec<ir::TypeId, TypeId>,
    /// Which quantifiers are left to the locals of destructurings ([`Program::settle`]).
    open: &'p HashMap<LocalId, Vec<bool>>,
    /// The variable of each of the module's locals met so far.
    locals: &'p mut IndexVec<LocalId, Option<VarId>>,
    pub(crate) body: Body,
    /// Where the definition first holds an error or a poisoned type.
    poison: Option<ByteRange>,
    /// In the value of a `let` that is copied for each type it is used at, but in no function of it: the conversions of numbers
    /// (`fromInt`), which are done once, before it.
    once: Option<Vec<(VarId, ExprId)>>,
}

impl<'a, 'm> Lowering<'_, 'a, 'm> {
    /// The body with `root`, or one [`Reason::Error`] node at the first poison.
    fn finish(mut self, root: ExprId, ty: TypeId) -> Body {
        if let Some(at) = self.poison {
            self.body = Body::default();
            let root = self.body.push(Expr::Unsupported(Reason::Error), ty, at);
            self.body.root = root;
            return self.body;
        }
        self.body.root = root;
        self.body
    }

    pub(crate) fn typed(&self) -> &'m TypedIr {
        self.m.typed
    }

    pub(crate) fn core(&self) -> &Core {
        &self.p.core
    }

    pub(crate) fn core_types(&mut self) -> &mut Types {
        &mut self.p.core.types
    }

    /// The Core type of a source type of the module.
    pub(crate) fn ty(&self, t: ir::TypeId) -> TypeId {
        self.types[t]
    }

    /// Adds an expression, noting a poisoned type.
    pub(crate) fn push(&mut self, expr: Expr, ty: TypeId, span: ByteRange) -> ExprId {
        if self.p.core.types.poisoned(ty) {
            self.poisoned(span);
        }
        self.body.push(expr, ty, span)
    }

    /// Notes an error at `span`.
    pub(crate) fn poisoned(&mut self, span: ByteRange) {
        self.poison.get_or_insert(span);
    }

    /// A variable lowering introduces.
    pub(crate) fn fresh(&mut self, ty: TypeId) -> VarId {
        self.body.var(NO_NAME, ty, &[])
    }

    /// The variable of local `l`, with its type and quantifiers.
    pub(crate) fn local(&mut self, l: LocalId) -> VarId {
        if let Some(v) = self.locals[l] {
            return v;
        }
        let typed = self.m.typed;
        let quant = &typed.quants[typed.local_quant[l].as_usize()];
        let quant: Vec<TypeId> = self.left(l, quant.iter().map(|&q| self.ty(q)));
        let v = self.body.var(typed.hir.locals[l].0, self.ty(typed.local_type[l]), &quant);
        self.body.vars[v].constrained = typed.local_context[l].len > 0;
        self.locals[l] = Some(v);
        v
    }

    /// Those of `xs`, one per quantifier of `l`, whose quantifier it still has.
    fn left(&self, l: LocalId, xs: impl Iterator<Item = TypeId>) -> Vec<TypeId> {
        match self.open.get(&l) {
            None => xs.collect(),
            Some(open) => xs.zip(open).filter(|&(_, &open)| open).map(|(x, _)| x).collect(),
        }
    }

    /// A string literal's bytes, added to the program's literals.
    pub(crate) fn string(&mut self, utf8: &[u8]) -> StrId {
        self.p.core.strings.push(utf8)
    }

    /// Constructor `g`: its union and tag.
    pub(crate) fn ctor(&self, g: GlobalRef) -> (UnionId, u32) {
        let iface = &self.p.interfaces[g.module.0 as usize];
        let c = &iface.ctors[g.item.index() as usize];
        (UnionId(self.p.first_union[g.module.0 as usize].0 + c.union), c.tag)
    }

    /// `\params -> body` of type `ty`, or `body` alone with no parameters. Each parameter is
    /// a pattern's variable, or a fresh one the patterns' decision tree takes apart.
    fn function(
        &mut self,
        params: Range<PatId>,
        body: ir::ExprId,
        ty: TypeId,
        span: ByteRange,
    ) -> ExprId {
        let typed = self.m.typed;
        if params.len == 0 {
            return self.expr(body);
        }
        let mut vars = Vec::with_capacity(params.len as usize);
        let mut taken_apart = Vec::new();
        for p in typed.hir.ids(params) {
            let v = match typed.hir.pats[p] {
                PatKind::Var(l) => self.local(l),
                _ => {
                    let v = self.fresh(self.ty(typed.pat_type[p]));
                    taken_apart.push((v, p));
                    v
                }
            };
            vars.push(v);
        }
        let once = self.once.take();
        let mut inner = self.expr(body);
        self.once = once;
        if !taken_apart.is_empty() {
            let (occs, pats) = taken_apart.into_iter().unzip();
            let result = self.body.types[inner];
            let clause = Clause { pats, action: inner };
            inner = matchcomp::decide(self, occs, vec![clause], result, span);
        }
        let params = self.body.list(vars.iter().map(|v| v.0));
        self.push(Expr::Lam { params, body: inner }, ty, span)
    }

    /// Lowers `e`. Calls are taken from an explicit stack (Infer::expr's shape): a frame per
    /// call, its lowered children on `operands`.
    fn expr(&mut self, e: ir::ExprId) -> ExprId {
        struct Frame {
            call: ir::ExprId,
            head: Head,
            base: usize,
        }
        let hir = &self.m.typed.hir;
        let mut frames: Vec<Frame> = Vec::new();
        let mut operands: Vec<ExprId> = Vec::new();
        let mut next = e;
        loop {
            let mut value = match hir.exprs[next] {
                ExprKind::Call { .. } => {
                    let head = self.head(next);
                    frames.push(Frame { call: next, head, base: operands.len() });
                    next = call_child(hir, next, head, 0).expect("a call has an argument");
                    continue;
                }
                _ => self.leaf(next),
            };
            loop {
                let Some(top) = frames.last() else { return value };
                operands.push(value);
                if let Some(c) = call_child(hir, top.call, top.head, operands.len() - top.base) {
                    next = c;
                    break;
                }
                let Frame { call, head, base } = frames.pop().expect("a call");
                value = self.call(call, head, &operands[base..]);
                operands.truncate(base);
            }
        }
    }

    /// What call `e`'s function is.
    fn head(&self, e: ir::ExprId) -> Head {
        let hir = &self.m.typed.hir;
        let ExprKind::Call { func, args } = hir.exprs[e] else { unreachable!("a call") };
        let ExprKind::Global(g) = hir.exprs[func] else { return Head::Func };
        if args.len == 2 && Some(g) == self.p.and {
            return Head::And;
        }
        if args.len == 2 && Some(g) == self.p.or {
            return Head::Or;
        }
        if args.len == 2 && Some(g) == self.p.cons {
            return Head::Con(CONS);
        }
        if g.item.kind() == ItemKind::Ctor {
            let (u, tag) = self.ctor(g);
            if self.p.core.unions[u].ctors[tag as usize].len() == args.len as usize {
                return Head::Con(tag);
            }
        }
        if g.item.kind() == ItemKind::Alias && self.alias_fields(g).len() == args.len as usize {
            return Head::Record(g);
        }
        Head::Func
    }

    /// Call `e`, its children lowered.
    fn call(&mut self, e: ir::ExprId, head: Head, children: &[ExprId]) -> ExprId {
        let typed = self.m.typed;
        let (ty, span) = (self.ty(typed.expr_type[e]), typed.hir.expr_span[e]);
        match head {
            Head::Func => {
                let args = self.body.list(children[1..].iter().map(|c| c.0));
                self.push(Expr::App { func: children[0], args }, ty, span)
            }
            Head::Con(tag) => {
                let args = self.body.list(children.iter().map(|c| c.0));
                self.push(Expr::Con { tag, args }, ty, span)
            }
            Head::Record(g) => self.record_of(self.alias_fields(g), children, ty, span),
            Head::And => {
                let no = self.push(Expr::Con { tag: FALSE, args: Range::default() }, ty, span);
                self.if_then_else(children[0], children[1], no, ty, span)
            }
            Head::Or => {
                let yes = self.push(Expr::Con { tag: TRUE, args: Range::default() }, ty, span);
                self.if_then_else(children[0], yes, children[1], ty, span)
            }
        }
    }

    /// `let c = cond in switch c { True -> yes; _ -> no }`.
    fn if_then_else(
        &mut self,
        cond: ExprId,
        yes: ExprId,
        no: ExprId,
        ty: TypeId,
        span: ByteRange,
    ) -> ExprId {
        let c = self.fresh(self.body.types[cond]);
        let arms = self.body.arm_list([
            Arm { test: Test::Tag(TRUE), body: yes },
            Arm { test: Test::Default, body: no },
        ]);
        let switch = self.push(Expr::Switch { on: c, arms }, ty, span);
        self.push(Expr::Let { var: c, value: cond, body: switch }, ty, span)
    }

    /// Lowers `e`, which is not a call.
    fn leaf(&mut self, e: ir::ExprId) -> ExprId {
        let typed = self.m.typed;
        let hir = &typed.hir;
        let (ty, span) = (self.ty(typed.expr_type[e]), hir.expr_span[e]);
        let expr = match hir.exprs[e] {
            // An integer literal is any number: at a type other than the two of the machine,
            // its class's `fromInt` of it.
            ExprKind::Literal(Literal::Int(l)) => {
                let n = hir.lit_ints[l];
                match (&self.core().types[ty], self.p.core.known.from_int) {
                    (Type::Float, _) => Expr::Float(float::of_int(n)),
                    (Type::Int, _) | (_, None) => Expr::Int(n),
                    (_, Some(from_int)) => {
                        let int = self.p.core.types.intern(Type::Int);
                        let n = self.push(Expr::Int(n), int, span);
                        let made = self.at_method(from_int, n, int, ty, span);
                        if self.once.is_none() {
                            made
                        } else {
                            let made = self.push(made, ty, span);
                            let var = self.fresh(ty);
                            self.once.as_mut().expect("checked").push((var, made));
                            Expr::Local(var, Range::default())
                        }
                    }
                }
            }
            ExprKind::Literal(Literal::Float(l)) => match float::literal(hir.lit_texts.get(l)) {
                Some(bits) => Expr::Float(bits),
                None => Expr::Unsupported(Reason::Error),
            },
            ExprKind::Literal(Literal::String(l)) => Expr::Str(self.string(hir.lit_texts.get(l))),
            ExprKind::Literal(Literal::Char(l)) => Expr::Char(code_point(hir.lit_texts.get(l))),
            ExprKind::Literal(Literal::Unit) => Expr::Con { tag: 0, args: Range::default() },
            ExprKind::Local(l) => {
                let v = self.local(l);
                let inst = self.instantiation(e);
                let inst = match inst.len {
                    0 => inst,
                    _ => {
                        let left = self.left(l, self.body.ids(inst));
                        self.body.list(left.iter().map(|t| t.0))
                    }
                };
                Expr::Local(v, inst)
            }
            ExprKind::Global(g) => return self.global(e, g),
            ExprKind::Lambda { params, body } => return self.function(params, body, ty, span),
            ExprKind::Call { .. } => unreachable!("calls are lowered by `expr`"),
            // `Nuni.Kernel.M.f` is the primitive `M.f`.
            ExprKind::Kernel(module, name) => {
                let (module, name) = (self.p.names.resolve(module), self.p.names.resolve(name));
                let module = module.strip_prefix("Nuni.Kernel.").unwrap_or(module);
                Expr::Primitive(self.p.primitive(format!("{module}.{name}")))
            }
            ExprKind::Negate(x) => {
                let x = self.expr(x);
                match (&self.core().types[ty], self.p.core.known.negate) {
                    (Type::Int | Type::Float, _) | (_, None) => {
                        let negate = self.p.primitive("Basics.negate".to_owned());
                        let fn_ty = self.p.core.types.arrows(&[ty], ty);
                        let func = self.push(Expr::Primitive(negate), fn_ty, span);
                        let args = self.body.list([x.0]);
                        Expr::App { func, args }
                    }
                    (_, Some(negate)) => self.at_method(negate, x, ty, ty, span),
                }
            }
            ExprKind::List(xs) => return self.list(xs, ty, span),
            ExprKind::If { branches, otherwise } => {
                let pairs: Vec<_> =
                    hir.pairs(branches).map(|(c, b)| (self.expr(c), self.expr(b))).collect();
                let last = self.expr(otherwise);
                return pairs
                    .into_iter()
                    .rev()
                    .fold(last, |no, (c, yes)| self.if_then_else(c, yes, no, ty, span));
            }
            ExprKind::Let { defs, body } => return self.let_in(defs, body, ty, span),
            ExprKind::Case { scrutinee, branches } => {
                let s = self.expr(scrutinee);
                let occ = self.fresh(self.body.types[s]);
                let clauses = hir
                    .pairs(branches)
                    .map(|(p, b)| Clause { pats: vec![p], action: self.expr(b) })
                    .collect();
                let tree = matchcomp::decide(self, vec![occ], clauses, ty, span);
                Expr::Let { var: occ, value: s, body: tree }
            }
            ExprKind::Tuple(xs) => {
                let args: Vec<ExprId> = hir.ids(xs).map(|x| self.expr(x)).collect();
                Expr::Con { tag: 0, args: self.body.list(args.iter().map(|a| a.0)) }
            }
            ExprKind::Record(fields) => return self.record(fields, ty, span),
            ExprKind::Access { record, field } => {
                let value = self.expr(record);
                let of = self.fresh(self.body.types[value]);
                let body = self.push(Expr::Access { of, field }, ty, span);
                Expr::Let { var: of, value, body }
            }
            ExprKind::Accessor(field) => return self.accessor(field, ty, span),
            ExprKind::Update { record, fields } => return self.update(record, fields, ty, span),
            ExprKind::Error => {
                self.poisoned(span);
                Expr::Unsupported(Reason::Error)
            }
        };
        self.push(expr, ty, span)
    }

    /// A use of variable `v`, which has no quantifiers.
    pub(crate) fn use_var(&mut self, v: VarId, span: ByteRange) -> ExprId {
        self.push(Expr::Local(v, Range::default()), self.body.vars[v].ty, span)
    }

    /// `let v = value in …` for each of `binds` in order, around `body`.
    fn lets(
        &mut self,
        binds: &[(VarId, ExprId)],
        body: ExprId,
        ty: TypeId,
        span: ByteRange,
    ) -> ExprId {
        binds
            .iter()
            .rev()
            .fold(body, |body, &(var, value)| self.push(Expr::Let { var, value, body }, ty, span))
    }

    /// `{ f = x, … }`.
    fn record(
        &mut self,
        fields: Range<(Symbol, ir::ExprId)>,
        ty: TypeId,
        span: ByteRange,
    ) -> ExprId {
        let hir = &self.m.typed.hir;
        let (names, values): (Vec<Symbol>, Vec<ExprId>) =
            hir.pairs(fields).map(|(name, x)| (name, self.expr(x))).unzip();
        self.record_of(&names, &values, ty, span)
    }

    /// The record giving each of `names` its value of `values`: the values bound in the order
    /// given, which is the order they are evaluated in, then the record of them in its type's
    /// order.
    fn record_of(
        &mut self,
        names: &[Symbol],
        values: &[ExprId],
        ty: TypeId,
        span: ByteRange,
    ) -> ExprId {
        let vars: Vec<VarId> = values.iter().map(|&x| self.fresh(self.body.types[x])).collect();
        let record = self.record_of_vars(names, &vars, ty, span);
        let binds: Vec<_> = vars.into_iter().zip(values.iter().copied()).collect();
        self.lets(&binds, record, ty, span)
    }

    /// The record giving each of `names` its variable of `vars`.
    fn record_of_vars(
        &mut self,
        names: &[Symbol],
        vars: &[VarId],
        ty: TypeId,
        span: ByteRange,
    ) -> ExprId {
        // A record type's fields are sorted by symbol.
        let mut named: Vec<_> = names.iter().zip(vars).collect();
        named.sort_unstable_by_key(|&(&name, _)| name);
        let args: Vec<ExprId> = named.iter().map(|&(_, &v)| self.use_var(v, span)).collect();
        let args = self.body.list(args.iter().map(|a| a.0));
        self.push(Expr::Record { args }, ty, span)
    }

    /// The fields of record alias `g`, in the order its constructor takes them.
    fn alias_fields(&self, g: GlobalRef) -> &'a [Symbol] {
        let alias = &self.p.interfaces[g.module.0 as usize].aliases[g.item.index() as usize];
        alias.record_fields.as_deref().expect("an alias used as a value is of a closed record")
    }

    /// Record alias `g`'s constructor as a value: `\x… -> { f = x, … }`, or `{}` itself.
    fn record_ctor(&mut self, g: GlobalRef, ty: TypeId, span: ByteRange) -> ExprId {
        let names = self.alias_fields(g);
        let Some((params, result)) = self.params(names.len(), ty) else {
            self.poisoned(span);
            return self.push(Expr::Unsupported(Reason::Error), ty, span);
        };
        let record = self.record_of_vars(names, &params, result, span);
        self.lambda(&params, record, ty, span)
    }

    /// `.field`: `\r -> r.field`.
    fn accessor(&mut self, field: Symbol, ty: TypeId, span: ByteRange) -> ExprId {
        let Some((params, result)) = self.params(1, ty) else {
            self.poisoned(span);
            return self.push(Expr::Unsupported(Reason::Error), ty, span);
        };
        let access = self.push(Expr::Access { of: params[0], field }, result, span);
        self.lambda(&params, access, ty, span)
    }

    /// Fresh variables for the first `arity` parameters of function type `ty`, and the type
    /// left; `None` if it takes fewer.
    fn params(&mut self, arity: usize, ty: TypeId) -> Option<(Vec<VarId>, TypeId)> {
        let mut params = Vec::with_capacity(arity);
        let mut result = ty;
        for _ in 0..arity {
            let Type::Fn([p, r]) = self.p.core.types[result] else { return None };
            params.push(self.fresh(p));
            result = r;
        }
        Some((params, result))
    }

    /// `\params -> body`, or `body` alone with no parameters.
    fn lambda(&mut self, params: &[VarId], body: ExprId, ty: TypeId, span: ByteRange) -> ExprId {
        if params.is_empty() {
            return body;
        }
        let params = self.body.list(params.iter().map(|v| v.0));
        self.push(Expr::Lam { params, body }, ty, span)
    }

    /// `{ r | f = x, … }`: `r` bound first, then each new value in source order, around the
    /// update.
    fn update(
        &mut self,
        record: ir::ExprId,
        fields: Range<(Symbol, ir::ExprId)>,
        ty: TypeId,
        span: ByteRange,
    ) -> ExprId {
        let hir = &self.m.typed.hir;
        let value = self.expr(record);
        let r = self.fresh(self.body.types[value]);
        let mut binds = vec![(r, value)];
        let mut set = Vec::with_capacity(fields.len as usize);
        for (name, x) in hir.pairs(fields) {
            let value = self.expr(x);
            let v = self.fresh(self.body.types[value]);
            binds.push((v, value));
            set.push((name, v));
        }
        let set: Vec<u32> = set
            .into_iter()
            .flat_map(|(name, v)| [name.as_u32(), self.use_var(v, span).0])
            .collect();
        let fields = self.body.list(set);
        let update = self.push(Expr::Update { of: r, fields }, ty, span);
        self.lets(&binds, update, ty, span)
    }

    /// Method `m` of `Num` at `ty`, applied to `x` of type `from`.
    fn at_method(
        &mut self,
        m: MethodId,
        x: ExprId,
        from: TypeId,
        ty: TypeId,
        span: ByteRange,
    ) -> Expr {
        let inst = self.body.list([ty.0]);
        let fn_ty = self.p.core.types.arrows(&[from], ty);
        let func = self.push(Expr::Method(m, inst), fn_ty, span);
        let args = self.body.list([x.0]);
        Expr::App { func, args }
    }

    /// The instantiation the frontend recorded for use `e`, if any.
    fn instantiation(&mut self, e: ir::ExprId) -> Range<TypeId> {
        let typed = self.m.typed;
        let Ok(k) = typed.inst.binary_search_by_key(&e, |&(x, _)| x) else {
            return Range::default();
        };
        let args: Vec<TypeId> =
            typed.inst_args[typed.inst[k].1.as_usize()].iter().map(|&t| self.ty(t)).collect();
        self.body.list(args.iter().map(|t| t.0))
    }

    /// A use of a top-level value or constructor.
    fn global(&mut self, e: ir::ExprId, g: GlobalRef) -> ExprId {
        let typed = self.m.typed;
        let (ty, span) = (self.ty(typed.expr_type[e]), typed.hir.expr_span[e]);
        let expr = match g.item.kind() {
            ItemKind::Ctor => return self.ctor_value(g, ty, span),
            ItemKind::Alias => return self.record_ctor(g, ty, span),
            ItemKind::Union | ItemKind::Class => unreachable!("a type or a class is not a value"),
            ItemKind::Method => Expr::Method(self.p.method(g), self.instantiation(e)),
            ItemKind::Value => match self.p.def_of(g) {
                Ok(d) => Expr::Global(d, self.instantiation(e)),
                Err(reason) => Expr::Unsupported(reason),
            },
        };
        self.push(expr, ty, span)
    }

    /// Constructor `g` as a value of type `ty`: itself if it has no fields, else
    /// `\x… -> g x…`.
    fn ctor_value(&mut self, g: GlobalRef, ty: TypeId, span: ByteRange) -> ExprId {
        let (u, tag) = self.ctor(g);
        let arity = self.p.core.unions[u].ctors[tag as usize].len();
        let Some((params, result)) = self.params(arity, ty) else {
            self.poisoned(span);
            return self.push(Expr::Unsupported(Reason::Error), ty, span);
        };
        let args: Vec<ExprId> = params.iter().map(|&v| self.use_var(v, span)).collect();
        let args = self.body.list(args.iter().map(|a| a.0));
        let con = self.push(Expr::Con { tag, args }, result, span);
        self.lambda(&params, con, ty, span)
    }

    /// `[x…]`: `x0 :: x1 :: … :: []`, the elements lowered left to right.
    fn list(&mut self, xs: Range<ir::ExprId>, ty: TypeId, span: ByteRange) -> ExprId {
        let hir = &self.m.typed.hir;
        let elems: Vec<ExprId> = hir.ids(xs).map(|x| self.expr(x)).collect();
        let nil = self.push(Expr::Con { tag: 0, args: Range::default() }, ty, span);
        elems.into_iter().rev().fold(nil, |tail, head| {
            let args = self.body.list([head.0, tail.0]);
            self.push(Expr::Con { tag: 1, args }, ty, span)
        })
    }

    /// `let defs in body`: each group bound in the HIR's order around the body.
    fn let_in(
        &mut self,
        defs: Range<LetDefId>,
        body: ir::ExprId,
        ty: TypeId,
        span: ByteRange,
    ) -> ExprId {
        let hir = &self.m.typed.hir;
        let mut steps = Vec::new();
        for group in hir.let_groups(defs) {
            let members: Vec<LetDefId> = hir.ids(group).collect();
            if let [d] = members[..] {
                let copied = pattern_or_local(hir, d).into_iter().any(|l| {
                    let v = self.local(l);
                    self.body.vars[v].quant.len > 0
                });
                let outer = std::mem::replace(&mut self.once, (copied && hir.let_defs[d].params.len == 0).then(Vec::new));
                let step = self.let_def(d);
                let once = std::mem::replace(&mut self.once, outer);
                steps.extend(once.into_iter().flatten().map(|(var, value)| Step::Let(var, value)));
                steps.push(step);
                continue;
            }
            let binds = members
                .iter()
                .flat_map(|&d| {
                    let value = self.let_value(d);
                    self.recursive_binds(d, value)
                })
                .collect();
            steps.push(Step::Rec(binds));
        }
        let mut acc = self.expr(body);
        for step in steps.into_iter().rev() {
            acc = match step {
                Step::Let(var, value) => self.push(Expr::Let { var, value, body: acc }, ty, span),
                Step::Rec(binds) => {
                    // A group is copied per instantiation as a whole, so a member of one with a
                    // context is copied as one ([`crate::ir::Binder::constrained`]).
                    if binds.iter().any(|&(v, _)| self.body.vars[v].constrained) {
                        binds.iter().for_each(|&(v, _)| self.body.vars[v].constrained = true);
                    }
                    let binds = self.body.list(binds.iter().flat_map(|&(v, e)| [v.0, e.0]));
                    self.push(Expr::LetRec { binds, body: acc }, ty, span)
                }
                Step::Destructure(var, value, p) if self.shared(var, p) => {
                    let body = self.parts(var, p, acc, ty, span);
                    self.push(Expr::Let { var, value, body }, ty, span)
                }
                Step::Destructure(var, value, p) => {
                    let clause = Clause { pats: vec![p], action: acc };
                    let tree = matchcomp::decide(self, vec![var], vec![clause], ty, span);
                    self.push(Expr::Let { var, value, body: tree }, ty, span)
                }
            };
        }
        acc
    }

    /// Whether a local of pattern `p` is used at several types, and then `var`, the value taken
    /// apart, is quantified as they are together.
    fn shared(&mut self, var: VarId, p: PatId) -> bool {
        let mut quant = Vec::new();
        for l in pattern_locals(&self.m.typed.hir, p) {
            let v = self.local(l);
            quant.extend(self.body.ids(self.body.vars[v].quant));
        }
        quant.sort_unstable();
        quant.dedup();
        self.body.vars[var].quant = self.body.list(quant.iter().map(|t: &TypeId| t.0));
        !quant.is_empty()
    }

    /// `body` with each local of `p` bound by a `let` of its own to its part of `whole`: each use at
    /// another type takes a copy of `whole` at that type apart.
    fn parts(&mut self, whole: VarId, p: PatId, body: ExprId, ty: TypeId, span: ByteRange) -> ExprId {
        let locals = pattern_locals(&self.m.typed.hir, p);
        let own: Vec<VarId> = locals.iter().map(|&l| self.local(l)).collect();
        let binder = self.body.vars[whole];
        let mut acc = body;
        for (k, &var) in own.iter().enumerate() {
            for (&l, &v) in locals.iter().zip(&own) {
                let part = self.fresh(self.body.vars[v].ty);
                self.locals[l] = Some(part);
            }
            let part = self.locals[locals[k]].expect("just made");
            let of = self.body.vars[var].ty;
            let action = self.push(Expr::Local(part, Range::default()), of, span);
            let copy = self.fresh(binder.ty);
            let clause = Clause { pats: vec![p], action };
            let part = matchcomp::decide(self, vec![copy], vec![clause], of, span);
            let value = self.push(Expr::Local(whole, binder.quant), binder.ty, span);
            let value = self.push(Expr::Let { var: copy, value, body: part }, of, span);
            acc = self.push(Expr::Let { var, value, body: acc }, ty, span);
        }
        for (&l, &v) in locals.iter().zip(&own) {
            self.locals[l] = Some(v);
        }
        acc
    }

    /// A group of one definition: a binding, or a recursive group of one if its value uses
    /// its own variable.
    fn let_def(&mut self, d: LetDefId) -> Step {
        let typed = self.m.typed;
        let start = self.body.exprs.next_index();
        let value = self.let_value(d);
        let l = match let_binds(&typed.hir.let_defs[d]) {
            LetBinds::Local(l) => l,
            LetBinds::Pattern(p) => {
                return Step::Destructure(self.fresh(self.ty(typed.pat_type[p])), value, p);
            }
        };
        let v = self.local(l);
        let own = |x: &Expr| matches!(x, Expr::Local(u, _) if *u == v);
        if self.body.exprs.as_slice()[start.0 as usize..].iter().any(own) {
            Step::Rec(self.recursive_binds(d, value))
        } else {
            Step::Let(v, value)
        }
    }

    /// `d`'s value: a function of its parameters, or its body.
    fn let_value(&mut self, d: LetDefId) -> ExprId {
        let typed = self.m.typed;
        let def = typed.hir.let_defs[d];
        let ty = match let_binds(&def) {
            LetBinds::Local(l) => self.ty(typed.local_type[l]),
            LetBinds::Pattern(p) => self.ty(typed.pat_type[p]),
        };
        self.function(def.params, def.body, ty, typed.hir.expr_span[def.body])
    }

    /// `d`'s bindings in a recursive group: its function, or each variable it binds as a
    /// [`Reason::RecursiveValue`]: the frontend refuses them in a `let`.
    fn recursive_binds(&mut self, d: LetDefId, value: ExprId) -> Vec<(VarId, ExprId)> {
        let hir = &self.m.typed.hir;
        let def = hir.let_defs[d];
        if let (Some(l), Expr::Lam { .. }) = (def.local, self.body.exprs[value]) {
            return vec![(self.local(l), value)];
        }
        let locals = pattern_or_local(hir, d);
        let span = hir.expr_span[def.body];
        let unsupported = |lw: &mut Self, l| {
            let v = lw.local(l);
            (v, lw.push(Expr::Unsupported(Reason::RecursiveValue), lw.body.vars[v].ty, span))
        };
        locals.into_iter().map(|l| unsupported(self, l)).collect()
    }
}

/// One `let` group, lowered, waiting for the code after it.
enum Step {
    /// `let var = value`.
    Let(VarId, ExprId),
    /// Mutually recursive functions.
    Rec(Vec<(VarId, ExprId)>),
    /// `pattern = value`, through a variable holding the value.
    Destructure(VarId, ExprId, PatId),
}

/// Child `k` of call `e` lowered as `head`: the function, then the arguments (a
/// constructor's or a short-circuit's function is not lowered).
fn call_child(hir: &ir::Hir, e: ir::ExprId, head: Head, k: usize) -> Option<ir::ExprId> {
    let ExprKind::Call { func, args } = hir.exprs[e] else { unreachable!("a call") };
    let k = match head {
        Head::Func if k == 0 => return Some(func),
        Head::Func => k - 1,
        Head::Con(_) | Head::Record(_) | Head::And | Head::Or => k,
    };
    (k < args.len as usize).then(|| hir.at(args, k))
}

/// What a `let` definition binds: one local, or a destructuring's pattern's.
enum LetBinds {
    Local(LocalId),
    Pattern(PatId),
}

fn let_binds(def: &ir::LetDef) -> LetBinds {
    match def.local {
        Some(l) => LetBinds::Local(l),
        None => LetBinds::Pattern(def.pattern.expect("a destructuring has a pattern")),
    }
}

/// The variables `let` definition `d` binds.
fn pattern_or_local(hir: &ir::Hir, d: LetDefId) -> Vec<LocalId> {
    match let_binds(&hir.let_defs[d]) {
        LetBinds::Local(l) => vec![l],
        LetBinds::Pattern(p) => pattern_locals(hir, p),
    }
}

/// The variables pattern `p` binds.
fn pattern_locals(hir: &ir::Hir, p: PatId) -> Vec<LocalId> {
    let locals = |q: PatId| match hir.pats[q] {
        PatKind::Var(l) | PatKind::Alias(_, l) => vec![l],
        PatKind::Record(ls) => hir.ids(ls).collect(),
        _ => Vec::new(),
    };
    pattern_nodes(hir, p).flat_map(locals).collect()
}

/// Pattern `p`'s nodes, each before its subpatterns (from an explicit stack: patterns nest
/// as deep as the program writes them).
pub(crate) fn pattern_nodes(hir: &ir::Hir, p: PatId) -> impl Iterator<Item = PatId> + '_ {
    let mut todo = vec![p];
    std::iter::from_fn(move || {
        let p = todo.pop()?;
        match hir.pats[p] {
            PatKind::Alias(q, _) => todo.push(q),
            PatKind::Ctor { args: ps, .. } | PatKind::Tuple(ps) | PatKind::List(ps) => {
                todo.extend(hir.ids(ps));
            }
            PatKind::Cons(h, t) => todo.extend([h, t]),
            PatKind::Var(_)
            | PatKind::Record(_)
            | PatKind::Anything
            | PatKind::Literal(_)
            | PatKind::Unit
            | PatKind::Error => {}
        }
        Some(p)
    })
}

/// The scalar value of a char literal's bytes (0 for a rejected, empty one).
pub(crate) fn code_point(bytes: &[u8]) -> u32 {
    str::from_utf8(bytes).ok().and_then(|s| s.chars().next()).map_or(0, u32::from)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_char_literal_is_its_code_point() {
        for c in ['a', 'é', '€', '\u{FFFF}', '😀'] {
            assert_eq!(code_point(c.to_string().as_bytes()), c as u32, "{c}");
        }
    }
}
