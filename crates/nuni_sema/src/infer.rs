//! Type inference: Hindley–Milner with level-based generalization.
//!
//! The algorithm infers directly over the HIR, with no constraint tree (architecture D6).
//! Generalization uses levels (Rémy 1992; Kiselyov, "How OCaml type checker works"): each
//! type variable records the let-level at which it was created, binding a variable lowers the
//! levels in the bound structure to its own, and at the end of a definition group only
//! variables above the outer level are generalized. Elm achieves the same with ranks and pools
//! (`compiler/src/Type/Solve.hs`).
//!
//! Type variables live in a union-find over flat arrays (`parent`, `level`, `content`), with
//! path halving. Constrained variables follow Elm's classes, joined as in
//! `compiler/src/Type/Unify.hs`: `number` admits `Int` and `Float`; `comparable` numbers,
//! `Char` and `String`; `appendable` `String`; `compappend` `String`. Two classes unify to the
//! more specific one where one exists (`number ⊓ comparable = number`,
//! `comparable ⊓ appendable = compappend`), and fail otherwise.
//!
//! Top-level groups are inferred in dependency order. Inside a group, unannotated definitions
//! are monomorphic; an annotated definition's scheme comes from its annotation before its body
//! is checked, which permits polymorphic recursion as in Elm. Annotation variables are rigid.
//!
//! The occurs check runs when a variable is bound, so no cyclic type is ever built; a failure
//! is INFINITE TYPE. Erroneous parts get the poison type `Error`, which unifies with anything
//! silently (I6). Type terms deeper than [`MAX_TYPE_DEPTH`] and work beyond the budget give
//! `Limit` diagnostics (I5).

use nuni_base::hash::FxHashMap as HashMap;

use nuni_base::{DiagCode, Diagnostic, FileId, IndexVec, Interner, Phase, Span, Symbol, codes};
use nuni_ir::{
    AnnId, AnnKind, Class, DefIndex, ExprId, ExprKind, Hir, ItemKind, Literal, LocalId, PatId,
    PatKind, Scheme, TyCon, TypeId, TypeNode, TypeTable, TypedIr,
};

/// The deepest type term inference builds (architecture I5).
pub const MAX_TYPE_DEPTH: u32 = 10_000;

const GENERIC: u32 = u32::MAX;

/// "No variable" in flat per-variable arrays.
const NONE: u32 = u32::MAX;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Content {
    Flex(Option<Class>),
    Rigid(Symbol, Option<Class>),
    Fn(u32, u32),
    Con(TyCon),
    Unit,
    Error,
}

/// Why unification failed.
enum Fail {
    Mismatch,
    Infinite,
    TooDeep,
}

struct Infer<'a> {
    hir: &'a Hir,
    /// The canonical name of a type head.
    tycon: &'a dyn Fn(&Hir, nuni_ir::GlobalRef) -> TyCon,
    file: FileId,
    interner: &'a Interner,
    parent: Vec<u32>,
    level: Vec<u32>,
    content: Vec<Content>,
    /// Visit marks for type walks: a variable is visited in the current walk when its mark
    /// equals `epoch`. Walks are linear in the distinct nodes of a shared type (a DAG), never
    /// in its tree expansion.
    mark: Vec<u32>,
    epoch: u32,
    cur_level: u32,
    /// The type variable of each expression, pattern and local.
    expr_var: IndexVec<ExprId, u32>,
    pat_var: IndexVec<PatId, u32>,
    /// The type variable of each local, or [`NONE`] before its binder is inferred.
    local_var: IndexVec<LocalId, u32>,
    /// Instantiation scratch, indexed by type variable: `copy[v]` is valid in the current
    /// instantiation when `copy_mark[v] == copy_epoch` (flat arrays, no per-use map).
    copy: Vec<u32>,
    copy_mark: Vec<u32>,
    copy_epoch: u32,
    /// Per definition: its type variable (monomorphic inside its group, generalized after).
    def_var: IndexVec<DefIndex, u32>,
    def_done: IndexVec<DefIndex, bool>,
    /// `(expr, fresh vars of the instantiation)`, in visit order.
    inst: Vec<(ExprId, Vec<u32>)>,
    /// Each annotated definition's skolems, paired with the annotation variables they copy:
    /// frozen to the same type, so a body's type compares with its scheme's (recheck).
    skolems: Vec<(u32, u32)>,
    diags: Vec<Diagnostic>,
    work: u64,
    budget: u64,
    limited: bool,
}

impl<'a> Infer<'a> {
    fn fresh(&mut self, c: Content) -> u32 {
        let v = self.parent.len() as u32;
        self.parent.push(v);
        self.level.push(self.cur_level);
        self.content.push(c);
        self.mark.push(0);
        self.copy.push(NONE);
        self.copy_mark.push(0);
        v
    }

    /// Starts an instantiation: no variable has a copy yet.
    fn new_instance(&mut self) {
        self.copy_epoch += 1;
    }

    fn set_copy(&mut self, r: u32, c: u32) {
        self.copy[r as usize] = c;
        self.copy_mark[r as usize] = self.copy_epoch;
    }

    fn copy_of(&self, r: u32) -> Option<u32> {
        (self.copy_mark[r as usize] == self.copy_epoch).then(|| self.copy[r as usize])
    }

    /// Starts a new walk: every variable becomes unvisited.
    fn new_walk(&mut self) {
        self.epoch += 1;
    }

    /// Marks `r` visited in the current walk; returns whether it already was.
    fn visited(&mut self, r: u32) -> bool {
        let seen = self.mark[r as usize] == self.epoch;
        self.mark[r as usize] = self.epoch;
        seen
    }

    fn find(&mut self, mut v: u32) -> u32 {
        while self.parent[v as usize] != v {
            let gp = self.parent[self.parent[v as usize] as usize];
            self.parent[v as usize] = gp;
            v = gp;
        }
        v
    }

    fn span(&self, (s, e): (u32, u32)) -> Span {
        Span::new(self.file, s, e)
    }

    fn report(&mut self, code: DiagCode, at: (u32, u32), msg: &str) {
        let span = self.span(at);
        self.diags.push(Diagnostic::error(Phase::Types, code, span, msg));
    }

    fn limit(&mut self, code: DiagCode, at: (u32, u32), msg: &str) {
        if !self.limited {
            self.limited = true;
            let span = self.span(at);
            self.diags.push(Diagnostic::limit(Phase::Types, code, span, msg));
        }
    }

    /// Checks that `v` does not occur in the structure of `root`, and lowers the levels of
    /// the variables there to `lvl` (Rémy's level adjustment). Depth-bounded.
    fn occurs_adjust(&mut self, v: u32, t: u32, lvl: u32, depth: u32) -> Result<(), Fail> {
        self.work += 1;
        if depth >= MAX_TYPE_DEPTH {
            return Err(Fail::TooDeep);
        }
        let r = self.find(t);
        if r == v {
            return Err(Fail::Infinite);
        }
        if self.visited(r) {
            return Ok(());
        }
        if self.level[r as usize] != GENERIC && self.level[r as usize] > lvl {
            self.level[r as usize] = lvl;
        }
        if let Content::Fn(a, b) = self.content[r as usize] {
            self.occurs_adjust(v, a, lvl, depth + 1)?;
            self.occurs_adjust(v, b, lvl, depth + 1)?;
        }
        Ok(())
    }

    fn class_admits(class: Option<Class>, con: TyCon) -> bool {
        match class {
            None => true,
            Some(Class::Number) => con == TyCon::INT || con == TyCon::FLOAT,
            Some(Class::Comparable) => {
                [TyCon::INT, TyCon::FLOAT, TyCon::CHAR, TyCon::STRING].contains(&con)
            }
            Some(Class::Appendable | Class::CompAppend) => con == TyCon::STRING,
        }
    }

    /// The meet of two classes, or `Err` when no type satisfies both.
    fn meet(a: Option<Class>, b: Option<Class>) -> Result<Option<Class>, ()> {
        use Class::*;
        Ok(match (a, b) {
            (None, x) | (x, None) => x,
            (Some(x), Some(y)) if x == y => Some(x),
            (Some(Number), Some(Comparable)) | (Some(Comparable), Some(Number)) => Some(Number),
            (Some(Comparable), Some(Appendable)) | (Some(Appendable), Some(Comparable)) => {
                Some(CompAppend)
            }
            (Some(CompAppend), Some(Comparable | Appendable))
            | (Some(Comparable | Appendable), Some(CompAppend)) => Some(CompAppend),
            _ => return Err(()),
        })
    }

    /// Whether a rigid variable of class `rigid` satisfies the flexible class `flex`.
    fn rigid_satisfies(rigid: Option<Class>, flex: Option<Class>) -> bool {
        use Class::*;
        match (flex, rigid) {
            (None, _) => true,
            (Some(f), Some(r)) if f == r => true,
            (Some(Comparable), Some(Number | CompAppend)) => true,
            (Some(Appendable), Some(CompAppend)) => true,
            _ => false,
        }
    }

    fn bind(&mut self, v: u32, to: u32) -> Result<(), Fail> {
        let lvl = self.level[v as usize];
        self.new_walk();
        self.occurs_adjust(v, to, lvl, 0)?;
        self.parent[v as usize] = to;
        Ok(())
    }

    fn unify(&mut self, a: u32, b: u32, depth: u32) -> Result<(), Fail> {
        self.work += 1;
        if depth >= MAX_TYPE_DEPTH {
            return Err(Fail::TooDeep);
        }
        let (a, b) = (self.find(a), self.find(b));
        if a == b {
            return Ok(());
        }
        let (ca, cb) = (self.content[a as usize], self.content[b as usize]);
        use Content::*;
        match (ca, cb) {
            (Error, _) | (_, Error) => {
                self.content[a as usize] = Error;
                self.content[b as usize] = Error;
                self.parent[b as usize] = a;
                Ok(())
            }
            (Flex(x), Flex(y)) => {
                let class = Self::meet(x, y).map_err(|()| Fail::Mismatch)?;
                let lvl = self.level[a as usize].min(self.level[b as usize]);
                self.parent[a as usize] = b;
                self.level[b as usize] = lvl;
                self.content[b as usize] = Flex(class);
                Ok(())
            }
            (Flex(x), Rigid(_, r)) => {
                if Self::rigid_satisfies(r, x) {
                    self.bind(a, b)
                } else {
                    Err(Fail::Mismatch)
                }
            }
            (Rigid(_, r), Flex(x)) => {
                if Self::rigid_satisfies(r, x) {
                    self.bind(b, a)
                } else {
                    Err(Fail::Mismatch)
                }
            }
            (Flex(x), Con(c)) => {
                if Self::class_admits(x, c) {
                    self.bind(a, b)
                } else {
                    Err(Fail::Mismatch)
                }
            }
            (Con(c), Flex(x)) => {
                if Self::class_admits(x, c) {
                    self.bind(b, a)
                } else {
                    Err(Fail::Mismatch)
                }
            }
            (Flex(None), _) => self.bind(a, b),
            (_, Flex(None)) => self.bind(b, a),
            (Flex(Some(_)), _) | (_, Flex(Some(_))) => Err(Fail::Mismatch),
            (Fn(a1, a2), Fn(b1, b2)) => {
                self.parent[a as usize] = b;
                self.unify(a1, b1, depth + 1)?;
                self.unify(a2, b2, depth + 1)
            }
            (Con(x), Con(y)) if x == y => {
                self.parent[a as usize] = b;
                Ok(())
            }
            (Unit, Unit) => {
                self.parent[a as usize] = b;
                Ok(())
            }
            _ => Err(Fail::Mismatch),
        }
    }

    /// Unifies and reports a failure at `at`; the parts become `Error` so it is reported once.
    fn expect(&mut self, actual: u32, expected: u32, at: (u32, u32)) {
        if self.work > self.budget {
            self.limit(codes::WORK_LIMIT, at, "type inference exceeded its work budget");
            return;
        }
        let Err(fail) = self.unify(actual, expected, 0) else { return };
        match fail {
            Fail::Mismatch => self.report(
                codes::TYPE_MISMATCH,
                at,
                "this expression has a type that does not match what is expected here",
            ),
            Fail::Infinite => {
                self.report(codes::INFINITE_TYPE, at, "this would need an infinite type")
            }
            Fail::TooDeep => self.limit(
                codes::TYPE_DEPTH_LIMIT,
                at,
                "this type is nested more than 10,000 levels deep",
            ),
        }
        // Both sides become the poison type, so the failure is reported once.
        self.poison(actual);
        self.poison(expected);
    }

    fn poison(&mut self, v: u32) {
        let r = self.find(v);
        self.content[r as usize] = Content::Error;
    }

    // ---- annotations, generalization, instantiation ----

    fn annotation_type(&mut self, ann: AnnId, rigids: &mut HashMap<Symbol, u32>) -> u32 {
        match self.hir.anns[ann] {
            AnnKind::Var(name) => {
                if let Some(&v) = rigids.get(&name) {
                    return v;
                }
                let class = Class::of_name(self.interner.resolve(name));
                let v = self.fresh(Content::Rigid(name, class));
                rigids.insert(name, v);
                v
            }
            // A nullary union; canonicalization marks every other application unsupported.
            AnnKind::App { head, args } if args.len == 0 => {
                let c = (self.tycon)(self.hir, self.hir.heads[head as usize]);
                self.fresh(Content::Con(c))
            }
            AnnKind::Arrow(a, b) => {
                let a = self.annotation_type(a, rigids);
                let b = self.annotation_type(b, rigids);
                self.fresh(Content::Fn(a, b))
            }
            AnnKind::Unit => self.fresh(Content::Unit),
            // Beyond the M1 subset: the poison type until M4 (the definition gets a Types
            // `UNSUPPORTED` from canonicalization, M3-D5).
            AnnKind::App { .. } | AnnKind::Tuple(_) | AnnKind::Record { .. } | AnnKind::Error => {
                self.fresh(Content::Error)
            }
        }
    }

    /// Marks every variable above `outer` in the structure of `v` generic.
    fn generalize(&mut self, v: u32, outer: u32, depth: u32) {
        if depth >= MAX_TYPE_DEPTH {
            return;
        }
        let r = self.find(v);
        if self.visited(r) {
            return;
        }
        let lvl = self.level[r as usize];
        if lvl != GENERIC && lvl > outer {
            self.level[r as usize] = GENERIC;
        }
        if let Content::Fn(a, b) = self.content[r as usize] {
            self.generalize(a, outer, depth + 1);
            self.generalize(b, outer, depth + 1);
        }
    }

    /// The generic variables of `v`'s structure, in preorder of first occurrence.
    fn generic_vars(&mut self, v: u32, out: &mut Vec<u32>, depth: u32) {
        self.work += 1;
        if depth >= MAX_TYPE_DEPTH {
            return;
        }
        let r = self.find(v);
        if self.visited(r) {
            return;
        }
        match self.content[r as usize] {
            Content::Flex(_) | Content::Rigid(..) => {
                if self.level[r as usize] == GENERIC {
                    out.push(r);
                }
            }
            Content::Fn(a, b) => {
                self.generic_vars(a, out, depth + 1);
                self.generic_vars(b, out, depth + 1);
            }
            _ => {}
        }
    }

    /// Copies `v` with its generic variables replaced by their copies in the current
    /// instantiation (see [`Infer::new_instance`]). Every copied node is recorded as a copy
    /// too, so a shared subterm is copied once and sharing is preserved.
    fn instantiate(&mut self, v: u32, depth: u32) -> u32 {
        if depth >= MAX_TYPE_DEPTH {
            return self.fresh(Content::Error);
        }
        let r = self.find(v);
        if let Some(fresh) = self.copy_of(r) {
            return fresh;
        }
        // Non-generic structure is shared, not copied.
        if self.level[r as usize] != GENERIC {
            return r;
        }
        self.work += 1;
        let copy = match self.content[r as usize] {
            Content::Fn(a, b) => {
                let a = self.instantiate(a, depth + 1);
                let b = self.instantiate(b, depth + 1);
                self.fresh(Content::Fn(a, b))
            }
            other => self.fresh(other),
        };
        self.set_copy(r, copy);
        copy
    }

    // ---- expressions ----

    fn expr(&mut self, e: ExprId) -> u32 {
        let at = self.hir.expr_span[e];
        let v = match self.hir.exprs[e] {
            ExprKind::Literal(Literal::Int) => self.fresh(Content::Flex(Some(Class::Number))),
            ExprKind::Literal(Literal::Float) => self.fresh(Content::Con(TyCon::FLOAT)),
            ExprKind::Literal(Literal::String) => self.fresh(Content::Con(TyCon::STRING)),
            ExprKind::Literal(Literal::Char) => self.fresh(Content::Con(TyCon::CHAR)),
            ExprKind::Literal(Literal::Unit) => self.fresh(Content::Unit),
            ExprKind::Local(l) => match self.local_var[l] {
                NONE => self.fresh(Content::Error),
                v => v,
            },
            ExprKind::Global(g) => {
                debug_assert_eq!(g.item.kind(), ItemKind::Value);
                let def = DefIndex(g.item.index());
                let dv = self.def_var[def];
                if self.work > self.budget {
                    self.limit(codes::WORK_LIMIT, at, "type inference exceeded its work budget");
                    self.fresh(Content::Error)
                } else if self.def_done[def] {
                    let mut vars = Vec::new();
                    self.new_walk();
                    self.generic_vars(dv, &mut vars, 0);
                    let fresh: Vec<u32> = vars
                        .iter()
                        .map(|&g| {
                            let c = match self.content[g as usize] {
                                Content::Rigid(_, class) | Content::Flex(class) => {
                                    Content::Flex(class)
                                }
                                other => other,
                            };
                            self.fresh(c)
                        })
                        .collect();
                    self.new_instance();
                    for (&g, &f) in vars.iter().zip(&fresh) {
                        self.set_copy(g, f);
                    }
                    // A use of a definition with no quantifiers has no row (the contract).
                    if !fresh.is_empty() {
                        self.inst.push((e, fresh));
                    }
                    self.instantiate(dv, 0)
                } else {
                    dv
                }
            }
            ExprKind::Lambda { params, body } => self.function_type(params, body),
            ExprKind::Call { func, args } => {
                let mut f = self.expr(func);
                // The HIR is borrowed for `'a`, independently of `self`: no copy is needed.
                let hir = self.hir;
                for &a in hir.extra(args) {
                    let av = self.expr(ExprId(a));
                    let r = self.fresh(Content::Flex(None));
                    let want = self.fresh(Content::Fn(av, r));
                    let at_arg = (self.hir.expr_span[func].0, self.hir.expr_span[ExprId(a)].1);
                    self.expect(f, want, at_arg);
                    f = r;
                }
                f
            }
            // Beyond the M1 subset (M3-D5): the poison type until M4.
            ExprKind::Kernel(..)
            | ExprKind::Negate(_)
            | ExprKind::List(_)
            | ExprKind::If { .. }
            | ExprKind::Let { .. }
            | ExprKind::Case { .. }
            | ExprKind::Accessor(_)
            | ExprKind::Access { .. }
            | ExprKind::Update { .. }
            | ExprKind::Record(_)
            | ExprKind::Tuple(_)
            | ExprKind::Error => self.fresh(Content::Error),
        };
        self.expr_var[e] = v;
        v
    }

    fn pattern(&mut self, p: PatId) -> u32 {
        let v = match self.hir.pats[p] {
            PatKind::Var(l) => {
                let v = self.fresh(Content::Flex(None));
                self.local_var[l] = v;
                v
            }
            PatKind::Anything => self.fresh(Content::Flex(None)),
            // Beyond the M1 subset (M3-D5): the poison type until M4.
            PatKind::Literal(_)
            | PatKind::Ctor { .. }
            | PatKind::Record(_)
            | PatKind::Tuple(_)
            | PatKind::List(_)
            | PatKind::Cons(..)
            | PatKind::Alias(..)
            | PatKind::Unit
            | PatKind::Error => self.fresh(Content::Error),
        };
        self.pat_var[p] = v;
        v
    }

    /// The type of `\params -> body`: the parameters' types, then the body's, folded into
    /// arrows from the right.
    fn function_type(&mut self, params: nuni_ir::Range, body: ExprId) -> u32 {
        let ps: Vec<PatId> = self.hir.extra(params).iter().map(|&p| PatId(p)).collect();
        let pvs: Vec<u32> = ps.iter().map(|&p| self.pattern(p)).collect();
        let mut t = self.expr(body);
        for &pv in pvs.iter().rev() {
            t = self.fresh(Content::Fn(pv, t));
        }
        t
    }

    fn def_body(&mut self, d: DefIndex) -> u32 {
        let def = self.hir.defs[d];
        self.function_type(def.params, def.body)
    }

    fn group(&mut self, group: &[DefIndex]) {
        let outer = self.cur_level;
        self.cur_level = outer + 1;
        // Annotated members: their schemes come from the annotations, generalized first.
        let mut rigid_of: HashMap<DefIndex, u32> = HashMap::default();
        let unsupported = |inf: &Self, d: DefIndex| inf.hir.defs[d].unsupported.is_some();
        for &d in group {
            if let Some(at) = self.hir.defs[d].unsupported {
                // Beyond milestone 1's inference (plan M3-D5): the poison type, one diagnostic.
                self.def_var[d] = self.fresh(Content::Error);
                self.def_done[d] = true;
                let span = Span::new(self.file, at.0, at.1);
                self.diags.push(Diagnostic::error(
                    Phase::Types,
                    codes::UNSUPPORTED,
                    span,
                    "this uses something the type checker does not cover yet".to_owned(),
                ));
            } else if let Some(ann) = self.hir.defs[d].annotation {
                let mut rigids = HashMap::default();
                let t = self.annotation_type(ann, &mut rigids);
                rigid_of.insert(d, t);
            } else {
                self.def_var[d] = self.fresh(Content::Flex(None));
            }
        }
        // Annotated definitions are usable polymorphically while the group is checked.
        for (&d, &t) in &rigid_of {
            self.new_walk();
            self.generalize(t, outer, 0);
            self.def_var[d] = t;
            self.def_done[d] = true;
        }
        for &d in group {
            if unsupported(self, d) {
                continue;
            }
            let body = self.def_body(d);
            let at = self.hir.defs[d].name_span;
            match rigid_of.get(&d) {
                Some(&ann) => {
                    // Check the body against a rigid (non-generic) copy of the annotation.
                    let mut vars = Vec::new();
                    self.new_walk();
                    self.generic_vars(ann, &mut vars, 0);
                    let skolems: Vec<u32> =
                        vars.iter().map(|&g| self.fresh(self.content[g as usize])).collect();
                    self.new_instance();
                    for (&g, &s) in vars.iter().zip(&skolems) {
                        self.set_copy(g, s);
                        self.skolems.push((s, g));
                    }
                    let expected = self.instantiate(ann, 0);
                    self.expect(body, expected, at);
                }
                None => {
                    let dv = self.def_var[d];
                    self.expect(body, dv, at);
                }
            }
        }
        self.cur_level = outer;
        for &d in group {
            if !rigid_of.contains_key(&d) && !unsupported(self, d) {
                let dv = self.def_var[d];
                self.new_walk();
                self.generalize(dv, outer, 0);
                self.def_done[d] = true;
            }
        }
    }

    // ---- freezing into the type table ----

    fn freeze(
        &mut self,
        v: u32,
        table: &mut TypeTable,
        memo: &mut [Option<TypeId>],
        depth: u32,
    ) -> TypeId {
        let r = self.find(v);
        if let Some(t) = memo[r as usize] {
            return t;
        }
        let node = if depth >= MAX_TYPE_DEPTH {
            TypeNode::Error
        } else {
            match self.content[r as usize] {
                Content::Flex(class) => TypeNode::Var { id: r, class, name: None },
                Content::Rigid(name, class) => TypeNode::Var { id: r, class, name: Some(name) },
                Content::Fn(a, b) => {
                    let a = self.freeze(a, table, memo, depth + 1);
                    let b = self.freeze(b, table, memo, depth + 1);
                    TypeNode::Fn(a, b)
                }
                Content::Con(c) => TypeNode::App(c, Vec::new()),
                Content::Unit => TypeNode::Unit,
                Content::Error => TypeNode::Error,
            }
        };
        // Variables are unique by identity and frozen once each (the memo): no hashing.
        let t = match node {
            TypeNode::Var { id, class, name } => table.push_var(id, class, name),
            other => table.intern(other),
        };
        memo[r as usize] = Some(t);
        t
    }
}

/// Infers the types of a canonicalized module.
pub fn infer(
    hir: Hir,
    file: FileId,
    interner: &Interner,
    tycon: &dyn Fn(&Hir, nuni_ir::GlobalRef) -> TyCon,
) -> (TypedIr, Vec<Diagnostic>) {
    let n_exprs = hir.exprs.len();
    let mut inf = Infer {
        hir: &hir,
        tycon,
        file,
        interner,
        parent: Vec::new(),
        level: Vec::new(),
        content: Vec::new(),
        mark: Vec::new(),
        epoch: 0,
        cur_level: 0,
        expr_var: IndexVec::from_iter(std::iter::repeat_n(0, n_exprs)),
        pat_var: IndexVec::from_iter(std::iter::repeat_n(0, hir.pats.len())),
        local_var: IndexVec::from_iter(std::iter::repeat_n(NONE, hir.locals.len())),
        copy: Vec::new(),
        copy_mark: Vec::new(),
        copy_epoch: 0,
        def_var: IndexVec::from_iter(std::iter::repeat_n(0, hir.defs.len())),
        def_done: IndexVec::from_iter(std::iter::repeat_n(false, hir.defs.len())),
        inst: Vec::new(),
        skolems: Vec::new(),
        diags: Vec::new(),
        work: 0,
        // I5: work (unification steps, occurs checks, type walks and instantiation copies) is
        // bounded by a constant times the module's size.
        budget: 64 * (n_exprs as u64 + hir.anns.len() as u64 + hir.pats.len() as u64) + 100_000,
        limited: false,
    };
    // Placeholder variable 0 so unvisited entries have a valid target.
    let placeholder = inf.fresh(Content::Error);
    debug_assert_eq!(placeholder, 0);
    for group in hir.sccs() {
        inf.group(group);
    }

    let mut table = TypeTable::default();
    // Freezing creates no variables, so the memo is sized once, indexed by variable.
    let mut memo = vec![None; inf.parent.len()];
    // A skolem still standing for itself freezes to its annotation variable's type, so an
    // annotated body's type is its scheme's type (a skolem bound to `Error` stays poison).
    for (s, g) in std::mem::take(&mut inf.skolems) {
        if inf.find(s) == s && matches!(inf.content[s as usize], Content::Rigid(..)) {
            let t = inf.freeze(g, &mut table, &mut memo, 0);
            memo[s as usize] = Some(t);
        }
    }
    let expr_type = (0..n_exprs)
        .map(|i| {
            let v = inf.expr_var[ExprId(i as u32)];
            inf.freeze(v, &mut table, &mut memo, 0)
        })
        .collect();
    let pat_type = (0..hir.pats.len())
        .map(|i| {
            let v = inf.pat_var[PatId(i as u32)];
            inf.freeze(v, &mut table, &mut memo, 0)
        })
        .collect();
    let mut quants = Vec::new();
    let mut vars = Vec::new();
    let def_scheme = (0..hir.defs.len())
        .map(|i| {
            let dv = inf.def_var[DefIndex(i as u32)];
            vars.clear();
            inf.new_walk();
            inf.generic_vars(dv, &mut vars, 0);
            let ty = inf.freeze(dv, &mut table, &mut memo, 0);
            let start = quants.len() as u32;
            for &g in &vars {
                quants.push(inf.freeze(g, &mut table, &mut memo, 0));
            }
            Scheme { quant: nuni_ir::Range { start, len: quants.len() as u32 - start }, ty }
        })
        .collect();
    let error = table.intern(TypeNode::Error);
    let local_type = (0..hir.locals.len())
        .map(|i| match inf.local_var[LocalId(i as u32)] {
            NONE => error,
            v => inf.freeze(v, &mut table, &mut memo, 0),
        })
        .collect();
    // No `let` generalization yet (M4 CP3): every local is monomorphic.
    let local_quant =
        IndexVec::from_iter(std::iter::repeat_n(nuni_ir::Range::default(), hir.locals.len()));
    let mut inst_rows: Vec<(ExprId, Vec<u32>)> = std::mem::take(&mut inf.inst);
    inst_rows.sort_by_key(|(e, _)| *e);
    let mut inst = Vec::with_capacity(inst_rows.len());
    let mut inst_args = Vec::new();
    for (e, vars) in inst_rows {
        let start = inst_args.len() as u32;
        for v in vars {
            inst_args.push(inf.freeze(v, &mut table, &mut memo, 0));
        }
        inst.push((e, start, inst_args.len() as u32 - start));
    }
    let diags = std::mem::take(&mut inf.diags);
    drop(inf);
    let typed = TypedIr {
        hir,
        types: table,
        expr_type,
        pat_type,
        def_scheme,
        quants,
        local_type,
        local_quant,
        inst,
        inst_args,
    };
    (typed, diags)
}

/// The typed IR of a module analyzed only through Names: every expression, pattern and
/// definition has the poison type, so importers type-check against it silently (I6).
pub fn untyped(hir: Hir) -> TypedIr {
    let mut types = TypeTable::default();
    let error = types.intern(TypeNode::Error);
    let expr_type = IndexVec::from_iter(std::iter::repeat_n(error, hir.exprs.len()));
    let pat_type = IndexVec::from_iter(std::iter::repeat_n(error, hir.pats.len()));
    let def_scheme = IndexVec::from_iter(std::iter::repeat_n(
        Scheme { quant: nuni_ir::Range::default(), ty: error },
        hir.defs.len(),
    ));
    let local_type = IndexVec::from_iter(std::iter::repeat_n(error, hir.locals.len()));
    let local_quant =
        IndexVec::from_iter(std::iter::repeat_n(nuni_ir::Range::default(), hir.locals.len()));
    TypedIr {
        hir,
        types,
        expr_type,
        pat_type,
        def_scheme,
        quants: Vec::new(),
        local_type,
        local_quant,
        inst: Vec::new(),
        inst_args: Vec::new(),
    }
}
