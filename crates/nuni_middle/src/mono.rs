//! Monomorphization: the program the roots reach, with one copy
//! of each definition per instantiation they use, so no type holds a variable (B-I2). This is
//! specialization as MLton does it (Weeks, "Whole-Program Compilation in MLton", ML Workshop 2006):
//! instances are found from the roots by a worklist, keyed by the definition and its instantiation,
//! a type list closed by substitution and hash-consed, so a key compares in constant time.
//!
//! Inside a body, a `let` group with quantifiers (`let` is generalized) is copied once per
//! instantiation its scope uses, all copies bound where the group was; a group nothing uses is
//! copied once, since a `let` value is evaluated even when unused, or if no type resolves it stands
//! for the top-level values it names, which are evaluated all the same. A type variable no
//! instantiation fixes defaults by its class (`number` to `Int`…, [`Types::close`]).
//!
//! Every primitive is resolved at its type (the interpreter resolves it by its values, so each
//! checks the other): to a [`Prim`] of [`PRIMS`], to `List.append` for `++` on lists, or
//! to a function generated per type: structural equality and order, the last field compared
//! in tail position, so comparing long lists takes no stack. A record's fields are compared in
//! the order of their names ([`Core::by_name`]), never their symbols' (I12). A primitive with no case at its type
//! is a `Backend` diagnostic, as is an unsupported node ([`nuni_core::reach`]).
//!
//! Copies multiply a program: each instance is a whole body, and types that grow round a cycle
//! of uses have no finite set of instances, which [`termination`] reports before any copy is
//! made. A finite program can still be too large: every node made is charged to a budget
//! linear in the lowered program's size ([`WORK_PER_NODE`]), past which the program is a
//! `Limit`, as inference's work budget. Bodies nest arbitrarily deep, so each is copied from an
//! explicit stack of tasks.

use std::cmp::Ordering;
use std::collections::VecDeque;

use nuni_base::hash::{FxHashMap as HashMap, FxHashSet};
use nuni_base::{ByteRange, Range};
use nuni_base::{Diagnostic, IndexVec, Interner, NO_NAME, Phase, Span, Symbol, codes};

use nuni_core::{
    Arm, Base, Body, Core, Def, DefId, EQ, Expr, ExprId, FALSE, GT, Head, LT, PRIMS, Prim, Site, TRUE, Test,
    Type, TypeId, UnionId, VarId, float, reach, termination,
};

/// The nodes monomorphization may make per node of the lowered program, and besides
/// ([`WORK_BASE`]).
const WORK_PER_NODE: usize = 32;
/// The nodes monomorphization may make whatever the program's size.
const WORK_BASE: usize = 1 << 20;

/// The monomorphic program `roots` reach, and each root's definition in it; or the `Backend`
/// diagnostics of what the roots reach that cannot run. `names` resolves the program's symbols,
/// for messages. Debug builds check the result (B-I1, B-I2).
pub fn monomorphize(
    core: &Core,
    roots: &[DefId],
    names: &Interner,
) -> Result<(Core, Vec<DefId>), Vec<Diagnostic>> {
    let reached = reach(core, roots);
    if !reached.diagnostics.is_empty() {
        return Err(reached.diagnostics);
    }
    let growing = termination(core, roots, names);
    if !growing.is_empty() {
        return Err(growing);
    }
    let mut m = Mono::new(core, names);
    let roots = roots
        .iter()
        .map(|&r| {
            let mut memo = HashMap::default();
            let inst = core.defs[r].quant.iter().map(|&q| m.out.types.close(q, &mut memo));
            let inst = inst.collect();
            m.demand(Work::Instance(r, inst), core.defs[r].site)
        })
        .collect();
    while let Some((d, work)) = m.queue.pop_front() {
        m.within_budget(0, d)?;
        let body = match work {
            Work::Instance(src, inst) => Copier::new(&mut m, d, src, &inst).run()?,
            generated => m.generate(d, generated),
        };
        m.work += body.exprs.len();
        m.out.defs[d].body = body;
    }
    if m.diagnostics.is_empty() {
        #[cfg(debug_assertions)]
        if let Err(e) = nuni_core::check(&m.out).and(nuni_core::check_monomorphic(&m.out)) {
            panic!("monomorphization broke B-I1 or B-I2: {:?}", &e[..e.len().min(3)]);
        }
        Ok((m.out, roots))
    } else {
        m.diagnostics.sort_by(|a, b| a.sort_key().cmp(&b.sort_key()));
        Err(m.diagnostics)
    }
}

/// A definition of the monomorphic program, by what it is a copy of or generated for.
#[derive(Clone, PartialEq, Eq, Hash, Debug)]
enum Work {
    /// A source definition at an instantiation of its quantifiers.
    Instance(DefId, Box<[TypeId]>),
    /// A structural comparison on a union type.
    Structural(Base, TypeId),
    /// A comparison built on a structural one.
    Derived(Derived, TypeId),
    /// `(::)` on a list type, unapplied.
    Cons(TypeId),
    /// A key's hash, of a type that has one but no primitive, or 0.
    Hash(TypeId),
    /// The hash of what came before and a union or a record.
    HashPart(TypeId),
    /// Whether a type of keys has a hash.
    IsHashed(TypeId),
    /// Format an aggregate, parenthesizing nested constructor applications.
    Debug(TypeId, bool),
}

/// `base`'s result's tag for two equal values: `True` or `EQ`.
fn same(base: Base) -> u32 {
    match base {
        Base::Equal => TRUE,
        Base::Order => EQ,
    }
}

/// A comparison built on a structural one.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
enum Derived {
    NotEqual,
    Lt,
    Le,
    Gt,
    Ge,
}

/// How a [`Derived`] comparison reads its base's result: the `Bool` tag it gives when the
/// result has tag `test`, and the one it gives otherwise.
struct Rule {
    base: Base,
    test: u32,
    pass: u32,
    fail: u32,
}

impl Derived {
    fn rule(self) -> Rule {
        let (base, test, pass, fail) = match self {
            Derived::NotEqual => (Base::Equal, TRUE, FALSE, TRUE),
            Derived::Lt => (Base::Order, LT, TRUE, FALSE),
            Derived::Le => (Base::Order, GT, FALSE, TRUE),
            Derived::Gt => (Base::Order, GT, TRUE, FALSE),
            Derived::Ge => (Base::Order, LT, FALSE, TRUE),
        };
        Rule { base, test, pass, fail }
    }
}

/// The program being built.
struct Mono<'c> {
    src: &'c Core,
    names: &'c Interner,
    out: Core,
    made: HashMap<Work, DefId>,
    queue: VecDeque<(DefId, Work)>,
    /// The nodes made so far, and how many may be.
    work: usize,
    budget: usize,
    diagnostics: Vec<Diagnostic>,
    bool: Option<TypeId>,
    order: Option<TypeId>,
}

impl<'c> Mono<'c> {
    fn new(src: &'c Core, names: &'c Interner) -> Self {
        let mut out = src.without_defs();
        out.known.list_append = None;
        let mut union = |u: Option<UnionId>| u.map(|u| out.types.intern(Type::Union(u, [].into())));
        let (bool, order) = (union(src.known.bool), union(src.known.order));
        let size: usize = src.defs.iter().map(|d| d.body.exprs.len()).sum();
        Mono {
            src,
            names,
            out,
            made: HashMap::default(),
            queue: VecDeque::new(),
            work: 0,
            budget: WORK_PER_NODE * size + WORK_BASE,
            diagnostics: Vec::new(),
            bool,
            order,
        }
    }

    /// Whether the nodes made, with `pending` more of definition `d`'s body, are within the
    /// budget: else its `Limit`.
    fn within_budget(&self, pending: usize, d: DefId) -> Result<(), Vec<Diagnostic>> {
        if self.work + pending <= self.budget {
            return Ok(());
        }
        let def = &self.out.defs[d];
        let ty = self.out.types.show(def.ty, &self.out.unions, self.names);
        let message = format!(
            "monomorphization makes more than {} nodes ({WORK_PER_NODE} per node of the \
             program, plus {WORK_BASE}), one copy of each definition per type it is used at; \
             `{}` is wanted at type `{ty}`",
            self.budget,
            self.names.resolve(def.site.name),
        );
        let site = def.site;
        let span = Span::new(site.file, site.span.start, site.span.end);
        Err(vec![Diagnostic::limit(Phase::Backend, codes::INSTANCE_LIMIT, span, message)])
    }

    /// The definition doing `work`, added (its body to be built) if new.
    fn demand(&mut self, work: Work, site: Site) -> DefId {
        if let Some(&d) = self.made.get(&work) {
            return d;
        }
        let (site, rank, ty) = match &work {
            Work::Instance(src, inst) => {
                let def = &self.src.defs[*src];
                let mut memo = def.quant.iter().copied().zip(inst.iter().copied()).collect();
                (def.site, def.rank, self.out.types.close(def.ty, &mut memo))
            }
            // A generated function has no effect to order: it comes after every value.
            &Work::Structural(base, t) => (site, u32::MAX, self.binary(t, self.result(base))),
            &Work::Derived(_, t) => (site, u32::MAX, self.binary(t, self.bool)),
            &Work::Hash(t) => {
                let int = self.out.types.intern(Type::Int);
                (site, u32::MAX, self.out.types.arrows(&[t], int))
            }
            &Work::HashPart(t) => {
                let int = self.out.types.intern(Type::Int);
                (site, u32::MAX, self.out.types.arrows(&[int, t], int))
            }
            &Work::IsHashed(t) => {
                let bool = self.bool.expect("the library asks with an `if`");
                (site, u32::MAX, self.out.types.arrows(&[t], bool))
            }
            &Work::Debug(t, _) => {
                let string = self.out.types.intern(Type::String);
                (site, u32::MAX, self.out.types.arrows(&[t], string))
            }
            &Work::Cons(t) => (site, u32::MAX, t),
        };
        let def =
            Def { site, rank, quant: Vec::new(), constrained: false, ty, body: Body::default() };
        let d = self.out.defs.push(def);
        self.made.insert(work.clone(), d);
        self.queue.push_back((d, work));
        d
    }

    /// `Bool` or `Order`, if the program has it.
    fn result(&self, base: Base) -> Option<TypeId> {
        match base {
            Base::Equal => self.bool,
            Base::Order => self.order,
        }
    }

    /// `t -> t -> r`.
    fn binary(&mut self, t: TypeId, r: Option<TypeId>) -> TypeId {
        let r = r.expect("a comparison is resolved only where its result type exists");
        self.out.types.arrows(&[t, t], r)
    }

    /// Primitive `name` at monomorphic type `ty`, needed at `site`: a [`Prim`] or a call of a
    /// definition; `None` if it has no case there.
    fn resolve(&mut self, name: &str, ty: TypeId, site: Site) -> Option<Expr> {
        let Type::Fn([arg, _]) = self.out.types[ty] else { return None };
        if let Some(p) = self.prim(name, arg) {
            return self.fits(p, ty).then_some(Expr::Prim(p));
        }
        match name {
            "Debug.toString" => self.debug(arg, false, site),
            "Basics.eq" => self.comparison(Base::Equal, arg, site),
            "Basics.compare" => self.comparison(Base::Order, arg, site),
            "Basics.neq" => self.derived(Derived::NotEqual, arg, site),
            "Basics.lt" => self.derived(Derived::Lt, arg, site),
            "Basics.le" => self.derived(Derived::Le, arg, site),
            "Basics.gt" => self.derived(Derived::Gt, arg, site),
            "Basics.ge" => self.derived(Derived::Ge, arg, site),
            "Dict.hash" => Some(self.call(Work::Hash(arg), site)),
            "Dict.isHashed" => Some(self.call(Work::IsHashed(arg), site)),
            "Basics.append" => match &self.out.types[arg] {
                Type::Union(UnionId::LIST, elem) => {
                    let append = self.src.known.list_append?;
                    let inst = elem.clone();
                    Some(self.call(Work::Instance(append, inst), site))
                }
                _ => None,
            },
            "List.cons" => Some(self.call(Work::Cons(ty), site)),
            _ => None,
        }
    }

    /// The operation primitive `name` is when its first argument has type `arg` ([`PRIMS`]).
    fn prim(&self, name: &str, arg: TypeId) -> Option<Prim> {
        let (types, known) = (&self.out.types, &self.src.known);
        PRIMS
            .iter()
            .find(|i| !i.name.is_empty() && i.name == name && i.params[0].admits(arg, types, known))
            .map(|i| i.prim)
    }

    /// Whether `ty` is a type operation `p` has. The library's calls of kernel functions have
    /// only the types that are written for them: without one, a result would be taken for whatever
    /// its variable defaults to, and `==` on two such be always true.
    fn fits(&self, p: Prim, mut ty: TypeId) -> bool {
        let (types, known, info) = (&self.out.types, &self.src.known, p.info());
        for param in info.params {
            let Type::Fn([arg, rest]) = types[ty] else { return false };
            if !param.admits(arg, types, known) {
                return false;
            }
            ty = rest;
        }
        info.result.admits(ty, types, known)
    }

    /// A use of the definition doing `work`.
    fn call(&mut self, work: Work, site: Site) -> Expr {
        Expr::Global(self.demand(work, site), Range::default())
    }

    /// A private library helper whose first argument is the collection. Its
    /// quantifiers need not occur in the order of the collection parameters.
    fn helper(&self, module: &str, name: &str, args: &[TypeId]) -> Option<Work> {
        let module = self.names.get(module)?;
        let name = self.names.get(name)?;
        let (id, def) = self.src.defs.iter_enumerated().find(|(_, def)| {
            let h = def.site.home;
            (h.author, h.project, h.module, def.site.name)
                == (Symbol::NUNI, Symbol::CORE, module, name)
        })?;
        let Type::Fn([first, _]) = self.src.types[def.ty] else { return None };
        let Type::Union(_, params) = &self.src.types[first] else { return None };
        let inst = def
            .quant
            .iter()
            .map(|q| args.get(params.iter().position(|p| p == q)?).copied())
            .collect::<Option<_>>()?;
        Some(Work::Instance(id, inst))
    }

    fn debug(&mut self, t: TypeId, nested: bool, site: Site) -> Option<Expr> {
        if let Some(p) = self.prim("Debug.toString", t) {
            return Some(Expr::Prim(p));
        }
        let work = match &self.out.types[t] {
            Type::Union(UnionId::LIST, args) => self.helper("Debug", "showList", args)?,
            Type::Union(u, args) if Some(*u) == self.src.known.dict => {
                self.helper("Debug", "showDict", args)?
            }
            Type::Union(u, args) if Some(*u) == self.src.known.set => {
                self.helper("Debug", "showSet", args)?
            }
            Type::Record(..) | Type::Union(..) => Work::Debug(t, nested),
            _ => return None,
        };
        Some(self.call(work, site))
    }

    /// Comparison `base` at `t`: a primitive, the instance written for the type, or a comparison
    /// of its structure.
    fn comparison(&mut self, base: Base, t: TypeId, site: Site) -> Option<Expr> {
        self.result(base)?;
        if let Some(p) = self.prim(base.primitive(), t) {
            return Some(Expr::Prim(p));
        }
        if let Some((head, args)) = Head::of(&self.out.types[t])
            && let Some(d) = self.src.written(base, head)
        {
            let work = Work::Instance(d, args.into());
            return Some(self.call(work, self.src.defs[d].site));
        }
        match &self.out.types[t] {
            Type::Union(..) | Type::Record(..) => Some(self.call(Work::Structural(base, t), site)),
            _ => None,
        }
    }

    /// Comparison `op` at `t`, if `t` has the structural comparison it is built on.
    fn derived(&mut self, op: Derived, t: TypeId, site: Site) -> Option<Expr> {
        self.comparison(op.rule().base, t, site)?;
        Some(self.call(Work::Derived(op, t), site))
    }

    /// Reports primitive `name` as having no case at `ty`.
    fn unresolved(&mut self, name: &str, ty: TypeId, site: Site) {
        let shown = self.out.types.show(ty, &self.out.unions, self.names);
        let span = Span::new(site.file, site.span.start, site.span.end);
        let message = format!("`{name}` at type `{shown}` is not supported by the backend yet");
        self.diagnostics.push(Diagnostic::error(Phase::Backend, codes::UNRESOLVED, span, message));
    }

    /// The body of generated definition `d`.
    fn generate(&mut self, d: DefId, work: Work) -> Body {
        let def = &self.out.defs[d];
        let site = def.site;
        let ty = def.ty;
        let mut g = Gen { m: self, body: Body::default(), site };
        let root = match work {
            Work::Instance(..) => unreachable!("instances are copied"),
            Work::Structural(base, t) => g.structural(base, t),
            Work::Derived(op, t) => g.derived(op, t),
            Work::Cons(_) => g.cons(ty),
            Work::Hash(t) => g.hash(t),
            Work::HashPart(t) => g.hash_part(t),
            Work::IsHashed(t) => {
                let hashed = g.m.src.hashed(&g.m.out.types, t);
                let x = g.var(t);
                let bool = g.result(Base::Equal);
                let body = g.tag(if hashed { TRUE } else { FALSE }, bool);
                g.lambda(&[x], body)
            }
            Work::Debug(t, nested) => g.debug(t, nested, ty),
        };
        g.body.root = root;
        g.body
    }
}

/// One output buffer for an append chain or a generated formatter. Keep the
/// accumulator and the next two strings out of the list, so a three-part
/// append loop can reuse its buffer without allocating any cells.
fn concat(core: &mut Core, body: &mut Body, span: ByteRange, pieces: &[ExprId]) -> ExprId {
    if let [only] = pieces {
        return *only;
    }
    let string = core.types.intern(Type::String);
    let (p, ty, args) = if let [a, b] = pieces {
        let ty = core.types.arrows(&[string, string], string);
        (Prim::StrAppend, ty, body.list([a.0, b.0]))
    } else {
        let list = core.types.intern(Type::Union(UnionId::LIST, [string].into()));
        let nil = Expr::Con { tag: nuni_core::NIL, args: Range::default() };
        let mut xs = body.push(nil, list, span);
        for &piece in pieces[3..].iter().rev() {
            let args = body.list([piece.0, xs.0]);
            xs = body.push(Expr::Con { tag: nuni_core::CONS, args }, list, span);
        }
        let ty = core.types.arrows(&[string, string, string, list], string);
        let args = body.list([pieces[0].0, pieces[1].0, pieces[2].0, xs.0]);
        (Prim::StrAppendMany, ty, args)
    };
    let func = body.push(Expr::Prim(p), ty, span);
    body.push(Expr::App { func, args }, string, span)
}

/// A generated function's body, built node by node at its site.
struct Gen<'m, 'c> {
    m: &'m mut Mono<'c>,
    body: Body,
    site: Site,
}

impl Gen<'_, '_> {
    fn node(&mut self, expr: Expr, ty: TypeId) -> ExprId {
        self.body.push(expr, ty, self.site.span)
    }

    fn var(&mut self, ty: TypeId) -> VarId {
        self.body.var(self.site.name, ty, &[])
    }

    fn local(&mut self, v: VarId) -> ExprId {
        self.node(Expr::Local(v, Range::default()), self.body.vars[v].ty)
    }

    /// Nullary constructor `tag` of union type `ty`.
    fn tag(&mut self, tag: u32, ty: TypeId) -> ExprId {
        self.node(Expr::Con { tag, args: Range::default() }, ty)
    }

    fn switch(&mut self, on: VarId, arms: Vec<Arm>, ty: TypeId) -> ExprId {
        let arms = self.body.arm_list(arms);
        self.node(Expr::Switch { on, arms }, ty)
    }

    /// `f x y`, of type `r`.
    fn call(&mut self, f: Expr, f_ty: TypeId, x: ExprId, y: ExprId, r: TypeId) -> ExprId {
        let func = self.node(f, f_ty);
        let args = self.body.list([x.0, y.0]);
        self.node(Expr::App { func, args }, r)
    }

    /// `\x y -> body x y`, `x` and `y` of type `t`, `body` of type `r`.
    fn lambda2(
        &mut self,
        t: TypeId,
        r: TypeId,
        body: impl FnOnce(&mut Self, VarId, VarId) -> ExprId,
    ) -> ExprId {
        let (x, y) = (self.var(t), self.var(t));
        let body = body(self, x, y);
        let params = self.body.list([x.0, y.0]);
        let ty = self.m.out.types.arrows(&[t, t], r);
        self.node(Expr::Lam { params, body }, ty)
    }

    /// `base`'s result type.
    fn result(&self, base: Base) -> TypeId {
        self.m.result(base).expect("a comparison is generated only where its result type exists")
    }

    /// Generate a formatter per aggregate type. A recursive field refers back
    /// to the already demanded formatter, as for structural comparison.
    fn debug(&mut self, t: TypeId, nested: bool, ty: TypeId) -> ExprId {
        let x = self.var(t);
        let string = self.m.out.types.intern(Type::String);
        let body = match self.m.out.types[t].clone() {
            Type::Record(names, fields) => {
                let mut pieces = vec![self.literal("{")];
                for (i, k) in self.m.out.by_name(&names).into_iter().enumerate() {
                    let prefix = if i == 0 { " " } else { ", " };
                    let label = self.m.names.resolve(names[k]);
                    pieces.push(self.literal(&format!("{prefix}{label} = ")));
                    pieces.push(self.debug_field(x, Part::Named(names[k]), fields[k], false));
                }
                pieces.push(self.literal(if names.is_empty() { "}" } else { " }" }));
                self.concat(pieces)
            }
            Type::Union(u, args) => {
                let union = self.m.out.unions[u].clone();
                let map: Vec<_> = union.params.iter().copied().zip(args.iter().copied()).collect();
                let tuple = union.is_tuple();
                let mut arms = vec![];
                for (tag, fields) in union.ctors.iter().enumerate() {
                    let wrap = tuple || (nested && !fields.is_empty());
                    let mut pieces = vec![];
                    if wrap {
                        pieces.push(self.literal("("));
                    }
                    if !tuple {
                        pieces.push(self.literal(&self.m.src.ctor_names[&u][tag]));
                    }
                    for (i, &field) in fields.iter().enumerate() {
                        if !tuple || i != 0 {
                            pieces.push(self.literal(if tuple { "," } else { " " }));
                        }
                        let f = self.m.out.types.subst(field, &map);
                        // A collection renders as a call such as Dict.fromList [].
                        let known = self.m.src.known;
                        let group = !tuple
                            && matches!(self.m.out.types[f], Type::Union(id, _)
                            if [known.dict, known.set].contains(&Some(id)));
                        if group {
                            pieces.push(self.literal("("));
                        }
                        pieces.push(self.debug_field(
                            x,
                            Part::Field(tag as u32, i as u32),
                            f,
                            !tuple,
                        ));
                        if group {
                            pieces.push(self.literal(")"));
                        }
                    }
                    if wrap {
                        pieces.push(self.literal(")"));
                    }
                    arms.push(Arm { test: Test::Tag(tag as u32), body: self.concat(pieces) });
                }
                self.switch(x, arms, string)
            }
            _ => unreachable!("only aggregates need generated formatters"),
        };
        let params = self.body.list([x.0]);
        self.node(Expr::Lam { params, body }, ty)
    }

    fn debug_field(&mut self, x: VarId, part: Part, t: TypeId, nested: bool) -> ExprId {
        let string = self.m.out.types.intern(Type::String);
        let ty = self.m.out.types.arrows(&[t], string);
        let Some(f) = self.m.debug(t, nested, self.site) else {
            self.m.unresolved("Debug.toString", ty, self.site);
            return self.node(Expr::Fail, string);
        };
        let func = self.node(f, ty);
        let arg = self.node(part.of(x), t);
        let args = self.body.list([arg.0]);
        self.node(Expr::App { func, args }, string)
    }

    fn literal(&mut self, text: &str) -> ExprId {
        let id = self.m.out.strings.push(text.as_bytes());
        let string = self.m.out.types.intern(Type::String);
        self.node(Expr::Str(id), string)
    }

    fn concat(&mut self, pieces: Vec<ExprId>) -> ExprId {
        concat(&mut self.m.out, &mut self.body, self.site.span, &pieces)
    }

    /// Comparison `base` on union or record type `t`: by tag, then the fields left to right,
    /// stopping at the first pair that differs, the last pair compared in tail position. Tags
    /// order constructors, so `[]` orders before `x :: xs`; for equality, the constructors
    /// other than `x`'s share one default arm. A record's fields go by name.
    fn structural(&mut self, base: Base, t: TypeId) -> ExprId {
        let r = self.result(base);
        let (names, types) = match self.m.out.types[t].clone() {
            Type::Record(names, types) => (names, types),
            Type::Union(u, args) => return self.constructors(base, t, u, &args),
            _ => unreachable!("a union or a record"),
        };
        let parts: Vec<(Part, TypeId)> = (self.m.out.by_name(&names).into_iter())
            .map(|k| (Part::Named(names[k]), types[k]))
            .collect();
        self.lambda2(t, r, |g, x, y| g.fields(base, x, y, &parts))
    }

    /// [`Gen::structural`] on union type `t`, `u` applied to `args`.
    fn constructors(&mut self, base: Base, t: TypeId, u: UnionId, args: &[TypeId]) -> ExprId {
        let r = self.result(base);
        let union = self.m.out.unions[u].clone();
        let map: Vec<(TypeId, TypeId)> =
            union.params.iter().copied().zip(args.iter().copied()).collect();
        let n = union.ctors.len() as u32;
        self.lambda2(t, r, |g, x, y| {
            let mut outer = Vec::with_capacity(n as usize);
            for (k, fields) in (0..n).zip(&union.ctors) {
                let parts: Vec<(Part, TypeId)> = (fields.iter().zip(0..))
                    .map(|(&f, index)| (Part::Field(k, index), g.m.out.types.subst(f, &map)))
                    .collect();
                let mut inner = Vec::new();
                for j in 0..n {
                    let body = match (base, j.cmp(&k)) {
                        (_, Ordering::Equal) => g.fields(base, x, y, &parts),
                        (Base::Equal, _) => continue,
                        (Base::Order, Ordering::Less) => g.tag(GT, r),
                        (Base::Order, Ordering::Greater) => g.tag(LT, r),
                    };
                    inner.push(Arm { test: Test::Tag(j), body });
                }
                if base == Base::Equal && n > 1 {
                    let differ = g.tag(FALSE, r);
                    inner.push(Arm { test: Test::Default, body: differ });
                }
                let body = g.switch(y, inner, r);
                outer.push(Arm { test: Test::Tag(k), body });
            }
            g.switch(x, outer, r)
        })
    }

    /// Parts `parts` of `x` and `y`, each of its type, compared by `base` in order: the first
    /// result that is not [`Base::same`] is the answer.
    fn fields(&mut self, base: Base, x: VarId, y: VarId, parts: &[(Part, TypeId)]) -> ExprId {
        let r = self.result(base);
        let Some((&last, init)) = parts.split_last() else { return self.tag(same(base), r) };
        let mut acc = self.field(base, x, y, last);
        for &part in init.iter().rev() {
            let value = self.field(base, x, y, part);
            let c = self.var(r);
            let differ = self.local(c);
            let arms = vec![
                Arm { test: Test::Tag(same(base)), body: acc },
                Arm { test: Test::Default, body: differ },
            ];
            let body = self.switch(c, arms, r);
            acc = self.node(Expr::Let { var: c, value, body }, r);
        }
        acc
    }

    /// Part `part` of `x` and `y`, of type `f`, compared by `base`.
    fn field(&mut self, base: Base, x: VarId, y: VarId, (part, f): (Part, TypeId)) -> ExprId {
        let r = self.result(base);
        let (fx, fy) = (self.node(part.of(x), f), self.node(part.of(y), f));
        let f_ty = self.m.out.types.arrows(&[f, f], r);
        match self.m.comparison(base, f, self.site) {
            Some(op) => self.call(op, f_ty, fx, fy, r),
            None => {
                self.m.unresolved(base.primitive(), f_ty, self.site);
                self.node(Expr::Fail, r)
            }
        }
    }

    /// Comparison `op` on `t`: its base comparison, then a test of the result.
    fn derived(&mut self, op: Derived, t: TypeId) -> ExprId {
        // Of `Float`s `x > y` is `y < x`: that one comes first takes one test less than that one comes last.
        let float = matches!(self.m.out.types[t], Type::Float);
        let (op, reversed) = match op {
            Derived::Gt if float => (Derived::Lt, true),
            Derived::Ge if float => (Derived::Le, true),
            _ => (op, false),
        };
        let rule = op.rule();
        let (base_r, bool) = (self.result(rule.base), self.result(Base::Equal));
        self.lambda2(t, bool, |g, x, y| {
            let base = g.m.comparison(rule.base, t, g.site);
            let base = base.expect("a derived comparison is demanded only where its base exists");
            let base_ty = g.m.out.types.arrows(&[t, t], base_r);
            let (ax, ay) = (g.local(x), g.local(y));
            let (first, second) = if reversed { (ay, ax) } else { (ax, ay) };
            let value = g.call(base, base_ty, first, second, base_r);
            let c = g.var(base_r);
            let (pass, fail) = (g.tag(rule.pass, bool), g.tag(rule.fail, bool));
            let arms = vec![
                Arm { test: Test::Tag(rule.test), body: pass },
                Arm { test: Test::Default, body: fail },
            ];
            let body = g.switch(c, arms, bool);
            g.node(Expr::Let { var: c, value, body }, bool)
        })
    }

    /// `\params -> body`.
    fn lambda(&mut self, params: &[VarId], body: ExprId) -> ExprId {
        let types: Vec<TypeId> = params.iter().map(|&p| self.body.vars[p].ty).collect();
        let ty = self.m.out.types.arrows(&types, self.body.types[body]);
        let params = self.body.list(params.iter().map(|p| p.0));
        self.node(Expr::Lam { params, body }, ty)
    }

    fn int(&mut self, n: i64) -> ExprId {
        let int = self.m.out.types.intern(Type::Int);
        self.node(Expr::Int(n), int)
    }

    /// The hash of a key: 0 for a type without one.
    fn hash(&mut self, t: TypeId) -> ExprId {
        let x = self.var(t);
        let start = self.int(0);
        let body = if self.m.src.hashed(&self.m.out.types, t) {
            let part = self.local(x);
            self.hash_with(start, part, t)
        } else {
            start
        };
        self.lambda(&[x], body)
    }

    /// The hash of `hash` and then `x`, of type `t`.
    fn hash_with(&mut self, hash: ExprId, x: ExprId, t: TypeId) -> ExprId {
        let int = self.m.out.types.intern(Type::Int);
        let number = match self.m.out.types[t] {
            Type::Int => x,
            Type::Char | Type::Float | Type::String => {
                let p = match self.m.out.types[t] {
                    Type::Char => Prim::CharToCode,
                    Type::Float => Prim::FloatHash,
                    _ => Prim::StrHash,
                };
                let ty = self.m.out.types.arrows(&[t], int);
                let func = self.node(Expr::Prim(p), ty);
                let args = self.body.list([x.0]);
                self.node(Expr::App { func, args }, int)
            }
            _ => {
                let ty = self.m.out.types.arrows(&[int, t], int);
                let part = self.m.call(Work::HashPart(t), self.site);
                return self.call(part, ty, hash, x, int);
            }
        };
        let ty = self.m.out.types.arrows(&[int, int], int);
        self.call(Expr::Prim(Prim::HashMix), ty, hash, number, int)
    }

    /// The hash of what came before and a union or a record, `t`: a union's tag if it has others,
    /// and the fields left to right, a record's by name.
    fn hash_part(&mut self, t: TypeId) -> ExprId {
        let int = self.m.out.types.intern(Type::Int);
        let (before, x) = (self.var(int), self.var(t));
        let fold = |g: &mut Self, mut hash: ExprId, parts: &[(Part, TypeId)]| {
            for &(part, f) in parts {
                let value = g.node(part.of(x), f);
                hash = g.hash_with(hash, value, f);
            }
            hash
        };
        let body = match self.m.out.types[t].clone() {
            Type::Record(names, types) => {
                let parts: Vec<_> =
                    self.m.out.by_name(&names).into_iter().map(|k| (Part::Named(names[k]), types[k])).collect();
                let start = self.local(before);
                fold(self, start, &parts)
            }
            Type::Union(u, args) => {
                let union = self.m.out.unions[u].clone();
                let map: Vec<(TypeId, TypeId)> = union.params.iter().copied().zip(args.iter().copied()).collect();
                let mut arms = Vec::new();
                for (tag, fields) in (0..).zip(&union.ctors) {
                    let parts: Vec<_> = (fields.iter().zip(0..))
                        .map(|(&f, index)| (Part::Field(tag, index), self.m.out.types.subst(f, &map)))
                        .collect();
                    let mut start = self.local(before);
                    if union.ctors.len() > 1 {
                        let (tag, ty) = (self.int(i64::from(tag)), self.m.out.types.arrows(&[int, int], int));
                        start = self.call(Expr::Prim(Prim::HashMix), ty, start, tag, int);
                    }
                    let body = fold(self, start, &parts);
                    arms.push(Arm { test: Test::Tag(tag), body });
                }
                self.switch(x, arms, int)
            }
            _ => unreachable!("a union or a record"),
        };
        self.lambda(&[before, x], body)
    }

    /// `\x xs -> x :: xs`, of type `ty`.
    fn cons(&mut self, ty: TypeId) -> ExprId {
        let types = &self.m.out.types;
        let Type::Fn([elem, rest]) = types[ty] else { unreachable!("a function") };
        let Type::Fn([list, _]) = types[rest] else { unreachable!("a function") };
        let (x, xs) = (self.var(elem), self.var(list));
        let fields = [self.local(x), self.local(xs)];
        let args = self.body.list(fields.iter().map(|a| a.0));
        let con = self.node(Expr::Con { tag: 1, args }, list);
        let params = self.body.list([x.0, xs.0]);
        self.node(Expr::Lam { params, body: con }, ty)
    }
}

/// A part of a value a generated comparison reads.
#[derive(Clone, Copy)]
enum Part {
    /// Field `.1` of constructor `.0`.
    Field(u32, u32),
    /// A record's field.
    Named(Symbol),
}

impl Part {
    /// The part of `v`.
    fn of(self, v: VarId) -> Expr {
        match self {
            Part::Field(tag, index) => Expr::Field { of: v, tag, index },
            Part::Named(field) => Expr::Access { of: v, field },
        }
    }
}

/// One instance's body: its source definition's, copied under a substitution.
struct Copier<'m, 'c> {
    m: &'m mut Mono<'c>,
    /// The instance.
    d: DefId,
    src: &'c Def,
    out: Body,
    /// Each source variable's copy where the walk is; a polymorphic group member's are its
    /// group's.
    vars: IndexVec<VarId, VarId>,
    /// Each source join point's copy where the walk is.
    joins: IndexVec<ExprId, ExprId>,
    /// The polymorphic `let` groups being copied, innermost last, and each member's group.
    groups: Vec<Group>,
    member: IndexVec<VarId, Option<usize>>,
    /// The substitutions in force, innermost last.
    scopes: Vec<Scope>,
    tasks: Vec<Task>,
    /// Copies made whose parent is not built yet.
    done: Vec<ExprId>,
    scratch: Vec<ExprId>,
}

/// A substitution: its pairs, and the images of the types closed under it so far.
struct Scope {
    pairs: Vec<(TypeId, TypeId)>,
    memo: HashMap<TypeId, TypeId>,
}

impl Scope {
    fn new(pairs: Vec<(TypeId, TypeId)>) -> Scope {
        Scope { memo: pairs.iter().copied().collect(), pairs }
    }
}

/// A `let` or `letrec` with quantifiers, being copied once per instantiation its scope uses.
struct Group {
    /// The source binding.
    binding: ExprId,
    /// The members' quantifiers, together.
    quant: Vec<TypeId>,
    /// Each member and its value.
    members: Vec<(VarId, ExprId)>,
    /// The substitution in force where the group is.
    scope: Vec<(TypeId, TypeId)>,
    /// One per instantiation, in the order of first use, and each one's position by the
    /// images of `quant`.
    copies: Vec<GroupCopy>,
    index: HashMap<Box<[TypeId]>, usize>,
    /// Copies whose values are copied or scheduled.
    next: usize,
}

/// A group's copy at one instantiation.
struct GroupCopy {
    /// The substitution the copy is made under.
    pairs: Vec<(TypeId, TypeId)>,
    /// Each member's variable in it.
    vars: Vec<VarId>,
}

/// Work left in a copy.
enum Task {
    /// Copy an expression, leaving its copy on `done`.
    Copy(ExprId),
    /// Build a node's copy from the copies of its children, the last `n` on `done`.
    Build(ExprId, usize),
    /// A run of constant pieces already merged into one output literal.
    Text(ExprId),
    /// Finish the append chain after copying its dynamic parts.
    Concat(ExprId, usize),
    /// Schedule a group's next copy, or finish it.
    Next(usize),
    /// Bind a group's copies around its body's copy.
    Finish(usize),
    /// Copy under a substitution from here on.
    Enter(Vec<(TypeId, TypeId)>),
    /// Return to the substitution before the last `Enter`.
    Leave,
}

impl<'m, 'c> Copier<'m, 'c> {
    /// The copier of instance `d`, source definition `src` at `inst`.
    fn new(m: &'m mut Mono<'c>, d: DefId, src: DefId, inst: &[TypeId]) -> Self {
        let core: &'c Core = m.src;
        let def = &core.defs[src];
        let pairs = def.quant.iter().copied().zip(inst.iter().copied()).collect();
        let body = &def.body;
        Copier {
            m,
            d,
            src: def,
            out: Body::default(),
            vars: body.vars.iter().map(|_| VarId(u32::MAX)).collect(),
            joins: body.exprs.iter().map(|_| ExprId(u32::MAX)).collect(),
            groups: Vec::new(),
            member: body.vars.iter().map(|_| None).collect(),
            scopes: vec![Scope::new(pairs)],
            tasks: Vec::new(),
            done: Vec::new(),
            scratch: Vec::new(),
        }
    }

    /// The copy.
    fn run(mut self) -> Result<Body, Vec<Diagnostic>> {
        self.tasks.push(Task::Copy(self.src.body.root));
        while let Some(task) = self.tasks.pop() {
            self.m.within_budget(self.out.exprs.len(), self.d)?;
            match task {
                Task::Copy(e) => self.copy(e),
                Task::Build(e, n) => self.build(e, n),
                Task::Text(id) => self.done.push(id),
                Task::Concat(e, n) => {
                    let start = self.done.len() - n;
                    let span = self.src.body.spans[e];
                    let id = concat(&mut self.m.out, &mut self.out, span, &self.done[start..]);
                    self.done.truncate(start);
                    self.done.push(id);
                }
                Task::Next(g) => self.next(g),
                Task::Finish(g) => self.finish(g),
                Task::Enter(pairs) => self.scopes.push(Scope::new(pairs)),
                Task::Leave => drop(self.scopes.pop()),
            }
        }
        self.out.root = self.done.pop().expect("the root's copy");
        Ok(self.out)
    }

    /// `t` closed under the substitution in force.
    fn close(&mut self, t: TypeId) -> TypeId {
        let scope = self.scopes.last_mut().expect("the instance's substitution");
        self.m.out.types.close(t, &mut scope.memo)
    }

    /// Adds a copy of leaf `e` that is `expr`.
    fn leaf(&mut self, e: ExprId, expr: Expr) {
        let b = &self.src.body;
        let (ty, span) = (b.types[e], b.spans[e]);
        let ty = self.close(ty);
        let copy = self.out.push(expr, ty, span);
        self.done.push(copy);
    }

    /// A copy of `v`'s binder for this copy's variables.
    fn bind(&mut self, v: VarId) {
        let binder = self.src.body.vars[v];
        let ty = self.close(binder.ty);
        self.vars[v] = self.out.var(binder.name, ty, &[]);
    }

    /// The closed instantiation of a use at `inst` of a binder quantified over `quant` (a
    /// use with none is at the binder's own type).
    fn instantiation(&mut self, quant: &[TypeId], inst: Range<TypeId>) -> Box<[TypeId]> {
        let args = self.src.body.instantiation(quant, inst);
        args.into_iter().map(|t| self.close(t)).collect()
    }

    /// Recognize only a direct primitive or an alias with that primitive
    /// as its entire definition. Looking through other code could skip effects.
    fn primitive_call(&mut self, e: ExprId, p: Prim) -> Option<Range<ExprId>> {
        let b = &self.src.body;
        let Expr::App { func, args } = b.exprs[e] else { return None };
        if args.len as usize != p.info().params.len() {
            return None;
        }
        let head = match b.exprs[func] {
            Expr::Global(d, _) => {
                let def = &self.m.src.defs[d].body;
                def.exprs[def.root]
            }
            Expr::Method(m, inst) => {
                let inst = self.instantiation(&self.m.src.methods[m].quant, inst);
                let (d, _) = self.m.src.resolve(&self.m.out.types, m, &inst)?;
                Expr::Primitive(self.m.src.alias(d)?)
            }
            head => head,
        };
        match head {
            Expr::Primitive(k) if self.m.src.primitives[k] == p.info().name => Some(args),
            Expr::Prim(op) if op == p => Some(args),
            _ => None,
        }
    }

    /// Flatten both associations in evaluation order, iteratively even for
    /// very wide chains. Coalesce adjacent literals before emitting any code.
    fn append(&mut self, e: ExprId, string: TypeId) {
        let b = &self.src.body;
        let mut stack = vec![e];
        let mut pieces = Vec::new();
        let mut text = Vec::new();
        let flush = |this: &mut Self, pieces: &mut Vec<Task>, text: &mut Vec<u8>| {
            let id = this.m.out.strings.push(text);
            pieces.push(Task::Text(this.out.push(Expr::Str(id), string, b.spans[e])));
            text.clear();
        };
        while let Some(part) = stack.pop() {
            if let Some(args) = self.primitive_call(part, Prim::StrAppend) {
                stack.extend(b.ids(args).rev());
            } else if let Expr::Str(id) = b.exprs[part] {
                text.extend_from_slice(self.m.src.strings.get(id));
            } else if let Some(args) = self.primitive_call(part, Prim::FromInt)
                && let Expr::Int(n) = b.exprs[b.at(args, 0)]
            {
                text.extend_from_slice(n.to_string().as_bytes());
            } else {
                if !text.is_empty() {
                    flush(self, &mut pieces, &mut text);
                }
                pieces.push(Task::Copy(part));
            }
        }
        if !text.is_empty() || pieces.is_empty() {
            flush(self, &mut pieces, &mut text);
        }
        self.tasks.push(Task::Concat(e, pieces.len()));
        self.tasks.extend(pieces.into_iter().rev());
    }

    fn copy(&mut self, e: ExprId) {
        let core: &'c Core = self.m.src;
        let b = &self.src.body;
        if self.primitive_call(e, Prim::StrAppend).is_some() {
            let ty = self.close(b.types[e]);
            if self.m.out.types[ty] == Type::String {
                self.append(e, ty);
                return;
            }
        }
        // A whole literal at a type known now to be the machine's.
        if let Expr::App { func, args } = b.exprs[e]
            && let Expr::Method(m, _) = b.exprs[func]
            && Some(m) == core.known.from_int
            && let Expr::Int(n) = b.exprs[b.at(args, 0)]
        {
            let ty = self.close(b.types[e]);
            match self.m.out.types[ty] {
                Type::Int => return self.leaf(e, Expr::Int(n)),
                Type::Float => return self.leaf(e, Expr::Float(float::of_int(n))),
                _ => {}
            }
        }
        match b.exprs[e] {
            x @ (Expr::Int(_) | Expr::Float(_) | Expr::Char(_) | Expr::Str(_) | Expr::Prim(_) | Expr::Fail) => {
                self.leaf(e, x);
            }
            Expr::Local(v, inst) => {
                let v = self.use_of(v, inst);
                self.leaf(e, Expr::Local(v, Range::default()));
            }
            Expr::Global(g, inst) => {
                let def = &core.defs[g];
                let inst = self.instantiation(&def.quant, inst);
                let d = self.m.demand(Work::Instance(g, inst), def.site);
                self.leaf(e, Expr::Global(d, Range::default()));
            }
            Expr::Method(m, inst) => {
                let inst = self.instantiation(&core.methods[m].quant, inst);
                let site = Site { span: b.spans[e], ..self.src.site };
                let found = core.resolve(&self.m.out.types, m, &inst);
                let primitive = match &found {
                    Some((d, _)) => core.alias(*d).map(|k| &*core.primitives[k]),
                    None => core.structural(m).map(Base::primitive),
                };
                let resolved = match (primitive, found) {
                    (Some(name), _) => {
                        let ty = self.close(b.types[e]);
                        self.m.resolve(name, ty, site)
                    }
                    (None, Some((d, inst))) => {
                        Some(self.m.call(Work::Instance(d, inst.into()), core.defs[d].site))
                    }
                    (None, None) => None,
                };
                let resolved = resolved.unwrap_or_else(|| {
                    let ty = self.close(b.types[e]);
                    self.m.unresolved(self.m.names.resolve(core.methods[m].name), ty, site);
                    Expr::Fail
                });
                self.leaf(e, resolved);
            }
            Expr::Primitive(k) => {
                let ty = self.close(b.types[e]);
                let site = Site { span: b.spans[e], ..self.src.site };
                let name = &core.primitives[k];
                let resolved = self.m.resolve(name, ty, site).unwrap_or_else(|| {
                    self.m.unresolved(name, ty, site);
                    Expr::Fail
                });
                self.leaf(e, resolved);
            }
            Expr::Field { of, tag, index } => {
                self.leaf(e, Expr::Field { of: self.vars[of], tag, index });
            }
            Expr::Access { of, field } => self.leaf(e, Expr::Access { of: self.vars[of], field }),
            Expr::Unsupported(_) => unreachable!("reach reports every unsupported node reached"),
            Expr::Let { var, value, body } if b.vars[var].quant.len > 0 => {
                self.group(e, vec![(var, value)], body);
            }
            Expr::LetRec { binds, body }
                if b.pairs(binds).any(|(v, _)| b.vars[v].quant.len > 0) =>
            {
                self.group(e, b.pairs(binds).collect(), body);
            }
            node => {
                match node {
                    Expr::Lam { params, .. } => b.ids(params).for_each(|p| self.bind(p)),
                    Expr::Let { var, .. } => self.bind(var),
                    Expr::LetRec { binds, .. } => b.pairs(binds).for_each(|(v, _)| self.bind(v)),
                    Expr::Join { params, .. } => {
                        b.ids(params).for_each(|p| self.bind(p));
                        let ty = self.close(b.types[e]);
                        self.joins[e] = self.out.push(Expr::Fail, ty, b.spans[e]);
                    }
                    _ => {}
                }
                b.push_children(e, &mut self.scratch);
                self.tasks.push(Task::Build(e, self.scratch.len()));
                self.tasks.extend(self.scratch.drain(..).map(Task::Copy));
            }
        }
    }

    /// The copy of node `e` from its children's copies, the last `n` on `done`.
    fn build(&mut self, e: ExprId, n: usize) {
        let b = &self.src.body;
        let kids = self.done.split_off(self.done.len() - n);
        let ids = |kids: &[ExprId]| kids.iter().map(|k| k.0).collect::<Vec<u32>>();
        let expr = match b.exprs[e] {
            Expr::Con { tag, .. } => Expr::Con { tag, args: self.out.list(ids(&kids)) },
            Expr::Record { .. } => Expr::Record { args: self.out.list(ids(&kids)) },
            Expr::Update { of, fields } => {
                let pairs = b.pairs(fields).zip(&kids).flat_map(|((f, _), k)| [f.as_u32(), k.0]);
                let fields = self.out.list(pairs.collect::<Vec<u32>>());
                Expr::Update { of: self.vars[of], fields }
            }
            Expr::App { .. } => Expr::App { func: kids[0], args: self.out.list(ids(&kids[1..])) },
            Expr::Lam { params, .. } => {
                let params = self.out.list(b.ids(params).map(|p| self.vars[p].0));
                Expr::Lam { params, body: kids[0] }
            }
            Expr::Let { var, .. } => {
                Expr::Let { var: self.vars[var], value: kids[0], body: kids[1] }
            }
            Expr::LetRec { binds, .. } => {
                let pairs = b.pairs(binds).zip(&kids).flat_map(|((v, _), k)| [self.vars[v].0, k.0]);
                let binds = self.out.list(pairs.collect::<Vec<u32>>());
                Expr::LetRec { binds, body: kids[n - 1] }
            }
            Expr::Switch { on, arms } => {
                let arms =
                    b.arms(arms).iter().zip(&kids).map(|(a, &body)| Arm { test: a.test, body });
                let arms = self.out.arm_list(arms.collect::<Vec<Arm>>());
                Expr::Switch { on: self.vars[on], arms }
            }
            Expr::Join { params, .. } => {
                let params = self.out.list(b.ids(params).map(|p| self.vars[p].0));
                let j = self.joins[e];
                self.out.exprs[j] = Expr::Join { params, rhs: kids[1], body: kids[0] };
                self.done.push(j);
                return;
            }
            Expr::Jump { to, .. } => {
                Expr::Jump { to: self.joins[to], args: self.out.list(ids(&kids)) }
            }
            _ => unreachable!("only nodes with children are built"),
        };
        let ty = self.close(b.types[e]);
        let copy = self.out.push(expr, ty, b.spans[e]);
        self.done.push(copy);
    }

    /// Starts copying polymorphic group `e` of `members`: its body first, which finds the
    /// instantiations its members are used at.
    fn group(&mut self, e: ExprId, members: Vec<(VarId, ExprId)>, body: ExprId) {
        let b = &self.src.body;
        let mut quant: Vec<TypeId> =
            members.iter().flat_map(|&(v, _)| b.ids(b.vars[v].quant)).collect();
        quant.sort_unstable();
        quant.dedup();
        let g = self.groups.len();
        for &(v, _) in &members {
            self.member[v] = Some(g);
        }
        let scope = self.scopes.last().expect("a substitution").pairs.clone();
        self.groups.push(Group {
            binding: e,
            quant,
            members,
            scope,
            copies: Vec::new(),
            index: HashMap::default(),
            next: 0,
        });
        self.tasks.extend([Task::Next(g), Task::Copy(body)]);
    }

    /// The copy of variable `v` for a use at `inst`.
    fn use_of(&mut self, v: VarId, inst: Range<TypeId>) -> VarId {
        let Some(g) = self.member[v] else { return self.vars[v] };
        let b = &self.src.body;
        let quant: Vec<TypeId> = b.ids(b.vars[v].quant).collect();
        let images = self.instantiation(&quant, inst);
        let key: Box<[TypeId]> = (0..self.groups[g].quant.len())
            .map(|k| {
                let q = self.groups[g].quant[k];
                match quant.iter().position(|&x| x == q) {
                    Some(i) => images[i],
                    None => self.close(q),
                }
            })
            .collect();
        let copy = self.copy_for(g, key);
        let group = &self.groups[g];
        let k = group.members.iter().position(|&(m, _)| m == v).expect("a member");
        group.copies[copy].vars[k]
    }

    /// The copy of group `g` at `key`, the images of its quantifiers, added if new.
    fn copy_for(&mut self, g: usize, key: Box<[TypeId]>) -> usize {
        if let Some(&k) = self.groups[g].index.get(&key) {
            return k;
        }
        let group = &self.groups[g];
        let mut pairs = group.scope.clone();
        pairs.extend(group.quant.iter().copied().zip(key.iter().copied()));
        let mut memo: HashMap<TypeId, TypeId> = pairs.iter().copied().collect();
        let b = &self.src.body;
        let vars = group
            .members
            .iter()
            .map(|&(v, _)| {
                let ty = self.m.out.types.close(b.vars[v].ty, &mut memo);
                self.out.var(b.vars[v].name, ty, &[])
            })
            .collect();
        let group = &mut self.groups[g];
        let k = group.copies.len();
        group.index.insert(key, k);
        group.copies.push(GroupCopy { pairs, vars });
        k
    }

    /// Schedules group `g`'s next copy (if nothing uses it, one at its quantifiers' defaults,
    /// or none if it has a context),
    /// or its finish when every copy is scheduled. A copy's values may use the group at new
    /// instantiations, so this runs again after each.
    fn next(&mut self, g: usize) {
        if self.groups[g].next == self.groups[g].copies.len() {
            if !self.groups[g].copies.is_empty() {
                self.tasks.push(Task::Finish(g));
                return;
            }
            let b = &self.src.body;
            if self.groups[g].members.iter().any(|&(v, _)| b.vars[v].constrained) {
                // A group with a context that nothing uses has no copy: no type resolves it.
                self.tasks.push(Task::Finish(g));
                return;
            }
            let quant = self.groups[g].quant.clone();
            let key = quant.into_iter().map(|q| self.close(q)).collect();
            self.copy_for(g, key);
        }
        let group = &mut self.groups[g];
        let k = group.next;
        group.next += 1;
        self.tasks.extend([Task::Next(g), Task::Leave]);
        self.tasks.extend(group.members.iter().rev().map(|&(_, value)| Task::Copy(value)));
        self.tasks.push(Task::Enter(group.copies[k].pairs.clone()));
    }

    /// Binds group `g`'s copies around its body's copy: nested `let`s in the order of
    /// first use, or one `letrec` of them all (a copy may call another).
    fn finish(&mut self, g: usize) {
        debug_assert_eq!(g + 1, self.groups.len(), "groups finish innermost first");
        let group = self.groups.pop().expect("the group");
        for &(v, _) in &group.members {
            self.member[v] = None;
        }
        let b = &self.src.body;
        let values =
            self.done.split_off(self.done.len() - group.copies.len() * group.members.len());
        let body = self.done.pop().expect("the body's copy");
        if group.copies.is_empty() {
            let named = named_values(self.m.src, b, &group.members);
            let body = named.into_iter().rev().fold(body, |body, g| self.naming(g, body));
            self.done.push(body);
            return;
        }
        let (ty, span) = (self.close(b.types[group.binding]), b.spans[group.binding]);
        let vars: Vec<VarId> = group.copies.iter().flat_map(|c| c.vars.iter().copied()).collect();
        let copy = match b.exprs[group.binding] {
            Expr::Let { .. } => {
                vars.into_iter().zip(values).rev().fold(body, |body, (var, value)| {
                    self.out.push(Expr::Let { var, value, body }, ty, span)
                })
            }
            _ => {
                let pairs: Vec<u32> =
                    vars.into_iter().zip(values).flat_map(|(v, x)| [v.0, x.0]).collect();
                let binds = self.out.list(pairs);
                self.out.push(Expr::LetRec { binds, body }, ty, span)
            }
        };
        self.done.push(copy);
    }

    /// `body` with a function around it that nothing calls and that names top-level value `g`.
    fn naming(&mut self, g: DefId, body: ExprId) -> ExprId {
        let core: &'c Core = self.m.src;
        let def = &core.defs[g];
        let ty = self.close(def.body.types[def.body.root]);
        let d = self.m.demand(Work::Instance(g, Box::default()), def.site);
        let (whole, span) = (self.out.types[body], self.out.spans[body]);
        let value = self.out.push(Expr::Global(d, Range::default()), ty, span);
        let fun = self.m.out.types.arrows(&[ty], ty);
        let param = self.out.var(NO_NAME, ty, &[]);
        let params = self.out.list([param.0]);
        let value = self.out.push(Expr::Lam { params, body: value }, fun, span);
        let var = self.out.var(NO_NAME, fun, &[]);
        self.out.push(Expr::Let { var, value, body }, whole, span)
    }
}

/// The top-level definitions of one type that `members` name, also by way of those of several, in the order they are found.
fn named_values(core: &Core, body: &Body, members: &[(VarId, ExprId)]) -> Vec<DefId> {
    let globals = |body: &Body, from: ExprId| -> Vec<DefId> {
        let named = body.walk_from(from).filter_map(|e| match body.exprs[e] {
            Expr::Global(g, _) => Some(g),
            _ => None,
        });
        named.collect()
    };
    let mut pending: VecDeque<DefId> = members.iter().flat_map(|&(_, value)| globals(body, value)).collect();
    let (mut seen, mut out) = (FxHashSet::default(), Vec::new());
    while let Some(g) = pending.pop_front() {
        if !seen.insert(g) {
            continue;
        }
        let def = &core.defs[g];
        if def.quant.is_empty() {
            out.push(g);
        } else {
            pending.extend(globals(&def.body, def.body.root));
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use nuni_base::{ByteRange, FileId, NO_NAME};
    use nuni_core::{PrimType, Union, UnionId};
    use nuni_ir::ModuleName;

    use super::*;

    #[test]
    fn every_operation_is_its_primitive_at_its_types() {
        let mut core = Core::default();
        let mut union = |tags| core.unions.push(Union { name: None, params: vec![], ctors: tags });
        assert_eq!(union(vec![vec![]; 2]), UnionId::LIST, "the list comes first");
        let (bool, order) = (union(vec![vec![]; 2]), union(vec![vec![]; 3]));
        let maybe = union(vec![vec![]; 2]);
        core.known.bool = Some(bool);
        core.known.order = Some(order);
        core.known.maybe = Some(maybe);
        let names = Interner::new();
        let mut m = Mono::new(&core, &names);
        let home = ModuleName { author: NO_NAME, project: NO_NAME, module: NO_NAME };
        let site = Site { name: NO_NAME, home, file: FileId(0), span: ByteRange::default() };
        for info in PRIMS {
            let t = &mut m.out.types;
            let int = t.intern(Type::Int);
            let fun = t.arrows(&[int], int);
            let mut at = |p: &PrimType| {
                let var = if *p == PrimType::Fn { fun } else { int };
                p.intern(t, &core.known, Some(var)).expect("the known unions")
            };
            let params: Vec<TypeId> = info.params.iter().map(&mut at).collect();
            let result = at(&info.result);
            let ty = t.arrows(&params, result);
            if info.name.is_empty() {
                assert_eq!(m.resolve(info.name, ty, site), None);
                continue;
            }
            assert_eq!(m.resolve(info.name, ty, site), Some(Expr::Prim(info.prim)), "{info:?}");
        }
    }
}
