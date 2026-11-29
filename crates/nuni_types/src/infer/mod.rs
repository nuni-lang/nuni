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
    Literal, LocalId, PatId, PatKind, PatLit, RecordType, Scheme, TyCon, TypeId, TypeNode,
    TypeTable, TypeView, TypedIr,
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
    /// The first pair of types a failing [`Infer::expect`] found unequal, as they were before
    /// unification linked them: copies of their contents, for the message.
    conflict: Option<(u32, u32)>,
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

mod annotation;
mod expr;
mod freeze;
mod generalize;
mod group;
mod import;
mod pattern;
mod row;
mod store;
mod unify;

impl<'a> Infer<'a> {
    pub(super) fn span(&self, (s, e): (u32, u32)) -> Span {
        Span::new(self.file, s, e)
    }

    pub(super) fn report(&mut self, code: DiagCode, at: (u32, u32), msg: &str) {
        let span = self.span(at);
        self.diags.push(Diagnostic::error(Phase::Types, code, span, msg));
    }

    pub(super) fn limit(&mut self, code: DiagCode, at: (u32, u32), msg: &str) {
        if !self.limited {
            self.limited = true;
            let span = self.span(at);
            self.diags.push(Diagnostic::limit(Phase::Types, code, span, msg));
        }
    }

    /// Whether the work budget is spent; then the `Limit` is reported at `at` (once).
    pub(super) fn over_budget(&mut self, at: (u32, u32)) -> bool {
        let over = self.work > self.budget;
        if over {
            self.limit(codes::WORK_LIMIT, at, "type inference exceeded its work budget");
        }
        over
    }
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
        conflict: None,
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
    let memo: &mut [Option<TypeId>] = &mut vec![None; inf.parent.len()];
    // A skolem still standing for itself freezes to its annotation variable's type, so an
    // annotated body's type is its scheme's type (a skolem bound to `Error` stays poison).
    for (s, g) in std::mem::take(&mut inf.skolems) {
        if inf.find(s) == s && matches!(inf.content[s as usize], Content::Rigid(..)) {
            let t = inf.freeze(g, &mut table, memo, 0);
            memo[s as usize] = Some(t);
        }
    }
    let expr_type = (0..n_exprs)
        .map(|i| {
            let v = inf.expr_var[ExprId(i as u32)];
            inf.freeze(v, &mut table, memo, 0)
        })
        .collect();
    let pat_type = (0..hir.pats.len())
        .map(|i| {
            let v = inf.pat_var[PatId(i as u32)];
            inf.freeze(v, &mut table, memo, 0)
        })
        .collect();
    let mut quants = Vec::new();
    let def_scheme = (0..hir.defs.len())
        .map(|i| {
            let d = DefIndex(i as u32);
            let dv = inf.def_var[d];
            let ty = inf.freeze(dv, &mut table, memo, 0);
            let quant = inf.freeze_gen(inf.def_gen[d], &mut table, memo, &mut quants);
            Scheme { quant, ty }
        })
        .collect();
    let other_scheme = (0..hir.other_values.len())
        .map(|k| {
            let ty = inf.freeze(inf.other_var[k], &mut table, memo, 0);
            let quant = inf.freeze_gen(inf.other_gen[k], &mut table, memo, &mut quants);
            Scheme { quant, ty }
        })
        .collect();
    let error = table.intern(TypeNode::Error);
    let local_type = (0..hir.locals.len())
        .map(|i| match inf.local_var[LocalId(i as u32)] {
            NONE => error,
            v => inf.freeze(v, &mut table, memo, 0),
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
            inf.freeze_gen(inf.local_gen[l], &mut table, memo, &mut quants)
        })
        .collect();
    let mut inst_rows: Vec<(ExprId, Vec<u32>)> = std::mem::take(&mut inf.inst);
    inst_rows.sort_by_key(|(e, _)| *e);
    let mut inst = Vec::with_capacity(inst_rows.len());
    let mut inst_args = Vec::new();
    for (e, vars) in inst_rows {
        let start = inst_args.len() as u32;
        for v in vars {
            inst_args.push(inf.freeze(v, &mut table, memo, 0));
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
