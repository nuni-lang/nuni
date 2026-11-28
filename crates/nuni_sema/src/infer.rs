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
//! is checked, so the group's other members use it polymorphically (polymorphic recursion
//! through another definition, as in Elm), while its own body uses it at its rigid type, as
//! Elm does (`docs/elm-legacy-decisions.md`). Annotation variables are rigid.
//!
//! The occurs check runs when a variable is bound, and finds any cycle on its walk (two
//! structures are linked before their members unify, which can close one); a failure is
//! INFINITE TYPE, and a cycle a failed unification left is poisoned (`break_cycles`).
//! Erroneous parts get the poison type `Error`, which unifies with anything silently (I6).
//! Type terms deeper than [`MAX_TYPE_DEPTH`] and work beyond the budget give `Limit`
//! diagnostics (I5).

use nuni_base::hash::FxHashMap as HashMap;

use nuni_base::{
    DiagCode, Diagnostic, FileId, IndexVec, Interner, ModuleId, Phase, Span, Symbol, codes,
};
use nuni_ir::{
    AnnId, AnnKind, Class, DefIndex, ExprId, ExprKind, Hir, Interface, ItemKind, LetDef, LetDefId,
    Literal, LocalId, PatId, PatKind, RecordType, Scheme, TyCon, TypeId, TypeNode, TypeTable,
    TypeView, TypedIr,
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
    /// Record fields `fpool[start..+len]` (sorted by field rank, never empty) and the
    /// extension: another record (a row continued), `EmptyRecord`, a variable or `Error`.
    Record(u32, u32, u32),
    /// The closed end of a row (`{}`).
    EmptyRecord,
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
    /// Record fields as (field, variable) pairs, ranges sorted by `field_rank`.
    fpool: Vec<(Symbol, u32)>,
    /// The session's field order (symbols by string, I12), indexed by symbol.
    field_rank: &'a [u32],
    /// Ground types (no variables): built once, shared by every use, never generalized,
    /// copied, poisoned or linked under another node, so their structure is stable. Two
    /// distinct ground nodes are compared structurally (`ground_eq`), with the results kept.
    ground: Vec<bool>,
    /// Whether a record node's own fields are all ground (an instance reuses the range).
    fields_ground: Vec<bool>,
    ground_eq_memo: HashMap<(u32, u32), bool>,
    /// The ground node of each nullary type constructor, `()` and `{}`.
    nullary: HashMap<u32, u32>,
    unit_node: u32,
    empty_record: u32,
    /// Alias expansions, by alias and argument roots: a nullary alias is expanded once (it is
    /// ground), and `R a` twice in one annotation is one node (so an instance's parameter and
    /// result share their field range).
    alias_memo: HashMap<(u32, Vec<u32>), u32>,
    /// Whether a non-ground expansion may be shared: only within one definition's annotation
    /// (generalized, never unified itself; its uses are instances), never in an expression.
    share_expansions: bool,
    /// The non-ground expansions shared within the current annotation.
    alias_scope: HashMap<(u32, Vec<u32>), u32>,
    /// The imported modules' interfaces.
    ifaces: HashMap<ModuleId, &'a Interface>,
    /// Per imported table, whether each type reaches no variable (ground), computed once.
    /// Imported ground types, converted once per module and shared.
    conv_ground: HashMap<(ModuleId, TypeId), u32>,
    /// Imported records whose fields are all ground: their field range, converted once.
    conv_fields: HashMap<(ModuleId, TypeId), (u32, u32)>,
    /// Frozen records by (segment range, frozen rest of the row).
    record_memo: HashMap<(u32, u32, TypeId), TypeId>,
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
    /// Per node: on the current `occurs_adjust` path (its cycle check).
    on_path: Vec<bool>,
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
    /// Each generalized definition's generic variables when its group was generalized, as a
    /// range of `local_gen_pool`: its uses' rows and its scheme's quantifiers, in one order
    /// (a later `flatten` may reorder a row's fields, so they are not walked again).
    def_gen: IndexVec<DefIndex, (u32, u32)>,
    /// Each other value's (port's, generated effect value's) type and generic variables.
    other_var: Vec<u32>,
    other_gen: Vec<(u32, u32)>,
    /// `(expr, fresh vars of the instantiation)`, in visit order.
    inst: Vec<(ExprId, Vec<u32>)>,
    /// Each annotated definition's skolems, paired with the annotation variables they copy:
    /// frozen to the same type, so a body's type compares with its scheme's (recheck).
    skolems: Vec<(u32, u32)>,
    diags: Vec<Diagnostic>,
    work: u64,
    budget: u64,
    /// Whether freezing cut a type at the depth limit (then a `Limit`).
    freeze_cut: bool,
    /// Per field rank, the [`Infer::repeats`] pass that last saw it (`field_epoch`).
    field_mark: Vec<u32>,
    field_epoch: u32,
    /// Scratch: the record nodes of the row [`Infer::segments`] is reading.
    seg_nodes: Vec<u32>,
    /// Per interface `TypeId`: one use's conversion, valid when its mark is `imp_epoch`
    /// ([`Infer::begin_import`]).
    imp_val: Vec<u32>,
    imp_mark: Vec<u32>,
    imp_epoch: u32,
    limited: bool,
    /// The annotated definitions whose bodies are being checked, innermost last, each with
    /// its rigid type: a use inside its own body is at that type, not an instance (Elm
    /// introduces a definition's rigid variables while its body is solved, and `makeCopy`
    /// copies only generic variables).
    checking: Vec<(Binder, u32)>,
}

/// A binder an annotated body is checked for.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Binder {
    Def(DefIndex),
    Local(LocalId),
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
        if args.is_empty() {
            if let Some(&v) = self.nullary.get(&id) {
                return v;
            }
            let v = self.fresh_ground(Content::App(id, 0, 0));
            self.nullary.insert(id, v);
            return v;
        }
        let (start, len) = self.range(args);
        self.node(Content::App(id, start, len))
    }

    /// A ground node: level 0, shared, its structure never changed by unification.
    fn fresh_ground(&mut self, c: Content) -> u32 {
        let v = self.fresh(c);
        self.level[v as usize] = 0;
        self.ground[v as usize] = true;
        v
    }

    /// A structure node, ground when all its children are.
    fn node(&mut self, c: Content) -> u32 {
        let mut i = 0;
        let mut ground = true;
        while let Some(x) = self.child(c, i) {
            let r = self.find(x);
            if !self.ground[r as usize] {
                ground = false;
                break;
            }
            i += 1;
        }
        let v = if ground { self.fresh_ground(c) } else { self.fresh(c) };
        if let Content::Record(start, len, _) = c {
            self.fields_ground[v as usize] = ground
                || (start..start + len).all(|k| {
                    let x = self.fpool[k as usize].1;
                    let r = self.find(x);
                    self.ground[r as usize]
                });
        }
        v
    }

    /// A record node over a sub-range of a range whose fields are known to be all ground or
    /// not (`fields_ground`), decided without scanning them.
    fn sub_record(&mut self, start: u32, len: u32, ext: u32, fields_ground: bool) -> u32 {
        let e = self.find(ext);
        let c = Content::Record(start, len, ext);
        let v = if fields_ground && self.ground[e as usize] {
            self.fresh_ground(c)
        } else {
            self.fresh(c)
        };
        self.fields_ground[v as usize] = fields_ground;
        v
    }

    fn rank(&self, f: Symbol) -> u32 {
        self.field_rank.get(f.as_u32() as usize).copied().unwrap_or(u32::MAX)
    }

    /// A record of `fields` (in any order; sorted here by rank) over `ext`, or `ext` itself
    /// when there are none.
    fn record(&mut self, mut fields: Vec<(Symbol, u32)>, ext: u32) -> u32 {
        if fields.is_empty() {
            return ext;
        }
        fields.sort_by_key(|&(f, _)| self.rank(f));
        let start = self.fpool.len() as u32;
        let len = fields.len() as u32;
        self.fpool.extend(fields);
        self.node(Content::Record(start, len, ext))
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
            Content::Record(start, len, _) if i < len => Some(self.fpool[(start + i) as usize].1),
            Content::Record(_, len, ext) if i == len => Some(ext),
            _ => None,
        }
    }

    /// The first child a type walk visits in node `r`: a record whose fields are all ground
    /// has variables only in its extension (walks skip its fields).
    fn first_child(&self, r: u32) -> u32 {
        match self.content[r as usize] {
            Content::Record(_, len, _) if self.fields_ground[r as usize] => len,
            _ => 0,
        }
    }

    fn fresh(&mut self, c: Content) -> u32 {
        let v = self.parent.len() as u32;
        self.parent.push(v);
        self.level.push(self.cur_level);
        self.content.push(c);
        self.mark.push(0);
        self.on_path.push(false);
        self.copy.push(NONE);
        self.copy_mark.push(0);
        self.ground.push(false);
        self.fields_ground.push(false);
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
        // A ground type holds no variable, and its levels are already the lowest.
        if self.ground[r as usize] {
            return Ok(());
        }
        if self.mark[r as usize] == self.epoch {
            // Met again on the walk's own path: a cycle. Unification links two structures
            // before their children, so `t` against `List t` can close one through a link
            // (no variable is bound to a type containing it, so `r == v` never fires); Elm's
            // separate occurs pass reports it as an infinite type. The node is poisoned, so
            // the cycle does not outlive the error.
            if self.on_path[r as usize] {
                self.content[r as usize] = Content::Error;
                return Err(Fail::Infinite);
            }
            return Ok(());
        }
        self.mark[r as usize] = self.epoch;
        if self.level[r as usize] != GENERIC && self.level[r as usize] > lvl {
            self.level[r as usize] = lvl;
        }
        self.on_path[r as usize] = true;
        let content = self.content[r as usize];
        let mut i = self.first_child(r);
        let mut out = Ok(());
        while let Some(c) = self.child(content, i) {
            out = self.occurs_adjust(v, c, lvl, depth + 1);
            if out.is_err() {
                break;
            }
            i += 1;
        }
        self.on_path[r as usize] = false;
        out
    }

    /// Lowers the levels in `t`'s structure to `lvl`, stopping at a node already at or below it
    /// (a child is never above its parent, so nothing under it needs lowering). `top` always
    /// descends: the merged row's root has just been given the lower level by `link`.
    fn lower(&mut self, t: u32, lvl: u32, depth: u32, top: bool) -> Result<(), Fail> {
        self.work += 1;
        if depth >= MAX_TYPE_DEPTH {
            return Err(Fail::TooDeep);
        }
        let r = self.find(t);
        if self.ground[r as usize] || self.visited(r) {
            return Ok(());
        }
        let l = self.level[r as usize];
        if l == GENERIC || (!top && l <= lvl) {
            return Ok(());
        }
        self.level[r as usize] = l.min(lvl);
        let content = self.content[r as usize];
        let mut i = self.first_child(r);
        while let Some(c) = self.child(content, i) {
            self.lower(c, lvl, depth + 1, false)?;
            i += 1;
        }
        Ok(())
    }

    /// Whether `v` still reaches a variable above level `outer` (Elm's `adjustRank`: a
    /// structure is as young as its youngest part): one fixed to outer types is not generic.
    fn stays_generic(&mut self, v: u32, outer: u32, depth: u32) -> bool {
        if depth >= MAX_TYPE_DEPTH {
            return true;
        }
        let r = self.find(v);
        // A ground type holds no variable; a node already visited reached none (else the walk
        // had stopped): with visit marks the walk is linear in a shared (DAG) type.
        if self.ground[r as usize] || self.visited(r) {
            return false;
        }
        self.work += 1;
        match self.content[r as usize] {
            Content::Flex(_) => self.level[r as usize] > outer,
            Content::Error => true,
            Content::Rigid(..) => false,
            c => {
                let mut i = 0;
                while let Some(x) = self.child(c, i) {
                    if self.stays_generic(x, outer, depth + 1) {
                        return true;
                    }
                    i += 1;
                }
                false
            }
        }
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
        if self.ground[to as usize] {
            // `v` takes the shared node's structure as its own (no variable can occur in it):
            // its class keeps a private root, which a later failure can poison (I6).
            self.adopt(v, to);
            return Ok(());
        }
        let lvl = self.level[v as usize];
        self.new_walk();
        self.occurs_adjust(v, to, lvl, 0)?;
        self.parent[v as usize] = to;
        Ok(())
    }

    /// Makes the private root `v` a shallow copy of the ground node `g`: the same content (its
    /// children are `g`'s, shared), so `v` stays its class's root. A class is never linked
    /// under a shared node: when a later unification of the class fails, the whole class
    /// becomes `Error`, as in Elm (where each use has its own copy), while `g` stays intact.
    fn adopt(&mut self, v: u32, g: u32) {
        self.content[v as usize] = self.content[g as usize];
        self.fields_ground[v as usize] = self.fields_ground[g as usize];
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
        let (ga, gb) = (self.ground[a as usize], self.ground[b as usize]);
        if ga && gb {
            // Never linked to each other: equal or not, structurally.
            return if self.ground_eq(a, b, depth) { Ok(()) } else { Err(Fail::Mismatch) };
        }
        let (ca, cb) = (self.content[a as usize], self.content[b as usize]);
        let res = self.unify_roots(a, b, ca, cb, ga, gb, depth);
        if res.is_err() && !(ga || gb) {
            self.after_failed_link(a, b, ca, cb);
        }
        res
    }

    /// Two private structures are linked before their members unify; when a member fails,
    /// the link stays, and it may have closed a cycle (`Just v` against `Just ( "s", v )`
    /// fails at `"s"` after linking v's tuple under the other) that no later walk meets.
    /// Every such cycle passes through the merged root: a walk from it poisons the nodes that
    /// close one, and only those (a node merely in a failed pair stays as it is, as in Elm, so
    /// later uses of it still report their own errors). Out of line: failures are rare, and
    /// `unify`'s frame is the hottest of inference.
    #[cold]
    #[inline(never)]
    fn after_failed_link(&mut self, a: u32, b: u32, ca: Content, cb: Content) {
        let structure = |c: Content| {
            matches!(
                c,
                Content::Fn(..) | Content::App(..) | Content::Tuple(..) | Content::Record(..)
            )
        };
        if structure(ca) && structure(cb) {
            let m = self.find(a);
            if m == self.find(b) {
                self.new_walk();
                self.break_cycles(m, 0);
            }
        }
    }

    /// Poisons every node of `v`'s structure that closes a cycle back onto the walk's path.
    fn break_cycles(&mut self, v: u32, depth: u32) {
        self.work += 1;
        if depth >= MAX_TYPE_DEPTH {
            return;
        }
        let r = self.find(v);
        if self.ground[r as usize] {
            return;
        }
        if self.mark[r as usize] == self.epoch {
            if self.on_path[r as usize] {
                self.content[r as usize] = Content::Error;
            }
            return;
        }
        self.mark[r as usize] = self.epoch;
        self.on_path[r as usize] = true;
        let content = self.content[r as usize];
        let mut i = self.first_child(r);
        while let Some(c) = self.child(content, i) {
            self.break_cycles(c, depth + 1);
            i += 1;
        }
        self.on_path[r as usize] = false;
    }

    /// [`Self::unify`] of two distinct roots with their contents.
    #[allow(clippy::too_many_arguments)]
    #[inline(always)]
    fn unify_roots(
        &mut self,
        a: u32,
        b: u32,
        ca: Content,
        cb: Content,
        ga: bool,
        gb: bool,
        depth: u32,
    ) -> Result<(), Fail> {
        use Content::*;
        match (ca, cb) {
            // A ground side absorbs nothing: the poison stays on the other side.
            (Error, _) | (_, Error) if ga || gb => Ok(()),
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
            // Against a ground type the private side is linked only once its parts unify (as
            // Elm merges after them): a failure leaves it its own root, for `expect` to poison,
            // instead of hidden under the shared node.
            (Fn(a1, a2), Fn(b1, b2)) => {
                let early = !(ga || gb);
                if early {
                    self.link(a, b);
                }
                self.unify(a1, b1, depth + 1)?;
                self.unify(a2, b2, depth + 1)?;
                if !early {
                    self.link(a, b);
                }
                Ok(())
            }
            (App(x, xs, xl), App(y, ys, yl)) if x == y && xl == yl => {
                self.unify_members(a, b, xs, ys, xl, ga || gb, depth)
            }
            (Tuple(xs, xl), Tuple(ys, yl)) if xl == yl => {
                self.unify_members(a, b, xs, ys, xl, ga || gb, depth)
            }
            (Unit, Unit) | (EmptyRecord, EmptyRecord) => {
                self.link(a, b);
                Ok(())
            }
            (Record(..), Record(..)) => self.unify_record(a, b, depth),
            _ => Err(Fail::Mismatch),
        }
    }

    /// Unifies the members `pool[xs..]` and `pool[ys..]` of two roots and links them: first
    /// when neither is ground, after the members when one is (see the `Fn` case).
    #[allow(clippy::too_many_arguments)]
    fn unify_members(
        &mut self,
        a: u32,
        b: u32,
        xs: u32,
        ys: u32,
        len: u32,
        ground: bool,
        depth: u32,
    ) -> Result<(), Fail> {
        if !ground {
            self.link(a, b);
        }
        for i in 0..len {
            let (p, q) = (self.pool[(xs + i) as usize], self.pool[(ys + i) as usize]);
            self.unify(p, q, depth + 1)?;
        }
        if ground {
            self.link(a, b);
        }
        Ok(())
    }

    /// Links two roots being unified. Against a ground one, the private side copies its
    /// structure and stays a root ([`Self::adopt`]). Otherwise the root takes the lower of the
    /// two levels: whatever reached either side reaches it (a root left at the higher level
    /// would be generalized while the lower side's binders still see it).
    fn link(&mut self, a: u32, b: u32) {
        let (ga, gb) = (self.ground[a as usize], self.ground[b as usize]);
        debug_assert!(!(ga && gb), "two shared ground nodes are never linked");
        if ga || gb {
            let (g, v) = if ga { (a, b) } else { (b, a) };
            self.adopt(v, g);
            return;
        }
        let lvl = self.level[a as usize].min(self.level[b as usize]);
        self.parent[a as usize] = b;
        self.level[b as usize] = lvl;
    }

    /// Whether two ground types are equal (memoized for the module: they never change).
    fn ground_eq(&mut self, a: u32, b: u32, depth: u32) -> bool {
        // A ground node's children may be variables bound to ground types.
        let (a, b) = (self.find(a), self.find(b));
        if a == b {
            return true;
        }
        if depth >= MAX_TYPE_DEPTH {
            return false;
        }
        let key = (a.min(b), a.max(b));
        if let Some(&eq) = self.ground_eq_memo.get(&key) {
            return eq;
        }
        self.work += 1;
        // Assumed equal while compared (a cycle cannot occur in ground types; this only
        // guards the memo).
        self.ground_eq_memo.insert(key, true);
        use Content::*;
        let eq = match (self.content[a as usize], self.content[b as usize]) {
            (Fn(a1, a2), Fn(b1, b2)) => {
                self.ground_eq(a1, b1, depth + 1) && self.ground_eq(a2, b2, depth + 1)
            }
            (App(x, xs, xl), App(y, ys, yl)) => {
                x == y
                    && xl == yl
                    && (0..xl).all(|i| {
                        let (p, q) = (self.pool[(xs + i) as usize], self.pool[(ys + i) as usize]);
                        self.ground_eq(p, q, depth + 1)
                    })
            }
            (Tuple(xs, xl), Tuple(ys, yl)) => {
                xl == yl
                    && (0..xl).all(|i| {
                        let (p, q) = (self.pool[(xs + i) as usize], self.pool[(ys + i) as usize]);
                        self.ground_eq(p, q, depth + 1)
                    })
            }
            (Unit, Unit) | (EmptyRecord, EmptyRecord) => true,
            (Record(..), Record(..)) => match (self.flatten(a, depth), self.flatten(b, depth)) {
                (Ok((sa, la, ea)), Ok((sb, lb, eb))) => {
                    la == lb
                        && (0..la).all(|i| {
                            let (f, x) = self.fpool[(sa + i) as usize];
                            let (g, y) = self.fpool[(sb + i) as usize];
                            f == g && self.ground_eq(x, y, depth + 1)
                        })
                        && self.ground_eq(ea, eb, depth + 1)
                }
                _ => false,
            },
            _ => false,
        };
        self.ground_eq_memo.insert(key, eq);
        eq
    }

    /// A record's whole row as one range of fields (sorted by rank) and the row's end. A row
    /// continued through extensions is merged into one range and stored back (the same type),
    /// so it is merged once.
    fn flatten(&mut self, v: u32, depth: u32) -> Result<(u32, u32, u32), Fail> {
        let r = self.find(v);
        let Content::Record(start, len, ext) = self.content[r as usize] else {
            return Ok((0, 0, r));
        };
        let mut tail = self.find(ext);
        if !matches!(self.content[tail as usize], Content::Record(..)) {
            return Ok((start, len, tail));
        }
        let mut fields: Vec<(Symbol, u32)> =
            self.fpool[start as usize..(start + len) as usize].to_vec();
        let mut steps = depth;
        while let Content::Record(s2, l2, e2) = self.content[tail as usize] {
            steps += 1;
            if steps >= MAX_TYPE_DEPTH {
                return Err(Fail::TooDeep);
            }
            fields.extend_from_slice(&self.fpool[s2 as usize..(s2 + l2) as usize]);
            tail = self.find(e2);
        }
        self.work += fields.len() as u64;
        // Outer segments first, and the sort is stable: a field a row repeats through its
        // extension keeps its outer occurrence (`gatherFields`, `Map.union` is left-biased).
        fields.sort_by_key(|&(f, _)| self.rank(f));
        fields.dedup_by_key(|&mut (f, _)| f);
        let fields_ground = fields.iter().all(|&(_, x)| {
            let x = self.find(x);
            self.ground[x as usize]
        });
        let start = self.fpool.len() as u32;
        let len = fields.len() as u32;
        self.fpool.extend(fields);
        self.content[r as usize] = Content::Record(start, len, tail);
        self.fields_ground[r as usize] = fields_ground;
        Ok((start, len, tail))
    }

    /// The segments of a record's row (each a sorted range of fields) and the row's end,
    /// walked without merging them.
    fn segments(
        &mut self,
        v: u32,
        out: &mut Vec<(u32, u32, bool)>,
        depth: u32,
    ) -> Result<u32, Fail> {
        let first = out.len();
        let mut nodes = std::mem::take(&mut self.seg_nodes);
        nodes.clear();
        let mut r = self.find(v);
        let mut steps = depth;
        while let Content::Record(start, len, ext) = self.content[r as usize] {
            out.push((start, len, self.fields_ground[r as usize]));
            nodes.push(r);
            r = self.find(ext);
            steps += 1;
            if steps >= MAX_TYPE_DEPTH {
                return Err(Fail::TooDeep);
            }
        }
        // A field repeated through an extension (`{ { s | x } | x }`, as phantom-type builders
        // make): merged once by `flatten`, which keeps the outer one. Each pair of segments is
        // checked from its smaller side.
        if out.len() - first > 1 && self.repeats(first, out) {
            self.seg_nodes = nodes;
            out.truncate(first);
            let (start, len, tail) = self.flatten(v, depth)?;
            let head = self.find(v);
            out.push((start, len, self.fields_ground[head as usize]));
            return Ok(tail);
        }
        self.compact_row(&mut nodes, first, out);
        self.seg_nodes = nodes;
        Ok(r)
    }

    /// Keeps a row's segment count logarithmic, as a binary counter does: while the last
    /// segment is at least as long as the one before it, the two (disjoint, sorted by rank)
    /// are merged into one range on the earlier node, which stands for the same row. A row
    /// grown one field access at a time then has O(log n) segments, each field is copied
    /// O(log n) times, and unifying with it costs O(log n) per field instead of O(n). The
    /// copies are counted as work. A ground node, and a range of ground fields, are never
    /// rewritten or copied.
    fn compact_row(&mut self, nodes: &mut Vec<u32>, first: usize, out: &mut Vec<(u32, u32, bool)>) {
        while nodes.len() >= 2 {
            let n = nodes.len();
            let ((ps, pl, pfg), (qs, ql, qfg)) = (out[first + n - 2], out[first + n - 1]);
            let (p, q) = (nodes[n - 2], nodes[n - 1]);
            // A range of ground fields is shared by every instance (an alias's, an
            // interface's): copying it would be per use, so it is never merged.
            if ql < pl || pfg || qfg || self.ground[p as usize] {
                break;
            }
            let Content::Record(_, _, ext) = self.content[q as usize] else { break };
            self.work += u64::from(pl + ql);
            let start = self.fpool.len() as u32;
            let (mut i, mut j) = (ps, qs);
            while i < ps + pl || j < qs + ql {
                let take_p = j >= qs + ql
                    || (i < ps + pl
                        && self.rank(self.fpool[i as usize].0)
                            < self.rank(self.fpool[j as usize].0));
                let k = if take_p { &mut i } else { &mut j };
                let entry = self.fpool[*k as usize];
                *k += 1;
                self.fpool.push(entry);
            }
            let fg = pfg && qfg;
            self.content[p as usize] = Content::Record(start, pl + ql, ext);
            self.fields_ground[p as usize] = fg;
            out[first + n - 2] = (start, pl + ql, fg);
            out.truncate(first + n - 1);
            nodes.pop();
        }
    }

    /// Whether two of a row's segments (`out[first..]`) share a field. The fields of every
    /// segment but the longest are marked by rank in this pass's epoch (a repeat among them
    /// shows at once), and each is looked up in the longest by binary search: the cost is the
    /// shorter segments' size times log n, so a long shared range (an alias's, an
    /// interface's) is never scanned, and a row grown one access at a time is not checked
    /// pairwise (cubic). The pass is counted as work.
    fn repeats(&mut self, first: usize, out: &[(u32, u32, bool)]) -> bool {
        let segs = &out[first..];
        let Some(longest) = (0..segs.len()).max_by_key(|&i| segs[i].1) else { return false };
        let (ls, ll, _) = segs[longest];
        self.field_epoch += 1;
        if self.field_mark.len() < self.field_rank.len() {
            self.field_mark.resize(self.field_rank.len(), 0);
        }
        for (si, &(start, len, _)) in segs.iter().enumerate() {
            if si == longest {
                continue;
            }
            self.work += u64::from(len);
            for k in start..start + len {
                let rk = self.rank(self.fpool[k as usize].0);
                let Some(mark) = self.field_mark.get_mut(rk as usize) else { return true };
                if *mark == self.field_epoch {
                    return true;
                }
                *mark = self.field_epoch;
                let big = &self.fpool[ls as usize..(ls + ll) as usize];
                if big.binary_search_by_key(&rk, |&(g, _)| self.rank(g)).is_ok() {
                    return true;
                }
            }
        }
        false
    }

    /// The larger row's fields not hit, as record nodes over sub-ranges of its segments
    /// (nothing copied), ending in `tail`.
    fn row_rest(&mut self, segs: &[(u32, u32, bool)], hits: &[Vec<u32>], tail: u32) -> u32 {
        let mut t = tail;
        for (&(start, len, fg), hit) in segs.iter().zip(hits).rev() {
            let mut end = len;
            for &h in hit.iter().rev() {
                if end > h + 1 {
                    t = self.sub_record(start + h + 1, end - h - 1, t, fg);
                }
                end = h;
            }
            if end > 0 {
                t = self.sub_record(start, end, t, fg);
            }
        }
        t
    }

    /// Records unify as rows (`Unify.hs` `unifyRecord`): the rows' ends first, then the shared
    /// fields in name order, every one tried. The shared fields are found from the smaller
    /// side by binary search in each segment of the larger; the larger side's own fields stay
    /// sub-ranges of its segments, so a merge costs the smaller side.
    fn unify_record(&mut self, a: u32, b: u32, depth: u32) -> Result<(), Fail> {
        let (raw_a, raw_b) = (self.content[a as usize], self.content[b as usize]);
        // The same leading fields (instances of one shared range): only the rest of the rows
        // differ, so nothing is searched.
        let ground = self.ground[a as usize] || self.ground[b as usize];
        if let (Content::Record(sa, la, ea), Content::Record(sb, lb, eb)) = (raw_a, raw_b)
            && (sa, la) == (sb, lb)
        {
            if !ground {
                self.link(a, b);
            }
            self.unify(ea, eb, depth + 1)?;
            if ground {
                self.link(a, b);
            }
            return Ok(());
        }
        let (level_a, level_b) = (self.level[a as usize], self.level[b as usize]);
        let (mut segs_a, mut segs_b) = (Vec::new(), Vec::new());
        let ta = self.segments(a, &mut segs_a, depth)?;
        let tb = self.segments(b, &mut segs_b, depth)?;
        let total =
            |segs: &[(u32, u32, bool)]| segs.iter().map(|&(_, l, _)| u64::from(l)).sum::<u64>();
        let (la, lb) = (total(&segs_a), total(&segs_b));
        let root_is_a = self.ground[a as usize];
        let (fga, fgb) = (self.fields_ground[a as usize], self.fields_ground[b as usize]);
        // (Against a ground row, linked only on success: see `unify_members`.)
        if !ground {
            self.link(a, b);
        }
        let a_small = la <= lb;
        let (small_segs, large_segs) =
            if a_small { (&segs_a, &segs_b) } else { (&segs_b, &segs_a) };
        let mut small: Vec<(Symbol, u32)> = small_segs
            .iter()
            .flat_map(|&(s, l, _)| self.fpool[s as usize..(s + l) as usize].iter().copied())
            .collect();
        if small_segs.len() > 1 {
            small.sort_by_key(|&(f, _)| self.rank(f));
        }
        self.work += small.len() as u64 * large_segs.len() as u64;
        let mut shared: Vec<(u32, u32)> = Vec::new();
        let mut uniq_small: Vec<(Symbol, u32)> = Vec::new();
        let mut hits: Vec<Vec<u32>> = vec![Vec::new(); large_segs.len()];
        for &(f, v) in &small {
            let rk = self.rank(f);
            let found = large_segs.iter().enumerate().find_map(|(si, &(s, l, _))| {
                let seg = &self.fpool[s as usize..(s + l) as usize];
                seg.binary_search_by_key(&rk, |&(g, _)| self.rank(g))
                    .ok()
                    .map(|j| (si, j, seg[j].1))
            });
            match found {
                Some((si, j, w)) => {
                    shared.push((v, w));
                    hits[si].push(j as u32);
                }
                None => uniq_small.push((f, v)),
            }
        }
        let large_total = if a_small { lb } else { la };
        let large_unique = large_total > shared.len() as u64;
        let (u1, u2) = if a_small {
            (!uniq_small.is_empty(), large_unique)
        } else {
            (large_unique, !uniq_small.is_empty())
        };
        let large_segs = large_segs.clone();
        // Side `mine` (true: a) own fields over `tail`.
        let mut rest = |inf: &mut Self, mine: bool, tail: u32| {
            if mine == a_small {
                inf.record(std::mem::take(&mut uniq_small), tail)
            } else {
                inf.row_rest(&large_segs, &hits, tail)
            }
        };
        // When one side's fields are all the other's, either side's own row (its end now
        // bound) is the merged one: the one with a shared ground range is kept, so the next
        // instance of it unifies by range (above).
        let merged = match (u1, u2) {
            (false, false) => {
                self.unify(ta, tb, depth + 1)?;
                None
            }
            (false, true) => {
                let sub = rest(self, false, tb);
                self.unify(ta, sub, depth + 1)?;
                (fga && !fgb).then_some((raw_a, true))
            }
            (true, false) => {
                let sub = rest(self, true, ta);
                self.unify(sub, tb, depth + 1)?;
                if fgb && !fga { Some((raw_b, true)) } else { Some((raw_a, fga)) }
            }
            (true, true) => {
                let ext = self.fresh(Content::Flex(None));
                let sub1 = rest(self, true, ext);
                let sub2 = rest(self, false, ext);
                self.unify(ta, sub2, depth + 1)?;
                self.unify(sub1, tb, depth + 1)?;
                // Every field: the larger side's own row, its end now bound to the smaller
                // side's own fields (no segment rebuilt).
                if a_small { Some((raw_b, fgb)) } else { Some((raw_a, fga)) }
            }
        };
        let mut failed = None;
        for (x, y) in shared {
            if let Err(f) = self.unify(x, y, depth + 1) {
                failed.get_or_insert(f);
            }
        }
        if let Some(f) = failed {
            return Err(f);
        }
        if ground {
            self.link(a, b);
        }
        let root = if root_is_a { a } else { b };
        if let Some((content, fields_ground)) = merged
            && !self.ground[root as usize]
        {
            self.content[root as usize] = content;
            self.fields_ground[root as usize] = fields_ground;
        }
        // The merged row's own fields came from one side only: if the other was at a lower
        // level, they are lowered to it too (pairs of shared fields were, by their unifying).
        if !self.ground[root as usize] && (level_a != level_b) {
            let lvl = level_a.min(level_b);
            self.new_walk();
            self.lower(root, lvl, depth, true)?;
        }
        Ok(())
    }

    /// Unifies and reports a failure at `at`; the parts become `Error` so it is reported once.
    fn expect(&mut self, actual: u32, expected: u32, at: (u32, u32)) {
        // Past the budget nothing is unified: both sides become `Error`, so a type left
        // unsolved is shown as unknown (`?`), not as a variable it never was.
        if self.over_budget(at) {
            self.poison(actual);
            self.poison(expected);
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

    /// Whether the work budget is spent; then the `Limit` is reported at `at` (once).
    fn over_budget(&mut self, at: (u32, u32)) -> bool {
        let over = self.work > self.budget;
        if over {
            self.limit(codes::WORK_LIMIT, at, "type inference exceeded its work budget");
        }
        over
    }

    /// Fresh flexible variables for a declaration's parameters, each classed by its name (a
    /// parameter named like a class keeps it, `Solve.hs` `nameToContent`).
    fn class_params(&mut self, params: &[Symbol]) -> Vec<u32> {
        params
            .iter()
            .map(|&p| {
                let class = Class::of_name(self.interner.resolve(p));
                self.fresh(Content::Flex(class))
            })
            .collect()
    }

    fn poison(&mut self, v: u32) {
        let r = self.find(v);
        // A private node never has a ground parent (`adopt`): its class's own root is
        // poisoned; a shared ground type stays intact (other uses never see this failure).
        debug_assert!(v == r || !self.ground[r as usize], "a private node under a ground one");
        if !self.ground[r as usize] {
            self.content[r as usize] = Content::Error;
        }
    }

    // ---- annotations, generalization, instantiation ----

    fn annotation_type(&mut self, ann: AnnId, rigids: &mut HashMap<Symbol, u32>) -> u32 {
        match self.hir.anns[ann] {
            AnnKind::Var(name) => self.var_type(name, rigids),
            // A union applied to arguments, or an alias expanded (this module's or, through
            // its interface, an imported one's).
            AnnKind::App { head, args } => {
                let g = self.hir.heads[head as usize];
                if g.item.kind() == ItemKind::Alias {
                    return self.alias_type(ann, g, args, rigids);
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
                self.node(Content::Tuple(start, len))
            }
            // Built as nodes, so a variable-free annotation is ground (shared safely). The
            // arrows are a spine with no syntactic limit (`a -> b -> …`), walked iteratively
            // (architecture, "Spines"); one longer than the type-depth limit is that Limit.
            AnnKind::Arrow(..) => {
                let hir = self.hir;
                let mut args = Vec::new();
                let mut last = ann;
                while let AnnKind::Arrow(a, b) = hir.anns[last] {
                    args.push(a);
                    last = b;
                    if args.len() as u32 >= MAX_TYPE_DEPTH {
                        self.limit(
                            codes::TYPE_DEPTH_LIMIT,
                            hir.ann_span[ann],
                            "this type is nested more than 10,000 levels deep",
                        );
                        return self.fresh(Content::Error);
                    }
                }
                let types: Vec<u32> =
                    args.iter().map(|&a| self.annotation_type(a, rigids)).collect();
                let mut t = self.annotation_type(last, rigids);
                for &a in types.iter().rev() {
                    t = self.node(Content::Fn(a, t));
                }
                t
            }
            AnnKind::Unit => self.unit_node,
            AnnKind::Record { fields, ext } => {
                let hir = self.hir;
                let fs: Vec<(Symbol, u32)> = hir
                    .extra(fields)
                    .chunks(2)
                    .filter_map(|p| match p {
                        [f, a] => Some((Symbol::from_raw(*f), *a)),
                        _ => None,
                    })
                    .collect();
                let fs: Vec<(Symbol, u32)> = fs
                    .into_iter()
                    .map(|(f, a)| (f, self.annotation_type(AnnId(a), rigids)))
                    .collect();
                let tail = if ext == u32::MAX {
                    self.empty_record
                } else {
                    self.var_type(Symbol::from_raw(ext), rigids)
                };
                self.extended(fs, tail, hir.ann_span[ann])
            }
            AnnKind::Error => self.fresh(Content::Error),
        }
    }

    /// A definition's annotation: within it, an alias applied to the same arguments twice is
    /// one node (`f : R a -> R a`: an instance's parameter and result share their row).
    fn header_annotation(&mut self, ann: AnnId, rigids: &mut HashMap<Symbol, u32>) -> u32 {
        self.share_expansions = true;
        self.alias_scope.clear();
        let t = self.annotation_type(ann, rigids);
        self.share_expansions = false;
        self.alias_scope.clear();
        t
    }

    /// An annotation variable: the one `rigids` maps its name to, or a new rigid variable.
    fn var_type(&mut self, name: Symbol, rigids: &mut HashMap<Symbol, u32>) -> u32 {
        if let Some(&v) = rigids.get(&name) {
            return v;
        }
        let class = Class::of_name(self.interner.resolve(name));
        let v = self.fresh(Content::Rigid(name, class));
        rigids.insert(name, v);
        v
    }

    /// `{ ext | fields }` where `ext` is a type: a variable or the poison type extends the
    /// record, a record (an extensible alias applied to a record) is merged into it, the
    /// written fields winning (`gatherFields`), and anything else is the bad-extension error.
    fn extended(&mut self, fields: Vec<(Symbol, u32)>, ext: u32, at: (u32, u32)) -> u32 {
        let e = self.find(ext);
        match self.content[e as usize] {
            Content::Flex(_) | Content::Rigid(..) | Content::Error | Content::EmptyRecord => {
                self.record(fields, e)
            }
            Content::Record(..) => {
                let Ok((start, len, tail)) = self.flatten(e, 0) else {
                    return self.fresh(Content::Error);
                };
                let mut all = fields;
                for k in start..start + len {
                    let (f, x) = self.fpool[k as usize];
                    if !all.iter().any(|&(g, _)| g == f) {
                        all.push((f, x));
                    }
                }
                self.record(all, tail)
            }
            _ => {
                self.report(
                    codes::BAD_EXTENSION,
                    at,
                    "this record is extended by a type that is not a record",
                );
                self.fresh(Content::Error)
            }
        }
    }

    /// One of the module's aliases applied to `args`: its body with the parameters replaced
    /// by the arguments' types. A nullary alias is expanded once and shared (it is ground).
    fn alias_type(
        &mut self,
        ann: AnnId,
        g: nuni_ir::GlobalRef,
        args: nuni_ir::Range,
        rigids: &mut HashMap<Symbol, u32>,
    ) -> u32 {
        let hir = self.hir;
        if g.module != hir.module {
            return self.import_alias(g, args, rigids);
        }
        let idx = g.item.index();
        let Some(decl) = hir.aliases.get(idx as usize) else { return self.fresh(Content::Error) };
        let arg_types: Vec<u32> =
            hir.extra(args).iter().map(|&a| self.annotation_type(AnnId(a), rigids)).collect();
        let key: Vec<u32> = arg_types.iter().map(|&t| self.find(t)).collect();
        if let Some(&v) = self.alias_memo.get(&(idx, key.clone())) {
            return v;
        }
        if self.share_expansions
            && let Some(&v) = self.alias_scope.get(&(idx, key.clone()))
        {
            return v;
        }
        self.work += 1;
        if self.over_budget(hir.ann_span[ann]) {
            return self.fresh(Content::Error);
        }
        let mut names: HashMap<Symbol, u32> =
            decl.params.iter().copied().zip(arg_types.iter().copied()).collect();
        let t = self.annotation_type(decl.body, &mut names);
        // A poisoned expansion is not shared (its uses fail independently).
        let root = self.find(t);
        if self.ground[root as usize] {
            self.alias_memo.insert((idx, key), t);
        } else if self.share_expansions && !matches!(self.content[root as usize], Content::Error) {
            self.alias_scope.insert((idx, key), t);
        }
        t
    }

    /// Marks every variable above `outer` in the structure of `v` generic.
    fn generalize(&mut self, v: u32, outer: u32, depth: u32) {
        if depth >= MAX_TYPE_DEPTH {
            return;
        }
        let r = self.find(v);
        if self.ground[r as usize] || self.visited(r) {
            return;
        }
        let lvl = self.level[r as usize];
        let own = lvl == GENERIC || lvl > outer;
        if own {
            self.level[r as usize] = GENERIC;
        }
        let content = self.content[r as usize];
        let mut all_ground = matches!(
            content,
            Content::Fn(..)
                | Content::App(..)
                | Content::Tuple(..)
                | Content::Record(..)
                | Content::Unit
                | Content::EmptyRecord
        );
        let mut i = self.first_child(r);
        while let Some(c) = self.child(content, i) {
            self.generalize(c, outer, depth + 1);
            let cr = self.find(c);
            all_ground &= self.ground[cr as usize];
            i += 1;
        }
        // This definition's own structure with no variable below it becomes ground: shared
        // by every instance, never copied (a private class root that adopted a ground node's
        // content, and the structure built over such roots, would otherwise be copied at
        // every use, doubling per level of `x_k = ( x_(k-1), x_(k-1) )`). Nothing outside the
        // definition reaches it but through its instances.
        if own && all_ground {
            self.ground[r as usize] = true;
            self.level[r as usize] = 0;
            if matches!(content, Content::Record(..)) {
                self.fields_ground[r as usize] = true;
            }
        }
    }

    /// The generic variables of `v`'s structure, in preorder of first occurrence.
    fn generic_vars(&mut self, v: u32, out: &mut Vec<u32>, depth: u32) {
        self.work += 1;
        if depth >= MAX_TYPE_DEPTH {
            return;
        }
        let r = self.find(v);
        if self.ground[r as usize] || self.visited(r) {
            return;
        }
        // A row that repeats a field is merged first (the outer field kept, as `freeze` does),
        // so a variable only the dropped field had is not a quantifier. (Quantifier lists are
        // recorded once, at generalization, so this cannot reorder a later use's row.)
        let chained = match self.content[r as usize] {
            Content::Record(_, _, ext) => {
                let e = self.find(ext);
                matches!(self.content[e as usize], Content::Record(..))
            }
            _ => false,
        };
        if chained {
            let mut segs = Vec::new();
            if self.segments(r, &mut segs, depth).is_err() {
                return;
            }
        }
        match self.content[r as usize] {
            Content::Flex(_) | Content::Rigid(..) => {
                if self.level[r as usize] == GENERIC {
                    out.push(r);
                }
            }
            other => {
                let mut i = self.first_child(r);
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
            // Ground fields are shared, so their range is reused (no copy per use).
            Content::Record(start, len, ext) if self.fields_ground[r as usize] => {
                let ext = self.instantiate(ext, depth + 1);
                let v = self.fresh(Content::Record(start, len, ext));
                self.fields_ground[v as usize] = true;
                v
            }
            Content::Record(start, len, ext) => {
                let fields: Vec<(Symbol, u32)> = (start..start + len)
                    .map(|k| {
                        let (f, x) = self.fpool[k as usize];
                        (f, self.instantiate(x, depth + 1))
                    })
                    .collect();
                let ext = self.instantiate(ext, depth + 1);
                let start = self.fpool.len() as u32;
                self.fpool.extend(fields);
                self.fresh(Content::Record(start, len, ext))
            }
            other => self.fresh(other),
        };
        self.set_copy(r, copy);
        copy
    }

    /// A use `e` of generalized local `l`: instantiates the generic variables recorded at its
    /// generalization (its `local_quant`).
    /// The rigid type of `b` while its own annotated body is checked: a use there has no
    /// row (recheck: the scheme's type itself).
    fn own_type(&self, b: Binder) -> Option<u32> {
        self.checking.iter().rev().find(|&&(c, _)| c == b).map(|&(_, t)| t)
    }

    fn use_local(&mut self, e: ExprId, l: LocalId) -> u32 {
        let vars = self.gen_vars(self.local_gen[l]);
        self.instance(e, self.local_var[l], &vars)
    }

    /// A fresh instance of `v` with `vars` (its generic variables) copied, recorded as `e`'s
    /// row.
    fn instance(&mut self, e: ExprId, v: u32, vars: &[u32]) -> u32 {
        self.instance_at(Some(e), v, vars)
    }

    /// [`Infer::instance`], with no row when `e` is `None` (an effect manager's check).
    fn instance_at(&mut self, e: Option<ExprId>, v: u32, vars: &[u32]) -> u32 {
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
        if let Some(e) = e
            && !fresh.is_empty()
        {
            self.inst.push((e, fresh));
        }
        self.instantiate(v, 0)
    }

    /// Checks `body` (an annotated definition's type, `ann`) against rigid copies of the
    /// annotation's generic variables, with their names in scope as rigid (RTV) while it is
    /// checked. Returns the skolems.
    fn check_annotated(
        &mut self,
        binder: Binder,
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
        self.checking.push((binder, expected));
        let bt = body(self);
        self.checking.pop();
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

    /// An expression's type. Calls are walked iteratively (architecture, "Spines"): an
    /// operator chain of n terms is n nested calls with no syntactic limit, so the calls in a
    /// call's function or argument position are taken from an explicit stack; every other
    /// form recurses, bounded by the CST's nesting limit. The order is Elm's `constrainCall`,
    /// argument by argument: the function's type, then each argument's, the function against
    /// `p -> r` and the argument against `p` (a failing argument poisons its own class, I6).
    fn expr(&mut self, e: ExprId) -> u32 {
        /// A call being checked: the next child to walk (0 the function, k the k-th argument)
        /// and the function type so far.
        struct Frame {
            call: ExprId,
            next: usize,
            f: u32,
        }
        let hir = self.hir;
        let mut stack: Vec<Frame> = Vec::new();
        let mut cur = e;
        loop {
            // Descend to the first non-call child.
            let mut val = match hir.exprs[cur] {
                ExprKind::Call { func, .. } => {
                    stack.push(Frame { call: cur, next: 0, f: NONE });
                    cur = func;
                    continue;
                }
                _ => self.expr_here(cur),
            };
            // Ascend: hand `val` to the call waiting for it.
            loop {
                let Some(top) = stack.last_mut() else { return val };
                let ExprKind::Call { func, args } = hir.exprs[top.call] else {
                    unreachable!("only calls are stacked")
                };
                let argv = hir.extra(args);
                if top.next == 0 {
                    top.f = val;
                } else {
                    let a = ExprId(argv[top.next - 1]);
                    let (call, f) = (top.call, top.f);
                    let p = self.fresh(Content::Flex(None));
                    let r = self.fresh(Content::Flex(None));
                    let want = self.fresh(Content::Fn(p, r));
                    // From the function to the argument, whichever comes first (an operator's
                    // left operand precedes it).
                    let (fs, xs) = (hir.expr_span[func], hir.expr_span[a]);
                    let at_arg = (fs.0.min(xs.0), fs.1.max(xs.1));
                    self.expect(f, want, at_arg);
                    self.expect(val, p, at_arg);
                    let top = stack.last_mut().expect("the call is still on the stack");
                    debug_assert_eq!(top.call, call);
                    top.f = r;
                }
                let top = stack.last_mut().expect("the call is still on the stack");
                top.next += 1;
                if top.next <= argv.len() {
                    cur = ExprId(argv[top.next - 1]);
                    break;
                }
                let Frame { call, f, .. } = stack.pop().expect("a call");
                self.expr_var[call] = f;
                val = f;
            }
        }
    }

    fn expr_here(&mut self, e: ExprId) -> u32 {
        let at = self.hir.expr_span[e];
        let v = match self.hir.exprs[e] {
            ExprKind::Literal(Literal::Int) => self.fresh(Content::Flex(Some(Class::Number))),
            ExprKind::Literal(Literal::Float) => self.app(TyCon::FLOAT, &[]),
            ExprKind::Literal(Literal::String) => self.app(TyCon::STRING, &[]),
            ExprKind::Literal(Literal::Char) => self.app(TyCon::CHAR, &[]),
            ExprKind::Literal(Literal::Unit) => self.unit_node,
            ExprKind::Local(l) => match self.local_var[l] {
                NONE => self.fresh(Content::Error),
                _ if let Some(t) = self.own_type(Binder::Local(l)) => t,
                _ if self.local_poly[l] => self.use_local(e, l),
                v => v,
            },
            ExprKind::Global(g) if matches!(g.item.kind(), ItemKind::Ctor | ItemKind::Alias) => {
                self.ctor_use(e, g)
            }
            ExprKind::Global(g) if g.module != self.hir.module => self.import_value(e, g, at),
            ExprKind::Global(g) if g.item.index() as usize >= self.hir.defs.len() => {
                let k = g.item.index() as usize - self.hir.defs.len();
                match self.other_var.get(k) {
                    Some(&v) => {
                        let vars = self.gen_vars(self.other_gen[k]);
                        self.instance(e, v, &vars)
                    }
                    None => self.fresh(Content::Error),
                }
            }
            ExprKind::Global(g) => {
                debug_assert_eq!(g.item.kind(), ItemKind::Value);
                let def = DefIndex(g.item.index());
                let dv = self.def_var[def];
                if self.over_budget(at) {
                    self.fresh(Content::Error)
                } else if let Some(t) = self.own_type(Binder::Def(def)) {
                    t
                } else if self.def_done[def] {
                    let vars = self.gen_vars(self.def_gen[def]);
                    self.instance(e, dv, &vars)
                } else {
                    dv
                }
            }
            ExprKind::Lambda { params, body } => self.function_type(params, body),
            ExprKind::Call { .. } => unreachable!("calls are walked by `expr`"),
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
            // `{ f = e, … }`: a closed record of the fields' types.
            ExprKind::Record(r) => {
                let hir = self.hir;
                let fields: Vec<(Symbol, u32)> = hir
                    .extra(r)
                    .chunks(2)
                    .filter_map(|p| match p {
                        [f, x] => Some((Symbol::from_raw(*f), *x)),
                        _ => None,
                    })
                    .collect::<Vec<_>>();
                // In name order, as Elm's `Map` of fields is constrained.
                let mut fields = fields;
                fields.sort_by_key(|&(f, _)| self.rank(f));
                let fields: Vec<(Symbol, u32)> =
                    fields.into_iter().map(|(f, x)| (f, self.expr(ExprId(x)))).collect();
                if fields.is_empty() {
                    self.empty_record
                } else {
                    self.record(fields, self.empty_record)
                }
            }
            // `e.f`: `e` is `{ f : a | r }`, and the access is `a` (`constrain`, `Access`).
            ExprKind::Access { record, field } => {
                let fv = self.fresh(Content::Flex(None));
                let ext = self.fresh(Content::Flex(None));
                let want = self.record(vec![(field, fv)], ext);
                let rv = self.expr(record);
                self.expect(rv, want, self.hir.expr_span[record]);
                fv
            }
            // `.f : { f : a | r } -> a`.
            ExprKind::Accessor(field) => {
                let fv = self.fresh(Content::Flex(None));
                let ext = self.fresh(Content::Flex(None));
                let r = self.record(vec![(field, fv)], ext);
                self.fresh(Content::Fn(r, fv))
            }
            // `{ r | f = e }` (`constrainUpdate`): `r` is `{ f : t | ext }` with each `t` the new
            // value's type, so an update keeps every field's type.
            ExprKind::Update { record, fields } => {
                let hir = self.hir;
                let mut pairs: Vec<(Symbol, ExprId)> = hir
                    .extra(fields)
                    .chunks(2)
                    .filter_map(|p| match p {
                        [f, x] => Some((Symbol::from_raw(*f), ExprId(*x))),
                        _ => None,
                    })
                    .collect();
                // In name order, as Elm's `Map` of updates is constrained.
                pairs.sort_by_key(|&(f, _)| self.rank(f));
                let ext = self.fresh(Content::Flex(None));
                let vars: Vec<u32> =
                    pairs.iter().map(|_| self.fresh(Content::Flex(None))).collect();
                let fields_type = self
                    .record(pairs.iter().map(|&(f, _)| f).zip(vars.iter().copied()).collect(), ext);
                let rec = self.fresh(Content::Flex(None));
                self.expect(rec, fields_type, at);
                let rv = self.expr(record);
                self.expect(rv, rec, hir.expr_span[record]);
                for (&(_, x), &v) in pairs.iter().zip(&vars) {
                    let xv = self.expr(x);
                    self.expect(xv, v, hir.expr_span[x]);
                }
                rec
            }
            ExprKind::Error => self.fresh(Content::Error),
        };
        self.expr_var[e] = v;
        v
    }

    /// A use of one of the module's union constructors: its arguments' types (from the
    /// union's declaration, over fresh copies of the union's parameters) folded into arrows
    /// around the union applied to those copies. The copies are the use's `inst` row, in the
    /// union's parameter order. An imported constructor comes from its module's interface.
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

    /// A record alias's constructor (`Point 1 2`): over fresh copies of the alias's parameters,
    /// its fields' types in declaration order, and the record.
    fn alias_ctor_parts(&mut self, k: u32) -> Option<(Vec<u32>, Vec<u32>, u32)> {
        let hir = self.hir;
        let decl = hir.aliases.get(k as usize)?;
        let order = decl.record_fields.as_ref()?;
        let params = self.class_params(&decl.params);
        let mut names: HashMap<Symbol, u32> =
            decl.params.iter().copied().zip(params.iter().copied()).collect();
        let record = self.annotation_type(decl.body, &mut names);
        let (start, len, _) = self.flatten(record, 0).ok()?;
        let mut args = Vec::with_capacity(order.len());
        for &f in order {
            let rk = self.rank(f);
            let range = &self.fpool[start as usize..(start + len) as usize];
            let j = range.binary_search_by_key(&rk, |&(g, _)| self.rank(g)).ok()?;
            args.push(range[j].1);
        }
        Some((params, args, record))
    }

    /// A constructor at a fresh instance: the copies of its union's parameters (classed by
    /// name, `nameToFlex`), its argument types over them, and the union applied to them; an
    /// imported constructor's from its interface, a record alias's from its fields.
    fn ctor_parts(&mut self, g: nuni_ir::GlobalRef) -> Option<(Vec<u32>, Vec<u32>, u32)> {
        if g.module != self.hir.module {
            return self.import_ctor_parts(g);
        }
        if g.item.kind() == ItemKind::Alias {
            return self.alias_ctor_parts(g.item.index());
        }
        if g.item.kind() != ItemKind::Ctor {
            return None;
        }
        let (u, k) = self.ctor_of[g.item.index() as usize];
        let hir = self.hir;
        let union = &hir.unions[u];
        let params = self.class_params(&union.params);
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

    // ---- imports ----

    /// Whether each type of module `m`'s interface table reaches no variable: one pass, as
    /// children precede parents in every table.
    fn ground_of(&mut self, m: ModuleId, t: TypeId) -> bool {
        self.ground_bits(m, t).0
    }

    /// [`Infer::ground_of`], and for a record whether its fields all are ground.
    fn ground_bits(&mut self, m: ModuleId, t: TypeId) -> (bool, bool) {
        self.ifaces[&m].types.ground_bits(t)
    }

    /// Converts type `t` of module `m`'s interface. Its variables are `subst`'s (quantifiers,
    /// or a union's or alias's parameters by name); ground parts are converted once per module
    /// and shared, the rest per use (`memo`, so a shared subterm stays shared).
    fn import_type(&mut self, m: ModuleId, t: TypeId, subst: &Subst, depth: u32) -> u32 {
        let ground = self.ground_of(m, t);
        if ground && let Some(&v) = self.conv_ground.get(&(m, t)) {
            return v;
        }
        // This use's conversion of `t`, if made (quantifiers are set at its start).
        if self.imp_mark[t.0 as usize] == self.imp_epoch {
            return self.imp_val[t.0 as usize];
        }
        if depth >= MAX_TYPE_DEPTH {
            return self.fresh(Content::Error);
        }
        // I5: each imported node converted (a ground one once per module, the rest per use)
        // brings its own allowance, as a node of the module does, for itself and each of its
        // children (walks over it follow edges: a record's fields may share one variable).
        // An import's size is not the module's to pay for.
        self.work += 1;
        let table: &'a TypeTable = &self.ifaces[&m].types;
        let edges = match table.view(t) {
            TypeView::Fn(..) => 2,
            TypeView::App(_, xs) | TypeView::Tuple(xs) => xs.len() as u64,
            TypeView::Record { fields, .. } => fields.len() as u64 + 1,
            _ => 0,
        };
        self.budget += 64 * (1 + edges);
        let v = match table.view(t) {
            TypeView::Var { name, .. } => match subst.get(name) {
                Some(v) => v,
                None => self.fresh(Content::Error),
            },
            TypeView::Error => self.fresh(Content::Error),
            TypeView::Unit => self.unit_node,
            TypeView::Alias { actual, .. } => self.import_type(m, actual, subst, depth + 1),
            TypeView::Fn(a, b) => {
                let a = self.import_type(m, a, subst, depth + 1);
                let b = self.import_type(m, b, subst, depth + 1);
                self.node(Content::Fn(a, b))
            }
            TypeView::App(c, xs) => {
                let xs: Vec<u32> =
                    xs.iter().map(|&x| self.import_type(m, x, subst, depth + 1)).collect();
                self.app(c, &xs)
            }
            TypeView::Tuple(xs) => {
                let xs: Vec<u32> =
                    xs.iter().map(|&x| self.import_type(m, x, subst, depth + 1)).collect();
                let (start, len) = self.range(&xs);
                self.node(Content::Tuple(start, len))
            }
            TypeView::Record { fields, ext, .. } => {
                let tail = match ext {
                    Some(e) => self.import_type(m, e, subst, depth + 1),
                    None => self.empty_record,
                };
                if fields.is_empty() {
                    tail
                } else if self.ground_bits(m, t).1 {
                    // Ground fields: one range for every use (an instance unifies by range).
                    let (start, len) = match self.conv_fields.get(&(m, t)) {
                        Some(&r) => r,
                        None => {
                            let fs: Vec<(Symbol, u32)> = fields
                                .iter()
                                .map(|&(f, x)| (f, self.import_type(m, x, subst, depth + 1)))
                                .collect();
                            let r = self.record(fs, self.empty_record);
                            let Content::Record(start, len, _) = self.content[r as usize] else {
                                unreachable!("a record of fields")
                            };
                            self.conv_fields.insert((m, t), (start, len));
                            (start, len)
                        }
                    };
                    self.sub_record(start, len, tail, true)
                } else {
                    let fs: Vec<(Symbol, u32)> = fields
                        .iter()
                        .map(|&(f, x)| (f, self.import_type(m, x, subst, depth + 1)))
                        .collect();
                    self.record(fs, tail)
                }
            }
        };
        if ground {
            self.conv_ground.insert((m, t), v);
        } else {
            self.imp_mark[t.0 as usize] = self.imp_epoch;
            self.imp_val[t.0 as usize] = v;
        }
        v
    }

    /// Starts one use's conversion of types of module `m`'s interface: a new generation of
    /// the per-`TypeId` scratch, which holds the use's conversions (a shared subterm converted
    /// once) and, set first, its quantifiers' fresh variables. No map is built per use.
    fn begin_import(&mut self, m: ModuleId) {
        self.imp_epoch += 1;
        let n = self.ifaces[&m].types.len();
        if self.imp_mark.len() < n {
            self.imp_mark.resize(n, 0);
            self.imp_val.resize(n, 0);
        }
    }

    /// A use of another module's value: a fresh instance of its scheme, the quantifiers'
    /// copies recorded as the use's row (in scheme order).
    fn import_value(&mut self, e: ExprId, g: nuni_ir::GlobalRef, at: (u32, u32)) -> u32 {
        let Some(&iface) = self.ifaces.get(&g.module) else { return self.fresh(Content::Error) };
        let Some(value) = iface.values.get(g.item.index() as usize) else {
            return self.fresh(Content::Error);
        };
        if self.over_budget(at) {
            return self.fresh(Content::Error);
        }
        let quants = iface.quantifiers(value.scheme);
        let fresh: Vec<u32> = quants
            .iter()
            .map(|&q| {
                let class = match iface.types.view(q) {
                    TypeView::Var { class, .. } => class,
                    _ => None,
                };
                self.fresh(Content::Flex(class))
            })
            .collect();
        self.begin_import(g.module);
        for (&q, &f) in quants.iter().zip(&fresh) {
            self.imp_mark[q.0 as usize] = self.imp_epoch;
            self.imp_val[q.0 as usize] = f;
        }
        let subst = Subst { names: &[], vars: &[] };
        let t = self.import_type(g.module, value.scheme.ty, &subst, 0);
        if !fresh.is_empty() {
            self.inst.push((e, fresh));
        }
        t
    }

    /// Another module's constructor (a union's, or a record alias's) at a fresh instance, as
    /// [`Infer::ctor_parts`].
    fn import_ctor_parts(&mut self, g: nuni_ir::GlobalRef) -> Option<(Vec<u32>, Vec<u32>, u32)> {
        let iface = *self.ifaces.get(&g.module)?;
        let (params, arg_types, con_params): (&[Symbol], Vec<TypeId>, Option<Symbol>) =
            match g.item.kind() {
                ItemKind::Ctor => {
                    let ctor = iface.ctors.get(g.item.index() as usize)?;
                    let union = iface.unions.get(ctor.union as usize)?;
                    (&union.params, ctor.args.clone(), Some(union.name))
                }
                ItemKind::Alias => {
                    let alias = iface.aliases.get(g.item.index() as usize)?;
                    let order = alias.record_fields.as_ref()?;
                    let TypeView::Record { fields, .. } =
                        iface.types.view(unalias(&iface.types, alias.body))
                    else {
                        return None;
                    };
                    let args = order
                        .iter()
                        .map(|&f| {
                            fields.binary_search_by_key(&f, |&(n, _)| n).ok().map(|i| fields[i].1)
                        })
                        .collect::<Option<Vec<_>>>()?;
                    (&alias.params, args, None)
                }
                _ => return None,
            };
        let vars = self.class_params(params);
        let subst = Subst { names: params, vars: &vars };
        self.begin_import(g.module);
        let args: Vec<u32> =
            arg_types.iter().map(|&a| self.import_type(g.module, a, &subst, 0)).collect();
        let result = match con_params {
            Some(name) => {
                let con = TyCon {
                    author: iface.canonical.author,
                    project: iface.canonical.project,
                    module: iface.canonical.module,
                    name,
                };
                self.app(con, &vars)
            }
            None => {
                let alias = &iface.aliases[g.item.index() as usize];
                self.import_type(g.module, alias.body, &subst, 0)
            }
        };
        Some((vars, args, result))
    }

    /// Another module's alias applied to annotations: its body with the parameters replaced.
    fn import_alias(
        &mut self,
        g: nuni_ir::GlobalRef,
        args: nuni_ir::Range,
        rigids: &mut HashMap<Symbol, u32>,
    ) -> u32 {
        let Some(&iface) = self.ifaces.get(&g.module) else { return self.fresh(Content::Error) };
        let Some(alias) = iface.aliases.get(g.item.index() as usize) else {
            return self.fresh(Content::Error);
        };
        let hir = self.hir;
        let arg_types: Vec<u32> =
            hir.extra(args).iter().map(|&a| self.annotation_type(AnnId(a), rigids)).collect();
        let subst = Subst { names: &alias.params, vars: &arg_types };
        self.begin_import(g.module);
        self.import_type(g.module, alias.body, &subst, 0)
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
            PatKind::Literal(Literal::Unit) | PatKind::Unit => self.unit_node,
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
            // `h :: t` chains are a spine (architecture, "Spines"): the conses are walked
            // iteratively, each head against the element type, then the last tail and each
            // cons's tail against its list type, innermost first.
            PatKind::Cons(..) => {
                let mut conses: Vec<(PatId, u32)> = Vec::new();
                let mut q = p;
                while let PatKind::Cons(head, tail) = hir.pats[q] {
                    let elem = self.fresh(Content::Flex(None));
                    let list = self.app(TyCon::LIST, &[elem]);
                    let hv = self.pattern(head);
                    self.expect(hv, elem, hir.pat_span[head]);
                    conses.push((q, list));
                    q = tail;
                }
                let mut tv = self.pattern(q);
                let mut tail = q;
                for &(c, list) in conses.iter().rev() {
                    self.expect(tv, list, hir.pat_span[tail]);
                    // The outer conses record their types here; `p`'s is recorded below.
                    if c != p {
                        self.pat_var[c] = list;
                    }
                    tv = list;
                    tail = c;
                }
                tv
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
            // `{ a, b }`: `{ a : t, b : u | r }`, each local bound at its field's type.
            PatKind::Record(r) => {
                let fields: Vec<(Symbol, u32)> = hir
                    .extra(r)
                    .iter()
                    .map(|&l| {
                        let l = LocalId(l);
                        let v = self.fresh(Content::Flex(None));
                        self.local_var[l] = v;
                        (hir.locals[l].0, v)
                    })
                    .collect();
                let ext = self.fresh(Content::Flex(None));
                self.record(fields, ext)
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
            PatKind::Cons(..) => {
                // Iteratively along the spine (architecture, "Spines").
                let mut q = p;
                while let PatKind::Cons(h, t) = hir.pats[q] {
                    self.pattern_locals(h, out);
                    q = t;
                }
                self.pattern_locals(q, out);
            }
            PatKind::Record(r) => out.extend(hir.extra(r).iter().map(|&l| LocalId(l))),
            PatKind::Anything | PatKind::Literal(_) | PatKind::Unit | PatKind::Error => {}
        }
    }

    /// Marks definition `d` generalized, recording its generic variables now.
    fn def_generalized(&mut self, d: DefIndex) {
        self.def_gen[d] = self.record_gen(self.def_var[d]);
        self.def_done[d] = true;
    }

    /// Appends `v`'s generic variables (preorder of first occurrence) to the pool of
    /// generalized binders' variables; their range there.
    fn record_gen(&mut self, v: u32) -> (u32, u32) {
        let mut vars = std::mem::take(&mut self.local_gen_pool);
        let start = vars.len() as u32;
        self.new_walk();
        self.generic_vars(v, &mut vars, 0);
        let range = (start, vars.len() as u32 - start);
        self.local_gen_pool = vars;
        range
    }

    /// Freezes the generic variables recorded in `range` onto `quants`; their range there.
    fn freeze_gen(
        &mut self,
        range: (u32, u32),
        table: &mut TypeTable,
        memo: &mut [Option<TypeId>],
        quants: &mut Vec<TypeId>,
    ) -> nuni_ir::Range {
        let start = quants.len() as u32;
        let (from, len) = range;
        for k in from..from + len {
            let g = self.local_gen_pool[k as usize];
            quants.push(self.freeze(g, table, memo, 0));
        }
        nuni_ir::Range { start, len: quants.len() as u32 - start }
    }

    /// The generic variables [`Self::record_gen`] recorded in `range`.
    fn gen_vars(&self, (from, len): (u32, u32)) -> Vec<u32> {
        self.local_gen_pool[from as usize..(from + len) as usize].to_vec()
    }

    /// Marks local `l` generalized, recording its generic variables now.
    fn generalized(&mut self, l: LocalId) {
        self.local_gen[l] = self.record_gen(self.local_var[l]);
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
                    let t = self.header_annotation(ann, &mut rigids);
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
            // A destructured local's type need not be reachable from the pattern's (a
            // constructor's argument is not part of its union's type): each is generalized
            // too, so no node of it is left below a generic variable.
            if def.pattern.is_some() {
                for &l in &bound {
                    let lv = self.local_var[l];
                    if lv != NONE {
                        self.new_walk();
                        self.generalize(lv, outer, 0);
                    }
                }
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
                self.check_annotated(
                    Binder::Local(def.local.expect("annotated")),
                    v,
                    |inf| inf.function_type(def.params, def.body),
                    at,
                );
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

    /// Ports and an effect manager's generated values: bound around every definition, each
    /// generalized over its variables (`Constrain/Module.hs` `letPort`, `letCmd`, `letSub`).
    fn other_values(&mut self) {
        let hir = self.hir;
        for o in &hir.other_values {
            self.cur_level = 1;
            let t = match o.kind {
                nuni_ir::OtherValueKind::Port => match o.annotation {
                    Some(a) => self.header_annotation(a, &mut HashMap::default()),
                    None => self.fresh(Content::Error),
                },
                nuni_ir::OtherValueKind::Effect => {
                    let command = self.interner.resolve(o.name) == "command";
                    let (union, out) = if command {
                        (hir.effect_cmd, TyCon::CMD)
                    } else {
                        (hir.effect_sub, TyCon::SUB)
                    };
                    match union {
                        Some(u) => {
                            let msg = self.fresh(Content::Flex(None));
                            let mine = self.effect_union(u, msg);
                            let theirs = self.app(out, &[msg]);
                            self.node(Content::Fn(mine, theirs))
                        }
                        None => self.fresh(Content::Error),
                    }
                }
            };
            self.cur_level = 0;
            self.new_walk();
            self.generalize(t, 0, 0);
            let range = self.record_gen(t);
            self.other_gen.push(range);
            self.other_var.push(t);
        }
    }

    /// The module's effect union `u` applied to `arg`.
    fn effect_union(&mut self, u: u32, arg: u32) -> u32 {
        let g = nuni_ir::GlobalRef {
            module: self.hir.module,
            item: nuni_ir::ItemRef::new(ItemKind::Union, u),
        };
        let con = (self.tycon)(self.hir, g);
        self.app(con, &[arg])
    }

    /// An effect manager's functions against Elm's shapes, after every definition
    /// (`constrainEffects`, `checkMap`): each is used at a fresh instance.
    fn effect_checks(&mut self) {
        let hir = self.hir;
        let (cmd, sub) = (hir.effect_cmd, hir.effect_sub);
        if cmd.is_none() && sub.is_none() {
            return;
        }
        self.cur_level = 1;
        let find = |inf: &Self, name: &str| {
            hir.defs
                .iter_enumerated()
                .find(|(_, d)| inf.interner.resolve(d.name) == name)
                .map(|(i, _)| i)
        };
        let mut f = || self.fresh(Content::Flex(None));
        let (s0, s1, s2, m1, m2, sm1, sm2) = (f(), f(), f(), f(), f(), f(), f());
        let never = self.app(TyCon::NEVER, &[]);
        let task = |inf: &mut Self, x: u32| inf.app(TyCon::TASK, &[never, x]);
        let arrows = |inf: &mut Self, ts: &[u32]| {
            let mut t = *ts.last().expect("a result");
            for &a in ts[..ts.len() - 1].iter().rev() {
                t = inf.node(Content::Fn(a, t));
            }
            t
        };
        let list_of = |inf: &mut Self, u: u32, msg: u32| {
            let e = inf.effect_union(u, msg);
            inf.app(TyCon::LIST, &[e])
        };
        let init = task(self, s0);
        let router1 = self.app(TyCon::ROUTER, &[m1, sm1]);
        let mut on_effects = vec![router1];
        for u in [cmd, sub].into_iter().flatten() {
            let l = list_of(self, u, m1);
            on_effects.push(l);
        }
        let t1 = task(self, s1);
        on_effects.extend([s1, t1]);
        let on_effects = arrows(self, &on_effects);
        let router2 = self.app(TyCon::ROUTER, &[m2, sm2]);
        let t2 = task(self, s2);
        let on_self = arrows(self, &[router2, sm2, s2, t2]);
        let check = |inf: &mut Self, name: &str, want: u32| -> Option<(u32, u32)> {
            let d = find(inf, name)?;
            let vars = inf.gen_vars(inf.def_gen[d]);
            let have = inf.instance_at(None, inf.def_var[d], &vars);
            let at = hir.defs[d].name_span;
            inf.expect(have, want, at);
            Some(at)
        };
        check(self, "init", init);
        let r1 = check(self, "onEffects", on_effects);
        let r2 = check(self, "onSelfMsg", on_self);
        if let Some(at) = r1 {
            self.expect(s0, s1, at);
        }
        if let Some(at) = r2 {
            self.expect(s0, s2, at);
            self.expect(sm1, sm2, at);
        }
        // Elm's `checkMap`: `a` and `b` are flexible, one level deeper, and must stay generic
        // after the map is used at `(a -> b) -> M a -> M b` (they may meet each other: a map
        // `(a -> a) -> M a -> M a` passes); one fixed to an outer type is a Types error, where
        // Elm crashes (`Type/Solve.hs` `isGeneric`).
        for (u, name) in [(cmd, "cmdMap"), (sub, "subMap")] {
            if let Some(u) = u {
                self.cur_level = 2;
                let (a, b) = (self.fresh(Content::Flex(None)), self.fresh(Content::Flex(None)));
                let ab = self.node(Content::Fn(a, b));
                let ua = self.effect_union(u, a);
                let ub = self.effect_union(u, b);
                let want = arrows(self, &[ab, ua, ub]);
                let before = self.diags.len();
                if let Some(at) = check(self, name, want)
                    && self.diags.len() == before
                    && !({
                        self.new_walk();
                        self.stays_generic(a, 1, 0)
                    } && {
                        self.new_walk();
                        self.stays_generic(b, 1, 0)
                    })
                {
                    self.report(
                        codes::EFFECT_MAP_NOT_POLYMORPHIC,
                        at,
                        "this map must work for any types `a` and `b`",
                    );
                }
                self.cur_level = 1;
            }
        }
        self.cur_level = 0;
    }

    fn group(&mut self, group: &[DefIndex]) {
        let outer = self.cur_level;
        self.cur_level = outer + 1;
        // Annotated members: their schemes come from the annotations, generalized first.
        let mut rigid_of: HashMap<DefIndex, u32> = HashMap::default();
        for &d in group {
            if let Some(ann) = self.hir.defs[d].annotation {
                let mut rigids = HashMap::default();
                let t = self.header_annotation(ann, &mut rigids);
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
            self.def_generalized(d);
        }
        // Elm's order (`recDefsHelp`): the unannotated members are solved and generalized
        // first, so the annotated bodies, checked last, see them polymorphically.
        let flexible = |d: DefIndex| !rigid_of.contains_key(&d);
        for &d in group {
            if flexible(d) {
                let at = self.hir.defs[d].name_span;
                let body = self.def_body(d);
                let dv = self.def_var[d];
                self.expect(body, dv, at);
            }
        }
        self.cur_level = outer;
        for &d in group {
            if flexible(d) {
                let dv = self.def_var[d];
                self.new_walk();
                self.generalize(dv, outer, 0);
                self.def_generalized(d);
            }
        }
        // Each annotated body against a rigid (non-generic) copy of its annotation.
        self.cur_level = outer + 1;
        for &d in group {
            if let Some(&ann) = rigid_of.get(&d) {
                let at = self.hir.defs[d].name_span;
                self.check_annotated(Binder::Def(d), ann, |inf| inf.def_body(d), at);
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
            // Reported once the module is frozen (I5: never a silent cut).
            self.freeze_cut = true;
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
                Content::EmptyRecord => TypeNode::Record(Box::new(RecordType {
                    fields: Vec::new(),
                    ext: None,
                    written_ext: false,
                })),
                Content::Record(start, len, ext) => {
                    // Segment by segment: the rest of the row first, then this segment over it,
                    // memoized by both (instances of one shared range freeze it once).
                    let rest = self.freeze(ext, table, memo, depth + 1);
                    if let Some(&t) = self.record_memo.get(&(start, len, rest)) {
                        memo[r as usize] = Some(t);
                        return t;
                    }
                    let mut fields: Vec<(Symbol, TypeId)> = (start..start + len)
                        .map(|k| {
                            let (f, x) = self.fpool[k as usize];
                            (f, self.freeze(x, table, memo, depth + 1))
                        })
                        .collect();
                    fields.sort_by_key(|&(f, _)| f);
                    let ext = match table.view(rest) {
                        TypeView::Record { fields: more, ext, .. } => {
                            // A field the rest repeats keeps this (outer) segment's type.
                            let own = fields.len();
                            for &(f, x) in more {
                                if fields[..own].binary_search_by_key(&f, |&(g, _)| g).is_err() {
                                    fields.push((f, x));
                                }
                            }
                            ext
                        }
                        TypeView::Var { .. } | TypeView::Error => Some(rest),
                        // A row that ends anywhere else is the poison type (a mismatch).
                        _ => Some(table.intern(TypeNode::Error)),
                    };
                    fields.sort_by_key(|&(f, _)| f);
                    let t = table.intern(TypeNode::Record(Box::new(RecordType {
                        fields,
                        ext,
                        written_ext: false,
                    })));
                    self.record_memo.insert((start, len, rest), t);
                    memo[r as usize] = Some(t);
                    return t;
                }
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

/// The variables of an imported type: by `TypeId` (a scheme's quantifiers) or by name (a
/// union's or alias's parameters).
struct Subst<'s> {
    names: &'s [Symbol],
    vars: &'s [u32],
}

impl Subst<'_> {
    /// The variable a named parameter stands for (a quantifier's is set in the use's
    /// scratch, [`Infer::begin_import`]).
    fn get(&self, name: Option<Symbol>) -> Option<u32> {
        let n = name?;
        self.names.iter().position(|&p| p == n).map(|i| self.vars[i])
    }
}

/// Follows aliases to the type they stand for.
fn unalias(table: &TypeTable, mut t: TypeId) -> TypeId {
    while let TypeView::Alias { actual, .. } = table.view(t) {
        t = actual;
    }
    t
}

/// Infers the types of a canonicalized module.
pub fn infer(
    hir: Hir,
    file: FileId,
    interner: &Interner,
    field_rank: &[u32],
    ifaces: HashMap<ModuleId, &Interface>,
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
        fpool: Vec::new(),
        field_rank,
        ground: Vec::new(),
        fields_ground: Vec::new(),
        ground_eq_memo: HashMap::default(),
        nullary: HashMap::default(),
        unit_node: 0,
        empty_record: 0,
        alias_memo: HashMap::default(),
        share_expansions: false,
        alias_scope: HashMap::default(),
        record_memo: HashMap::default(),
        ifaces,
        conv_ground: HashMap::default(),
        conv_fields: HashMap::default(),
        tycon,
        file,
        interner,
        parent: Vec::new(),
        level: Vec::new(),
        content: Vec::new(),
        mark: Vec::new(),
        on_path: Vec::new(),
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
        def_gen: IndexVec::from_iter(std::iter::repeat_n((0, 0), hir.defs.len())),
        other_var: Vec::new(),
        other_gen: Vec::new(),
        inst: Vec::new(),
        skolems: Vec::new(),
        diags: Vec::new(),
        work: 0,
        // I5: work (unification steps, occurs checks, type walks and instantiation copies) is
        // bounded by a constant times the module's size.
        budget: 64 * (n_exprs as u64 + hir.anns.len() as u64 + hir.pats.len() as u64) + 100_000,
        freeze_cut: false,
        field_mark: Vec::new(),
        field_epoch: 0,
        seg_nodes: Vec::new(),
        imp_val: Vec::new(),
        imp_mark: Vec::new(),
        imp_epoch: 0,
        limited: false,
        checking: Vec::new(),
    };
    // Placeholder variable 0 so unvisited entries have a valid target.
    let placeholder = inf.fresh(Content::Error);
    debug_assert_eq!(placeholder, 0);
    inf.unit_node = inf.fresh_ground(Content::Unit);
    inf.empty_record = inf.fresh_ground(Content::EmptyRecord);
    inf.other_values();
    for group in hir.sccs() {
        inf.group(group);
    }
    inf.effect_checks();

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
    let def_scheme = (0..hir.defs.len())
        .map(|i| {
            let d = DefIndex(i as u32);
            let dv = inf.def_var[d];
            let ty = inf.freeze(dv, &mut table, &mut memo, 0);
            let quant = inf.freeze_gen(inf.def_gen[d], &mut table, &mut memo, &mut quants);
            Scheme { quant, ty }
        })
        .collect();
    let other_scheme = (0..hir.other_values.len())
        .map(|k| {
            let ty = inf.freeze(inf.other_var[k], &mut table, &mut memo, 0);
            let quant = inf.freeze_gen(inf.other_gen[k], &mut table, &mut memo, &mut quants);
            Scheme { quant, ty }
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
    // in the order its uses' rows give them (`use_local`).
    let local_quant = (0..hir.locals.len())
        .map(|i| {
            let l = LocalId(i as u32);
            if inf.local_var[l] == NONE || !inf.local_poly[l] {
                return nuni_ir::Range::default();
            }
            inf.freeze_gen(inf.local_gen[l], &mut table, &mut memo, &mut quants)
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
    if inf.freeze_cut {
        // Only a type deep in its own right is cut: a cycle left by an error would be cut too,
        // and no correct module has one (inference poisons them).
        debug_assert!(!inf.diags.is_empty(), "a recorded type cut with no Types diagnostic");
        inf.limit(
            codes::TYPE_DEPTH_LIMIT,
            (0, 0),
            "a recorded type is nested more than 10,000 levels deep",
        );
    }
    let diags = std::mem::take(&mut inf.diags);
    drop(inf);
    let typed = TypedIr {
        hir,
        types: table,
        expr_type,
        pat_type,
        def_scheme,
        other_scheme,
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
    let other_scheme =
        vec![Scheme { quant: nuni_ir::Range::default(), ty: error }; hir.other_values.len()];
    TypedIr {
        other_scheme,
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
