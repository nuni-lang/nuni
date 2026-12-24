//! Pattern matching compiled to decision trees: Luc Maranget, "Compiling Pattern Matching to
//! Good Decision Trees", ML Workshop 2008.
//!
//! A clause matrix holds one row of patterns per clause over a vector of occurrences (the
//! variables holding the values being matched). If no row is left, no clause matches: the
//! leaf is [`Expr::Fail`], the incomplete-match trap. If the first row is all wildcards, it
//! matches: the leaf binds its variables and runs its action. Otherwise the matrix splits on
//! one column: specialized by each constructor or literal heading that column (its fields
//! become new columns), plus the default matrix of the rows with a wildcard there when the
//! heads do not cover the column's type (Maranget's `S(c, P)` and `D(P)`).
//!
//! The column is chosen by his "needed columns" heuristic `n` (§8): the column needed by the
//! most rows, ties to the leftmost. A column is needed by a row when every decision tree tests
//! it before taking that row; a constructor in the row's cell is the sufficient condition used
//! here (§4: a row cannot match before its constructor is tested).
//!
//! A clause reached from several leaves (the default matrix copies wildcard rows) becomes a
//! join point its leaves jump to, its variables the parameters, so no action is duplicated.
//!
//! A decision tree can be exponential in the number of columns, so the tree is given a budget
//! linear in the patterns' size; past it, each clause is compiled alone and falls through to the
//! next, a backtracking automaton's linear code ([`budget`]).
//!
//! Patterns nest as deep as the program writes them (a `::` chain of 300,000 is accepted), so
//! nothing here recurses: matrices wait on an explicit stack, and the tree is built in one
//! flat array where a node's children come after it, so it is emitted from the last node to
//! the first. A column every row leaves a wildcard is dropped, which keeps a chain's matrices
//! narrow, and the variables a row binds are a list shared with the rows it was split from.

use elmx_base::{ByteRange, Range, Symbol};
use elmx_ir::literal::decode;
use elmx_ir::{LocalId, PatId, PatKind, PatLit};

use crate::ir::{Arm, Expr, ExprId, Test, VarId};
use crate::lower::{Lowering, code_point, pattern_nodes};
use crate::types::{Type, TypeId};

/// One clause: a pattern per occurrence, and the action it leads to.
pub(crate) struct Clause {
    pub(crate) pats: Vec<PatId>,
    pub(crate) action: ExprId,
}

/// The code matching `occs` against `clauses` in order, of the actions' type `ty`: one decision
/// tree, or past its [`budget`], a tree per clause, built last first so each can jump to the
/// next one's join point where it fails.
pub(crate) fn decide(
    lw: &mut Lowering<'_, '_, '_>,
    occs: Vec<VarId>,
    clauses: Vec<Clause>,
    ty: TypeId,
    span: ByteRange,
) -> ExprId {
    let budget = budget(lw, &clauses);
    let mut m = Matcher { lw, span, bound: Vec::new(), nodes: Vec::new() };
    if m.tree(&occs, &clauses, budget) {
        return m.emit(&clauses, ty, None);
    }
    let mut chain = Chain { next: None, fail: None, joins: Vec::new() };
    for one in clauses.chunks(1).rev() {
        m.tree(&occs, one, usize::MAX);
        m.link(one, ty, &mut chain);
    }
    let mut root = chain.next.expect("a match has a clause");
    for (join, rhs) in chain.joins.into_iter().rev() {
        m.lw.body.exprs[join] = Expr::Join { params: Range::default(), rhs, body: root };
        root = join;
    }
    root
}

/// The code of the trees built so far, the last first: the latest tree's code, not yet in a
/// join point; the join point it falls through to (none: the incomplete-match trap); and each
/// later tree's join point, with its code.
struct Chain {
    next: Option<ExprId>,
    fail: Option<ExprId>,
    joins: Vec<(ExprId, ExprId)>,
}

/// How many decision-tree nodes `clauses` may take before they are compiled one by one. Decision
/// trees are exponential in the number of columns at worst (Maranget 2008, §2; a 15-row match on a
/// constructor of 30 `Bool` fields made 28.7 million nodes). Clause by clause, as a backtracking
/// automaton (Le Fessant and Maranget, "Optimizing Pattern Matching", ICFP 2001), the code is
/// linear in the patterns' size and retests what earlier clauses tested.
fn budget(lw: &Lowering<'_, '_, '_>, clauses: &[Clause]) -> usize {
    let hir = &lw.typed().hir;
    let size: usize =
        clauses.iter().flat_map(|c| &c.pats).map(|&p| pattern_nodes(hir, p).count()).sum();
    PER_PATTERN_NODE * size + BASE
}

/// [`budget`]'s terms: what no ordinary `case` comes near.
const PER_PATTERN_NODE: usize = 16;
const BASE: usize = 4096;

/// A matrix cell: a pattern, the suffix of a list pattern from an element on, or a wildcard.
/// Variables and aliases are bound when a cell is placed, so a placed cell is a wildcard or
/// has a head.
#[derive(Clone, Copy)]
enum Cell {
    Wild,
    Pat(PatId),
    List { pat: PatId, from: u32 },
}

/// What a pattern's variable is bound to: the occurrence it matches, or a field of the record
/// an occurrence holds (a record pattern's).
#[derive(Clone, Copy)]
enum Source {
    Occ(VarId),
    Field(VarId, Symbol),
}

/// A pattern's variable and what it is bound to.
type Bound = (VarId, Source);

/// The end of a list of [`Matcher::bound`].
const NONE: u32 = u32::MAX;

/// A matrix row: its cells, the last of the variables bound so far (a list through
/// [`Matcher::bound`]), and its clause (its index in the run).
#[derive(Clone)]
struct Row {
    cells: Vec<Cell>,
    binds: u32,
    action: usize,
}

/// A clause matrix: its occurrences, and a row of one cell per occurrence for each clause
/// still possible.
struct Matrix {
    occs: Vec<VarId>,
    rows: Vec<Row>,
}

impl Matrix {
    /// Drops the columns every row leaves a wildcard: no decision tests them.
    fn prune(&mut self) {
        let keep: Vec<bool> = (0..self.occs.len())
            .map(|c| self.rows.iter().any(|r| !matches!(r.cells[c], Cell::Wild)))
            .collect();
        if keep.iter().all(|&k| k) {
            return;
        }
        retain_flagged(&mut self.occs, &keep);
        for row in &mut self.rows {
            retain_flagged(&mut row.cells, &keep);
        }
    }
}

/// `xs` without the items whose flag in `keep` is false.
fn retain_flagged<T>(xs: &mut Vec<T>, keep: &[bool]) {
    let mut flags = keep.iter();
    xs.retain(|_| *flags.next().expect("one flag per item"));
}

/// What a cell tests: a constructor's tag, or a literal (a `Char` or `String` by its value in
/// the pattern pool, where equal values are one entry).
#[derive(Clone, Copy, PartialEq, Eq)]
enum Head {
    Tag(u32),
    Int(i64),
    Char(u32),
    Str(u32),
}

/// A node of the decision tree, in [`Matcher::nodes`].
enum Node {
    Fail,
    /// A clause taken (its index in the run), with its variables in [`VarId`] order.
    Leaf {
        action: usize,
        binds: Vec<Bound>,
    },
    Switch {
        on: VarId,
        branches: Vec<Branch>,
        default: Option<usize>,
    },
}

/// A switch's way for one head: new occurrences for its fields, and the node it leads to.
struct Branch {
    head: Head,
    fields: Vec<VarId>,
    node: usize,
}

struct Matcher<'l, 'p, 'a, 'm> {
    lw: &'l mut Lowering<'p, 'a, 'm>,
    span: ByteRange,
    /// The rows' bound variables: each with the index of the one bound before it, or [`NONE`].
    bound: Vec<(Bound, u32)>,
    /// The tree, its root first; a node's children come after it.
    nodes: Vec<Node>,
}

impl Matcher<'_, '_, '_, '_> {
    /// The row of clause `k`, `clause`, matching `occs`.
    fn row(&mut self, occs: &[VarId], k: usize, clause: &Clause) -> Row {
        let mut row = Row { cells: Vec::with_capacity(occs.len()), binds: NONE, action: k };
        for (&p, &o) in clause.pats.iter().zip(occs) {
            self.place(&mut row, Cell::Pat(p), o);
        }
        row
    }

    /// Compiles the tree matching `occs` against `run`, a run of clauses, each row's action
    /// its index in `run`; `false` if it outgrows `budget` nodes (one clause alone is linear
    /// in its patterns).
    fn tree(&mut self, occs: &[VarId], run: &[Clause], budget: usize) -> bool {
        self.nodes.clear();
        self.bound.clear();
        let rows = run.iter().enumerate().map(|(k, c)| self.row(occs, k, c)).collect();
        self.compile(Matrix { occs: occs.to_vec(), rows }, budget)
    }

    /// Emits the tree just compiled from `run` in front of `chain`: the tree before it moves
    /// into a join point this one falls through to.
    fn link(&mut self, run: &[Clause], ty: TypeId, chain: &mut Chain) {
        if let Some(code) = chain.next.take() {
            // A placeholder until the chain is complete (`decide`).
            let join = self.lw.push(Expr::Fail, ty, self.span);
            chain.joins.push((join, code));
            chain.fail = Some(join);
        }
        chain.next = Some(self.emit(run, ty, chain.fail));
    }

    /// Places `cell`, matched against `occ`, at the end of `row`: variables and aliases are
    /// bound, a record's to its fields, and a list pattern becomes its suffix from 0.
    fn place(&mut self, row: &mut Row, mut cell: Cell, occ: VarId) {
        let hir = &self.lw.typed().hir;
        while let Cell::Pat(p) = cell {
            cell = match hir.pats[p] {
                PatKind::Var(l) => {
                    self.bind(row, l, Source::Occ(occ));
                    Cell::Wild
                }
                PatKind::Alias(q, l) => {
                    self.bind(row, l, Source::Occ(occ));
                    Cell::Pat(q)
                }
                // Each local is named as its field.
                PatKind::Record(ls) => {
                    for l in hir.ids(ls) {
                        self.bind(row, l, Source::Field(occ, hir.locals[l].0));
                    }
                    Cell::Wild
                }
                PatKind::Anything => Cell::Wild,
                PatKind::Error => {
                    self.lw.poisoned(hir.pat_span[p]);
                    Cell::Wild
                }
                PatKind::List(_) => Cell::List { pat: p, from: 0 },
                PatKind::Literal(_)
                | PatKind::Ctor { .. }
                | PatKind::Tuple(_)
                | PatKind::Unit
                | PatKind::Cons(..) => break,
            };
        }
        row.cells.push(cell);
    }

    /// Adds local `l`, bound to `source`, to the variables `row` binds.
    fn bind(&mut self, row: &mut Row, l: LocalId, source: Source) {
        self.bound.push(((self.lw.local(l), source), row.binds));
        row.binds = (self.bound.len() - 1) as u32;
    }

    /// The variables of the list ending at `last`, in [`VarId`] order.
    fn bound_vars(&self, mut last: u32) -> Vec<Bound> {
        let mut binds = Vec::new();
        while last != NONE {
            let (b, before) = self.bound[last as usize];
            binds.push(b);
            last = before;
        }
        binds.sort_unstable_by_key(|&(v, _)| v);
        binds
    }

    /// What a placed cell tests.
    fn head(&self, cell: Cell) -> Option<Head> {
        let typed = self.lw.typed();
        let p = match cell {
            Cell::Wild => return None,
            Cell::List { pat, from } => {
                let PatKind::List(xs) = typed.hir.pats[pat] else { unreachable!("a list pattern") };
                return Some(Head::Tag(u32::from(from < xs.len)));
            }
            Cell::Pat(p) => p,
        };
        Some(match typed.hir.pats[p] {
            PatKind::Literal(PatLit::Int(n)) => Head::Int(n),
            PatKind::Literal(PatLit::Char(k)) => Head::Char(k),
            PatKind::Literal(PatLit::Str(k)) => Head::Str(k),
            PatKind::Ctor { head, .. } => Head::Tag(self.lw.ctor(typed.hir.heads[head as usize]).1),
            PatKind::Tuple(_) | PatKind::Unit => Head::Tag(0),
            PatKind::Cons(..) => Head::Tag(1),
            _ => unreachable!("a placed cell is a wildcard or has a head"),
        })
    }

    /// A headed cell's fields, in order.
    fn fields(&self, cell: Cell) -> Vec<Cell> {
        let hir = &self.lw.typed().hir;
        match cell {
            Cell::Wild => Vec::new(),
            Cell::List { pat, from } => {
                let PatKind::List(xs) = hir.pats[pat] else { unreachable!("a list pattern") };
                if from == xs.len {
                    return Vec::new();
                }
                vec![Cell::Pat(hir.at(xs, from as usize)), Cell::List { pat, from: from + 1 }]
            }
            Cell::Pat(p) => match hir.pats[p] {
                PatKind::Ctor { args: ps, .. } | PatKind::Tuple(ps) => {
                    hir.ids(ps).map(Cell::Pat).collect()
                }
                PatKind::Cons(h, t) => vec![Cell::Pat(h), Cell::Pat(t)],
                _ => Vec::new(),
            },
        }
    }

    /// Maranget's compilation scheme `CC(o, P → A)`, from an explicit stack of matrices, each
    /// with the node it becomes; `false` if the tree outgrows `budget` nodes.
    fn compile(&mut self, root: Matrix, budget: usize) -> bool {
        let mut todo = vec![(self.reserve(), root)];
        while let Some((at, mut m)) = todo.pop() {
            if self.nodes.len() > budget {
                return false;
            }
            m.prune();
            self.nodes[at] = self.split(m, &mut todo);
        }
        true
    }

    /// A node for a matrix yet to be compiled.
    fn reserve(&mut self) -> usize {
        self.nodes.push(Node::Fail);
        self.nodes.len() - 1
    }

    /// `m`'s node: a failure, a leaf, or a switch on its needed column whose specialized and
    /// default matrices are left on `todo`.
    fn split(&mut self, m: Matrix, todo: &mut Vec<(usize, Matrix)>) -> Node {
        let Some(first) = m.rows.first() else { return Node::Fail };
        let Some(col) = needed_column(&m.rows) else {
            return Node::Leaf { action: first.action, binds: self.bound_vars(first.binds) };
        };
        let occ = m.occs[col];
        let mut heads: Vec<(Head, Cell)> = Vec::new();
        for row in &m.rows {
            if let Some(h) = self.head(row.cells[col])
                && !heads.iter().any(|&(g, _)| g == h)
            {
                heads.push((h, row.cells[col]));
            }
        }

        let mut branches = Vec::with_capacity(heads.len());
        for &(head, example) in &heads {
            let fields = self.field_vars(occ, head, self.fields(example).len());
            let occs = [&m.occs[..col], &fields, &m.occs[col + 1..]].concat();
            let mut rows = Vec::new();
            for row in &m.rows {
                let cell = row.cells[col];
                let parts = match self.head(cell) {
                    None => vec![Cell::Wild; fields.len()],
                    Some(h) if h == head => self.fields(cell),
                    Some(_) => continue,
                };
                let mut sub =
                    Row { cells: row.cells[..col].to_vec(), binds: row.binds, action: row.action };
                for (&part, &o) in parts.iter().zip(&fields) {
                    self.place(&mut sub, part, o);
                }
                sub.cells.extend_from_slice(&row.cells[col + 1..]);
                rows.push(sub);
            }
            let node = self.reserve();
            todo.push((node, Matrix { occs, rows }));
            branches.push(Branch { head, fields, node });
        }

        let default = (!self.covers(occ, &heads)).then(|| {
            let occs = [&m.occs[..col], &m.occs[col + 1..]].concat();
            let rows = m
                .rows
                .into_iter()
                .filter(|r| matches!(r.cells[col], Cell::Wild))
                .map(|mut r| {
                    r.cells.remove(col);
                    r
                })
                .collect();
            let node = self.reserve();
            todo.push((node, Matrix { occs, rows }));
            node
        });
        Node::Switch { on: occ, branches, default }
    }

    /// Whether `heads` are all the constructors of `occ`'s union (literals never are).
    fn covers(&self, occ: VarId, heads: &[(Head, Cell)]) -> bool {
        let core = self.lw.core();
        let Type::Union(u, _) = core.types[self.lw.body.vars[occ].ty] else { return false };
        heads.iter().all(|(h, _)| matches!(h, Head::Tag(_)))
            && heads.len() == core.unions[u].ctors.len()
    }

    /// New occurrences for the `arity` fields of `head`, typed from `occ`'s union (poisoned
    /// if `occ`'s type is).
    fn field_vars(&mut self, occ: VarId, head: Head, arity: usize) -> Vec<VarId> {
        let core = self.lw.core();
        let types: Vec<TypeId> = match (head, &core.types[self.lw.body.vars[occ].ty]) {
            (Head::Tag(tag), Type::Union(u, args)) => {
                let union = &core.unions[*u];
                let map: Vec<(TypeId, TypeId)> =
                    union.params.iter().copied().zip(args.iter().copied()).collect();
                let fields = union.ctors[tag as usize].clone();
                let types = self.lw.core_types();
                fields.into_iter().map(|f| types.subst(f, &map)).collect()
            }
            _ => vec![self.lw.core_types().intern(Type::Error); arity],
        };
        types.into_iter().map(|t| self.lw.fresh(t)).collect()
    }

    /// The tree compiled from `run` as Core, from its last node to its root (its work in
    /// proportion to the run's size, not the whole match's): a join point around it for each
    /// clause reached from two leaves or more, the other clauses' actions placed at their
    /// one leaf, and where no clause matches, a jump to `fail` if given,
    /// else the trap.
    fn emit(&mut self, run: &[Clause], ty: TypeId, fail: Option<ExprId>) -> ExprId {
        let span = self.span;
        let mut leaves = vec![(0, None); run.len()];
        for node in &self.nodes {
            if let Node::Leaf { action, binds } = node {
                leaves[*action] = (leaves[*action].0 + 1, Some(binds));
            }
        }
        // The code of each clause this tree reaches.
        let actions: Vec<Option<ExprId>> = leaves
            .iter()
            .zip(run)
            .map(|(&(n, _), c)| (n > 0).then_some(c.action))
            .collect();
        let code_of = |k: usize| actions[k].expect("a leaf's clause is reached");
        // A join point's node is reserved first: its leaves jump to it before it is built.
        let joins: Vec<Option<(ExprId, Vec<VarId>)>> = leaves
            .into_iter()
            .map(|(n, binds)| {
                let params = binds.map(|b: &Vec<Bound>| b.iter().map(|&(v, _)| v).collect());
                (n > 1).then(|| (self.lw.push(Expr::Fail, ty, span), params.unwrap_or_default()))
            })
            .collect();

        let nodes = std::mem::take(&mut self.nodes);
        let mut code: Vec<Option<ExprId>> = vec![None; nodes.len()];
        let built = |code: &[Option<ExprId>], k: usize| {
            code[k].expect("a node's children are emitted before it")
        };
        for (k, node) in nodes.into_iter().enumerate().rev() {
            code[k] = Some(match node {
                Node::Fail => failure(self.lw, fail, ty, span),
                Node::Leaf { action, binds } => match &joins[action] {
                    Some((to, _)) => {
                        let args: Vec<ExprId> =
                            binds.iter().map(|&(x, o)| self.bound(x, o)).collect();
                        let args = self.lw.body.list(args.iter().map(|a| a.0));
                        self.lw.push(Expr::Jump { to: *to, args }, ty, span)
                    }
                    None => binds.iter().rev().fold(code_of(action), |body, &(x, o)| {
                        let value = self.bound(x, o);
                        self.lw.push(Expr::Let { var: x, value, body }, ty, span)
                    }),
                },
                // A union of one constructor: its fields are taken with no test.
                Node::Switch { on, branches, default: None } if branches.len() == 1 => {
                    let Branch { head: Head::Tag(tag), fields, node } = &branches[0] else {
                        unreachable!("literals never cover a type")
                    };
                    self.unpack(on, *tag, fields, built(&code, *node), ty)
                }
                Node::Switch { on, branches, default } => {
                    let mut arms = Vec::with_capacity(branches.len() + 1);
                    for Branch { head, fields, node } in branches {
                        let code = built(&code, node);
                        let (test, code) = match head {
                            Head::Tag(tag) => {
                                (Test::Tag(tag), self.unpack(on, tag, &fields, code, ty))
                            }
                            Head::Int(n) => (Test::Int(n), code),
                            Head::Char(k) => (Test::Char(code_point(&self.literal(k))), code),
                            Head::Str(k) => {
                                let bytes = self.literal(k);
                                (Test::Str(self.lw.string(&bytes)), code)
                            },
                        };
                        arms.push(Arm { test, body: code });
                    }
                    if let Some(d) = default {
                        arms.push(Arm { test: Test::Default, body: built(&code, d) });
                    }
                    let arms = self.lw.body.arm_list(arms);
                    self.lw.push(Expr::Switch { on, arms }, ty, span)
                }
            });
        }

        let mut root = built(&code, 0);
        for (k, join) in joins.into_iter().enumerate().rev() {
            let Some((join, params)) = join else { continue };
            let params = self.lw.body.list(params.iter().map(|v| v.0));
            self.lw.body.exprs[join] = Expr::Join { params, rhs: code_of(k), body: root };
            root = join;
        }
        root
    }

    /// `code` with `fields` bound to the fields of `on`, which holds constructor `tag`.
    fn unpack(
        &mut self,
        on: VarId,
        tag: u32,
        fields: &[VarId],
        code: ExprId,
        ty: TypeId,
    ) -> ExprId {
        fields.iter().enumerate().rev().fold(code, |body, (index, &v)| {
            let field = Expr::Field { of: on, tag, index: index as u32 };
            let value = self.lw.push(field, self.lw.body.vars[v].ty, self.span);
            self.lw.push(Expr::Let { var: v, value, body }, ty, self.span)
        })
    }

    /// The value a leaf binds `x` to: its occurrence, or a field of one.
    fn bound(&mut self, x: VarId, source: Source) -> ExprId {
        match source {
            Source::Occ(o) => self.lw.use_var(o, self.span),
            Source::Field(of, field) => {
                let ty = self.lw.body.vars[x].ty;
                self.lw.push(Expr::Access { of, field }, ty, self.span)
            }
        }
    }

    /// The bytes a pattern literal's text denotes.
    fn literal(&self, k: u32) -> Vec<u8> {
        let mut bytes = Vec::new();
        decode(self.lw.typed().hir.pat_texts.get(k), &mut bytes);
        bytes
    }
}

/// Where no clause of a tree matches: a jump to `fail`, the next tree's join point, or after
/// the last tree, the incomplete-match trap.
fn failure(
    lw: &mut Lowering<'_, '_, '_>,
    fail: Option<ExprId>,
    ty: TypeId,
    span: ByteRange,
) -> ExprId {
    match fail {
        Some(to) => lw.push(Expr::Jump { to, args: Range::default() }, ty, span),
        None => lw.push(Expr::Fail, ty, span),
    }
}

/// The column to split on, or `None` if the first row is all wildcards.
fn needed_column(rows: &[Row]) -> Option<usize> {
    if rows[0].cells.iter().all(|c| matches!(c, Cell::Wild)) {
        return None;
    }
    let needed = |col: usize| rows.iter().filter(|r| !matches!(r.cells[col], Cell::Wild)).count();
    // `max_by_key` keeps the last of equal maxima: from the right, that is the leftmost.
    (0..rows[0].cells.len()).rev().max_by_key(|&col| needed(col))
}
