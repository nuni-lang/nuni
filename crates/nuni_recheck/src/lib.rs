//! An independent checker for the typed IR (I7): it verifies that every expression's type
//! agrees with its children's types and the recorded instantiations, without re-running
//! inference. It must not depend on `nuni_canon` or `nuni_types` (the crate graph test
//! enforces it), so that a bug in inference cannot hide itself here.
//!
//! The rules read recorded types only:
//! - a literal's type has its literal class (`FromInteger`, `FromDecimal`) and a negation's
//!   `Num`, as a predicate of the expression (without the core library: `Int`, `Float`);
//! - a call's function type is `argument -> result` for each argument in turn; a lambda's type
//!   is its parameters' types folded into arrows around its body's;
//! - a local use equals its binder's type; a use of a definition equals the definition's
//!   scheme instantiated with the use's `inst` row (as many arguments as quantifiers), or,
//!   with no row, the scheme's type itself (a use inside the definition's own group);
//! - every definition's body type equals its scheme's type (inference freezes an annotated
//!   body's skolems to the scheme's quantifiers), and its quantifiers are exactly the
//!   variables of its type (a top-level definition has no enclosing environment);
//! - every record in the table is canonical (flat: its extension a variable or the poison
//!   type); and a form these rules do not cover must carry the poison type;
//! - a use of a scheme with a context (a definition, a method or a `let`-bound local) satisfies
//!   each predicate at its row: on a type constructor by an instance of the interfaces, whose
//!   context holds in turn on the arguments; on a type variable by the context of a definition
//!   enclosing the use, through superclasses (Jones, *Qualified Types*, 1994). The instance
//!   matcher is this crate's own.
//!
//! Equality is modulo aliases ([`nuni_ir::alias_classes`]) and treats the poison type `Error`
//! as equal to anything, as inference does (I6). Every rule is a conjunction, so each walk is
//! a worklist of pairs still to compare that stops at the first that differs, with each pair
//! visited once (types are DAGs). The worklist is an explicit stack with no depth limit: an
//! accepted program can carry types deeper than inference's limit (freeze shares a node frozen
//! near one root wherever it recurs), and a walk that gave up there would hide a difference
//! below it. Every expression form has a rule; a form without one is a failure (inference grew
//! a form recheck does not check).

use std::sync::Arc;

use nuni_base::IndexVec;
use nuni_base::hash::{FxHashMap as HashMap, FxHashSet as HashSet};
use nuni_ir::{
    CoreClass, DefIndex, ExprId, ExprKind, GlobalRef, Interface, ItemKind, LetDefId, Literal, LocalId,
    PatId, PatKind, PatLit, Pred, Range, Scheme, TyCon, TypeId, TypeTable, TypeView, TypedIr,
};

/// One inconsistency found in a typed IR.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct RecheckError {
    /// What is inconsistent.
    pub message: String,
}

/// Verifies `typed` against the interfaces of its dependencies, indexed by `ModuleId`.
pub fn recheck(typed: &TypedIr, deps: &[Arc<Interface>]) -> Result<(), Vec<RecheckError>> {
    let instances =
        deps.iter().flat_map(|i| &i.instances).map(|i| ((i.class, i.head), i)).collect();
    let core = deps
        .iter()
        .flat_map(|iface| {
            iface.classes.iter().enumerate().filter_map(|(k, c)| {
                let item = nuni_ir::ItemRef::new(ItemKind::Class, k as u32);
                Some((
                    CoreClass::of(iface.canonical, c.name)?,
                    GlobalRef { module: iface.module, item },
                ))
            })
        })
        .collect();
    let mut c = Check {
        t: typed,
        deps,
        class: nuni_ir::alias_classes(&typed.types),
        inst: typed.inst.iter().copied().collect(),
        errors: Vec::new(),
        ground: Default::default(),
        held: Default::default(),
        tree: Tree::new(&typed.hir),
        instances,
        core,
    };
    // Canonical records: an extension is a variable, the poison type or absent.
    for i in 0..typed.types.len() {
        let id = TypeId(i as u32);
        if let TypeView::Record { ext: Some(e), .. } = typed.types.view(id)
            && !matches!(typed.types.view(e), TypeView::Var { .. } | TypeView::Error)
        {
            c.fail(format!(
                "{id:?}: a record extended by {:?}, not a variable",
                typed.types.view(e)
            ));
        }
    }
    for (e, _) in typed.hir.exprs.iter_enumerated() {
        c.expr(e);
    }
    for (p, _) in typed.hir.pats.iter_enumerated() {
        c.pattern(p);
    }
    for (d, _) in typed.hir.defs.iter_enumerated() {
        c.definition(d);
    }
    for (d, _) in typed.hir.let_defs.iter_enumerated() {
        c.let_def(d);
    }
    c.generalizations();
    if c.errors.is_empty() { Ok(()) } else { Err(c.errors) }
}

/// Verifies that no recorded type of `typed` contains the poison type `Error`. It holds for an
/// accepted module (poison only comes from an error or an uncovered form, both of which reject
/// it); [`recheck`] treats `Error` as equal to anything, so this is what catches poison that
/// inference let through.
pub fn poison_free(typed: &TypedIr) -> Result<(), RecheckError> {
    let tt = &typed.types;
    let mut seen = HashSet::default();
    let mut has_error = |root: TypeId| {
        let mut stack = vec![root];
        while let Some(t) = stack.pop() {
            if !seen.insert(t) {
                continue;
            }
            match tt.view(t) {
                TypeView::Error => return true,
                TypeView::Fn(a, r) => stack.extend([a, r]),
                TypeView::App(_, xs) | TypeView::Tuple(xs) => stack.extend_from_slice(xs),
                TypeView::VarApp(f, xs) => {
                    stack.push(f);
                    stack.extend_from_slice(xs);
                }
                TypeView::Alias { actual, args, .. } => {
                    stack.push(actual);
                    stack.extend_from_slice(args);
                }
                TypeView::Record { fields, ext, .. } => {
                    stack.extend(fields.iter().map(|&(_, x)| x));
                    stack.extend(ext);
                }
                TypeView::Var { .. } | TypeView::Unit => {}
            }
        }
        false
    };
    let fail = |what: String| Err(RecheckError { message: format!("{what} contains `Error`") });
    for (e, &t) in typed.expr_type.iter_enumerated() {
        if has_error(t) {
            return fail(format!("{e:?}'s type"));
        }
    }
    for (p, &t) in typed.pat_type.iter_enumerated() {
        if has_error(t) {
            return fail(format!("{p:?}'s type"));
        }
    }
    for (d, s) in typed.def_scheme.iter_enumerated() {
        if has_error(s.ty) {
            return fail(format!("{d:?}'s scheme"));
        }
    }
    if typed.inst_args.iter().any(|&t| has_error(t)) {
        return fail("an instantiation argument".to_owned());
    }
    Ok(())
}

struct Check<'a> {
    t: &'a TypedIr,
    deps: &'a [Arc<Interface>],
    class: IndexVec<TypeId, u32>,
    inst: HashMap<ExprId, Range<TypeId>>,
    errors: Vec<RecheckError>,
    /// Per scheme table (by address) and type: whether it reaches no variable, and for a
    /// record whether its fields all are (its extension aside).
    ground: std::cell::RefCell<HashMap<usize, Vec<(bool, bool)>>>,
    /// Scheme comparisons known to hold whatever the substitution: see [`Check::held_key`].
    held: std::cell::RefCell<HashSet<HeldKey>>,
    /// The HIR's parent links: the definitions enclosing a use.
    tree: Tree,
    /// Every instance of the interfaces, by class and head: its arity and its context.
    instances: HashMap<(GlobalRef, TyCon), &'a nuni_ir::IInstance>,
    /// The core classes among the interfaces' classes.
    core: HashMap<CoreClass, GlobalRef>,
}

/// A scheme comparison remembered across uses.
#[derive(Clone, Copy, PartialEq, Eq, Hash)]
struct HeldKey {
    /// The scheme's table, by address.
    table: usize,
    /// The scheme type, aliases followed.
    scheme: TypeId,
    /// The module type, aliases followed.
    module: TypeId,
    /// The record a use fills the scheme type's extension with ([`Check::filling_record`]).
    filler: Option<TypeId>,
}

impl<'a> Check<'a> {
    fn fail(&mut self, message: String) {
        self.errors.push(RecheckError { message });
    }

    fn view(&self, t: TypeId) -> TypeView<'_> {
        self.t.types.view(self.t.types.unalias(t))
    }

    fn show(&self, t: TypeId) -> String {
        format!("{t:?} {:?}", self.view(t))
    }

    // ---- equality within the module's table ----

    /// Whether `a` and `b` are one type modulo aliases, the poison type agreeing with anything.
    fn eq(&self, a: TypeId, b: TypeId) -> bool {
        let tt = &self.t.types;
        let mut seen = HashSet::default();
        let mut pending = vec![(a, b)];
        while let Some((a, b)) = pending.pop() {
            let (a, b) = (tt.unalias(a), tt.unalias(b));
            if self.class[a] == self.class[b] || !seen.insert((a, b)) {
                continue;
            }
            let agrees = match (tt.view(a), tt.view(b)) {
                (TypeView::Error, _) | (_, TypeView::Error) => true,
                (x, y) => same_shape(x, y, &mut pending),
            };
            if !agrees {
                return false;
            }
        }
        true
    }

    // ---- a scheme (in its own table) against a module type, under substitution ----

    /// Whether `s` (a type of `src`, a scheme's table) with its quantifiers replaced by the
    /// module types in `subst` is the module type `m`.
    fn scheme_eq(&self, src: &TypeTable, s: TypeId, subst: &[(TypeId, TypeId)], m: TypeId) -> bool {
        let tt = &self.t.types;
        // Sorted by quantifier, for binary search (a scheme may have thousands of quantifiers:
        // a record of thousands of fields of independent types).
        let mut sorted = subst.to_vec();
        sorted.sort_unstable_by_key(|&(q, _)| q);
        let mut seen = HashSet::default();
        // Remembered only once the whole walk holds: a pair is decided when everything below
        // it is, and a pair met again may still have its children pending.
        let mut held = Vec::new();
        let mut pending = vec![(s, m)];
        while let Some((s, m)) = pending.pop() {
            let (s, m) = (src.unalias(s), tt.unalias(m));
            if !seen.insert((s, m)) {
                continue;
            }
            if let Some(key) = self.held_key(src, s, &sorted, m) {
                if self.held.borrow().contains(&key) {
                    continue;
                }
                held.push(key);
            }
            if !self.scheme_node(src, s, &sorted, m, &mut pending) {
                return false;
            }
        }
        self.held.borrow_mut().extend(held);
        true
    }

    /// The key under which comparing `s` (aliases followed) with `m` is remembered across
    /// uses, when no substitution can change its result: `s` is ground, or a record with
    /// ground fields whose quantified extension the use fills with a record (kept per record).
    fn held_key(
        &self,
        src: &TypeTable,
        s: TypeId,
        subst: &[(TypeId, TypeId)],
        m: TypeId,
    ) -> Option<HeldKey> {
        let key = |filler| HeldKey {
            table: std::ptr::from_ref(src) as usize,
            scheme: s,
            module: m,
            filler,
        };
        let (ground, fields_ground) = self.ground_bits(src, s);
        if ground {
            return Some(key(None));
        }
        if !fields_ground {
            return None;
        }
        let TypeView::Record { ext, .. } = src.view(s) else { return None };
        self.filling_record(ext, subst).map(|filler| key(Some(filler)))
    }

    /// The record (aliases followed) a use fills the scheme record extension `ext` with, if
    /// `ext` is a quantifier its substitution makes a record.
    fn filling_record(&self, ext: Option<TypeId>, subst: &[(TypeId, TypeId)]) -> Option<TypeId> {
        let tt = &self.t.types;
        let arg = tt.unalias(lookup(subst, ext?)?);
        matches!(tt.view(arg), TypeView::Record { .. }).then_some(arg)
    }

    /// Whether `s` of the scheme table `src` reaches no variable (one pass per table: children
    /// precede parents).
    fn is_ground(&self, src: &TypeTable, s: TypeId) -> bool {
        self.ground_bits(src, s).0
    }

    /// [`Check::is_ground`], and for a record whether its fields all are ground.
    fn ground_bits(&self, src: &TypeTable, s: TypeId) -> (bool, bool) {
        let key = std::ptr::from_ref(src) as usize;
        let mut ground = self.ground.borrow_mut();
        let g = ground.entry(key).or_insert_with(|| {
            let mut g: Vec<(bool, bool)> = Vec::with_capacity(src.len());
            for i in 0..src.len() {
                let gr = |x: TypeId| g[x.0 as usize].0;
                let bits = match src.view(TypeId(i as u32)) {
                    TypeView::Var { .. } | TypeView::VarApp(..) | TypeView::Error => (false, false),
                    TypeView::Unit => (true, false),
                    TypeView::Fn(a, b) => (gr(a) && gr(b), false),
                    TypeView::App(_, xs) | TypeView::Tuple(xs) => {
                        (xs.iter().all(|&x| gr(x)), false)
                    }
                    TypeView::Record { fields, ext, .. } => {
                        let fields_ground = fields.iter().all(|&(_, x)| gr(x));
                        (fields_ground && ext.is_none_or(gr), fields_ground)
                    }
                    TypeView::Alias { actual, .. } => g[actual.0 as usize],
                };
                g.push(bits);
            }
            g
        });
        g.get(s.0 as usize).copied().unwrap_or((false, false))
    }

    /// One pair of [`Check::scheme_eq`], aliases followed: whether its two nodes agree, the
    /// pairs below them pushed onto `pending`.
    fn scheme_node(
        &self,
        src: &TypeTable,
        s: TypeId,
        subst: &[(TypeId, TypeId)],
        m: TypeId,
        pending: &mut Vec<(TypeId, TypeId)>,
    ) -> bool {
        let tt = &self.t.types;
        match (src.view(s), tt.view(m)) {
            (TypeView::Error, _) | (_, TypeView::Error) => true,
            (TypeView::Var { .. }, _) => match lookup(subst, s) {
                Some(arg) => self.eq(arg, m),
                // A variable no quantifier names: only the module's own table can mean it.
                None => std::ptr::eq(src, tt) && self.eq(s, m),
            },
            // A variable applied to `xs`: the module type is the variable's image applied to
            // them, so its arguments end with theirs and begin with the image's.
            (TypeView::VarApp(f, xs), TypeView::App(_, ys) | TypeView::VarApp(_, ys))
                if ys.len() >= xs.len() =>
            {
                let k = ys.len() - xs.len();
                let image = match lookup(subst, f) {
                    Some(arg) => arg,
                    None if std::ptr::eq(src, tt) => f,
                    None => return false,
                };
                pending.extend(xs.iter().copied().zip(ys[k..].iter().copied()));
                self.applies(image, m, k)
            }
            (
                sv @ TypeView::Record { fields: f1, ext: e1, .. },
                mv @ TypeView::Record { fields: f2, ext: e2, .. },
            ) => {
                // A quantified extension instantiated by a record: the module's (flat) record
                // is the scheme's fields and the argument's together, a field both have
                // keeping the scheme's (outer) one (`gatherFields`).
                let filler = self.filling_record(e1, subst).map(|a| tt.view(a));
                let Some(TypeView::Record { fields: fa, ext: ea, .. }) = filler else {
                    return same_shape(sv, mv, pending);
                };
                let inner = || fa.iter().filter(|&&(n, _)| field(f1, n).is_none());
                if f2.len() != f1.len() + inner().count() {
                    return false;
                }
                for &(n, x) in f1 {
                    let Some(y) = field(f2, n) else { return false };
                    pending.push((x, y));
                }
                inner().all(|&(n, x)| field(f2, n).is_some_and(|y| self.eq(x, y)))
                    && match (ea, e2) {
                        (None, None) => true,
                        (Some(x), Some(y)) => self.eq(x, y),
                        _ => false,
                    }
            }
            (x, y) => same_shape(x, y, pending),
        }
    }

    /// Whether module type `image` applied to the arguments of module type `m` after its first
    /// `k` is `m`: `m`'s head applied to those `k` (a constructor's partial application, or a
    /// variable's).
    fn applies(&self, image: TypeId, m: TypeId, k: usize) -> bool {
        let tt = &self.t.types;
        let prefix = |ys: &[TypeId], zs: &[TypeId]| {
            zs.len() == k && ys[..k].iter().zip(zs).all(|(&y, &z)| self.eq(y, z))
        };
        match (tt.view(m), self.view(image)) {
            (_, TypeView::Error) => true,
            (TypeView::App(c, ys), TypeView::App(d, zs)) => c == d && prefix(ys, zs),
            (TypeView::VarApp(g, ys), TypeView::VarApp(h, zs)) => self.eq(g, h) && prefix(ys, zs),
            (TypeView::VarApp(g, _), TypeView::Var { .. }) => k == 0 && self.eq(g, image),
            _ => false,
        }
    }

    /// The type of field `f` of the record type `t` (in the module's table), if `t` is a
    /// record with that field.
    fn field_of(&self, t: TypeId, f: nuni_base::Symbol) -> Option<TypeId> {
        match self.view(t) {
            TypeView::Record { fields, .. } => field(fields, f),
            _ => None,
        }
    }

    // ---- rules ----

    fn expr(&mut self, e: ExprId) {
        let t = self.t.expr_type[e];
        if matches!(self.view(t), TypeView::Error) {
            return;
        }
        let hir = &self.t.hir;
        match hir.exprs[e] {
            ExprKind::Literal(lit) => {
                let ok = match (lit, self.view(t)) {
                    (Literal::Int(_), _) => self.number(e, t),
                    (Literal::Float(_), TypeView::App(c, [])) => c == TyCon::FLOAT,
                    (Literal::String(_), TypeView::App(c, [])) => c == TyCon::STRING,
                    (Literal::Char(_), TypeView::App(c, [])) => c == TyCon::CHAR,
                    (Literal::Unit, TypeView::Unit) => true,
                    _ => false,
                };
                if !ok {
                    let msg = format!("{e:?}: a {lit:?} literal has type {}", self.show(t));
                    self.fail(msg);
                }
            }
            ExprKind::Local(l) => {
                let b = self.t.local_type[l];
                let tir = self.t;
                let quants = &tir.quants[tir.local_quant[l].as_usize()];
                // Through its row when the binder is generalized (an unannotated one used in its
                // own group has none, and is used at the binder's type).
                let ok = match self.row(e) {
                    Some(args) => {
                        if args.len() != quants.len() {
                            let msg = format!(
                                "{e:?}: {} instantiation arguments for local {l:?}'s {} quantifiers",
                                args.len(),
                                quants.len()
                            );
                            return self.fail(msg);
                        }
                        let subst: Vec<(TypeId, TypeId)> =
                            quants.iter().copied().zip(args.iter().copied()).collect();
                        self.predicates(e, tir.local_context[l].of(&tir.preds), args);
                        self.scheme_eq(&tir.types, b, &subst, t)
                    }
                    None => self.eq(t, b),
                };
                if !ok {
                    let msg = format!(
                        "{e:?}: local {l:?} used at {} but bound at {}",
                        self.show(t),
                        self.show(b)
                    );
                    self.fail(msg);
                }
            }
            ExprKind::Global(g) if matches!(g.item.kind(), ItemKind::Value | ItemKind::Method) => {
                self.global_use(e, g, t)
            }
            ExprKind::Global(g) if g.item.kind() == ItemKind::Ctor => self.ctor_use(e, g, t),
            ExprKind::Global(g) if g.item.kind() == ItemKind::Alias => self.alias_ctor_use(e, g, t),
            ExprKind::Record(r) => {
                let ok = match self.view(t) {
                    TypeView::Record { fields, ext: None, .. } => {
                        let mut pairs = hir.pairs(r);
                        fields.len() == pairs.len()
                            && pairs.all(|(f, x)| {
                                field(fields, f).is_some_and(|y| self.eq(y, self.t.expr_type[x]))
                            })
                    }
                    _ => false,
                };
                if !ok {
                    self.fail(format!("{e:?}: a record recorded as {}", self.show(t)));
                }
            }
            ExprKind::Access { record, field: f } => {
                let rt = self.t.expr_type[record];
                if matches!(self.view(rt), TypeView::Error) {
                    return;
                }
                if !self.field_of(rt, f).is_some_and(|y| self.eq(y, t)) {
                    let msg = format!(
                        "{e:?}: an access recorded as {} on {}",
                        self.show(t),
                        self.show(rt)
                    );
                    self.fail(msg);
                }
            }
            ExprKind::Accessor(f) => {
                let ok = match self.view(t) {
                    TypeView::Fn(r, x) => self.field_of(r, f).is_some_and(|y| self.eq(y, x)),
                    _ => false,
                };
                if !ok {
                    self.fail(format!("{e:?}: an accessor recorded as {}", self.show(t)));
                }
            }
            ExprKind::Update { record, fields } => {
                let rt = self.t.expr_type[record];
                let ok = (matches!(self.view(rt), TypeView::Error) || self.eq(t, rt))
                    && hir.pairs(fields).all(|(f, x)| {
                        self.field_of(t, f).is_some_and(|y| self.eq(y, self.t.expr_type[x]))
                    });
                if !ok {
                    self.fail(format!("{e:?}: an update recorded as {}", self.show(t)));
                }
            }
            // A kernel value is unconstrained (`CTrue`): any type is consistent.
            ExprKind::Kernel(..) => {}
            ExprKind::Negate(x) => {
                let xt = self.t.expr_type[x];
                if !self.eq(t, xt) || !self.number(e, t) {
                    let msg = format!(
                        "{e:?}: negation of {} recorded as {}",
                        self.show(xt),
                        self.show(t)
                    );
                    self.fail(msg);
                }
            }
            ExprKind::List(r) => {
                let elem = match self.view(t) {
                    TypeView::App(c, [elem]) if c == TyCon::LIST => *elem,
                    _ => return self.fail(format!("{e:?}: a list recorded as {}", self.show(t))),
                };
                for x in hir.ids(r) {
                    let xt = self.t.expr_type[x];
                    if !self.eq(xt, elem) {
                        let msg = format!(
                            "{e:?}: list entry {} in a list of {}",
                            self.show(xt),
                            self.show(elem)
                        );
                        self.fail(msg);
                    }
                }
            }
            ExprKind::Tuple(r) => {
                let ok = match self.view(t) {
                    TypeView::Tuple(xs) => {
                        let members = hir.ids(r);
                        xs.len() == members.len()
                            && xs.iter().zip(members).all(|(&x, m)| self.eq(x, self.t.expr_type[m]))
                    }
                    _ => false,
                };
                if !ok {
                    self.fail(format!("{e:?}: a tuple recorded as {}", self.show(t)));
                }
            }
            ExprKind::If { branches, otherwise } => {
                for (c, b) in hir.pairs(branches) {
                    let (c, b) = (self.t.expr_type[c], self.t.expr_type[b]);
                    if !matches!(self.view(c), TypeView::Error | TypeView::App(TyCon::BOOL, [])) {
                        self.fail(format!("{e:?}: an `if` condition of type {}", self.show(c)));
                    }
                    if !self.eq(b, t) {
                        self.fail(format!(
                            "{e:?}: an `if` branch {} in an `if` of {}",
                            self.show(b),
                            self.show(t)
                        ));
                    }
                }
                let o = self.t.expr_type[otherwise];
                if !self.eq(o, t) {
                    self.fail(format!(
                        "{e:?}: an `if`'s `else` {} in an `if` of {}",
                        self.show(o),
                        self.show(t)
                    ));
                }
            }
            ExprKind::Case { scrutinee, branches } => {
                let st = self.t.expr_type[scrutinee];
                for (p, b) in hir.pairs(branches) {
                    let (p, b) = (self.t.pat_type[p], self.t.expr_type[b]);
                    if !self.eq(p, st) {
                        self.fail(format!(
                            "{e:?}: a `case` pattern {} on a scrutinee of {}",
                            self.show(p),
                            self.show(st)
                        ));
                    }
                    if !self.eq(b, t) {
                        self.fail(format!(
                            "{e:?}: a `case` branch {} in a `case` of {}",
                            self.show(b),
                            self.show(t)
                        ));
                    }
                }
            }
            ExprKind::Lambda { params, body } => {
                let cur = match self.peel_params(t, params) {
                    Ok(Some(cur)) => cur,
                    Ok(None) => return,
                    Err((cur, pt)) => {
                        let msg = format!(
                            "{e:?}: lambda type {} does not take parameter {}",
                            self.show(cur),
                            self.show(pt)
                        );
                        return self.fail(msg);
                    }
                };
                let bt = self.t.expr_type[body];
                if !self.eq(cur, bt) {
                    let msg = format!(
                        "{e:?}: lambda result {} but body {}",
                        self.show(cur),
                        self.show(bt)
                    );
                    self.fail(msg);
                }
            }
            ExprKind::Call { func, args } => {
                let mut cur = self.t.expr_type[func];
                for a in hir.ids(args) {
                    let at = self.t.expr_type[a];
                    match self.view(cur) {
                        // A poisoned function leaves its result unconstrained (I6).
                        TypeView::Error => return,
                        TypeView::Fn(p, r) if self.eq(p, at) => cur = r,
                        _ => {
                            let msg = format!(
                                "{e:?}: function {} applied to {}",
                                self.show(cur),
                                self.show(at)
                            );
                            return self.fail(msg);
                        }
                    }
                }
                if !self.eq(cur, t) {
                    let msg = format!(
                        "{e:?}: call result {} recorded as {}",
                        self.show(cur),
                        self.show(t)
                    );
                    self.fail(msg);
                }
            }
            ExprKind::Let { body, .. } => {
                let bt = self.t.expr_type[body];
                if !self.eq(t, bt) {
                    let msg = format!(
                        "{e:?}: a `let` recorded as {} but its body {}",
                        self.show(t),
                        self.show(bt)
                    );
                    self.fail(msg);
                }
            }
            // Every form has a rule above: one reaching here is a form inference grew and
            // recheck does not check yet.
            _ => {
                let msg = format!("{e:?}: a form recheck does not check has type {}", self.show(t));
                self.fail(msg);
            }
        }
    }

    /// The use `e`'s instantiation row (`TypedIr::inst`), if it has one.
    fn row(&self, e: ExprId) -> Option<&'a [TypeId]> {
        let tir = self.t;
        self.inst.get(&e).map(|&r| &tir.inst_args[r.as_usize()])
    }

    /// A use of a value or a method: its scheme under the use's `inst` row, its context
    /// satisfied there.
    fn global_use(&mut self, e: ExprId, g: nuni_ir::GlobalRef, t: TypeId) {
        let home = g.module == self.t.hir.module;
        let i = g.item.index() as usize;
        let method = g.item.kind() == ItemKind::Method;
        let (src, scheme, quants, context): (&TypeTable, Scheme, &[TypeId], &[Pred]) = if home {
            let s = if method {
                self.t.method_scheme.get(i).copied()
            } else {
                self.t.def_scheme.get(DefIndex(i as u32)).copied()
            };
            let Some(s) = s else {
                return self.fail(format!("{e:?}: no item {g:?} in the module"));
            };
            (&self.t.types, s, self.t.quantifiers(s), self.t.context(s))
        } else {
            let Some(iface) = self.deps.get(g.module.0 as usize) else {
                return self.fail(format!("{e:?}: no interface for {:?}", g.module));
            };
            let s = if method {
                iface.methods.get(i).map(|m| m.scheme)
            } else {
                iface.values.get(i).map(|v| v.scheme)
            };
            let Some(s) = s else {
                return self.fail(format!("{e:?}: no item {g:?} in {:?}", g.module));
            };
            (&*iface.types, s, iface.quantifiers(s), iface.context(s))
        };
        let ok = match self.row(e) {
            Some(args) => {
                if args.len() != quants.len() {
                    let msg = format!(
                        "{e:?}: {} instantiation arguments for {} quantifiers",
                        args.len(),
                        quants.len()
                    );
                    return self.fail(msg);
                }
                let subst: Vec<(TypeId, TypeId)> =
                    quants.iter().copied().zip(args.iter().copied()).collect();
                self.predicates(e, context, args);
                self.scheme_eq(src, scheme.ty, &subst, t)
            }
            // No row: a use inside the definition's own group, at its (monomorphic) type.
            None if home => self.eq(scheme.ty, t),
            None if quants.is_empty() => self.scheme_eq(src, scheme.ty, &[], t),
            None => {
                return self.fail(format!(
                    "{e:?}: an imported polymorphic value used with no instantiation"
                ));
            }
        };
        if !ok {
            let msg = format!(
                "{e:?}: a use of {g:?} recorded as {} disagrees with its scheme",
                self.show(t)
            );
            self.fail(msg);
        }
    }

    /// Whether `t`, a type at `e`, is a number's: it has `Num`, by an instance or a context
    /// enclosing `e`; without the core library, whether it is `Int`.
    fn number(&self, e: ExprId, t: TypeId) -> bool {
        match self.core.get(&CoreClass::Num) {
            Some(&class) => self.unsatisfied(class, t, &self.enclosing_context(e)).is_none(),
            None => match self.view(t) {
                TypeView::Error => true,
                TypeView::App(k, []) => k == TyCon::INT,
                _ => false,
            },
        }
    }

    /// Each predicate of `context` at the use `e`'s row `args` holds: by an instance, or by a
    /// context enclosing the use.
    fn predicates(&mut self, e: ExprId, context: &[Pred], args: &[TypeId]) {
        if context.is_empty() {
            return;
        }
        let given = self.enclosing_context(e);
        for p in context {
            let Some(&t) = args.get(p.var as usize) else {
                return self.fail(format!("{e:?}: a predicate on quantifier {} of none", p.var));
            };
            if let Some((class, t)) = self.unsatisfied(p.class, t, &given) {
                let msg = format!("{e:?}: {class:?} on {} holds by no instance or context", {
                    self.show(t)
                });
                self.fail(msg);
            }
        }
    }

    /// The predicates the definitions enclosing `e` give: the top-level definition's context
    /// and that of each `let` definition whose body holds `e`, on their quantifiers.
    fn enclosing_context(&self, e: ExprId) -> Vec<(GlobalRef, TypeId)> {
        let tir = self.t;
        let mut given = Vec::new();
        let on = |quants: &[TypeId], context: &[Pred], given: &mut Vec<_>| {
            for p in context {
                if let Some(&q) = quants.get(p.var as usize) {
                    given.push((p.class, q));
                }
            }
        };
        let mut child = e;
        loop {
            match self.tree.up[child.0 as usize] {
                None => break,
                Some(Up::Def(d)) => {
                    let s = tir.def_scheme[d];
                    on(tir.quantifiers(s), tir.context(s), &mut given);
                    break;
                }
                Some(Up::LetDef(d)) => {
                    if let Some(l) = tir.hir.let_defs[d].local {
                        let quants = tir.local_quant[l].of(&tir.quants);
                        on(quants, tir.local_context[l].of(&tir.preds), &mut given);
                    }
                    let Some((up, _)) = self.tree.let_of.get(&d) else { break };
                    child = *up;
                }
                Some(Up::Expr(p)) => child = p,
            }
        }
        given
    }

    /// The first predicate of `class` on `t`, reduced by instances (a core class's on a
    /// record, a tuple or `()` by their parts), that neither an instance nor `given` satisfies,
    /// if any.
    fn unsatisfied(
        &self,
        class: GlobalRef,
        t: TypeId,
        given: &[(GlobalRef, TypeId)],
    ) -> Option<(GlobalRef, TypeId)> {
        let mut work = vec![(class, t)];
        // Each predicate once, as inference reduces them: parts may share types.
        let mut seen = HashSet::default();
        while let Some((class, t)) = work.pop() {
            let t = self.t.types.unalias(t);
            if !seen.insert((class, t)) {
                continue;
            }
            let structural = self.is_structural(class);
            let ok = match self.view(t) {
                TypeView::Error => true,
                TypeView::Var { .. } => given
                    .iter()
                    .any(|&(c, v)| self.eq(v, t) && self.superclasses(c).contains(&class)),
                TypeView::App(con, args) => match self.instances.get(&(class, con)) {
                    Some(i) if i.arity as usize == args.len() => {
                        work.extend(i.context.iter().map(|&(c, k)| (c, args[k as usize])));
                        true
                    }
                    _ => false,
                },
                TypeView::Tuple(parts) if structural => {
                    work.extend(parts.iter().map(|&p| (class, p)));
                    true
                }
                TypeView::Record { fields, ext, .. } if structural => {
                    work.extend(fields.iter().map(|&(_, f)| (class, f)).chain(ext.map(|e| (class, e))));
                    true
                }
                TypeView::Unit => structural,
                _ => false,
            };
            if !ok {
                return Some((class, t));
            }
        }
        None
    }

    /// Whether records, tuples and `()` have instances of `class`.
    fn is_structural(&self, class: GlobalRef) -> bool {
        let iface = self.deps.get(class.module.0 as usize);
        let decl =
            iface.and_then(|i| Some((i.canonical, i.classes.get(class.item.index() as usize)?)));
        decl.is_some_and(|(module, c)| {
            CoreClass::of(module, c.name).is_some_and(CoreClass::structural)
        })
    }

    /// `class` and its superclasses, directly or not.
    fn superclasses(&self, class: GlobalRef) -> Vec<GlobalRef> {
        let mut out = vec![class];
        let mut k = 0;
        while k < out.len() {
            let c = out[k];
            k += 1;
            let decl = self
                .deps
                .get(c.module.0 as usize)
                .and_then(|i| i.classes.get(c.item.index() as usize));
            for &s in decl.map_or(&[][..], |d| &d.supers) {
                if !out.contains(&s) {
                    out.push(s);
                }
            }
        }
        out
    }

    /// A use of a union constructor: its interface's argument types (over the union's
    /// parameters, substituted by the use's `inst` row in parameter order) folded into arrows
    /// around the union applied to the row.
    fn ctor_use(&mut self, e: ExprId, g: nuni_ir::GlobalRef, t: TypeId) {
        let Some(iface) = self.deps.get(g.module.0 as usize) else {
            return self.fail(format!("{e:?}: no interface for {:?}", g.module));
        };
        let Some(ctor) = iface.ctors.get(g.item.index() as usize) else {
            return self.fail(format!(
                "{e:?}: no constructor {} in {:?}",
                g.item.index(),
                g.module
            ));
        };
        let union = &iface.unions[ctor.union as usize];
        let row = self.row(e).unwrap_or(&[]);
        if row.len() != union.params.len() {
            let msg = format!(
                "{e:?}: {} instantiation arguments for {} union parameters",
                row.len(),
                union.params.len()
            );
            return self.fail(msg);
        }
        // The parameters' variables in the interface's table, by name.
        let src = &*iface.types;
        let subst = param_subst(src, &ctor.args, &union.params, row);
        let mut cur = t;
        for &a in &ctor.args {
            match self.view(cur) {
                TypeView::Error => return,
                TypeView::Fn(p, r) if self.scheme_eq(src, a, &subst, p) => cur = r,
                _ => {
                    let msg = format!(
                        "{e:?}: constructor type {} disagrees with its arguments",
                        self.show(t)
                    );
                    return self.fail(msg);
                }
            }
        }
        let con = union_con(iface, union.name);
        let ok = match self.view(cur) {
            TypeView::Error => true,
            TypeView::App(c, xs) => {
                c == con
                    && xs.len() == row.len()
                    && xs.iter().zip(row).all(|(&x, &y)| self.eq(x, y))
            }
            _ => false,
        };
        if !ok {
            let msg = format!("{e:?}: constructor result {} is not its union", self.show(cur));
            self.fail(msg);
        }
    }

    fn pattern(&mut self, p: PatId) {
        let t = self.t.pat_type[p];
        if matches!(self.view(t), TypeView::Error) {
            return;
        }
        let tir = self.t;
        let hir = &tir.hir;
        let pt = |q: PatId| tir.pat_type[q];
        let bad = match hir.pats[p] {
            PatKind::Var(l) | PatKind::Alias(_, l) if !self.eq(t, tir.local_type[l]) => {
                Some(format!("binds local {l:?} at {}", self.show(tir.local_type[l])))
            }
            PatKind::Alias(inner, _) if !self.eq(t, pt(inner)) => {
                Some(format!("aliases a pattern of {}", self.show(pt(inner))))
            }
            PatKind::Var(_) | PatKind::Alias(..) | PatKind::Anything => None,
            PatKind::Literal(PatLit::Int(_)) => {
                let ok = matches!(self.view(t), TypeView::App(k, []) if k == TyCon::INT);
                (!ok).then(|| "is an integer literal".to_owned())
            }
            PatKind::Literal(lit) => {
                let want = if matches!(lit, PatLit::Str(_)) { TyCon::STRING } else { TyCon::CHAR };
                let ok = matches!(self.view(t), TypeView::App(k, []) if k == want);
                (!ok).then(|| format!("is a {lit:?} literal"))
            }
            PatKind::Unit => {
                (!matches!(self.view(t), TypeView::Unit)).then(|| "is `()`".to_owned())
            }
            PatKind::Tuple(r) => {
                let ok = match self.view(t) {
                    TypeView::Tuple(xs) => {
                        xs.len() == r.len as usize
                            && xs.iter().zip(hir.ids(r)).all(|(&x, q)| self.eq(x, pt(q)))
                    }
                    _ => false,
                };
                (!ok).then(|| "is a tuple of other parts".to_owned())
            }
            PatKind::List(r) => {
                let ok = match self.view(t) {
                    TypeView::App(c, [e]) if c == TyCon::LIST => {
                        hir.ids(r).all(|q| self.eq(*e, pt(q)))
                    }
                    _ => false,
                };
                (!ok).then(|| "is a list of other parts".to_owned())
            }
            PatKind::Cons(h, tail) => {
                let ok = match self.view(t) {
                    TypeView::App(c, [e]) if c == TyCon::LIST => {
                        self.eq(*e, pt(h)) && self.eq(t, pt(tail))
                    }
                    _ => false,
                };
                (!ok).then(|| "is a `::` of other parts".to_owned())
            }
            PatKind::Ctor { head, args } => self.ctor_pattern(hir.heads[head as usize], args, t),
            PatKind::Record(r) => {
                let ok = hir.ids(r).all(|l| {
                    self.field_of(t, hir.locals[l].0).is_some_and(|y| self.eq(y, tir.local_type[l]))
                });
                (!ok).then(|| "is a record of other fields".to_owned())
            }
            PatKind::Error => None,
        };
        if let Some(why) = bad {
            let msg = format!("{p:?}: a pattern recorded as {} {why}", self.show(t));
            self.fail(msg);
        }
    }

    /// A use of a record alias's constructor: its fields' types in declaration order (the
    /// alias's body, over its parameters substituted by the use's row), then the record.
    fn alias_ctor_use(&mut self, e: ExprId, g: nuni_ir::GlobalRef, t: TypeId) {
        let Some(iface) = self.deps.get(g.module.0 as usize) else {
            return self.fail(format!("{e:?}: no interface for {:?}", g.module));
        };
        let Some(alias) = iface.aliases.get(g.item.index() as usize) else {
            return self.fail(format!("{e:?}: no alias {} in {:?}", g.item.index(), g.module));
        };
        let Some(order) = &alias.record_fields else {
            return self.fail(format!("{e:?}: an alias with no record constructor"));
        };
        let row = self.row(e).unwrap_or(&[]);
        if row.len() != alias.params.len() {
            let msg = format!(
                "{e:?}: {} instantiation arguments for {} alias parameters",
                row.len(),
                alias.params.len()
            );
            return self.fail(msg);
        }
        let src = &*iface.types;
        let body = src.unalias(alias.body);
        let subst = param_subst(src, &[body], &alias.params, row);
        let TypeView::Record { fields, .. } = src.view(body) else {
            return self.fail(format!("{e:?}: a record constructor of a non-record alias"));
        };
        let mut cur = t;
        for &f in order {
            let Some(a) = field(fields, f) else {
                return self.fail(format!("{e:?}: a record constructor of a missing field"));
            };
            match self.view(cur) {
                TypeView::Error => return,
                TypeView::Fn(p, r) if self.scheme_eq(src, a, &subst, p) => cur = r,
                _ => {
                    let msg = format!(
                        "{e:?}: constructor type {} disagrees with its arguments",
                        self.show(t)
                    );
                    return self.fail(msg);
                }
            }
        }
        if !matches!(self.view(cur), TypeView::Error) && !self.scheme_eq(src, body, &subst, cur) {
            let msg = format!("{e:?}: constructor result {} is not its record", self.show(cur));
            self.fail(msg);
        }
    }

    /// A constructor pattern of type `t`: the union applied to some arguments, and each
    /// argument pattern its constructor argument type under them (and their classes).
    fn ctor_pattern(
        &mut self,
        g: nuni_ir::GlobalRef,
        args: Range<PatId>,
        t: TypeId,
    ) -> Option<String> {
        let Some(iface) = self.deps.get(g.module.0 as usize) else {
            return Some(format!("has no interface for {:?}", g.module));
        };
        let Some(ctor) = iface.ctors.get(g.item.index() as usize) else {
            return Some(format!("names no constructor {}", g.item.index()));
        };
        let union = &iface.unions[ctor.union as usize];
        let con = union_con(iface, union.name);
        let row: Vec<TypeId> = match self.view(t) {
            TypeView::App(c, xs) if c == con && xs.len() == union.params.len() => xs.to_vec(),
            _ => return Some("is not its constructor's union".to_owned()),
        };
        let src = &*iface.types;
        let subst = param_subst(src, &ctor.args, &union.params, &row);
        let tir = self.t;
        let pats = tir.hir.ids(args);
        if pats.len() != ctor.args.len() {
            return Some("has the wrong number of arguments".to_owned());
        }
        for (&a, q) in ctor.args.iter().zip(pats) {
            if !self.scheme_eq(src, a, &subst, tir.pat_type[q]) {
                return Some("has an argument of another type".to_owned());
            }
        }
        None
    }

    /// A `let` definition: a function's or value's body is its local's type (parameters
    /// folded into arrows), a destructuring's body is its pattern's type.
    fn let_def(&mut self, d: LetDefId) {
        let tir = self.t;
        let def = tir.hir.let_defs[d];
        let bt = tir.expr_type[def.body];
        match (def.pattern, def.local) {
            (Some(p), _) => {
                let pt = tir.pat_type[p];
                if !self.eq(pt, bt) {
                    let msg = format!(
                        "{d:?}: a destructuring of {} by a pattern of {}",
                        self.show(bt),
                        self.show(pt)
                    );
                    self.fail(msg);
                }
            }
            (None, Some(l)) => {
                let lt = tir.local_type[l];
                if matches!(self.view(lt), TypeView::Error) {
                    return;
                }
                let cur = match self.peel_params(lt, def.params) {
                    Ok(Some(cur)) => cur,
                    Ok(None) => return,
                    Err((cur, pt)) => {
                        let msg = format!(
                            "{d:?}: local type {} does not take parameter {}",
                            self.show(cur),
                            self.show(pt)
                        );
                        return self.fail(msg);
                    }
                };
                if !self.eq(cur, bt) {
                    let msg = format!(
                        "{d:?}: local type result {} but body {}",
                        self.show(cur),
                        self.show(bt)
                    );
                    self.fail(msg);
                }
            }
            (None, None) => {}
        }
    }

    /// A `let`-bound local whose definition has no parameters and calls something has no quantifiers: it is
    /// one value of one type. Every other's quantifiers are exactly the variables of its type that no
    /// binder in scope at its `let` fixes: none of them is fixed (over-generalization), and
    /// every variable not fixed is one (under-generalization). In scope: the types of enclosing
    /// parameters and `case` patterns, an enclosing `let`'s locals outside their own
    /// quantifiers, and the definitions whose bodies enclose it (an annotated one's own type;
    /// an unannotated one's, with its group's other unannotated members, monomorphic there).
    fn generalizations(&mut self) {
        let tir = self.t;
        let hir = &tir.hir;
        if hir.let_defs.is_empty() {
            return;
        }
        let tree = Tree::new(hir);
        for (l, &q) in tir.local_quant.iter_enumerated() {
            let Some(&d) = tree.binder.get(&l) else {
                if q.len != 0 {
                    self.fail(format!("{l:?}: generalized but bound by no `let`"));
                }
                continue;
            };
            if matches!(self.view(tir.local_type[l]), TypeView::Error) {
                continue;
            }
            let quants = &tir.quants[q.as_usize()];
            let mut own = Vec::new();
            if !self.is_ground(&tir.types, tir.local_type[l]) {
                variables(&tir.types, tir.local_type[l], &mut HashSet::default(), &mut own);
            }
            let distinct: HashSet<TypeId> = quants.iter().copied().collect();
            if distinct.len() != quants.len() || !quants.iter().all(|x| own.contains(x)) {
                let msg =
                    format!("{l:?}: quantifiers {quants:?} are not distinct variables of its type");
                self.fail(msg);
                continue;
            }
            if works(hir, d) {
                if !quants.is_empty() {
                    self.fail(format!("{l:?}: quantifies {quants:?}, though it is evaluated once"));
                }
                continue;
            }
            let env = tree.scope_vars(tir, d);
            if let Some(x) = quants.iter().find(|x| env.contains(x)) {
                let msg = format!("{l:?}: quantifies {x:?}, which a binder in scope fixes");
                self.fail(msg);
            } else if let Some(x) = own.iter().find(|x| !env.contains(x) && !quants.contains(x)) {
                let msg = format!("{l:?}: does not quantify {x:?}, which no binder in scope fixes");
                self.fail(msg);
            }
        }
    }

    /// Peels one arrow off `ty` per parameter, each against the parameter pattern's type: the
    /// result type, `None` at the poison type (it agrees with anything), or the failing pair
    /// (the type left, the parameter's type).
    fn peel_params(
        &mut self,
        ty: TypeId,
        params: Range<PatId>,
    ) -> Result<Option<TypeId>, (TypeId, TypeId)> {
        let tir = self.t;
        let mut cur = ty;
        for p in tir.hir.ids(params) {
            let pt = tir.pat_type[p];
            match self.view(cur) {
                TypeView::Error => return Ok(None),
                TypeView::Fn(a, r) if self.eq(a, pt) => cur = r,
                _ => return Err((cur, pt)),
            }
        }
        Ok(Some(cur))
    }

    fn definition(&mut self, d: DefIndex) {
        let def = self.t.hir.defs[d];
        let scheme = self.t.def_scheme[d];
        if matches!(self.view(scheme.ty), TypeView::Error) {
            return;
        }
        // The body: parameters' types folded into arrows around the body's type (a poisoned
        // part agrees with any body, the quantifiers are still checked).
        match self.peel_params(scheme.ty, def.params) {
            Ok(Some(cur)) => {
                let bt = self.t.expr_type[def.body];
                if !self.eq(cur, bt) {
                    let msg = format!(
                        "{d:?}: scheme result {} but body {}",
                        self.show(cur),
                        self.show(bt)
                    );
                    self.fail(msg);
                }
            }
            Ok(None) => {}
            Err((cur, pt)) => {
                let msg = format!(
                    "{d:?}: scheme {} does not take parameter {}",
                    self.show(cur),
                    self.show(pt)
                );
                return self.fail(msg);
            }
        }
        // Quantifiers: exactly the scheme type's variables, each once.
        let mut vars = Vec::new();
        // (A ground type has none: no walk.)
        if !self.is_ground(&self.t.types, scheme.ty) {
            variables(&self.t.types, scheme.ty, &mut HashSet::default(), &mut vars);
        }
        let quants = self.t.quantifiers(scheme);
        let qset: HashSet<TypeId> = quants.iter().copied().collect();
        let vset: HashSet<TypeId> = vars.iter().copied().collect();
        if qset.len() != quants.len() || qset != vset {
            let msg =
                format!("{d:?}: quantifiers {quants:?} are not the scheme's variables {vars:?}");
            self.fail(msg);
        }
    }
}

/// Whether evaluating `let` definition `d` calls something: it has no parameters, and its body has a call that is
/// not under a lambda and not a constructor's, or a node that chooses between such or takes one apart.
fn works(hir: &nuni_ir::Hir, d: LetDefId) -> bool {
    let def = &hir.let_defs[d];
    let mut todo = vec![def.body];
    while def.params.len == 0
        && let Some(e) = todo.pop()
    {
        match hir.exprs[e] {
            ExprKind::Call { func, args } => match hir.exprs[func] {
                ExprKind::Global(g) if matches!(g.item.kind(), ItemKind::Ctor | ItemKind::Alias) => todo.extend(hir.ids(args)),
                _ => return true,
            },
            ExprKind::Negate(_)
            | ExprKind::If { .. }
            | ExprKind::Let { .. }
            | ExprKind::Case { .. }
            | ExprKind::Access { .. }
            | ExprKind::Update { .. } => return true,
            ExprKind::List(parts) | ExprKind::Tuple(parts) => todo.extend(hir.ids(parts)),
            ExprKind::Record(fields) => todo.extend(hir.pairs(fields).map(|(_, e)| e)),
            _ => {}
        }
    }
    false
}

/// The substitution of a declaration's named parameters (`params`, as written in `src`'s
/// variables under `roots`) by the row's types, in parameter order.
fn param_subst(
    src: &TypeTable,
    roots: &[TypeId],
    params: &[nuni_base::Symbol],
    row: &[TypeId],
) -> Vec<(TypeId, TypeId)> {
    let mut vars = Vec::new();
    let mut seen = HashSet::default();
    for &a in roots {
        variables(src, a, &mut seen, &mut vars);
    }
    vars.iter()
        .filter_map(|&v| match src.view(v) {
            TypeView::Var { name: Some(n), .. } => {
                params.iter().position(|&p| p == n).map(|i| (v, row[i]))
            }
            _ => None,
        })
        .collect()
}

/// The type constructor of union `name` of the module `iface` describes.
fn union_con(iface: &Interface, name: nuni_base::Symbol) -> TyCon {
    TyCon {
        author: iface.canonical.author,
        project: iface.canonical.project,
        module: iface.canonical.module,
        name,
    }
}

/// Whether `a` and `b` are one constructor at one arity (records: the same field names, both
/// extended or neither), their children pushed onto `pending` pairwise. Variables and the
/// poison type are the caller's to decide; here they differ from everything.
fn same_shape(a: TypeView, b: TypeView, pending: &mut Vec<(TypeId, TypeId)>) -> bool {
    match (a, b) {
        (TypeView::Fn(a1, r1), TypeView::Fn(a2, r2)) => pending.extend([(a1, a2), (r1, r2)]),
        (TypeView::App(c1, x1), TypeView::App(c2, x2)) if c1 == c2 && x1.len() == x2.len() => {
            pending.extend(x1.iter().copied().zip(x2.iter().copied()));
        }
        (TypeView::Tuple(x1), TypeView::Tuple(x2)) if x1.len() == x2.len() => {
            pending.extend(x1.iter().copied().zip(x2.iter().copied()));
        }
        (TypeView::VarApp(f1, x1), TypeView::VarApp(f2, x2)) if x1.len() == x2.len() => {
            pending.push((f1, f2));
            pending.extend(x1.iter().copied().zip(x2.iter().copied()));
        }
        (
            TypeView::Record { fields: f1, ext: e1, .. },
            TypeView::Record { fields: f2, ext: e2, .. },
        ) if f1.len() == f2.len()
            && e1.is_some() == e2.is_some()
            && f1.iter().zip(f2).all(|(x, y)| x.0 == y.0) =>
        {
            pending.extend(f1.iter().zip(f2).map(|(&(_, x), &(_, y))| (x, y)));
            pending.extend(e1.zip(e2));
        }
        (TypeView::Unit, TypeView::Unit) => {}
        _ => return false,
    }
    true
}

/// A quantifier's argument in a substitution sorted by quantifier.
fn lookup(subst: &[(TypeId, TypeId)], q: TypeId) -> Option<TypeId> {
    subst.binary_search_by_key(&q, |&(x, _)| x).ok().map(|i| subst[i].1)
}

/// A field's type in a record's fields (sorted by symbol).
fn field(fields: &[(nuni_base::Symbol, TypeId)], f: nuni_base::Symbol) -> Option<TypeId> {
    fields.binary_search_by_key(&f, |&(g, _)| g).ok().map(|i| fields[i].1)
}

/// Where an expression sits: under another expression, as a top-level definition's body, or
/// as a `let` definition's body.
#[derive(Clone, Copy, PartialEq)]
enum Up {
    Expr(ExprId),
    Def(DefIndex),
    LetDef(LetDefId),
}

/// The HIR's parent links, for scope walks.
struct Tree {
    up: Vec<Option<Up>>,
    /// Each `let` definition's `let` expression, and the definitions of its group.
    let_of: HashMap<LetDefId, (ExprId, Vec<LetDefId>)>,
    /// Each local bound by a `let` definition (its name or its destructuring).
    binder: HashMap<LocalId, LetDefId>,
    /// Each `case` branch body's pattern.
    branch_pat: HashMap<ExprId, PatId>,
    /// Each top-level definition's group.
    top_group: Vec<std::ops::Range<usize>>,
    top_order: Vec<DefIndex>,
}

impl Tree {
    fn new(hir: &nuni_ir::Hir) -> Tree {
        let mut up = vec![None; hir.exprs.len()];
        let mut set = |e: ExprId, u: Up| up[e.0 as usize] = Some(u);
        let mut let_of = HashMap::default();
        let mut branch_pat = HashMap::default();
        for (e, k) in hir.exprs.iter_enumerated() {
            let p = Up::Expr(e);
            match *k {
                ExprKind::Lambda { body, .. } => {
                    set(body, p);
                                    }
                ExprKind::Call { func, args } => {
                    set(func, p);
                    for a in hir.ids(args) {
                        set(a, p);
                    }
                }
                ExprKind::Negate(x) | ExprKind::Access { record: x, .. } => set(x, p),
                ExprKind::List(r) | ExprKind::Tuple(r) => {
                    for x in hir.ids(r) {
                        set(x, p);
                    }
                }
                ExprKind::If { branches, otherwise } => {
                    for (c, b) in hir.pairs(branches) {
                        set(c, p);
                        set(b, p);
                    }
                    set(otherwise, p);
                }
                ExprKind::Case { scrutinee, branches } => {
                    set(scrutinee, p);
                    for (q, b) in hir.pairs(branches) {
                        set(b, p);
                        branch_pat.insert(b, q);
                    }
                }
                ExprKind::Let { defs, body } => {
                    set(body, p);
                    for group in hir.let_groups(defs) {
                        let group: Vec<LetDefId> = hir.ids(group).collect();
                        for &d in &group {
                            let def = &hir.let_defs[d];
                            set(def.body, Up::LetDef(d));
                            let_of.insert(d, (e, group.clone()));
                        }
                    }
                }
                ExprKind::Update { record, fields } => {
                    set(record, p);
                    for (_, x) in hir.pairs(fields) {
                        set(x, p);
                    }
                }
                ExprKind::Record(fields) => {
                    for (_, x) in hir.pairs(fields) {
                        set(x, p);
                    }
                }
                ExprKind::Literal(_)
                | ExprKind::Local(_)
                | ExprKind::Global(_)
                | ExprKind::Kernel(..)
                | ExprKind::Accessor(_)
                | ExprKind::Error => {}
            }
        }
        for (d, def) in hir.defs.iter_enumerated() {
            set(def.body, Up::Def(d));
        }
        let mut binder = HashMap::default();
        for (d, def) in hir.let_defs.iter_enumerated() {
            if let Some(l) = def.local {
                binder.insert(l, d);
            }
            if let Some(p) = def.pattern {
                let mut ls = Vec::new();
                pattern_locals(hir, p, &mut ls);
                for l in ls {
                    binder.insert(l, d);
                }
            }
        }
        let mut top_group = vec![0..0; hir.defs.len()];
        let mut top_order = Vec::with_capacity(hir.defs.len());
        for group in hir.sccs() {
            let r = top_order.len()..top_order.len() + group.len();
            for &d in group {
                top_group[d.0 as usize] = r.clone();
            }
            top_order.extend_from_slice(group);
        }
        Tree { up, let_of, binder, branch_pat, top_group, top_order }
    }

    /// The type variables fixed in scope at `let` definition `d`'s `let`.
    fn scope_vars(&self, tir: &TypedIr, d: LetDefId) -> HashSet<TypeId> {
        let hir = &tir.hir;
        let mut env = HashSet::default();
        let add = |t: TypeId, env: &mut HashSet<TypeId>| {
            let mut vs = Vec::new();
            variables(&tir.types, t, &mut HashSet::default(), &mut vs);
            env.extend(vs);
        };
        // What a `let` definition's own quantifiers leave is fixed for all that comes after it.
        let fixed = |x: LetDefId, env: &mut HashSet<TypeId>| {
            let def = hir.let_defs[x];
            let mut ls: Vec<LocalId> = def.local.into_iter().collect();
            if let Some(q) = def.pattern {
                pattern_locals(hir, q, &mut ls);
            }
            for l in ls {
                let quants = &tir.quants[tir.local_quant[l].as_usize()];
                let mut vs = Vec::new();
                variables(&tir.types, tir.local_type[l], &mut HashSet::default(), &mut vs);
                env.extend(vs.into_iter().filter(|v| !quants.contains(v)));
            }
        };
        let before = |d: LetDefId, env: &mut HashSet<TypeId>| {
            if let Some((e, group)) = self.let_of.get(&d)
                && let ExprKind::Let { defs, .. } = hir.exprs[*e]
            {
                hir.ids(defs).take_while(|x| !group.contains(x)).for_each(|x| fixed(x, env));
            }
        };
        let Some((start, _)) = self.let_of.get(&d) else { return env };
        before(d, &mut env);
        let mut child = *start;
        loop {
            match self.up[child.0 as usize] {
                None => break,
                Some(Up::Def(top)) => {
                    // An annotated body sees its own (rigid) type; an unannotated one its
                    // group's unannotated members, monomorphic until the group is generalized.
                    if hir.defs[top].annotation.is_some() {
                        add(tir.def_scheme[top].ty, &mut env);
                    } else {
                        for &g in &self.top_order[self.top_group[top.0 as usize].clone()] {
                            if hir.defs[g].annotation.is_none() {
                                add(tir.def_scheme[g].ty, &mut env);
                            }
                        }
                    }
                    break;
                }
                Some(Up::LetDef(ld)) => {
                    // The same within a `let` group (annotated bodies are checked last).
                    let Some((e, group)) = self.let_of.get(&ld) else { break };
                    let annotated = |d: LetDefId| {
                        let def = hir.let_defs[d];
                        def.annotation.is_some() && def.local.is_some()
                    };
                    let members: Vec<LetDefId> = if annotated(ld) {
                        vec![ld]
                    } else {
                        group.iter().copied().filter(|&g| !annotated(g)).collect()
                    };
                    for g in members {
                        let def = hir.let_defs[g];
                        if let Some(l) = def.local {
                            add(tir.local_type[l], &mut env);
                        }
                        if let Some(p) = def.pattern {
                            add(tir.pat_type[p], &mut env);
                        }
                    }
                    before(ld, &mut env);
                    child = *e;
                }
                Some(Up::Expr(p)) => {
                    match hir.exprs[p] {
                        ExprKind::Lambda { params, body } if body == child => {
                            for q in hir.ids(params) {
                                add(tir.pat_type[q], &mut env);
                            }
                        }
                        ExprKind::Case { .. } => {
                            if let Some(&q) = self.branch_pat.get(&child) {
                                add(tir.pat_type[q], &mut env);
                            }
                        }
                        ExprKind::Let { defs, body } if body == child => {
                            hir.ids(defs).for_each(|x| fixed(x, &mut env));
                        }
                        _ => {}
                    }
                    child = p;
                }
            }
        }
        env
    }
}

fn pattern_locals(hir: &nuni_ir::Hir, p: PatId, out: &mut Vec<LocalId>) {
    for q in sub_patterns(hir, p) {
        match hir.pats[q] {
            PatKind::Var(l) | PatKind::Alias(_, l) => out.push(l),
            PatKind::Record(r) => out.extend(hir.ids(r)),
            _ => {}
        }
    }
}

/// `p` and every pattern inside it.
fn sub_patterns(hir: &nuni_ir::Hir, p: PatId) -> Vec<PatId> {
    let (mut out, mut stack) = (Vec::new(), vec![p]);
    while let Some(p) = stack.pop() {
        out.push(p);
        match hir.pats[p] {
            PatKind::Alias(inner, _) => stack.push(inner),
            PatKind::Tuple(r) | PatKind::List(r) | PatKind::Ctor { args: r, .. } => {
                stack.extend(hir.ids(r))
            }
            PatKind::Cons(h, t) => stack.extend([h, t]),
            PatKind::Var(_)
            | PatKind::Record(_)
            | PatKind::Anything
            | PatKind::Literal(_)
            | PatKind::Unit
            | PatKind::Error => {}
        }
    }
    out
}

/// The variables reachable from `t` (expansions only, as the alias's arguments repeat them),
/// each once, with visit marks (types are DAGs).
fn variables(table: &TypeTable, t: TypeId, seen: &mut HashSet<TypeId>, out: &mut Vec<TypeId>) {
    let mut stack = vec![t];
    while let Some(t) = stack.pop() {
        if !seen.insert(t) {
            continue;
        }
        match table.view(t) {
            TypeView::Var { .. } => out.push(t),
            TypeView::Alias { actual, .. } => stack.push(actual),
            TypeView::App(_, xs) | TypeView::Tuple(xs) => stack.extend_from_slice(xs),
            TypeView::VarApp(f, xs) => {
                stack.push(f);
                stack.extend_from_slice(xs);
            }
            TypeView::Fn(a, b) => stack.extend([a, b]),
            TypeView::Record { fields, ext, .. } => {
                stack.extend(fields.iter().map(|&(_, t)| t));
                stack.extend(ext);
            }
            TypeView::Unit | TypeView::Error => {}
        }
    }
}
