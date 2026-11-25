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
    AnnId, AnnKind, Class, DefIndex, ExprId, ExprKind, Hir, ItemKind, LetDef, LetDefId, Literal,
    LocalId, PatId, PatKind, Scheme, TyCon, TypeId, TypeNode, TypeTable, TypedIr,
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
    /// A type constructor (an index into `cons`) applied to arguments (`pool[start..+len]`).
    App(u32, u32, u32),
    /// A 2- or 3-tuple of the variables `pool[start..+len]`.
    Tuple(u32, u32),
    Unit,
    Error,
}

const _: () = assert!(size_of::<Content>() <= 16);

/// Why unification failed.
enum Fail {
    Mismatch,
    Infinite,
    TooDeep,
}

struct Infer<'a> {
    hir: &'a Hir,
    /// The module's type constructors, each once (`Content::App` names them by index).
    cons: Vec<TyCon>,
    con_ids: HashMap<TyCon, u32>,
    /// Arguments of `App` and members of `Tuple` contents, as ranges (no `Vec` per variable).
    pool: Vec<u32>,
    /// Constructor `k` of the module: (its union, its position in the union).
    ctor_of: Vec<(usize, usize)>,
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
    /// Whether a local's binder is generalized: its uses are instantiated (`let` definitions
    /// after their group, annotated ones within it too).
    local_poly: IndexVec<LocalId, bool>,
    /// A generalized local's generic variables when its group was generalized, as a range of
    /// `local_gen_pool` (an enclosing definition's generalization later makes more of its
    /// type's variables generic, but those are not its quantifiers).
    local_gen: IndexVec<LocalId, (u32, u32)>,
    local_gen_pool: Vec<u32>,
    /// The rigid type variables in scope (Elm's RTV): each enclosing annotation's variable
    /// names, mapped to the skolems its body is checked against.
    rtv: HashMap<Symbol, u32>,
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
    fn con_id(&mut self, c: TyCon) -> u32 {
        let next = self.cons.len() as u32;
        let id = *self.con_ids.entry(c).or_insert(next);
        if id == next {
            self.cons.push(c);
        }
        id
    }

    fn range(&mut self, xs: &[u32]) -> (u32, u32) {
        let start = self.pool.len() as u32;
        self.pool.extend_from_slice(xs);
        (start, xs.len() as u32)
    }

    /// A fresh `c args`.
    fn app(&mut self, c: TyCon, args: &[u32]) -> u32 {
        let id = self.con_id(c);
        let (start, len) = self.range(args);
        self.fresh(Content::App(id, start, len))
    }

    /// The pool entries of `(start, len)`, copied (the pool may grow while they are used).
    fn members(&self, start: u32, len: u32) -> Vec<u32> {
        self.pool[start as usize..(start + len) as usize].to_vec()
    }

    /// Child `i` of a structured content, if it has one: walks index children instead of
    /// collecting them (the pool only grows, so an index stays valid while they recurse).
    fn child(&self, c: Content, i: u32) -> Option<u32> {
        match c {
            Content::Fn(a, _) if i == 0 => Some(a),
            Content::Fn(_, b) if i == 1 => Some(b),
            Content::App(_, start, len) | Content::Tuple(start, len) if i < len => {
                Some(self.pool[(start + i) as usize])
            }
            _ => None,
        }
    }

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
        let content = self.content[r as usize];
        let mut i = 0;
        while let Some(c) = self.child(content, i) {
            self.occurs_adjust(v, c, lvl, depth + 1)?;
            i += 1;
        }
        Ok(())
    }

    /// A flexible variable `v` of `class` meets the structure `s` (`Unify.hs`
    /// `unifyFlexSuperStructure`): a nullary type the class admits; `List x` for `appendable`
    /// (any `x`) and for `comparable` and `compappend` (`x` comparable); a tuple for
    /// `comparable` (each member comparable); anything else is a mismatch.
    fn class_structure(
        &mut self,
        v: u32,
        s: u32,
        class: Class,
        other: Content,
        depth: u32,
    ) -> Result<(), Fail> {
        use Class::*;
        let comparable_members: Vec<u32> = match other {
            Content::App(c, _, 0) => {
                let con = self.cons[c as usize];
                let admits = match class {
                    Number => con == TyCon::INT || con == TyCon::FLOAT,
                    Comparable => {
                        [TyCon::INT, TyCon::FLOAT, TyCon::CHAR, TyCon::STRING].contains(&con)
                    }
                    Appendable | CompAppend => con == TyCon::STRING,
                };
                if !admits {
                    return Err(Fail::Mismatch);
                }
                Vec::new()
            }
            Content::App(c, start, 1) if self.cons[c as usize] == TyCon::LIST => match class {
                Number => return Err(Fail::Mismatch),
                Appendable => Vec::new(),
                Comparable | CompAppend => self.members(start, 1),
            },
            Content::Tuple(start, len) if class == Comparable => self.members(start, len),
            _ => return Err(Fail::Mismatch),
        };
        self.bind(v, s)?;
        for m in comparable_members {
            let c = self.fresh(Content::Flex(Some(Comparable)));
            self.unify(m, c, depth + 1)?;
        }
        Ok(())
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
            (Flex(None), _) => self.bind(a, b),
            (_, Flex(None)) => self.bind(b, a),
            (Flex(Some(class)), other) => self.class_structure(a, b, class, other, depth),
            (other, Flex(Some(class))) => self.class_structure(b, a, class, other, depth),
            (Fn(a1, a2), Fn(b1, b2)) => {
                self.parent[a as usize] = b;
                self.unify(a1, b1, depth + 1)?;
                self.unify(a2, b2, depth + 1)
            }
            (App(x, xs, xl), App(y, ys, yl)) if x == y && xl == yl => {
                self.parent[a as usize] = b;
                for i in 0..xl {
                    let (p, q) = (self.pool[(xs + i) as usize], self.pool[(ys + i) as usize]);
                    self.unify(p, q, depth + 1)?;
                }
                Ok(())
            }
            (Tuple(xs, xl), Tuple(ys, yl)) if xl == yl => {
                self.parent[a as usize] = b;
                for i in 0..xl {
                    let (p, q) = (self.pool[(xs + i) as usize], self.pool[(ys + i) as usize]);
                    self.unify(p, q, depth + 1)?;
                }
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
            // A union applied to arguments (aliases are expanded from M4 CP5; canonicalization
            // marks them unsupported until then).
            AnnKind::App { head, args } => {
                let g = self.hir.heads[head as usize];
                if g.item.kind() == ItemKind::Alias {
                    return self.fresh(Content::Error);
                }
                let c = (self.tycon)(self.hir, g);
                let hir = self.hir;
                let xs: Vec<u32> = hir
                    .extra(args)
                    .iter()
                    .map(|&x| self.annotation_type(AnnId(x), rigids))
                    .collect();
                self.app(c, &xs)
            }
            AnnKind::Tuple(r) => {
                let hir = self.hir;
                let xs: Vec<u32> =
                    hir.extra(r).iter().map(|&x| self.annotation_type(AnnId(x), rigids)).collect();
                let (start, len) = self.range(&xs);
                self.fresh(Content::Tuple(start, len))
            }
            AnnKind::Arrow(a, b) => {
                let a = self.annotation_type(a, rigids);
                let b = self.annotation_type(b, rigids);
                self.fresh(Content::Fn(a, b))
            }
            AnnKind::Unit => self.fresh(Content::Unit),
            // Beyond the M1 subset: the poison type until M4 (the definition gets a Types
            // `UNSUPPORTED` from canonicalization, M3-D5).
            AnnKind::Record { .. } | AnnKind::Error => self.fresh(Content::Error),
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
        let content = self.content[r as usize];
        let mut i = 0;
        while let Some(c) = self.child(content, i) {
            self.generalize(c, outer, depth + 1);
            i += 1;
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
            other => {
                let mut i = 0;
                while let Some(c) = self.child(other, i) {
                    self.generic_vars(c, out, depth + 1);
                    i += 1;
                }
            }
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
            Content::App(c, start, len) => {
                let xs: Vec<u32> = self
                    .members(start, len)
                    .into_iter()
                    .map(|x| self.instantiate(x, depth + 1))
                    .collect();
                let (start, len) = self.range(&xs);
                self.fresh(Content::App(c, start, len))
            }
            Content::Tuple(start, len) => {
                let xs: Vec<u32> = self
                    .members(start, len)
                    .into_iter()
                    .map(|x| self.instantiate(x, depth + 1))
                    .collect();
                let (start, len) = self.range(&xs);
                self.fresh(Content::Tuple(start, len))
            }
            other => self.fresh(other),
        };
        self.set_copy(r, copy);
        copy
    }

    /// A use `e` of a generalized binder of type `v`: a fresh instance, its generic variables
    /// (in preorder of first occurrence, the scheme's order) recorded as `e`'s `inst` row.
    fn use_scheme(&mut self, e: ExprId, v: u32) -> u32 {
        let mut vars = Vec::new();
        self.new_walk();
        self.generic_vars(v, &mut vars, 0);
        self.instance(e, v, &vars)
    }

    /// A use `e` of generalized local `l`: instantiates the generic variables recorded at its
    /// generalization (its `local_quant`).
    fn use_local(&mut self, e: ExprId, l: LocalId) -> u32 {
        let (from, len) = self.local_gen[l];
        let vars = self.local_gen_pool[from as usize..(from + len) as usize].to_vec();
        self.instance(e, self.local_var[l], &vars)
    }

    /// A fresh instance of `v` with `vars` (its generic variables) copied, recorded as `e`'s
    /// row.
    fn instance(&mut self, e: ExprId, v: u32, vars: &[u32]) -> u32 {
        let fresh: Vec<u32> = vars
            .iter()
            .map(|&g| {
                let c = match self.content[g as usize] {
                    Content::Rigid(_, class) | Content::Flex(class) => Content::Flex(class),
                    other => other,
                };
                self.fresh(c)
            })
            .collect();
        self.new_instance();
        for (&g, &f) in vars.iter().zip(&fresh) {
            self.set_copy(g, f);
        }
        // A use of a binder with no quantifiers has no row (the contract).
        if !fresh.is_empty() {
            self.inst.push((e, fresh));
        }
        self.instantiate(v, 0)
    }

    /// Checks `body` (an annotated definition's type, `ann`) against rigid copies of the
    /// annotation's generic variables, with their names in scope as rigid (RTV) while it is
    /// checked. Returns the skolems.
    fn check_annotated(
        &mut self,
        ann: u32,
        body: impl FnOnce(&mut Self) -> u32,
        at: (u32, u32),
    ) -> Vec<u32> {
        let mut vars = Vec::new();
        self.new_walk();
        self.generic_vars(ann, &mut vars, 0);
        let skolems: Vec<u32> =
            vars.iter().map(|&g| self.fresh(self.content[g as usize])).collect();
        self.new_instance();
        // The scope is extended in place and restored after (no copy per definition).
        let mut shadowed = Vec::new();
        for (&g, &s) in vars.iter().zip(&skolems) {
            self.set_copy(g, s);
            self.skolems.push((s, g));
            if let Content::Rigid(name, _) = self.content[g as usize] {
                shadowed.push((name, self.rtv.insert(name, s)));
            }
        }
        let expected = self.instantiate(ann, 0);
        let bt = body(self);
        self.expect(bt, expected, at);
        for (name, old) in shadowed.into_iter().rev() {
            match old {
                Some(v) => self.rtv.insert(name, v),
                None => self.rtv.remove(&name),
            };
        }
        skolems
    }

    // ---- expressions ----

    fn expr(&mut self, e: ExprId) -> u32 {
        let at = self.hir.expr_span[e];
        let v = match self.hir.exprs[e] {
            ExprKind::Literal(Literal::Int) => self.fresh(Content::Flex(Some(Class::Number))),
            ExprKind::Literal(Literal::Float) => self.app(TyCon::FLOAT, &[]),
            ExprKind::Literal(Literal::String) => self.app(TyCon::STRING, &[]),
            ExprKind::Literal(Literal::Char) => self.app(TyCon::CHAR, &[]),
            ExprKind::Literal(Literal::Unit) => self.fresh(Content::Unit),
            ExprKind::Local(l) => match self.local_var[l] {
                NONE => self.fresh(Content::Error),
                _ if self.local_poly[l] => self.use_local(e, l),
                v => v,
            },
            ExprKind::Global(g) if g.item.kind() == ItemKind::Ctor => self.ctor_use(e, g),
            ExprKind::Global(g) => {
                debug_assert_eq!(g.item.kind(), ItemKind::Value);
                let def = DefIndex(g.item.index());
                let dv = self.def_var[def];
                if self.work > self.budget {
                    self.limit(codes::WORK_LIMIT, at, "type inference exceeded its work budget");
                    self.fresh(Content::Error)
                } else if self.def_done[def] {
                    self.use_scheme(e, dv)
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
            // A kernel value is unconstrained (`Constrain/Expression.hs:49`, `CTrue`).
            ExprKind::Kernel(..) => self.fresh(Content::Flex(None)),
            ExprKind::Negate(x) => {
                let n = self.fresh(Content::Flex(Some(Class::Number)));
                let xv = self.expr(x);
                self.expect(xv, n, self.hir.expr_span[x]);
                n
            }
            ExprKind::List(r) => {
                let elem = self.fresh(Content::Flex(None));
                let hir = self.hir;
                for &x in hir.extra(r) {
                    let xv = self.expr(ExprId(x));
                    self.expect(xv, elem, hir.expr_span[ExprId(x)]);
                }
                self.app(TyCon::LIST, &[elem])
            }
            ExprKind::Tuple(r) => {
                let hir = self.hir;
                let xs: Vec<u32> = hir.extra(r).iter().map(|&x| self.expr(ExprId(x))).collect();
                let (start, len) = self.range(&xs);
                self.fresh(Content::Tuple(start, len))
            }
            ExprKind::If { branches, otherwise } => {
                // Conditions are `Bool`; the branches and the final `else` share one type.
                let result = self.fresh(Content::Flex(None));
                let hir = self.hir;
                for pair in hir.extra(branches).chunks(2) {
                    let (c, b) = (ExprId(pair[0]), ExprId(pair[1]));
                    let cv = self.expr(c);
                    let bool_ = self.app(TyCon::BOOL, &[]);
                    self.expect(cv, bool_, hir.expr_span[c]);
                    let bv = self.expr(b);
                    self.expect(bv, result, hir.expr_span[b]);
                }
                let ov = self.expr(otherwise);
                self.expect(ov, result, hir.expr_span[otherwise]);
                result
            }
            ExprKind::Case { scrutinee, branches } => {
                // Each branch's pattern matches the scrutinee; the branches share one type.
                let sv = self.expr(scrutinee);
                let result = self.fresh(Content::Flex(None));
                let hir = self.hir;
                for pair in hir.extra(branches).chunks(2) {
                    let (p, b) = (PatId(pair[0]), ExprId(pair[1]));
                    let pv = self.pattern(p);
                    self.expect(pv, sv, hir.pat_span[p]);
                    let bv = self.expr(b);
                    self.expect(bv, result, hir.expr_span[b]);
                }
                result
            }
            ExprKind::Let { defs, body } => {
                // Groups of mutually dependent definitions, in dependency order.
                let hir = self.hir;
                let ids = hir.extra(defs);
                let mut start = 0;
                for (i, &d) in ids.iter().enumerate() {
                    if hir.let_defs[LetDefId(d)].group_end || i + 1 == ids.len() {
                        self.let_group(&ids[start..=i]);
                        start = i + 1;
                    }
                }
                self.expr(body)
            }
            // Beyond what inference covers so far (M3-D5): the poison type until later M4
            // checkpoints.
            ExprKind::Accessor(_)
            | ExprKind::Access { .. }
            | ExprKind::Update { .. }
            | ExprKind::Record(_)
            | ExprKind::Error => self.fresh(Content::Error),
        };
        self.expr_var[e] = v;
        v
    }

    /// A use of one of the module's union constructors: its arguments' types (from the
    /// union's declaration, over fresh copies of the union's parameters) folded into arrows
    /// around the union applied to those copies. The copies are the use's `inst` row, in the
    /// union's parameter order. Other modules' constructors arrive with imports (M4 CP5).
    fn ctor_use(&mut self, e: ExprId, g: nuni_ir::GlobalRef) -> u32 {
        let Some((params, arg_types, mut t)) = self.ctor_parts(g) else {
            return self.fresh(Content::Error);
        };
        for &a in arg_types.iter().rev() {
            t = self.fresh(Content::Fn(a, t));
        }
        if !params.is_empty() {
            self.inst.push((e, params));
        }
        t
    }

    /// One of the module's constructors at a fresh instance: the copies of its union's
    /// parameters (classed by name, `nameToFlex`), its argument types over them, and the union
    /// applied to them. `None` for another module's constructor (M4 CP5).
    fn ctor_parts(&mut self, g: nuni_ir::GlobalRef) -> Option<(Vec<u32>, Vec<u32>, u32)> {
        if g.module != self.hir.module || g.item.kind() != ItemKind::Ctor {
            return None;
        }
        let (u, k) = self.ctor_of[g.item.index() as usize];
        let hir = self.hir;
        let union = &hir.unions[u];
        // A parameter named like a class keeps it (`Solve.hs` `nameToContent`).
        let params: Vec<u32> = union
            .params
            .iter()
            .map(|&p| {
                let class = Class::of_name(self.interner.resolve(p));
                self.fresh(Content::Flex(class))
            })
            .collect();
        let mut names: HashMap<Symbol, u32> =
            union.params.iter().copied().zip(params.iter().copied()).collect();
        let args: Vec<AnnId> = hir.extra(union.ctors[k].args).iter().map(|&a| AnnId(a)).collect();
        let arg_types: Vec<u32> =
            args.iter().map(|&a| self.annotation_type(a, &mut names)).collect();
        let con = (self.tycon)(
            hir,
            nuni_ir::GlobalRef {
                module: g.module,
                item: nuni_ir::ItemRef::new(ItemKind::Union, u as u32),
            },
        );
        let result = self.app(con, &params);
        Some((params, arg_types, result))
    }

    /// A pattern's type (`Constrain/Pattern.hs`): sub-patterns are checked against the
    /// types their position gives, so a mismatch is reported at the sub-pattern.
    fn pattern(&mut self, p: PatId) -> u32 {
        let hir = self.hir;
        let v = match hir.pats[p] {
            PatKind::Var(l) => {
                let v = self.fresh(Content::Flex(None));
                self.local_var[l] = v;
                v
            }
            PatKind::Anything => self.fresh(Content::Flex(None)),
            // An `Int` pattern is an `Int`, not a `number` (`PInt` is `T.int`).
            PatKind::Literal(Literal::Int) => self.app(TyCon::INT, &[]),
            PatKind::Literal(Literal::Float) => self.app(TyCon::FLOAT, &[]),
            PatKind::Literal(Literal::String) => self.app(TyCon::STRING, &[]),
            PatKind::Literal(Literal::Char) => self.app(TyCon::CHAR, &[]),
            PatKind::Literal(Literal::Unit) | PatKind::Unit => self.fresh(Content::Unit),
            PatKind::Tuple(r) => {
                let xs: Vec<u32> = hir.extra(r).iter().map(|&x| self.pattern(PatId(x))).collect();
                let (start, len) = self.range(&xs);
                self.fresh(Content::Tuple(start, len))
            }
            PatKind::List(r) => {
                let elem = self.fresh(Content::Flex(None));
                for &x in hir.extra(r) {
                    let xv = self.pattern(PatId(x));
                    self.expect(xv, elem, hir.pat_span[PatId(x)]);
                }
                self.app(TyCon::LIST, &[elem])
            }
            PatKind::Cons(head, tail) => {
                let elem = self.fresh(Content::Flex(None));
                let list = self.app(TyCon::LIST, &[elem]);
                let hv = self.pattern(head);
                self.expect(hv, elem, hir.pat_span[head]);
                let tv = self.pattern(tail);
                self.expect(tv, list, hir.pat_span[tail]);
                list
            }
            PatKind::Alias(inner, l) => {
                let v = self.pattern(inner);
                self.local_var[l] = v;
                v
            }
            PatKind::Ctor { head, args } => {
                let g = hir.heads[head as usize];
                match self.ctor_parts(g) {
                    Some((_, arg_types, result)) => {
                        for (&a, &want) in hir.extra(args).iter().zip(&arg_types) {
                            let av = self.pattern(PatId(a));
                            self.expect(av, want, hir.pat_span[PatId(a)]);
                        }
                        result
                    }
                    None => {
                        // Still bind the arguments' locals (poisoned, like the pattern).
                        for &a in hir.extra(args) {
                            let av = self.pattern(PatId(a));
                            self.poison(av);
                        }
                        self.fresh(Content::Error)
                    }
                }
            }
            // Records arrive in M4 CP4 (canonicalization marks them unsupported until then).
            PatKind::Record(r) => {
                for &l in hir.extra(r) {
                    self.local_var[LocalId(l)] = self.fresh(Content::Error);
                }
                self.fresh(Content::Error)
            }
            PatKind::Error => self.fresh(Content::Error),
        };
        self.pat_var[p] = v;
        v
    }

    /// The locals a pattern binds, in order.
    fn pattern_locals(&self, p: PatId, out: &mut Vec<LocalId>) {
        let hir = self.hir;
        match hir.pats[p] {
            PatKind::Var(l) => out.push(l),
            PatKind::Alias(inner, l) => {
                self.pattern_locals(inner, out);
                out.push(l);
            }
            PatKind::Tuple(r) | PatKind::List(r) => {
                for &x in hir.extra(r) {
                    self.pattern_locals(PatId(x), out);
                }
            }
            PatKind::Ctor { args, .. } => {
                for &x in hir.extra(args) {
                    self.pattern_locals(PatId(x), out);
                }
            }
            PatKind::Cons(h, t) => {
                self.pattern_locals(h, out);
                self.pattern_locals(t, out);
            }
            PatKind::Record(r) => out.extend(hir.extra(r).iter().map(|&l| LocalId(l))),
            PatKind::Anything | PatKind::Literal(_) | PatKind::Unit | PatKind::Error => {}
        }
    }

    /// Marks local `l` generalized, recording its generic variables now.
    fn generalized(&mut self, l: LocalId) {
        let mut vars = std::mem::take(&mut self.local_gen_pool);
        let start = vars.len() as u32;
        self.new_walk();
        self.generic_vars(self.local_var[l], &mut vars, 0);
        self.local_gen[l] = (start, vars.len() as u32 - start);
        self.local_gen_pool = vars;
        self.local_poly[l] = true;
    }

    /// One group of mutually dependent `let` definitions (Elm's `Let`/`LetRec`): binders
    /// first (annotated ones from their annotations, generalized at once; the others
    /// monomorphic within the group), then bodies, then generalization at the `let`'s level.
    /// A destructuring generalizes each local it binds on its own (`constrainDestruct`).
    fn let_group(&mut self, group: &[u32]) {
        let hir = self.hir;
        let outer = self.cur_level;
        self.cur_level = outer + 1;
        let defs: Vec<LetDef> = group.iter().map(|&d| hir.let_defs[LetDefId(d)]).collect();
        // Per definition: its type variable.
        let mut vars = Vec::with_capacity(defs.len());
        for def in &defs {
            let v = match (def.pattern, def.local, def.annotation) {
                (Some(p), _, _) => self.pattern(p),
                (None, Some(l), Some(ann)) => {
                    // Names an enclosing annotation binds are its rigid variables (RTV).
                    // (Borrowed for the annotation; its new names are removed again after.)
                    let mut rigids = std::mem::take(&mut self.rtv);
                    let before = rigids.len();
                    let t = self.annotation_type(ann, &mut rigids);
                    self.new_walk();
                    self.generalize(t, outer, 0);
                    if rigids.len() != before {
                        let mut fresh = Vec::new();
                        self.new_walk();
                        self.generic_vars(t, &mut fresh, 0);
                        for g in fresh {
                            if let Content::Rigid(name, _) = self.content[g as usize] {
                                rigids.remove(&name);
                            }
                        }
                    }
                    self.rtv = rigids;
                    self.local_var[l] = t;
                    self.generalized(l);
                    t
                }
                (None, Some(l), None) => {
                    let v = self.fresh(Content::Flex(None));
                    self.local_var[l] = v;
                    v
                }
                (None, None, _) => self.fresh(Content::Error),
            };
            vars.push(v);
        }
        let at_of = |def: &LetDef| match (def.local, def.pattern) {
            (Some(l), _) => hir.locals[l].1,
            (None, Some(p)) => hir.pat_span[p],
            (None, None) => hir.expr_span[def.body],
        };
        let annotated = |def: &LetDef| def.annotation.is_some() && def.local.is_some();
        // Elm's order (`recDefsHelp`): unannotated definitions and destructurings are solved
        // and generalized first; the annotated bodies, checked last, see them polymorphically.
        for (def, &v) in defs.iter().zip(&vars) {
            if def.pattern.is_some() {
                let bv = self.expr(def.body);
                self.expect(bv, v, hir.expr_span[def.body]);
            } else if !annotated(def) {
                let bv = self.function_type(def.params, def.body);
                self.expect(bv, v, at_of(def));
            }
        }
        self.cur_level = outer;
        let mut bound = Vec::new();
        for (def, &v) in defs.iter().zip(&vars) {
            if annotated(def) {
                continue;
            }
            self.new_walk();
            self.generalize(v, outer, 0);
            bound.clear();
            match (def.pattern, def.local) {
                (Some(p), _) => self.pattern_locals(p, &mut bound),
                (None, Some(l)) => bound.push(l),
                (None, None) => {}
            }
            for &l in &bound {
                self.generalized(l);
            }
        }
        self.cur_level = outer + 1;
        for (def, &v) in defs.iter().zip(&vars) {
            if !annotated(def) {
                continue;
            }
            let at = at_of(def);
            let skolems =
                self.check_annotated(v, |inf| inf.function_type(def.params, def.body), at);
            // A skolem now standing for a type from outside the definition (its level fell to
            // the enclosing one's): the annotation is more general than the definition. Nothing
            // checked later can reach these skolems (Elm: `isGeneric` after each body).
            for s in skolems {
                let r = self.find(s);
                if self.level[r as usize] <= outer
                    && matches!(self.content[r as usize], Content::Rigid(..))
                {
                    self.report(
                        codes::ESCAPED_TYPE_VARIABLE,
                        at,
                        "this annotation's type variable stands for a type from outside \
                         the definition, so the definition is less general than its annotation",
                    );
                    break;
                }
            }
        }
        self.cur_level = outer;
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
        // Elm's order (`recDefsHelp`): the unannotated members are solved and generalized
        // first, so the annotated bodies, checked last, see them polymorphically.
        let flexible = |inf: &Self, d: DefIndex| !rigid_of.contains_key(&d) && !unsupported(inf, d);
        for &d in group {
            if flexible(self, d) {
                let at = self.hir.defs[d].name_span;
                let body = self.def_body(d);
                let dv = self.def_var[d];
                self.expect(body, dv, at);
            }
        }
        self.cur_level = outer;
        for &d in group {
            if flexible(self, d) {
                let dv = self.def_var[d];
                self.new_walk();
                self.generalize(dv, outer, 0);
                self.def_done[d] = true;
            }
        }
        // Each annotated body against a rigid (non-generic) copy of its annotation.
        self.cur_level = outer + 1;
        for &d in group {
            if let Some(&ann) = rigid_of.get(&d) {
                let at = self.hir.defs[d].name_span;
                self.check_annotated(ann, |inf| inf.def_body(d), at);
            }
        }
        self.cur_level = outer;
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
                Content::App(c, start, len) => {
                    let con = self.cons[c as usize];
                    let args = self
                        .members(start, len)
                        .into_iter()
                        .map(|x| self.freeze(x, table, memo, depth + 1))
                        .collect();
                    TypeNode::App(con, args)
                }
                Content::Tuple(start, len) => TypeNode::Tuple(
                    self.members(start, len)
                        .into_iter()
                        .map(|x| self.freeze(x, table, memo, depth + 1))
                        .collect(),
                ),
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
    let ctor_of = hir
        .unions
        .iter()
        .enumerate()
        .flat_map(|(u, d)| (0..d.ctors.len()).map(move |k| (u, k)))
        .collect();
    let mut inf = Infer {
        hir: &hir,
        cons: Vec::new(),
        con_ids: HashMap::default(),
        pool: Vec::new(),
        ctor_of,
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
        local_poly: IndexVec::from_iter(std::iter::repeat_n(false, hir.locals.len())),
        local_gen: IndexVec::from_iter(std::iter::repeat_n((0, 0), hir.locals.len())),
        local_gen_pool: Vec::new(),
        rtv: HashMap::default(),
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
    // A generalized local's quantifiers: its type's generic variables at its generalization,
    // in the order its uses' rows give them (`use_scheme`).
    let local_quant = (0..hir.locals.len())
        .map(|i| {
            let l = LocalId(i as u32);
            if inf.local_var[l] == NONE || !inf.local_poly[l] {
                return nuni_ir::Range::default();
            }
            let (from, len) = inf.local_gen[l];
            let start = quants.len() as u32;
            for i in from..from + len {
                let g = inf.local_gen_pool[i as usize];
                quants.push(inf.freeze(g, &mut table, &mut memo, 0));
            }
            nuni_ir::Range { start, len: quants.len() as u32 - start }
        })
        .collect();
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
