//! Type inference: Hindley–Milner (Milner 1978; Damas and Milner 1982) with level-based
//! generalization, solved as the HIR is walked, with no constraint tree (architecture D6).
//!
//! Generalization uses levels (Rémy 1992; Kiselyov, "How OCaml type checker works"): each
//! type variable records the let-level at which it was created, binding a variable lowers the
//! levels in the bound structure to its own, and at the end of a definition group only
//! variables above the outer level are generalized. Elm achieves the same with ranks and pools
//! (`compiler/src/Type/Solve.hs:158`, `CLet`; `:276`, `generalize`).
//!
//! Type variables live in a union-find over flat arrays (`parent`, `level`, `content`), with
//! path halving (Tarjan and van Leeuwen 1984). Constrained variables follow Elm's classes,
//! joined as in `compiler/src/Type/Unify.hs:288` (`unifyFlexSuper`) and `:375`
//! (`unifyFlexSuperStructure`): `number` admits `Int` and `Float`; `comparable` numbers,
//! `Char`, `String`, and lists and tuples of comparables; `appendable` `String` and lists;
//! `compappend` `String` and lists of comparables. Two classes unify to the more specific one
//! where one exists (`number ⊓ comparable = number`, `comparable ⊓ appendable = compappend`),
//! and fail otherwise.
//!
//! Top-level groups are inferred in dependency order. Inside a group, unannotated definitions
//! are monomorphic; an annotated definition's scheme comes from its annotation before its body
//! is checked, so the group's other members use it polymorphically (polymorphic recursion
//! through another definition, as in Elm), while its own body uses it at its rigid type, as
//! Elm does (`docs/elm-legacy-decisions.md`). Annotation variables are rigid.
//!
//! The occurs check runs when a variable is bound, and finds any cycle on its walk (two
//! structures are linked before their members unify, which can close one); Elm checks once per
//! `let` instead (`Solve.hs:256`, `Type/Occurs.hs:20`). A failure is INFINITE TYPE, and a cycle
//! a failed unification left is poisoned (`break_cycles`). Erroneous parts get the poison type
//! `Error`, which unifies with anything silently (I6). Type terms deeper than
//! [`MAX_TYPE_DEPTH`] and work beyond the budget give `Limit` diagnostics (I5); a cut with no
//! span in reach is flagged (`cut_here`) and reported by the nearest caller holding one
//! (`report_cut`, plan E6-D3).
//!
//! The modules: `var` (the vocabulary: variables, levels, pool ranges, epoch marks) and
//! `store` (the union-find and its pools); the typing walk, `expr`, `pattern`, `annotation` and
//! `group`; the solver, `unify` and `row`; `generalize` (and instantiation); `import` (other
//! modules' types); `freeze` (into the typed IR).

use elmx_base::hash::FxHashMap as HashMap;

use elmx_base::{
    ByteRange, DiagCode, Diagnostic, FileId, Idx, IndexVec, Interner, MAX_TYPE_DEPTH, ModuleId,
    Phase, Span, Symbol, codes,
};
use elmx_ir::{
    AnnId, AnnKind, Class, DefIndex, ExprId, ExprKind, Hir, Interface, ItemKind, LetDef, LetDefId,
    Literal, LocalId, PatId, PatKind, PatLit, Range, RecordType, Scheme, TyCon, TypeId, TypeNode,
    TypeTable, TypeView, TypedIr,
};

use crate::messages;

use explain::Place;

use crate::marks::{Marked, Marks};
use var::{FieldRange, Level, Var, VarRange};

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Content {
    Flex(Option<Class>),
    Rigid(Symbol, Option<Class>),
    Fn(Var, Var),
    /// A type constructor (an index into `cons`) applied to arguments (a range of `pool`).
    App(u32, VarRange),
    /// A 2- or 3-tuple of the variables in a range of `pool`.
    Tuple(VarRange),
    /// Record fields (a range of `fpool`, sorted by field rank, never empty) and the
    /// extension: another record (a row continued), `EmptyRecord`, a variable or `Error`.
    Record(FieldRange, Var),
    /// The closed end of a row (`{}`).
    EmptyRecord,
    Unit,
    Error,
}

const _: () = assert!(size_of::<Content>() <= 16);

/// Why unification failed.
enum Fail {
    /// TYPE MISMATCH: two types that cannot be one.
    Mismatch,
    /// INFINITE TYPE: a variable bound to a structure containing it.
    Infinite,
    /// A walk cut at [`MAX_TYPE_DEPTH`]: the module's `Limit`, not a judgement of the types.
    TooDeep,
}

struct Infer<'a> {
    hir: &'a Hir,
    /// The module's type constructors, each once (`Content::App` names them by index).
    cons: Vec<TyCon>,
    con_ids: HashMap<TyCon, u32>,
    /// Arguments of `App` and members of `Tuple` contents, as ranges (no `Vec` per variable).
    pool: Vec<Var>,
    /// Constructor `k` of the module: (its union, its position in the union).
    ctor_of: Vec<(u32, u32)>,
    /// Record fields as (field, variable) pairs, ranges sorted by `field_rank`.
    fpool: Vec<(Symbol, Var)>,
    /// The session's field order (symbols by string, I12), indexed by symbol.
    field_rank: &'a [u32],
    /// Ground types (no variables): built once, shared by every use, never generalized,
    /// copied, poisoned or linked under another node, so their structure is stable. Two
    /// distinct ground nodes are compared structurally (`ground_eq`), with the results kept.
    ground: IndexVec<Var, bool>,
    /// Whether a record node's own fields are all ground (an instance reuses the range).
    fields_ground: IndexVec<Var, bool>,
    ground_eq_memo: HashMap<(Var, Var), bool>,
    /// The ground node of each nullary type constructor, `()` and `{}`.
    nullary: HashMap<u32, Var>,
    unit_node: Var,
    empty_record: Var,
    /// Alias expansions, by alias and argument roots: a nullary alias is expanded once (it is
    /// ground), and `R a` twice in one annotation is one node (so an instance's parameter and
    /// result share their field range).
    alias_memo: HashMap<(u32, Vec<Var>), Var>,
    /// Whether a non-ground expansion may be shared: only within one definition's annotation
    /// (generalized, never unified itself; its uses are instances), never in an expression.
    share_expansions: bool,
    /// The non-ground expansions shared within the current annotation.
    alias_scope: HashMap<(u32, Vec<Var>), Var>,
    /// The imported modules' interfaces.
    ifaces: &'a HashMap<ModuleId, &'a Interface>,
    /// The imports, for what modules are called here.
    imports: &'a [elmx_ir::Import<'a>],
    /// Imported ground types, converted once per module and shared.
    conv_ground: HashMap<(ModuleId, TypeId), Var>,
    /// Imported records whose fields are all ground: their field range, converted once.
    conv_fields: HashMap<(ModuleId, TypeId), FieldRange>,
    /// Frozen records by (segment range, frozen rest of the row).
    record_memo: HashMap<(FieldRange, TypeId), TypeId>,
    /// The canonical name of a type head.
    tycon: &'a dyn Fn(&Hir, elmx_ir::GlobalRef) -> TyCon,
    file: FileId,
    interner: &'a Interner,
    parent: IndexVec<Var, Var>,
    level: IndexVec<Var, Level>,
    content: IndexVec<Var, Content>,
    /// Visit marks for type walks: the variables visited in the current walk. Walks are
    /// linear in the distinct nodes of a shared type (a DAG), never in its tree expansion.
    marks: Marks<Var>,
    /// Per node: on the path of the current `occurs_adjust` or `break_cycles` walk (their
    /// cycle check).
    on_path: IndexVec<Var, bool>,
    /// The level new variables are created at: one deeper per enclosing group being solved.
    cur_level: Level,
    /// The type variable of each expression and pattern.
    expr_var: IndexVec<ExprId, Var>,
    pat_var: IndexVec<PatId, Var>,
    /// The type variable of each local, or [`Var::NONE`] before its binder is inferred.
    local_var: IndexVec<LocalId, Var>,
    /// Whether a local's binder is generalized: its uses are instantiated (`let` definitions
    /// after their group, annotated ones within it too).
    local_poly: IndexVec<LocalId, bool>,
    /// A generalized local's generic variables when its group was generalized, as a range of
    /// `gen_pool` (an enclosing definition's generalization later makes more of its type's
    /// variables generic, but those are not its quantifiers).
    local_gen: IndexVec<LocalId, VarRange>,
    /// The generic variables of every generalized binder (local, definition, other value).
    gen_pool: Vec<Var>,
    /// The rigid type variables in scope (Elm's RTV): each enclosing annotation's variable
    /// names, mapped to the skolems its body is checked against.
    rtv: HashMap<Symbol, Var>,
    /// Instantiation scratch, indexed by type variable: each variable's copy in the current
    /// instantiation, if made (flat arrays, no per-use map).
    copy: Marked<Var, Var>,
    /// Per definition: its type variable (monomorphic inside its group, generalized after).
    def_var: IndexVec<DefIndex, Var>,
    /// Whether a definition is generalized: its uses are instances.
    def_done: IndexVec<DefIndex, bool>,
    /// Each generalized definition's generic variables when its group was generalized, as a
    /// range of `gen_pool`: its uses' rows and its scheme's quantifiers, in one order (a later
    /// `flatten` may reorder a row's fields, so they are not walked again).
    def_gen: IndexVec<DefIndex, VarRange>,
    /// Each other value's (port's, generated effect value's) type and generic variables.
    other_var: Vec<Var>,
    other_gen: Vec<VarRange>,
    /// `(expr, fresh vars of the instantiation)`, in visit order.
    inst: Vec<(ExprId, Vec<Var>)>,
    /// Each annotated definition's skolems, paired with the annotation variables they copy:
    /// frozen to the same type, so a body's type compares with its scheme's (recheck).
    skolems: Vec<(Var, Var)>,
    diags: Vec<Diagnostic>,
    /// Work done and allowed (I5): unification steps, occurs checks, type walks and copies,
    /// against a constant per node of the module and of each imported type converted.
    work: u64,
    budget: u64,
    /// Whether freezing cut a type at the depth limit (then a `Limit`).
    freeze_cut: bool,
    /// The first pair of types a failing [`Infer::expect`] found unequal, as they were before
    /// unification linked them: copies of their contents, for the message.
    conflict: Option<(Var, Var)>,
    /// How many [`Infer::expect`]s ran, and which of them failed with a mismatch.
    expected: u32,
    failed: Vec<u32>,
    /// The ones known to fail, in order: each says its mismatch at length.
    explain: Vec<u32>,
    /// The field ranks the current [`Infer::repeats`] pass has seen.
    field_marks: Marks<u32>,
    /// Scratch: the record nodes of the row [`Infer::segments`] is reading.
    seg_nodes: Vec<Var>,
    /// Per interface `TypeId`: one use's conversion, if made ([`Infer::begin_import`]).
    imp: Marked<TypeId, Var>,
    /// Whether the module's one `Limit` is reported ([`Infer::limit`]).
    limited: bool,
    /// A depth cut with no span in reach happened (converting an annotation or an imported
    /// type, a walk of a binder's type): the nearest caller holding a span reports it
    /// ([`Infer::report_cut`]).
    cut: bool,
    /// The annotated definitions whose bodies are being checked, innermost last, each with
    /// its rigid type: a use inside its own body is at that type, not an instance (Elm
    /// introduces a definition's rigid variables while its body is solved, and `makeCopy`
    /// copies only generic variables).
    checking: Vec<(Binder, Var)>,
}

/// A binder an annotated body is checked for.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Binder {
    Def(DefIndex),
    Local(LocalId),
}

mod annotation;
mod explain;
mod expr;
mod freeze;
mod generalize;
mod group;
mod import;
mod pattern;
mod row;
mod store;
mod unify;
mod var;

impl<'a> Infer<'a> {
    /// The state before anything of `hir` is inferred: a type variable per expression,
    /// pattern, local and definition still to be made, and the shared nodes every module has.
    fn new(
        hir: &'a Hir,
        file: FileId,
        interner: &'a Interner,
        field_rank: &'a [u32],
        ifaces: &'a HashMap<ModuleId, &'a Interface>,
        imports: &'a [elmx_ir::Import<'a>],
        tycon: &'a dyn Fn(&Hir, elmx_ir::GlobalRef) -> TyCon,
    ) -> Self {
        let mut inf = Infer {
            hir,
            cons: Vec::new(),
            con_ids: HashMap::default(),
            pool: Vec::new(),
            ctor_of: hir.ctor_slots(),
            fpool: Vec::new(),
            field_rank,
            ground: IndexVec::new(),
            fields_ground: IndexVec::new(),
            ground_eq_memo: HashMap::default(),
            nullary: HashMap::default(),
            unit_node: Var::PLACEHOLDER,
            empty_record: Var::PLACEHOLDER,
            alias_memo: HashMap::default(),
            share_expansions: false,
            alias_scope: HashMap::default(),
            record_memo: HashMap::default(),
            ifaces,
            imports,
            conv_ground: HashMap::default(),
            conv_fields: HashMap::default(),
            tycon,
            file,
            interner,
            parent: IndexVec::new(),
            level: IndexVec::new(),
            content: IndexVec::new(),
            marks: Marks::new(),
            on_path: IndexVec::new(),
            cur_level: Level::TOP,
            expr_var: filled(hir.exprs.len(), Var::PLACEHOLDER),
            pat_var: filled(hir.pats.len(), Var::PLACEHOLDER),
            local_var: filled(hir.locals.len(), Var::NONE),
            local_poly: filled(hir.locals.len(), false),
            local_gen: filled(hir.locals.len(), VarRange::EMPTY),
            gen_pool: Vec::new(),
            rtv: HashMap::default(),
            copy: Marked::new(),
            def_var: filled(hir.defs.len(), Var::PLACEHOLDER),
            def_done: filled(hir.defs.len(), false),
            def_gen: filled(hir.defs.len(), VarRange::EMPTY),
            other_var: Vec::new(),
            other_gen: Vec::new(),
            inst: Vec::new(),
            skolems: Vec::new(),
            diags: Vec::new(),
            work: 0,
            budget: crate::work_budget(hir.exprs.len() + hir.anns.len() + hir.pats.len()),
            freeze_cut: false,
            conflict: None,
            expected: 0,
            failed: Vec::new(),
            explain: Vec::new(),
            field_marks: Marks::new(),
            seg_nodes: Vec::new(),
            imp: Marked::new(),
            limited: false,
            cut: false,
            checking: Vec::new(),
        };
        // Variable 0, so an entry not yet inferred points at a valid variable.
        let placeholder = inf.fresh(Content::Error);
        debug_assert_eq!(placeholder, Var::PLACEHOLDER);
        inf.unit_node = inf.fresh_ground(Content::Unit);
        inf.empty_record = inf.fresh_ground(Content::EmptyRecord);
        inf
    }

    /// `at` in this module's file.
    pub(super) fn span(&self, at: ByteRange) -> Span {
        at.in_file(self.file)
    }

    /// Reports a Types error at `at`.
    pub(super) fn report(&mut self, code: DiagCode, at: ByteRange, msg: &str) {
        let span = self.span(at);
        self.diags.push(Diagnostic::error(Phase::Types, code, span, msg));
    }

    /// Reports the module's `Limit`: only the first is kept (plan E6-D3).
    pub(super) fn limit(&mut self, code: DiagCode, at: ByteRange, msg: &str) {
        if !self.limited {
            self.limited = true;
            let span = self.span(at);
            self.diags.push(Diagnostic::limit(Phase::Types, code, span, msg));
        }
    }

    /// A depth cut where no span is in reach: the poison type, the cut flagged for the
    /// nearest caller holding a span ([`Infer::report_cut`]).
    #[cold]
    pub(super) fn cut_here(&mut self) -> Var {
        self.cut = true;
        self.fresh(Content::Error)
    }

    /// Reports a depth cut flagged since the last report as the module's `Limit` at `at`, the
    /// nearest place holding a span (plan E6-D3); whether there was one.
    #[inline]
    pub(super) fn report_cut(&mut self, at: ByteRange) -> bool {
        let cut = std::mem::take(&mut self.cut);
        if cut {
            self.limit(codes::TYPE_DEPTH_LIMIT, at, elmx_base::TYPE_DEPTH_MESSAGE);
        }
        cut
    }

    /// Whether the work budget is spent; then the `Limit` is reported at `at` (once).
    pub(super) fn over_budget(&mut self, at: ByteRange) -> bool {
        let over = self.work > self.budget;
        if over {
            self.limit(codes::WORK_LIMIT, at, messages::INFERENCE_WORK_LIMIT);
        }
        over
    }
}

/// Infers the types of a canonicalized module: its typed IR and its Types diagnostics.
pub(crate) fn infer(
    hir: Hir,
    file: FileId,
    interner: &Interner,
    field_rank: &[u32],
    ifaces: &HashMap<ModuleId, &Interface>,
    imports: &[elmx_ir::Import<'_>],
    tycon: &dyn Fn(&Hir, elmx_ir::GlobalRef) -> TyCon,
) -> (TypedIr, Vec<Diagnostic>) {
    let n_exprs = hir.exprs.len();
    let inferred = |explain: Vec<u32>| {
        let mut inf = Infer::new(&hir, file, interner, field_rank, ifaces, imports, tycon);
        inf.explain = explain;
        inf.other_values();
        for group in hir.sccs() {
            inf.group(group);
        }
        inf.effect_checks();
        inf
    };
    let mut inf = inferred(Vec::new());
    if !inf.failed.is_empty() {
        // Again, to say its mismatches at length (`explain`).
        let mut failed = std::mem::take(&mut inf.failed);
        failed.truncate(explain::EXPLAINED);
        inf = inferred(failed);
    }

    let mut table = TypeTable::default();
    // Freezing creates no variables, so the memo is sized once, indexed by variable.
    let memo: &mut IndexVec<Var, Option<TypeId>> = &mut filled(inf.parent.len(), None);
    // A skolem still standing for itself freezes to its annotation variable's type, so an
    // annotated body's type is its scheme's type (a skolem bound to `Error` stays poison).
    for (s, g) in std::mem::take(&mut inf.skolems) {
        if inf.find(s) == s && matches!(inf.content[s], Content::Rigid(..)) {
            let t = inf.freeze(g, &mut table, memo, 0);
            memo[s] = Some(t);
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
            Var::NONE => error,
            v => inf.freeze(v, &mut table, memo, 0),
        })
        .collect();
    // A generalized local's quantifiers: its type's generic variables at its generalization,
    // in the order its uses' rows give them (`use_local`).
    let local_quant = (0..hir.locals.len())
        .map(|i| {
            let l = LocalId(i as u32);
            if inf.local_var[l] == Var::NONE || !inf.local_poly[l] {
                return elmx_ir::Range::default();
            }
            inf.freeze_gen(inf.local_gen[l], &mut table, memo, &mut quants)
        })
        .collect();
    let mut inst_rows: Vec<(ExprId, Vec<Var>)> = std::mem::take(&mut inf.inst);
    inst_rows.sort_by_key(|(e, _)| *e);
    let mut inst = Vec::with_capacity(inst_rows.len());
    let mut inst_args = Vec::new();
    for (e, vars) in inst_rows {
        let start = inst_args.len() as u32;
        for v in vars {
            inst_args.push(inf.freeze(v, &mut table, memo, 0));
        }
        inst.push((e, Range::new(start, inst_args.len() as u32 - start)));
    }
    if inf.freeze_cut {
        // A type deep in its own right that no walk measured: unification nests bindings each
        // within the depth (`c := U -> … -> e`, `e := U -> … -> d`), and only freezing walks
        // the result. No span is in reach: the module's start. (A cycle a failed unification
        // left is cut too, after that failure's error.)
        inf.limit(codes::TYPE_DEPTH_LIMIT, ByteRange::default(), messages::RECORDED_TYPE_TOO_DEEP);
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
pub(crate) fn untyped(hir: Hir) -> TypedIr {
    let mut types = TypeTable::default();
    let error = types.intern(TypeNode::Error);
    let none = Scheme { quant: elmx_ir::Range::default(), ty: error };
    TypedIr {
        expr_type: filled(hir.exprs.len(), error),
        pat_type: filled(hir.pats.len(), error),
        def_scheme: filled(hir.defs.len(), none),
        other_scheme: vec![none; hir.other_values.len()],
        quants: Vec::new(),
        local_type: filled(hir.locals.len(), error),
        local_quant: filled(hir.locals.len(), elmx_ir::Range::default()),
        inst: Vec::new(),
        inst_args: Vec::new(),
        hir,
        types,
    }
}

/// An array of `n` copies of `x`.
fn filled<I: Idx, T: Clone>(n: usize, x: T) -> IndexVec<I, T> {
    IndexVec::from_iter(std::iter::repeat_n(x, n))
}
