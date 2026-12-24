//! Exhaustiveness and redundancy (`Patterns`; Elm's `Nitpick/PatternMatches.hs:206`
//! `check`), after inference, over the HIR. A `case` reports its first branch no value
//! reaches, else the values no branch matches; a function's, lambda's or `let`
//! destructuring's pattern reports the values it does not match. Each pattern group reports
//! at most one error (`:400` `checkPatterns`). The algorithm is Maranget's usefulness
//! ("Warnings for pattern matching", 2007), in [`matrix`]; how patterns become constructors,
//! in [`space`].
//!
//! The walk visits every pattern group once; the driver sorts the diagnostics by position.
//!
//! A group that is ill-typed (a pattern whose type holds the poison type, or two heads of one
//! column from different families) or holds a poison pattern (one that failed to
//! canonicalize, or a constructor of an erroneous union) is skipped, so no error cascades
//! from an earlier one (plan M5-D4).

mod matrix;
pub(crate) mod space;

use elmx_base::hash::FxHashMap as HashMap;
use elmx_base::{ByteRange, DiagCode, Diagnostic, FileId, Interner, ModuleId, Phase, codes};
use elmx_ir::{ExprKind, Interface, PatId, PatKind, TypedIr};

use crate::messages;
use matrix::{Matrix, Stop};
use space::{Cell, Space};

pub(crate) use matrix::Token;

/// What [`check`] reads.
pub(crate) struct Input<'a> {
    pub typed: &'a TypedIr,
    pub file: FileId,
    pub interner: &'a Interner,
    pub imports: &'a HashMap<ModuleId, &'a Interface>,
    /// Per type of the typed IR's table, whether the poison type is in it ([`crate::tainted`]).
    pub tainted: &'a [bool],
    /// Whether the module already has a Names or Types error: a spent budget then ends the
    /// phase without a `Limit`, so that error decides the verdict ([`Checker::spent`]).
    pub earlier_errors: bool,
}

/// The kind of a pattern group, as Elm reports it (its `Context`: `BadArg`, `BadDestruct`,
/// `BadCase`).
#[derive(Clone, Copy, PartialEq, Eq)]
enum Group {
    /// A function's or lambda's parameter.
    Arg,
    /// A `let` destructuring.
    Destruct,
    /// A `case`'s branches.
    Case,
}

/// The work budget was spent; the phase ends.
struct Spent;

/// The module's Patterns diagnostics: every pattern group is checked once, wherever it sits
/// (the diagnostics are sorted by position after, so the order decides only which group a
/// spent budget stops at).
pub(crate) fn check(input: &Input<'_>) -> Vec<Diagnostic> {
    let hir = &input.typed.hir;
    let space = Space::new(hir, input.interner, input.imports);
    let mut c = Checker {
        matrix: Matrix::new(&space),
        space,
        input,
        // I5: work (matrix cells written) is bounded by a constant times the module's size.
        budget: crate::work_budget(hir.exprs.len() + hir.pats.len()),
        diags: Vec::new(),
    };
    // A spent budget has already reported (or, after an earlier error, not) in `spent`.
    let _ = c.all_groups();
    c.diags
}

struct Checker<'a> {
    input: &'a Input<'a>,
    space: Space<'a>,
    matrix: Matrix,
    budget: u64,
    diags: Vec<Diagnostic>,
}

impl Checker<'_> {
    /// Checks the module's pattern groups: each definition's, `let` definition's and lambda's
    /// parameters, each `let` destructuring, each `case` (Elm's `:237` `checkDef` and `:261`
    /// `checkExpr`).
    fn all_groups(&mut self) -> Result<(), Spent> {
        let hir = &self.input.typed.hir;
        for def in hir.defs.iter() {
            for p in hir.ids(def.params) {
                self.group(Group::Arg, hir.pat_span[p], &[p])?;
            }
        }
        for def in hir.let_defs.iter() {
            match def.pattern {
                Some(p) => self.group(Group::Destruct, hir.pat_span[p], &[p])?,
                None => {
                    for p in hir.ids(def.params) {
                        self.group(Group::Arg, hir.pat_span[p], &[p])?;
                    }
                }
            }
        }
        for (e, expr) in hir.exprs.iter_enumerated() {
            match *expr {
                ExprKind::Lambda { params, .. } => {
                    for p in hir.ids(params) {
                        self.group(Group::Arg, hir.pat_span[p], &[p])?;
                    }
                }
                ExprKind::Case { branches, .. } => {
                    let rows: Vec<PatId> = hir.pairs(branches).map(|(p, _)| p).collect();
                    self.group(Group::Case, hir.expr_span[e], &rows)?;
                }
                _ => {}
            }
        }
        Ok(())
    }

    /// Checks one pattern group (`checkPatterns`), whose error is reported at `region`. An
    /// ill-typed group (a poisoned pattern, or heads that disagree) is skipped.
    fn group(&mut self, g: Group, region: ByteRange, rows: &[PatId]) -> Result<(), Spent> {
        if rows.iter().any(|&p| self.poisoned(p)) {
            return Ok(());
        }
        match self.problem(g, region, rows) {
            Ok(Some((code, at, msg))) => self.report(code, at, msg),
            Ok(None) | Err(Stop::Disagree) => {}
            Err(Stop::Budget) => return Err(self.spent(region)),
        }
        Ok(())
    }

    /// The error of a group, if it has one: its first redundant row, else the values it
    /// misses (Elm checks redundancy first, `:483` `toNonRedundantRows`).
    fn problem(
        &mut self,
        g: Group,
        region: ByteRange,
        rows: &[PatId],
    ) -> Result<Option<(DiagCode, ByteRange, String)>, Stop> {
        let reach = self.matrix.reach(&self.space, rows, &mut self.budget)?;
        if let Some(i) = reach.redundant {
            let at = self.input.typed.hir.pat_span[rows[i]];
            return Ok(Some((codes::REDUNDANT_PATTERN, at, messages::redundant_pattern(i + 1))));
        }
        if reach.exhaustive {
            return Ok(None);
        }
        // One more than shown says there are more.
        let cap = messages::SHOWN + 1;
        let ws = self.matrix.witnesses(&self.space, rows, cap, &mut self.budget)?;
        let list = messages::missing_values(&self.space, &ws);
        let (code, msg) = match g {
            Group::Case => (codes::MISSING_PATTERNS, messages::missing_branches(&list)),
            Group::Arg => (codes::UNSAFE_PATTERN, messages::unsafe_argument(&list)),
            Group::Destruct => (codes::UNSAFE_PATTERN, messages::unsafe_destructure(&list)),
        };
        Ok(Some((code, region, msg)))
    }

    /// Whether `p` or a pattern in it is a constructor of the poison family or has a type with
    /// the poison type (as an error pattern always does: inference gives it that type).
    fn poisoned(&self, p: PatId) -> bool {
        let t = self.input.typed;
        let mut stack = vec![p];
        while let Some(q) = stack.pop() {
            if self.input.tainted[t.pat_type[q].0 as usize] {
                return true;
            }
            match t.hir.pats[q] {
                PatKind::Ctor { args, .. } => {
                    if self.space.head(Cell::of(q)).is_some_and(|h| h.family == space::POISON) {
                        return true;
                    }
                    stack.extend(t.hir.ids(args));
                }
                PatKind::Tuple(r) | PatKind::List(r) => {
                    stack.extend(t.hir.ids(r));
                }
                PatKind::Cons(h, tl) => stack.extend([h, tl]),
                PatKind::Alias(inner, _) => stack.push(inner),
                PatKind::Var(_)
                | PatKind::Anything
                | PatKind::Literal(_)
                | PatKind::Record(_)
                | PatKind::Unit
                | PatKind::Error => {}
            }
        }
        false
    }

    fn report(&mut self, code: DiagCode, at: ByteRange, msg: String) {
        let span = at.in_file(self.input.file);
        self.diags.push(Diagnostic::error(Phase::Patterns, code, span, msg));
    }

    /// Ends the phase on a spent budget: a `Limit`, unless an earlier error decides the
    /// verdict. Silent then by design (plan E6-D3): a `Limit` outranks an error in the
    /// verdict, so it would hide the error that made the module wrong, and the patterns left
    /// unchecked add nothing to a module already rejected
    /// (`a_spent_budget_is_a_limit_unless_an_earlier_error_decides`,
    /// `elmx_driver/tests/pipeline.rs`).
    fn spent(&mut self, at: ByteRange) -> Spent {
        if !self.input.earlier_errors {
            let span = at.in_file(self.input.file);
            let msg = messages::PATTERNS_WORK_LIMIT;
            self.diags.push(Diagnostic::limit(Phase::Patterns, codes::WORK_LIMIT, span, msg));
        }
        Spent
    }
}
