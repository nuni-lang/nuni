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
//! are DAGs) and bounded in depth. Milestone 4 grows the rules with the language: forms not
//! yet covered by inference carry the poison type and are not checked.

use std::sync::Arc;

use nuni_base::IndexVec;
use nuni_base::hash::{FxHashMap as HashMap, FxHashSet as HashSet};
use nuni_ir::{
    Class, DefIndex, ExprId, ExprKind, Interface, ItemKind, Literal, PatId, PatKind, TyCon, TypeId,
    TypeTable, TypeView, TypedIr,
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
        self.scheme_in(src, s, subst, m, &mut HashSet::default(), 0)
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
        let go = |x: TypeId, y: TypeId, seen: &mut HashSet<(TypeId, TypeId)>| {
            self.scheme_in(src, x, subst, y, seen, depth + 1)
        };
        match (src.view(s), tt.view(m)) {
            (TypeView::Error, _) | (_, TypeView::Error) => true,
            (TypeView::Var { .. }, _) => match subst.iter().find(|&&(q, _)| q == s) {
                Some(&(_, arg)) => self.eq(arg, m),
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
                // Generalized locals (non-empty `local_quant`) arrive with `let` (M4 CP3).
                let b = self.t.local_type[l];
                if !self.eq(t, b) {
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
                let mut cur = t;
                for &p in hir.extra(params) {
                    let pt = self.t.pat_type[PatId(p)];
                    match self.view(cur) {
                        TypeView::Error => return,
                        TypeView::Fn(a, r) if self.eq(a, pt) => cur = r,
                        _ => {
                            let msg = format!(
                                "{e:?}: lambda type {} does not take parameter {}",
                                self.show(cur),
                                self.show(pt)
                            );
                            return self.fail(msg);
                        }
                    }
                }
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
            // Not covered by inference yet, so recorded as the poison type and returned above: a
            // real type here means inference grew a form recheck does not check.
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
            let s = self.t.def_scheme[DefIndex(g.item.index())];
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
        if let PatKind::Var(l) = self.t.hir.pats[p] {
            let b = self.t.local_type[l];
            if !self.eq(t, b) {
                let msg = format!(
                    "{p:?}: pattern {} binds local {l:?} at {}",
                    self.show(t),
                    self.show(b)
                );
                self.fail(msg);
            }
        }
    }

    fn definition(&mut self, d: DefIndex) {
        let def = self.t.hir.defs[d];
        let scheme = self.t.def_scheme[d];
        if matches!(self.view(scheme.ty), TypeView::Error) {
            return;
        }
        // The body: parameters' types folded into arrows around the body's type.
        let mut cur = scheme.ty;
        for &p in self.t.hir.extra(def.params) {
            let pt = self.t.pat_type[PatId(p)];
            match self.view(cur) {
                TypeView::Error => break,
                TypeView::Fn(a, r) if self.eq(a, pt) => cur = r,
                _ => {
                    let msg = format!(
                        "{d:?}: scheme {} does not take parameter {}",
                        self.show(cur),
                        self.show(pt)
                    );
                    return self.fail(msg);
                }
            }
        }
        let bt = self.t.expr_type[def.body];
        if !self.eq(cur, bt) {
            let msg = format!("{d:?}: scheme result {} but body {}", self.show(cur), self.show(bt));
            self.fail(msg);
        }
        // Quantifiers: exactly the scheme type's variables, each once.
        let mut vars = Vec::new();
        variables(&self.t.types, scheme.ty, &mut HashSet::default(), &mut vars);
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

/// Follows aliases to the type they stand for.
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
