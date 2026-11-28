//! An independent checker for the typed IR (I7): it verifies that every expression's type
//! agrees with its children's types and the recorded instantiations, without re-running
//! inference. It must not depend on `nuni_sema` (the crate graph test enforces it), so that
//! a bug in inference cannot hide itself here.
//!
//! The rules read recorded types only:
//! - a literal has its literal's type (an integer: `number`, `Int` or `Float`);
//! - a call's function type is `argument -> result` for each argument in turn; a lambda's type
//!   is its parameters' types folded into arrows around its body's;
//! - a local use equals its binder's type; a use of a definition equals the definition's
//!   scheme instantiated with the use's `inst` row (as many arguments as quantifiers), or,
//!   with no row, the scheme's type itself (a use inside the definition's own group);
//! - every definition's body type equals its scheme's type (inference freezes an annotated
//!   body's skolems to the scheme's quantifiers), and its quantifiers are exactly the
//!   variables of its type (a top-level definition has no enclosing environment);
//! - every record in the table is canonical (flat: its extension a variable or the poison
//!   type); and a form these rules do not cover must carry the poison type.
//!
//! Equality is modulo aliases ([`nuni_ir::alias_classes`]) and treats the poison type `Error`
//! as equal to anything, as inference does (I6). Walks are memoized on pairs of types (types
//! are DAGs) and bounded in depth. Every expression form has a rule; a form without one is a
//! failure (inference grew a form recheck does not check).

use std::sync::Arc;

use nuni_base::IndexVec;
use nuni_base::hash::{FxHashMap as HashMap, FxHashSet as HashSet};
use nuni_ir::{
    Class, DefIndex, ExprId, ExprKind, Interface, ItemKind, LetDefId, Literal, LocalId, PatId,
    PatKind, Range, TyCon, TypeId, TypeTable, TypeView, TypedIr,
};

/// One inconsistency found in a typed IR.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct RecheckError {
    /// What is inconsistent.
    pub message: String,
}

/// The deepest type walked; beyond it a comparison gives up as equal (inference's own depth
/// limit keeps real types shallower).
const MAX_DEPTH: u32 = 10_000;

/// Verifies `typed` against the interfaces of its dependencies, indexed by `ModuleId`.
pub fn recheck(typed: &TypedIr, deps: &[Arc<Interface>]) -> Result<(), Vec<RecheckError>> {
    let mut c = Check {
        t: typed,
        deps,
        class: nuni_ir::alias_classes(&typed.types),
        inst: typed.inst.iter().map(|&(e, start, len)| (e, (start, len))).collect(),
        errors: Vec::new(),
        ground: Default::default(),
        ground_pairs: Default::default(),
        ext_pairs: Default::default(),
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
    inst: HashMap<ExprId, (u32, u32)>,
    errors: Vec<RecheckError>,
    /// Per scheme table (by address) and type: whether it reaches no variable, and for a
    /// record whether its fields all are (its extension aside).
    ground: std::cell::RefCell<HashMap<usize, Vec<(bool, bool)>>>,
    /// Results of comparing a ground scheme type with a module type: they hold for every use
    /// (no substitution reaches them), so they are kept across uses.
    ground_pairs: std::cell::RefCell<HashMap<(usize, TypeId, TypeId), bool>>,
    /// Results for a record whose quantified extension a use fills: by the filling argument.
    ext_pairs: std::cell::RefCell<HashMap<(usize, TypeId, TypeId, TypeId), bool>>,
}

impl Check<'_> {
    fn fail(&mut self, message: String) {
        self.errors.push(RecheckError { message });
    }

    fn view(&self, t: TypeId) -> TypeView<'_> {
        self.t.types.view(unalias(&self.t.types, t))
    }

    fn show(&self, t: TypeId) -> String {
        format!("{t:?} {:?}", self.view(t))
    }

    // ---- equality within the module's table ----

    fn eq(&self, a: TypeId, b: TypeId) -> bool {
        self.eq_in(a, b, &mut HashSet::default(), 0)
    }

    fn eq_in(
        &self,
        a: TypeId,
        b: TypeId,
        seen: &mut HashSet<(TypeId, TypeId)>,
        depth: u32,
    ) -> bool {
        let tt = &self.t.types;
        let (a, b) = (unalias(tt, a), unalias(tt, b));
        if a == b || self.class[a] == self.class[b] || depth > MAX_DEPTH {
            return true;
        }
        if !seen.insert((a, b)) {
            return true;
        }
        let go = |x: TypeId, y: TypeId, seen: &mut HashSet<(TypeId, TypeId)>| {
            self.eq_in(x, y, seen, depth + 1)
        };
        match (tt.view(a), tt.view(b)) {
            (TypeView::Error, _) | (_, TypeView::Error) => true,
            (TypeView::Fn(a1, r1), TypeView::Fn(a2, r2)) => go(a1, a2, seen) && go(r1, r2, seen),
            (TypeView::App(c1, x1), TypeView::App(c2, x2)) => {
                c1 == c2 && x1.len() == x2.len() && x1.iter().zip(x2).all(|(&x, &y)| go(x, y, seen))
            }
            (TypeView::Tuple(x1), TypeView::Tuple(x2)) => {
                x1.len() == x2.len() && x1.iter().zip(x2).all(|(&x, &y)| go(x, y, seen))
            }
            (
                TypeView::Record { fields: f1, ext: e1, .. },
                TypeView::Record { fields: f2, ext: e2, .. },
            ) => {
                f1.len() == f2.len()
                    && f1.iter().zip(f2).all(|(&(n1, x), &(n2, y))| n1 == n2 && go(x, y, seen))
                    && match (e1, e2) {
                        (None, None) => true,
                        (Some(x), Some(y)) => go(x, y, seen),
                        _ => false,
                    }
            }
            (TypeView::Unit, TypeView::Unit) => true,
            _ => false,
        }
    }

    // ---- a scheme (in its own table) against a module type, under substitution ----

    /// Whether `s` (a type of `src`, a scheme's table) with its quantifiers replaced by the
    /// module types in `subst` is the module type `m`. A fresh memo per use: the result
    /// depends on the substitution.
    fn scheme_eq(&self, src: &TypeTable, s: TypeId, subst: &[(TypeId, TypeId)], m: TypeId) -> bool {
        // Sorted by quantifier, for binary search (a scheme may have thousands of quantifiers:
        // a literal record of `number` fields).
        let mut sorted = subst.to_vec();
        sorted.sort_unstable_by_key(|&(q, _)| q);
        self.scheme_in(src, s, &sorted, m, &mut HashSet::default(), 0)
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
                    TypeView::Var { .. } | TypeView::Error => (false, false),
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

    fn scheme_in(
        &self,
        src: &TypeTable,
        s: TypeId,
        subst: &[(TypeId, TypeId)],
        m: TypeId,
        seen: &mut HashSet<(TypeId, TypeId)>,
        depth: u32,
    ) -> bool {
        let tt = &self.t.types;
        let (s, m) = (unalias(src, s), unalias(tt, m));
        if depth > MAX_DEPTH || !seen.insert((s, m)) {
            return true;
        }
        // A ground scheme part compares the same at every use: kept across uses (types are
        // DAGs, so a result is never one assumed while it was computed).
        let key = (std::ptr::from_ref(src) as usize, s, m);
        let ground = self.is_ground(src, s);
        if ground && let Some(&r) = self.ground_pairs.borrow().get(&key) {
            return r;
        }
        let r = self.scheme_node(src, s, subst, m, seen, depth);
        if ground {
            self.ground_pairs.borrow_mut().insert(key, r);
        }
        r
    }

    /// One node of [`Check::scheme_in`], `s` and `m` with aliases followed.
    fn scheme_node(
        &self,
        src: &TypeTable,
        s: TypeId,
        subst: &[(TypeId, TypeId)],
        m: TypeId,
        seen: &mut HashSet<(TypeId, TypeId)>,
        depth: u32,
    ) -> bool {
        let tt = &self.t.types;
        let go = |x: TypeId, y: TypeId, seen: &mut HashSet<(TypeId, TypeId)>| {
            self.scheme_in(src, x, subst, y, seen, depth + 1)
        };
        match (src.view(s), tt.view(m)) {
            (TypeView::Error, _) | (_, TypeView::Error) => true,
            (TypeView::Var { .. }, _) => match lookup(subst, s) {
                Some(arg) => self.eq(arg, m),
                // A variable no quantifier names: only the module's own table can mean it.
                None => std::ptr::eq(src, tt) && self.eq(s, m),
            },
            (TypeView::Fn(a1, r1), TypeView::Fn(a2, r2)) => go(a1, a2, seen) && go(r1, r2, seen),
            (TypeView::App(c1, x1), TypeView::App(c2, x2)) => {
                c1 == c2 && x1.len() == x2.len() && x1.iter().zip(x2).all(|(&x, &y)| go(x, y, seen))
            }
            (TypeView::Tuple(x1), TypeView::Tuple(x2)) => {
                x1.len() == x2.len() && x1.iter().zip(x2).all(|(&x, &y)| go(x, y, seen))
            }
            (
                TypeView::Record { fields: f1, ext: e1, .. },
                TypeView::Record { fields: f2, ext: e2, .. },
            ) => {
                // A quantified extension instantiated by a record: the module's (flat) record
                // is the scheme's fields and the argument's together, a field both have
                // keeping the scheme's (outer) one (`gatherFields`).
                let arg = e1.and_then(|x| lookup(subst, x));
                if let Some(a) = arg
                    && let TypeView::Record { fields: fa, ext: ea, .. } = tt.view(unalias(tt, a))
                {
                    // Compared once per filling argument when the scheme's fields are ground.
                    let key = (std::ptr::from_ref(src) as usize, s, m, a);
                    let fields_ground = self.ground_bits(src, s).1;
                    if fields_ground && let Some(&r) = self.ext_pairs.borrow().get(&key) {
                        return r;
                    }
                    let inner: Vec<_> =
                        fa.iter().filter(|&&(n, _)| field(f1, n).is_none()).collect();
                    let r = f2.len() == f1.len() + inner.len()
                        && f1.iter().all(|&(n, x)| field(f2, n).is_some_and(|y| go(x, y, seen)))
                        && inner.iter().all(|&&(n, x)| field(f2, n).is_some_and(|y| self.eq(x, y)))
                        && match (ea, e2) {
                            (None, None) => true,
                            (Some(x), Some(y)) => self.eq(x, y),
                            _ => false,
                        };
                    if fields_ground {
                        self.ext_pairs.borrow_mut().insert(key, r);
                    }
                    return r;
                }
                f1.len() == f2.len()
                    && f1.iter().zip(f2).all(|(&(n1, x), &(n2, y))| n1 == n2 && go(x, y, seen))
                    && match (e1, e2) {
                        (None, None) => true,
                        (Some(x), Some(y)) => go(x, y, seen),
                        _ => false,
                    }
            }
            (TypeView::Unit, TypeView::Unit) => true,
            _ => false,
        }
    }

    /// The type of field `f` of the record type `t` (in the module's table), if `t` is a
    /// record with that field.
    fn field_of(&self, t: TypeId, f: nuni_base::Symbol) -> Option<TypeId> {
        match self.view(unalias(&self.t.types, t)) {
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
                    (Literal::Int, TypeView::Var { class: Some(nuni_ir::Class::Number), .. }) => {
                        true
                    }
                    (Literal::Int, TypeView::App(c, [])) => c == TyCon::INT || c == TyCon::FLOAT,
                    (Literal::Float, TypeView::App(c, [])) => c == TyCon::FLOAT,
                    (Literal::String, TypeView::App(c, [])) => c == TyCon::STRING,
                    (Literal::Char, TypeView::App(c, [])) => c == TyCon::CHAR,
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
                let quants = slice(&tir.quants, tir.local_quant[l]);
                // Through its row when the binder is generalized (an unannotated one used in its
                // own group has none, and is used at the binder's type).
                let ok = match self.inst.get(&e) {
                    Some(&(start, len)) => {
                        let args = &tir.inst_args[start as usize..(start + len) as usize];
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
                        if !self.classes_admit(e, &tir.types, &subst) {
                            return;
                        }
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
            ExprKind::Global(g) if g.item.kind() == ItemKind::Value => self.global_use(e, g, t),
            ExprKind::Global(g) if g.item.kind() == ItemKind::Ctor => self.ctor_use(e, g, t),
            ExprKind::Global(g) if g.item.kind() == ItemKind::Alias => self.alias_ctor_use(e, g, t),
            ExprKind::Record(r) => {
                let pairs = hir.extra(r);
                let ok = match self.view(unalias(&self.t.types, t)) {
                    TypeView::Record { fields, ext: None, .. } => {
                        fields.len() * 2 == pairs.len()
                            && pairs.chunks(2).all(|p| match p {
                                [f, x] => field(fields, nuni_base::Symbol::from_raw(*f))
                                    .is_some_and(|y| self.eq(y, self.t.expr_type[ExprId(*x)])),
                                _ => false,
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
                    && hir.extra(fields).chunks(2).all(|p| match p {
                        [f, x] => self
                            .field_of(t, nuni_base::Symbol::from_raw(*f))
                            .is_some_and(|y| self.eq(y, self.t.expr_type[ExprId(*x)])),
                        _ => false,
                    });
                if !ok {
                    self.fail(format!("{e:?}: an update recorded as {}", self.show(t)));
                }
            }
            // A kernel value is unconstrained (`CTrue`): any type is consistent.
            ExprKind::Kernel(..) => {}
            ExprKind::Negate(x) => {
                let xt = self.t.expr_type[x];
                if !self.eq(t, xt) || !self.number_like(t) {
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
                for &x in hir.extra(r) {
                    let xt = self.t.expr_type[ExprId(x)];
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
                        let members = hir.extra(r);
                        xs.len() == members.len()
                            && xs
                                .iter()
                                .zip(members)
                                .all(|(&x, &m)| self.eq(x, self.t.expr_type[ExprId(m)]))
                    }
                    _ => false,
                };
                if !ok {
                    self.fail(format!("{e:?}: a tuple recorded as {}", self.show(t)));
                }
            }
            ExprKind::If { branches, otherwise } => {
                for pair in hir.extra(branches).chunks(2) {
                    let (c, b) =
                        (self.t.expr_type[ExprId(pair[0])], self.t.expr_type[ExprId(pair[1])]);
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
                for pair in hir.extra(branches).chunks(2) {
                    let (p, b) =
                        (self.t.pat_type[PatId(pair[0])], self.t.expr_type[ExprId(pair[1])]);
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
                for &a in hir.extra(args) {
                    let at = self.t.expr_type[ExprId(a)];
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

    /// A use of a value: its definition's scheme under the use's `inst` row.
    fn global_use(&mut self, e: ExprId, g: nuni_ir::GlobalRef, t: TypeId) {
        let home = g.module == self.t.hir.module;
        let (src, scheme, quants): (&TypeTable, _, &[TypeId]) = if home {
            // A definition, or (past them) a port or generated effect value.
            let i = g.item.index() as usize;
            let s = match self.t.def_scheme.get(DefIndex(i as u32)) {
                Some(&s) => s,
                None => match self.t.other_scheme.get(i - self.t.def_scheme.len()) {
                    Some(&s) => s,
                    None => return self.fail(format!("{e:?}: no value {i} in the module")),
                },
            };
            (&self.t.types, s, self.t.quantifiers(s))
        } else {
            let Some(iface) = self.deps.get(g.module.0 as usize) else {
                return self.fail(format!("{e:?}: no interface for {:?}", g.module));
            };
            let Some(v) = iface.values.get(g.item.index() as usize) else {
                return self.fail(format!("{e:?}: no value {} in {:?}", g.item.index(), g.module));
            };
            (&*iface.types, v.scheme, iface.quantifiers(v.scheme))
        };
        let ok = match self.inst.get(&e) {
            Some(&(start, len)) => {
                let args = &self.t.inst_args[start as usize..(start + len) as usize];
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
                if !self.classes_admit(e, src, &subst) {
                    return;
                }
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

    /// Whether every substituted argument is a type its quantifier's class admits (a
    /// `number` quantifier never stands for `String`); fails the use when one is not.
    fn classes_admit(&mut self, e: ExprId, src: &TypeTable, subst: &[(TypeId, TypeId)]) -> bool {
        for &(q, arg) in subst {
            if let TypeView::Var { class: Some(c), .. } = src.view(q)
                && !admits(&self.t.types, c, arg, 0)
            {
                let msg = format!("{e:?}: {} instantiates a {c:?} variable", self.show(arg));
                self.fail(msg);
                return false;
            }
        }
        true
    }

    /// Whether `t` is a `number` type: a variable of class `number`, `Int` or `Float`.
    fn number_like(&self, t: TypeId) -> bool {
        match self.view(t) {
            TypeView::Var { class: Some(nuni_ir::Class::Number), .. } | TypeView::Error => true,
            TypeView::App(c, []) => c == TyCon::INT || c == TyCon::FLOAT,
            _ => false,
        }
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
        let row: &[TypeId] = match self.inst.get(&e) {
            Some(&(start, len)) => &self.t.inst_args[start as usize..(start + len) as usize],
            None => &[],
        };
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
        let mut vars = Vec::new();
        let mut seen = HashSet::default();
        for &a in &ctor.args {
            variables(src, a, &mut seen, &mut vars);
        }
        let subst: Vec<(TypeId, TypeId)> = vars
            .iter()
            .filter_map(|&v| match src.view(v) {
                TypeView::Var { name: Some(n), .. } => {
                    union.params.iter().position(|&p| p == n).map(|i| (v, row[i]))
                }
                _ => None,
            })
            .collect();
        if !self.classes_admit(e, src, &subst) {
            return;
        }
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
        let con = TyCon {
            author: iface.canonical.author,
            project: iface.canonical.project,
            module: iface.canonical.module,
            name: union.name,
        };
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
            PatKind::Literal(lit) => {
                let want = match lit {
                    Literal::Int => Some(TyCon::INT),
                    Literal::Float => Some(TyCon::FLOAT),
                    Literal::String => Some(TyCon::STRING),
                    Literal::Char => Some(TyCon::CHAR),
                    Literal::Unit => None,
                };
                let ok = match (want, self.view(t)) {
                    (Some(c), TypeView::App(k, [])) => c == k,
                    (None, TypeView::Unit) => true,
                    _ => false,
                };
                (!ok).then(|| format!("is a {lit:?} literal"))
            }
            PatKind::Unit => {
                (!matches!(self.view(t), TypeView::Unit)).then(|| "is `()`".to_owned())
            }
            PatKind::Tuple(r) => {
                let ok = match self.view(t) {
                    TypeView::Tuple(xs) => {
                        xs.len() == r.len as usize
                            && xs.iter().zip(hir.extra(r)).all(|(&x, &q)| self.eq(x, pt(PatId(q))))
                    }
                    _ => false,
                };
                (!ok).then(|| "is a tuple of other parts".to_owned())
            }
            PatKind::List(r) => {
                let ok = match self.view(t) {
                    TypeView::App(c, [e]) if c == TyCon::LIST => {
                        hir.extra(r).iter().all(|&q| self.eq(*e, pt(PatId(q))))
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
                let ok = hir.extra(r).iter().all(|&l| {
                    let l = LocalId(l);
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
        let row: &[TypeId] = match self.inst.get(&e) {
            Some(&(start, len)) => &self.t.inst_args[start as usize..(start + len) as usize],
            None => &[],
        };
        if row.len() != alias.params.len() {
            let msg = format!(
                "{e:?}: {} instantiation arguments for {} alias parameters",
                row.len(),
                alias.params.len()
            );
            return self.fail(msg);
        }
        let src = &*iface.types;
        let body = unalias(src, alias.body);
        let mut vars = Vec::new();
        variables(src, body, &mut HashSet::default(), &mut vars);
        let subst: Vec<(TypeId, TypeId)> = vars
            .iter()
            .filter_map(|&v| match src.view(v) {
                TypeView::Var { name: Some(n), .. } => {
                    alias.params.iter().position(|&p| p == n).map(|i| (v, row[i]))
                }
                _ => None,
            })
            .collect();
        if !self.classes_admit(e, src, &subst) {
            return;
        }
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
    fn ctor_pattern(&mut self, g: nuni_ir::GlobalRef, args: Range, t: TypeId) -> Option<String> {
        let Some(iface) = self.deps.get(g.module.0 as usize) else {
            return Some(format!("has no interface for {:?}", g.module));
        };
        let Some(ctor) = iface.ctors.get(g.item.index() as usize) else {
            return Some(format!("names no constructor {}", g.item.index()));
        };
        let union = &iface.unions[ctor.union as usize];
        let con = TyCon {
            author: iface.canonical.author,
            project: iface.canonical.project,
            module: iface.canonical.module,
            name: union.name,
        };
        let row: Vec<TypeId> = match self.view(t) {
            TypeView::App(c, xs) if c == con && xs.len() == union.params.len() => xs.to_vec(),
            _ => return Some("is not its constructor's union".to_owned()),
        };
        let src = &*iface.types;
        let mut vars = Vec::new();
        let mut seen = HashSet::default();
        for &a in &ctor.args {
            variables(src, a, &mut seen, &mut vars);
        }
        let subst: Vec<(TypeId, TypeId)> = vars
            .iter()
            .filter_map(|&v| match src.view(v) {
                TypeView::Var { name: Some(n), .. } => {
                    union.params.iter().position(|&p| p == n).map(|i| (v, row[i]))
                }
                _ => None,
            })
            .collect();
        for &(q, arg) in &subst {
            if let TypeView::Var { class: Some(c), .. } = src.view(q)
                && !admits(&self.t.types, c, arg, 0)
            {
                return Some(format!("instantiates a {c:?} variable with {}", self.show(arg)));
            }
        }
        let tir = self.t;
        let pats = tir.hir.extra(args);
        if pats.len() != ctor.args.len() {
            return Some("has the wrong number of arguments".to_owned());
        }
        for (&a, &q) in ctor.args.iter().zip(pats) {
            if !self.scheme_eq(src, a, &subst, tir.pat_type[PatId(q)]) {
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

    /// Every `let`-bound local's quantifiers are exactly the variables of its type that no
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
            let quants = slice(&tir.quants, q);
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
        params: Range,
    ) -> Result<Option<TypeId>, (TypeId, TypeId)> {
        let tir = self.t;
        let mut cur = ty;
        for &p in tir.hir.extra(params) {
            let pt = tir.pat_type[PatId(p)];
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

/// Whether class `c` admits the type `t` (spec `types.class`): a variable admits it when its
/// own class is at least as specific.
fn admits(table: &TypeTable, c: Class, t: TypeId, depth: u32) -> bool {
    if depth > MAX_DEPTH {
        return true;
    }
    let comparable = |x: TypeId| admits(table, Class::Comparable, x, depth + 1);
    match table.view(unalias(table, t)) {
        TypeView::Error => true,
        TypeView::Var { class: Some(own), .. } => {
            own == c
                || matches!(
                    (own, c),
                    (Class::Number | Class::CompAppend, Class::Comparable)
                        | (Class::CompAppend, Class::Appendable)
                )
        }
        TypeView::App(k, []) if k == TyCon::INT || k == TyCon::FLOAT => {
            matches!(c, Class::Number | Class::Comparable)
        }
        TypeView::App(k, []) if k == TyCon::CHAR => c == Class::Comparable,
        TypeView::App(k, []) if k == TyCon::STRING => c != Class::Number,
        TypeView::App(k, [x]) if k == TyCon::LIST => match c {
            Class::Number => false,
            Class::Appendable => true,
            Class::Comparable | Class::CompAppend => comparable(*x),
        },
        TypeView::Tuple(xs) => c == Class::Comparable && xs.iter().all(|&x| comparable(x)),
        _ => false,
    }
}

/// A quantifier's argument in a substitution sorted by quantifier.
fn lookup(subst: &[(TypeId, TypeId)], q: TypeId) -> Option<TypeId> {
    subst.binary_search_by_key(&q, |&(x, _)| x).ok().map(|i| subst[i].1)
}

/// A field's type in a record's fields (sorted by symbol).
fn field(fields: &[(nuni_base::Symbol, TypeId)], f: nuni_base::Symbol) -> Option<TypeId> {
    fields.binary_search_by_key(&f, |&(g, _)| g).ok().map(|i| fields[i].1)
}

fn slice(pool: &[TypeId], r: Range) -> &[TypeId] {
    &pool[r.start as usize..(r.start + r.len) as usize]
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
        let mut set = |e: u32, u: Up| up[e as usize] = Some(u);
        let mut let_of = HashMap::default();
        let mut branch_pat = HashMap::default();
        for (e, k) in hir.exprs.iter_enumerated() {
            let p = Up::Expr(e);
            match *k {
                ExprKind::Lambda { body, .. } => set(body.0, p),
                ExprKind::Call { func, args } => {
                    set(func.0, p);
                    for &a in hir.extra(args) {
                        set(a, p);
                    }
                }
                ExprKind::Negate(x) | ExprKind::Access { record: x, .. } => set(x.0, p),
                ExprKind::List(r) | ExprKind::Tuple(r) => {
                    for &x in hir.extra(r) {
                        set(x, p);
                    }
                }
                ExprKind::If { branches, otherwise } => {
                    for &x in hir.extra(branches) {
                        set(x, p);
                    }
                    set(otherwise.0, p);
                }
                ExprKind::Case { scrutinee, branches } => {
                    set(scrutinee.0, p);
                    for pair in hir.extra(branches).chunks(2) {
                        if let [q, b] = pair {
                            set(*b, p);
                            branch_pat.insert(ExprId(*b), PatId(*q));
                        }
                    }
                }
                ExprKind::Let { defs, body } => {
                    set(body.0, p);
                    let ids: Vec<LetDefId> = hir.extra(defs).iter().map(|&d| LetDefId(d)).collect();
                    let mut start = 0;
                    for i in 0..ids.len() {
                        set(hir.let_defs[ids[i]].body.0, Up::LetDef(ids[i]));
                        if hir.let_defs[ids[i]].group_end || i + 1 == ids.len() {
                            for &d in &ids[start..=i] {
                                let_of.insert(d, (e, ids[start..=i].to_vec()));
                            }
                            start = i + 1;
                        }
                    }
                }
                ExprKind::Update { record, fields } => {
                    set(record.0, p);
                    for pair in hir.extra(fields).chunks(2) {
                        if let [_, x] = pair {
                            set(*x, p);
                        }
                    }
                }
                ExprKind::Record(fields) => {
                    for pair in hir.extra(fields).chunks(2) {
                        if let [_, x] = pair {
                            set(*x, p);
                        }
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
            set(def.body.0, Up::Def(d));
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
        let Some((start, _)) = self.let_of.get(&d) else { return env };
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
                    // The same within a `let` group (Elm checks annotated bodies last).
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
                    child = *e;
                }
                Some(Up::Expr(p)) => {
                    match hir.exprs[p] {
                        ExprKind::Lambda { params, body } if body == child => {
                            for &q in hir.extra(params) {
                                add(tir.pat_type[PatId(q)], &mut env);
                            }
                        }
                        ExprKind::Case { .. } => {
                            if let Some(&q) = self.branch_pat.get(&child) {
                                add(tir.pat_type[q], &mut env);
                            }
                        }
                        ExprKind::Let { defs, body } if body == child => {
                            for &x in hir.extra(defs) {
                                let def = hir.let_defs[LetDefId(x)];
                                let mut ls: Vec<LocalId> = def.local.into_iter().collect();
                                if let Some(q) = def.pattern {
                                    pattern_locals(hir, q, &mut ls);
                                }
                                for l in ls {
                                    let quants = slice(&tir.quants, tir.local_quant[l]);
                                    let mut vs = Vec::new();
                                    variables(
                                        &tir.types,
                                        tir.local_type[l],
                                        &mut HashSet::default(),
                                        &mut vs,
                                    );
                                    env.extend(vs.into_iter().filter(|v| !quants.contains(v)));
                                }
                            }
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
    match hir.pats[p] {
        PatKind::Var(l) => out.push(l),
        PatKind::Alias(inner, l) => {
            pattern_locals(hir, inner, out);
            out.push(l);
        }
        PatKind::Tuple(r) | PatKind::List(r) => {
            for &x in hir.extra(r) {
                pattern_locals(hir, PatId(x), out);
            }
        }
        PatKind::Ctor { args, .. } => {
            for &x in hir.extra(args) {
                pattern_locals(hir, PatId(x), out);
            }
        }
        PatKind::Cons(h, t) => {
            pattern_locals(hir, h, out);
            pattern_locals(hir, t, out);
        }
        PatKind::Record(r) => out.extend(hir.extra(r).iter().map(|&l| LocalId(l))),
        PatKind::Anything | PatKind::Literal(_) | PatKind::Unit | PatKind::Error => {}
    }
}

/// Follows aliases to the type they stand for.
fn unalias(table: &TypeTable, mut t: TypeId) -> TypeId {
    while let TypeView::Alias { actual, .. } = table.view(t) {
        t = actual;
    }
    t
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
            TypeView::Fn(a, b) => stack.extend([a, b]),
            TypeView::Record { fields, ext, .. } => {
                stack.extend(fields.iter().map(|&(_, t)| t));
                stack.extend(ext);
            }
            TypeView::Unit | TypeView::Error => {}
        }
    }
}
