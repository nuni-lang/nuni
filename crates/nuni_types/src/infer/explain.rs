//! What a mismatch's message needs of the module: the names around the place, and both types
//! as they were before they were compared. A failed unification leaves the two half linked,
//! so a module that has one is inferred again, the same way, and each `expect` known to fail
//! first shows its types ([`super::infer`]): a module without errors pays nothing.

use super::*;
use crate::mismatch::{self, Callee, Site, Types};

/// Where two types meet.
#[derive(Clone, Copy)]
pub(super) enum Place {
    /// Argument `index` of `call`.
    Argument { call: ExprId, index: usize },
    /// What `call` calls, given argument `index`.
    Callee { call: ExprId, index: usize },
    Item(usize),
    Condition,
    /// Branch `index` of `of` (an `else` included).
    IfBranch { index: usize, of: usize },
    CaseBranch(usize),
    /// A result of the innermost annotated definition.
    Result,
    Negated,
    Access(Symbol),
    /// The record of update `.0`.
    Updated(ExprId),
    NewValue(Symbol),
    CasePattern,
    InnerPattern,
    /// A parameter of the innermost annotated definition.
    Parameter,
    Taken,
    /// A `do` block, as `andThen` gives it.
    Block,
    /// A step of a `do`, against the block.
    Step,
    /// What a step finds, against the pattern that names it.
    Found,
    /// What a step finds, on a line without a pattern.
    Alone,
    /// The last line of a `do`, against the block.
    LastStep,
    Other,
}

/// The most mismatches of a module said at length.
pub(super) const EXPLAINED: usize = 100;

impl Infer<'_> {
    /// The mismatch of `actual` and `expected` at `at`, at length; its line is empty if it is
    /// the usual one. Changes nothing the inference goes by.
    pub(super) fn explained(
        &mut self,
        actual: Var,
        expected: Var,
        at: ByteRange,
        place: Place,
    ) -> Diagnostic {
        let site = self.site(place);
        let (work, cut) = (self.work, self.freeze_cut);
        let records = std::mem::take(&mut self.record_memo);
        let mut table = TypeTable::default();
        let mut memo: HashMap<Var, TypeId> = HashMap::default();
        self.showing = true;
        let found = self.freeze(actual, &mut table, &mut memo, 0);
        let wanted = self.freeze(expected, &mut table, &mut memo, 0);
        self.showing = false;
        self.record_memo = records;
        (self.work, self.freeze_cut) = (work, cut);

        let types = Types { table: &table, interner: self.interner };
        let said = mismatch::explain(&types, &site, found, wanted);
        // The field of `record.field` is written last.
        let at = match place {
            Place::Access(f) => {
                let whole = self.span(at);
                let name = self.interner.resolve(f).len() as u32;
                Span::new(self.file, whole.end.saturating_sub(name).max(whole.start), whole.end)
            }
            _ => self.span(at),
        };
        let message = said.message.unwrap_or_default();
        let d = Diagnostic::error(Phase::Types, codes::TYPE_MISMATCH, at, message)
            .explain(said.above, said.below);
        match place {
            Place::Access(_) => d.offer(at, &said.instead),
            _ => d,
        }
    }

    fn site(&self, place: Place) -> Site {
        let name = |s: Symbol| self.interner.resolve(s).to_owned();
        let annotated = || match self.checking.last() {
            Some(&(Binder::Def(d), _)) => name(self.hir.defs[d].name),
            Some(&(Binder::Local(l), _)) => name(self.hir.locals[l].0),
            None => String::new(),
        };
        match place {
            Place::Argument { call, index } => {
                let (callee, of) = self.callee(call);
                Site::Argument { callee, index, of }
            }
            Place::Callee { call, index } => {
                let (callee, of) = self.callee(call);
                Site::Callee { callee, taken: index, of }
            }
            Place::Item(index) => Site::Item { index },
            Place::Condition => Site::Condition,
            Place::IfBranch { index, of } => Site::IfBranch { index, last: index + 1 == of },
            Place::CaseBranch(index) => Site::CaseBranch { index },
            Place::Result if self.checking.is_empty() => Site::Other,
            Place::Result => Site::Result { name: annotated() },
            Place::Negated => Site::Negated,
            Place::Access(f) => Site::Access { field: name(f) },
            Place::Updated(e) => {
                let ExprKind::Update { fields, .. } = self.hir.exprs[e] else {
                    return Site::Other;
                };
                Site::Updated { fields: self.hir.pairs(fields).map(|(f, _): (Symbol, ExprId)| name(f)).collect() }
            }
            Place::NewValue(f) => Site::NewValue { field: name(f) },
            Place::CasePattern => Site::CasePattern,
            Place::InnerPattern => Site::InnerPattern,
            Place::Parameter => Site::Parameter { name: annotated() },
            Place::Taken => Site::Taken,
            Place::Block => Site::Block,
            Place::Step => Site::Step { last: false },
            Place::Found => Site::Found,
            Place::Alone => Site::Alone,
            Place::LastStep => Site::Step { last: true },
            Place::Other => Site::Other,
        }
    }

    /// What `call` calls, and with how many arguments.
    fn callee(&self, call: ExprId) -> (Callee, usize) {
        let hir = self.hir;
        let ExprKind::Call { func, args } = hir.exprs[call] else {
            return (Callee::Unnamed, 1);
        };
        let of = args.len as usize;
        let name = |s: Symbol| Callee::Named(self.interner.resolve(s).to_owned());
        let callee = match hir.exprs[func] {
            ExprKind::Local(l) => name(hir.locals[l].0),
            ExprKind::Global(g) => {
                let own = g.module == hir.module;
                let i = g.item.index() as usize;
                let iface = self.ifaces.get(&g.module);
                let infix = of > 0 && hir.expr_span[hir.at(args, 0)].start < hir.expr_span[func].start;
                let op = iface.and_then(|m| m.binops.iter().find(|b| b.func == g.item));
                match (g.item.kind(), op, iface) {
                    (_, Some(op), _) if infix => {
                        Callee::Operator(self.interner.resolve(op.name).to_owned())
                    }
                    (ItemKind::Value, ..) if own => {
                        hir.defs.iter().nth(i).map_or(Callee::Unnamed, |d| name(d.name))
                    }
                    (ItemKind::Value, _, Some(m)) => {
                        // As written: with its module, unless only the name fits.
                        let at = hir.expr_span[func];
                        let value = self.interner.resolve(m.values[i].name);
                        let import = self.imports.iter().find(|i| i.module == g.module);
                        let module = import.and_then(|i| i.name).unwrap_or(m.canonical.module);
                        let module = self.interner.resolve(module);
                        Callee::Named(match (at.end - at.start) as usize > value.len() {
                            true => mismatch::qualified(module, value),
                            false => value.to_owned(),
                        })
                    }
                    (ItemKind::Alias, ..) if own => name(hir.aliases[i].name),
                    (ItemKind::Alias, _, Some(m)) => name(m.aliases[i].name),
                    (ItemKind::Ctor, ..) if own => {
                        let (u, k) = self.ctor_of[i];
                        name(hir.unions[u as usize].ctors[k as usize].name)
                    }
                    (ItemKind::Ctor, _, Some(m)) => name(m.ctors[i].name),
                    _ => Callee::Unnamed,
                }
            }
            _ => Callee::Unnamed,
        };
        (callee, of)
    }
}
