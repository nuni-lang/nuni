//! Exhaustiveness and redundancy (`Patterns`; Elm's `Nitpick/PatternMatches.hs`), after
//! inference, over the HIR. A `case` reports its first branch no value reaches, else the
//! values no branch matches; a function's, lambda's or `let` destructuring's pattern reports
//! the values it does not match. Each pattern group reports at most one error.
//!
//! The walk visits every pattern group once; the driver sorts the diagnostics by position.
//!
//! A group that is ill-typed (a pattern whose type holds the poison type, or two heads of one
//! column from different families) or holds a poison pattern (one that failed to
//! canonicalize, or a constructor of an erroneous union) is skipped, so no error cascades
//! from an earlier one (plan M5-D4).

mod matrix;
mod space;

use nuni_base::hash::FxHashMap as HashMap;
use nuni_base::{Diagnostic, FileId, ModuleId, Phase, Span, codes};
use nuni_ir::{ExprId, ExprKind, Interface, LetDefId, PatId, PatKind, TypeId, TypeView, TypedIr};

use matrix::{Matrix, Stop, Token};
use space::{Cell, Space};

/// What [`check`] reads.
pub(crate) struct Input<'a> {
    pub typed: &'a TypedIr,
    pub file: FileId,
    pub module: ModuleId,
    pub interner: &'a nuni_base::Interner,
    pub imports: &'a HashMap<ModuleId, &'a Interface>,
    /// Whether the module already has a Names or Types error: a spent budget then ends the
    /// phase without a `Limit`, so that error decides the verdict.
    pub earlier_errors: bool,
}

/// The kind of a pattern group, as Elm reports it.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Group {
    /// A function's or lambda's parameter.
    Arg,
    /// A `let` destructuring.
    Destruct,
    /// A `case`'s branches.
    Case,
}

/// A step of the walk.
#[derive(Clone, Copy)]
enum Task {
    Expr(ExprId),
    Pattern(Group, PatId),
    Case(ExprId),
}

/// The work budget was spent; the phase ends.
struct Spent;

/// The module's Patterns diagnostics.
pub(crate) fn check(input: &Input<'_>) -> Vec<Diagnostic> {
    let hir = &input.typed.hir;
    let space = Space::new(hir, input.interner, input.module, input.imports);
    let mut c = Checker {
        matrix: Matrix::new(&space),
        space,
        input,
        tainted: tainted(&input.typed.types),
        // I5: work (matrix cells written) is bounded by a constant times the module's size.
        budget: 64 * (hir.pats.len() as u64 + hir.exprs.len() as u64) + 100_000,
        stack: Vec::new(),
        diags: Vec::new(),
    };
    for scc in hir.sccs() {
        for &d in scc {
            let def = &hir.defs[d];
            let params = hir.extra(def.params).iter().map(|&p| Task::Pattern(Group::Arg, PatId(p)));
            c.stack.extend(params.chain([Task::Expr(def.body)]).rev());
            if c.drain().is_err() {
                return c.diags;
            }
        }
    }
    c.diags
}

/// Per type of the module's table, whether the poison type is in it (a node's children
/// precede it).
fn tainted(types: &nuni_ir::TypeTable) -> Vec<bool> {
    let mut bad: Vec<bool> = Vec::with_capacity(types.len());
    for i in 0..types.len() {
        let b = |t: &TypeId| bad[t.0 as usize];
        let v = match types.view(TypeId(i as u32)) {
            TypeView::Error => true,
            TypeView::Var { .. } | TypeView::Unit => false,
            TypeView::Fn(a, r) => b(&a) || b(&r),
            TypeView::App(_, xs) | TypeView::Tuple(xs) => xs.iter().any(b),
            TypeView::Record { fields, ext, .. } => {
                fields.iter().any(|(_, t)| b(t)) || ext.as_ref().is_some_and(b)
            }
            TypeView::Alias { args, actual, .. } => b(&actual) || args.iter().any(b),
        };
        bad.push(v);
    }
    bad
}

struct Checker<'a> {
    input: &'a Input<'a>,
    space: Space<'a>,
    matrix: Matrix,
    tainted: Vec<bool>,
    budget: u64,
    /// The walk's pending steps, the next one last.
    stack: Vec<Task>,
    diags: Vec<Diagnostic>,
}

impl Checker<'_> {
    /// Runs the walk until the stack is empty.
    fn drain(&mut self) -> Result<(), Spent> {
        while let Some(t) = self.stack.pop() {
            match t {
                Task::Expr(e) => self.children(e),
                Task::Pattern(g, p) => {
                    self.group(g, self.input.typed.hir.pat_span[p], &[p])?;
                }
                Task::Case(e) => {
                    let hir = &self.input.typed.hir;
                    let ExprKind::Case { branches, .. } = hir.exprs[e] else { continue };
                    let rows: Vec<PatId> =
                        hir.extra(branches).chunks(2).map(|b| PatId(b[0])).collect();
                    self.group(Group::Case, hir.expr_span[e], &rows)?;
                }
            }
        }
        Ok(())
    }

    /// Pushes the steps under `e`.
    fn children(&mut self, e: ExprId) {
        let hir = &self.input.typed.hir;
        let mark = self.stack.len();
        let exprs = |r| hir.extra(r).iter().map(|&x| Task::Expr(ExprId(x)));
        let args = |r| hir.extra(r).iter().map(|&p| Task::Pattern(Group::Arg, PatId(p)));
        let values = |r| hir.extra(r).chunks(2).map(|f| Task::Expr(ExprId(f[1])));
        match hir.exprs[e] {
            ExprKind::Lambda { params, body } => {
                self.stack.extend(args(params).chain([Task::Expr(body)]));
            }
            ExprKind::Call { func, args } => {
                self.stack.push(Task::Expr(func));
                self.stack.extend(exprs(args));
            }
            ExprKind::Negate(x) | ExprKind::Access { record: x, .. } => {
                self.stack.push(Task::Expr(x));
            }
            ExprKind::List(r) | ExprKind::Tuple(r) => self.stack.extend(exprs(r)),
            ExprKind::If { branches, otherwise } => {
                self.stack.extend(exprs(branches).chain([Task::Expr(otherwise)]));
            }
            ExprKind::Let { defs, body } => {
                for &d in hir.extra(defs) {
                    let def = &hir.let_defs[LetDefId(d)];
                    match def.pattern {
                        Some(p) => self.stack.push(Task::Pattern(Group::Destruct, p)),
                        None => self.stack.extend(args(def.params)),
                    }
                    self.stack.push(Task::Expr(def.body));
                }
                self.stack.push(Task::Expr(body));
            }
            ExprKind::Case { scrutinee, branches } => {
                self.stack.extend([Task::Expr(scrutinee), Task::Case(e)]);
                let bodies = hir.extra(branches).chunks(2).map(|b| Task::Expr(ExprId(b[1])));
                self.stack.extend(bodies);
            }
            ExprKind::Update { record, fields } => {
                self.stack.push(Task::Expr(record));
                self.stack.extend(values(fields));
            }
            ExprKind::Record(fields) => self.stack.extend(values(fields)),
            ExprKind::Literal(_)
            | ExprKind::Local(_)
            | ExprKind::Global(_)
            | ExprKind::Kernel(..)
            | ExprKind::Accessor(_)
            | ExprKind::Error => {}
        }
        self.stack[mark..].reverse();
    }

    /// Checks one pattern group (`checkPatterns`), whose error is reported at `region`.
    fn group(&mut self, g: Group, region: (u32, u32), rows: &[PatId]) -> Result<(), Spent> {
        if rows.iter().any(|&p| self.poisoned(p)) {
            return Ok(());
        }
        let hir = &self.input.typed.hir;
        let reach = match self.matrix.reach(&self.space, rows, &mut self.budget) {
            Ok(r) => r,
            Err(Stop::Disagree) => return Ok(()),
            Err(Stop::Budget) => return Err(self.spent(region)),
        };
        if let Some(i) = reach.redundant {
            let msg = format!(
                "the {} pattern is redundant: a previous pattern handles every value of this \
                 shape",
                ordinal(i + 1)
            );
            self.report(codes::REDUNDANT_PATTERN, hir.pat_span[rows[i]], msg);
            return Ok(());
        }
        if reach.exhaustive {
            return Ok(());
        }
        // One more than shown says there are more.
        const SHOWN: usize = 4;
        let ws = match self.matrix.witnesses(&self.space, rows, SHOWN + 1, &mut self.budget) {
            Ok(ws) => ws,
            Err(Stop::Disagree) => return Ok(()),
            Err(Stop::Budget) => return Err(self.spent(region)),
        };
        let mut list: Vec<String> =
            ws.iter().take(SHOWN).map(|w| format!("`{}`", show(&self.space, w))).collect();
        if ws.len() > SHOWN {
            list.push("…".to_owned());
        }
        let list = list.join(", ");
        let (code, msg) = match g {
            Group::Case => (
                codes::MISSING_PATTERNS,
                format!("this `case` does not have branches for all possibilities: {list}"),
            ),
            Group::Arg => (
                codes::UNSAFE_PATTERN,
                format!("this pattern does not cover all possibilities, such as {list}"),
            ),
            Group::Destruct => (
                codes::UNSAFE_PATTERN,
                format!("this pattern does not cover all possible values, such as {list}"),
            ),
        };
        self.report(code, region, msg);
        Ok(())
    }

    /// Whether `p` or a pattern in it is a constructor of the poison family or has a type with
    /// the poison type (as an error pattern always does: inference gives it that type).
    fn poisoned(&self, p: PatId) -> bool {
        let t = self.input.typed;
        let mut stack = vec![p];
        while let Some(q) = stack.pop() {
            if self.tainted[t.pat_type[q].0 as usize] {
                return true;
            }
            match t.hir.pats[q] {
                PatKind::Ctor { args, .. } => {
                    if self.space.head(Cell::of(q)).is_some_and(|h| h.family == space::POISON) {
                        return true;
                    }
                    stack.extend(t.hir.extra(args).iter().map(|&x| PatId(x)));
                }
                PatKind::Tuple(r) | PatKind::List(r) => {
                    stack.extend(t.hir.extra(r).iter().map(|&x| PatId(x)));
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

    fn report(&mut self, code: nuni_base::DiagCode, at: (u32, u32), msg: String) {
        let span = Span::new(self.input.file, at.0, at.1);
        self.diags.push(Diagnostic::error(Phase::Patterns, code, span, msg));
    }

    /// Ends the phase on a spent budget: a `Limit`, unless an earlier error decides the
    /// verdict.
    fn spent(&mut self, at: (u32, u32)) -> Spent {
        if !self.input.earlier_errors {
            let span = Span::new(self.input.file, at.0, at.1);
            let msg = "checking patterns exceeded its work budget";
            self.diags.push(Diagnostic::limit(Phase::Patterns, codes::WORK_LIMIT, span, msg));
        }
        Spent
    }
}

/// `1st`, `2nd`, `3rd`, `4th`, … `11th`, `21st` (Elm's `intToOrdinal`).
fn ordinal(n: usize) -> String {
    let suffix = match (n % 100, n % 10) {
        (11..=13, _) => "th",
        (_, 1) => "st",
        (_, 2) => "nd",
        (_, 3) => "rd",
        _ => "th",
    };
    format!("{n}{suffix}")
}

/// Prints a missing value in Elm's pattern syntax (`Reporting/Error/Pattern.hs`
/// `patternToDoc`): constructors unqualified, a finite list as `[_,_]`, its entries in
/// reverse as Elm prints them, a `::` chain parenthesized unless it stands alone.
fn show(space: &Space<'_>, tokens: &[Token]) -> String {
    // The tree: in preorder, a node's arguments follow it.
    let mut kids: Vec<Vec<usize>> = vec![Vec::new(); tokens.len()];
    let mut open: Vec<(usize, u32)> = Vec::new();
    for (i, &t) in tokens.iter().enumerate() {
        if let Some((parent, left)) = open.last_mut() {
            kids[*parent].push(i);
            *left -= 1;
        }
        let arity = match t {
            Token::Ctor(h) => space.arity(h),
            Token::Wild => 0,
        };
        if arity > 0 {
            open.push((i, arity));
        }
        while open.last().is_some_and(|&(_, left)| left == 0) {
            open.pop();
        }
    }
    let mut out = String::new();
    Printer { space, tokens, kids: &kids }.doc(0, Ctx::Plain, &mut out);
    out
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Ctx {
    /// A constructor's argument.
    Arg,
    /// The head of a `::`.
    Head,
    /// Anywhere else.
    Plain,
}

struct Printer<'a> {
    space: &'a Space<'a>,
    tokens: &'a [Token],
    kids: &'a [Vec<usize>],
}

impl Printer<'_> {
    fn doc(&self, n: usize, ctx: Ctx, out: &mut String) {
        let is =
            |m: usize, tag| self.tokens[m] == Token::Ctor(space::Head { family: space::LIST, tag });
        let mut entries = Vec::new();
        let mut m = n;
        while is(m, 1) {
            entries.push(self.kids[m][0]);
            m = self.kids[m][1];
        }
        if is(m, 0) {
            out.push('[');
            for (i, &e) in entries.iter().rev().enumerate() {
                if i > 0 {
                    out.push(',');
                }
                self.doc(e, Ctx::Plain, out);
            }
            out.push(']');
            return;
        }
        if !entries.is_empty() {
            let paren = ctx != Ctx::Plain;
            if paren {
                out.push('(');
            }
            for &e in &entries {
                self.doc(e, Ctx::Head, out);
                out.push_str(" :: ");
            }
            self.doc(m, Ctx::Plain, out);
            if paren {
                out.push(')');
            }
            return;
        }
        let Token::Ctor(h) = self.tokens[n] else {
            out.push('_');
            return;
        };
        let args = &self.kids[n];
        match h.family {
            space::UNIT => out.push_str("()"),
            space::PAIR | space::TRIPLE => {
                out.push_str("( ");
                for (i, &a) in args.iter().enumerate() {
                    if i > 0 {
                        out.push_str(", ");
                    }
                    self.doc(a, Ctx::Plain, out);
                }
                out.push_str(" )");
            }
            family => {
                let paren = ctx == Ctx::Arg && !args.is_empty();
                if paren {
                    out.push('(');
                }
                let fam = &self.space.families[family as usize];
                match fam.names.get(h.tag as usize) {
                    Some(&name) => out.push_str(self.space.interner.resolve(name)),
                    None => out.push('_'),
                }
                for &a in args {
                    out.push(' ');
                    self.doc(a, Ctx::Arg, out);
                }
                if paren {
                    out.push(')');
                }
            }
        }
    }
}
