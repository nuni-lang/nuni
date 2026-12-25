//! Kinds: which types take arguments, and how many (Jones, "A System of Constructor Classes:
//! Overloading and Implicit Higher-Order Polymorphism", FPCA 1993). Nothing is written: a type
//! declaration's parameters get their kinds from their uses in its constructors or its body,
//! the module's declarations solved together; a class's variable from its methods' types and
//! its superclasses; an annotation's variables from their uses and its context. A kind nothing
//! fixes is `*`.
//!
//! A type variable is applied to types only (its kind is `*` or `* -> … -> *`,
//! [`elmx_ir::Kind`]), so a kind is a count of arguments and solving is unification of counts:
//! a union-find whose members sit at offsets from their root (`f` applied to one argument in
//! a place of kind `k` has `k`'s count plus one), every member's count at least zero.
//!
//! Checked here: annotations (a variable's or a type's arguments of the kinds its parameters
//! take, a type of kind `*` wherever a value's type stands), contexts (a class on a variable of
//! its variable's kind), and instance heads (the head of its class's kind: `Functor (Result
//! e)` needs `Result e` of kind `* -> *`). Inference may then trust every type it builds from
//! these to be well-kinded.

use std::borrow::Cow;

use elmx_base::hash::FxHashMap as HashMap;
use elmx_base::{ByteRange, Diagnostic, FileId, Interner, ModuleId, Phase, Symbol, codes};
use elmx_ir::{AnnId, AnnKind, GlobalRef, Hir, Interface, ItemKind, Kind};

use crate::messages;

/// A kind as solving sees it: node `node`'s count of arguments plus `add`. Node 0 is fixed at
/// zero, so `{ node: 0, add: k }` is the constant `k`.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
struct Term {
    node: u32,
    add: u32,
}

impl Term {
    /// The constant kind `k`.
    fn of(k: Kind) -> Term {
        Term { node: 0, add: k.arity() }
    }

    /// `*`.
    const STAR: Term = Term { node: 0, add: 0 };

    /// This kind plus `n` more arguments.
    fn plus(self, n: u32) -> Term {
        Term { add: self.add + n, ..self }
    }
}

/// Why two kinds could not be made one.
enum Clash {
    /// Two different counts (or one below zero).
    Differ,
    /// A count equal to itself plus some more: `f f`.
    Infinite,
}

/// The union-find of argument counts: per node its parent, its offset from it (its count is
/// its parent's plus the offset), and per root its fixed count, if any, and the least offset of
/// its members from it (so fixing the root keeps every member at zero or more).
struct Solver {
    parent: Vec<u32>,
    offset: Vec<i64>,
    fixed: Vec<Option<i64>>,
    least: Vec<i64>,
}

impl Solver {
    /// A solver holding only node 0, fixed at zero.
    fn new() -> Solver {
        Solver { parent: vec![0], offset: vec![0], fixed: vec![Some(0)], least: vec![0] }
    }

    /// A new unknown kind.
    fn fresh(&mut self) -> Term {
        let node = self.parent.len() as u32;
        self.parent.push(node);
        self.offset.push(0);
        self.fixed.push(None);
        self.least.push(0);
        Term { node, add: 0 }
    }

    /// `n`'s root and `n`'s offset from it, the path compressed.
    fn find(&mut self, n: u32) -> (u32, i64) {
        let p = self.parent[n as usize];
        if p == n {
            return (n, 0);
        }
        let (root, above) = self.find(p);
        let off = self.offset[n as usize] + above;
        self.parent[n as usize] = root;
        self.offset[n as usize] = off;
        (root, off)
    }

    /// `t`'s count, if fixed.
    fn value(&mut self, t: Term) -> Option<i64> {
        let (root, off) = self.find(t.node);
        self.fixed[root as usize].map(|v| v + off + i64::from(t.add))
    }

    /// `t` as a kind, if fixed.
    fn kind(&mut self, t: Term) -> Option<Kind> {
        self.value(t).map(|v| Kind::of_arity(v.max(0) as u32))
    }

    /// Makes `a` and `b` one count; nothing changes on a clash.
    fn unify(&mut self, a: Term, b: Term) -> Result<(), Clash> {
        let ((ra, oa), (rb, ob)) = (self.find(a.node), self.find(b.node));
        // count(ra) = count(rb) + d
        let d = ob + i64::from(b.add) - oa - i64::from(a.add);
        if ra == rb {
            return match (d, self.fixed[ra as usize]) {
                (0, _) => Ok(()),
                (_, Some(_)) => Err(Clash::Differ),
                (_, None) => Err(Clash::Infinite),
            };
        }
        let least = self.least[rb as usize].min(self.least[ra as usize] + d);
        let fixed = match (self.fixed[ra as usize], self.fixed[rb as usize]) {
            (Some(x), Some(y)) if x != y + d => return Err(Clash::Differ),
            (Some(x), _) => Some(x - d),
            (None, y) => y,
        };
        if fixed.is_some_and(|v| v + least < 0) {
            return Err(Clash::Differ);
        }
        self.parent[ra as usize] = rb;
        self.offset[ra as usize] = d;
        self.least[rb as usize] = least;
        self.fixed[rb as usize] = fixed;
        Ok(())
    }

    /// Fixes every root nothing fixed at the least count that keeps its members at zero or
    /// more: an unconstrained kind is `*`.
    fn default_all(&mut self) {
        for n in 0..self.parent.len() {
            if self.parent[n] == n as u32 && self.fixed[n].is_none() {
                self.fixed[n] = Some(-self.least[n]);
            }
        }
    }
}

/// The kinds of the module's own declarations: its types' parameters and its classes'
/// variables, as terms (constants once solved).
#[derive(Clone, Default)]
pub(crate) struct Kinds {
    unions: Vec<Vec<Term>>,
    aliases: Vec<Vec<Term>>,
    classes: Vec<Term>,
}

impl Kinds {
    /// The kinds of the parameters of the module's union `u`.
    pub(crate) fn union(&self, u: usize) -> Vec<Kind> {
        self.unions[u].iter().map(|t| Kind::of_arity(t.add)).collect()
    }

    /// The kinds of the parameters of the module's alias `a`.
    pub(crate) fn alias(&self, a: usize) -> Vec<Kind> {
        self.aliases[a].iter().map(|t| Kind::of_arity(t.add)).collect()
    }

    /// The kind of the module's class `c`'s variable.
    pub(crate) fn class(&self, c: usize) -> Kind {
        Kind::of_arity(self.classes[c].add)
    }
}

/// What kind checking reads.
pub(crate) struct Input<'a> {
    pub(crate) hir: &'a Hir,
    pub(crate) ifaces: &'a HashMap<ModuleId, &'a Interface>,
    pub(crate) interner: &'a Interner,
    pub(crate) file: FileId,
}

/// One kind check: the solver, the module's kinds, the variables in scope and the errors.
struct Check<'i, 'a> {
    input: &'i Input<'a>,
    solver: Solver,
    /// Owned while the declarations are solved, borrowed once they are.
    kinds: Cow<'i, Kinds>,
    scope: HashMap<Symbol, Term>,
    diags: Vec<Diagnostic>,
}

/// The kinds of the module's types and classes, and the errors in its declarations: type
/// declarations, classes and instance heads with their contexts.
pub(crate) fn declarations(input: &Input<'_>) -> (Kinds, Vec<Diagnostic>) {
    let hir = input.hir;
    let mut solver = Solver::new();
    let mut params = |n: usize| (0..n).map(|_| solver.fresh()).collect::<Vec<_>>();
    let unions = hir.unions.iter().map(|u| params(u.params.len())).collect();
    let aliases = hir.aliases.iter().map(|a| params(a.params.len())).collect();
    let mut c = Check {
        input,
        solver,
        kinds: Cow::Owned(Kinds { unions, aliases, classes: Vec::new() }),
        scope: HashMap::default(),
        diags: Vec::new(),
    };
    // The types together, then the classes over them, then what uses both.
    for (u, d) in hir.unions.iter().enumerate() {
        c.enter(&d.params, &c.kinds.unions[u].clone());
        for ctor in &d.ctors {
            for a in hir.ids(ctor.args) {
                c.ann(a, Term::STAR);
            }
        }
    }
    for (a, d) in hir.aliases.iter().enumerate() {
        c.enter(&d.params, &c.kinds.aliases[a].clone());
        c.ann(d.body, Term::STAR);
    }
    c.solved();
    let classes = hir.classes.iter().map(|_| c.solver.fresh()).collect();
    c.kinds.to_mut().classes = classes;
    for (k, d) in hir.classes.iter().enumerate() {
        let own = c.kinds.classes[k];
        for s in &d.supers {
            let want = c.class_kind(s.class);
            if c.solver.unify(own, want).is_err() {
                let msg = c.class_clash(s.class, d.var, own);
                c.report(s.span, &msg);
            }
        }
        for m in &d.methods {
            c.enter(&[d.var], &[own]);
            c.annotation(m.annotation);
        }
    }
    c.solved();
    for d in &hir.instances {
        c.instance(d);
    }
    (c.kinds.into_owned(), c.diags)
}

impl Kinds {
    /// Checks a value's annotation and its context, `scope` the kinds of the enclosing
    /// annotations' variables it may use: the kinds of its own variables, or `None` after
    /// reporting its errors in `diags`.
    pub(crate) fn annotation(
        &self,
        input: &Input<'_>,
        ann: AnnId,
        scope: impl Iterator<Item = (Symbol, Kind)>,
        diags: &mut Vec<Diagnostic>,
    ) -> Option<HashMap<Symbol, Kind>> {
        let scope: HashMap<Symbol, Term> = scope.map(|(n, k)| (n, Term::of(k))).collect();
        let outer: Vec<Symbol> = scope.keys().copied().collect();
        let mut c = Check {
            input,
            solver: Solver::new(),
            kinds: Cow::Borrowed(self),
            scope,
            diags: Vec::new(),
        };
        c.annotation(ann);
        if !c.diags.is_empty() {
            diags.append(&mut c.diags);
            return None;
        }
        c.solver.default_all();
        let own = c.scope.into_iter().filter(|(n, _)| !outer.contains(n));
        Some(own.map(|(n, t)| (n, c.solver.kind(t).unwrap_or(Kind::STAR))).collect())
    }
}

impl<'a> Check<'_, 'a> {
    /// Starts a declaration or an annotation: `names` in scope at `terms`, nothing else.
    fn enter(&mut self, names: &[Symbol], terms: &[Term]) {
        self.scope = names.iter().copied().zip(terms.iter().copied()).collect();
    }

    /// Defaults what is unsolved, and makes every declaration's kind a constant.
    fn solved(&mut self) {
        self.solver.default_all();
        let solver = &mut self.solver;
        let mut constant = |t: &mut Term| *t = Term::of(solver.kind(*t).unwrap_or(Kind::STAR));
        let Kinds { unions, aliases, classes } = self.kinds.to_mut();
        unions.iter_mut().chain(aliases.iter_mut()).flatten().for_each(&mut constant);
        classes.iter_mut().for_each(constant);
    }

    /// An annotation of kind `*` with its context: each class on a variable of its kind.
    fn annotation(&mut self, ann: AnnId) {
        self.ann(ann, Term::STAR);
        for c in self.input.hir.context(ann) {
            let want = self.class_kind(c.class);
            let var = self.var(c.var);
            if self.solver.unify(var, want).is_err() {
                let msg = self.class_clash(c.class, c.var, var);
                self.report(c.span, &msg);
            }
        }
    }

    /// Annotation `root` in a place of kind `want`, and everything inside it, in preorder. The
    /// walk is iterative: an annotation may be as deep as its source is long.
    fn ann(&mut self, root: AnnId, want: Term) {
        let mut work = vec![(root, want)];
        while let Some((ann, want)) = work.pop() {
            let start = work.len();
            self.one(ann, want, &mut work);
            work[start..].reverse();
        }
    }

    /// Annotation `ann` in a place of kind `want`, its parts and their kinds pushed on `work`.
    fn one(&mut self, ann: AnnId, want: Term, work: &mut Vec<(AnnId, Term)>) {
        let hir = self.input.hir;
        let at = hir.ann_span[ann];
        match hir.anns[ann] {
            AnnKind::Var(name) => {
                let var = self.var(name);
                if let Err(clash) = self.solver.unify(var, want) {
                    let subject = messages::type_variable(self.text(name));
                    self.clash(clash, at, &subject, var, want);
                }
            }
            AnnKind::VarApp { var, args } => {
                let n = args.len;
                let head = self.var(var);
                if let Err(clash) = self.solver.unify(head, want.plus(n)) {
                    let name = self.text(var);
                    match (clash, self.solver.kind(head)) {
                        (Clash::Differ, Some(k)) if k.arity() < n => {
                            self.report(at, &messages::over_applied(name, &k.to_string(), n));
                        }
                        (clash, _) => {
                            let subject = messages::type_variable(name);
                            self.clash(clash, at, &subject, head, want.plus(n));
                        }
                    }
                }
                work.extend(hir.ids(args).map(|a| (a, Term::STAR)));
            }
            AnnKind::App { head, args } => {
                let g = hir.heads[head as usize];
                let params = self.params(g);
                let n = args.len as usize;
                // A partial application leaves parameters of kind `*` only: it stands where a
                // variable could, and a variable takes types.
                let rest = &params[n.min(params.len())..];
                let fits = self.solver.unify(want, Term::of(Kind::of_arity(rest.len() as u32)));
                let fits =
                    fits.is_ok() && rest.iter().all(|&p| self.solver.unify(p, Term::STAR).is_ok());
                if !fits {
                    let name = self.text(self.type_name(g));
                    let subject = messages::applied(name, n as u32);
                    let rest: Vec<Kind> =
                        rest.iter().map(|&p| self.solver.kind(p).unwrap_or(Kind::STAR)).collect();
                    let needs = self.shown(want);
                    let msg = messages::kind_mismatch(&subject, &Kind::constructor(&rest), &needs);
                    self.report(at, &msg);
                }
                work.extend(hir.ids(args).zip(params.iter().copied()));
            }
            AnnKind::Arrow(..) | AnnKind::Tuple(_) | AnnKind::Record { .. } | AnnKind::Unit => {
                if self.solver.unify(want, Term::STAR).is_err() {
                    let msg = messages::kind_mismatch("this type", "*", &self.shown(want));
                    self.report(at, &msg);
                }
                self.children(ann, work);
            }
            AnnKind::Error => {}
        }
    }

    /// The parts of an arrow, a tuple or a record, each of kind `*` (a record's extension
    /// too).
    fn children(&mut self, ann: AnnId, work: &mut Vec<(AnnId, Term)>) {
        let hir = self.input.hir;
        match hir.anns[ann] {
            AnnKind::Arrow(a, b) => work.extend([(a, Term::STAR), (b, Term::STAR)]),
            AnnKind::Tuple(parts) => work.extend(hir.ids(parts).map(|p| (p, Term::STAR))),
            AnnKind::Record { fields, ext } => {
                work.extend(hir.pairs(fields).map(|(_, f)| (f, Term::STAR)));
                if ext != u32::MAX {
                    let name = Symbol::from_raw(ext);
                    let var = self.var(name);
                    if let Err(clash) = self.solver.unify(var, Term::STAR) {
                        let subject = messages::type_variable(self.text(name));
                        self.clash(clash, hir.ann_span[ann], &subject, var, Term::STAR);
                    }
                }
            }
            _ => {}
        }
    }

    /// An instance's head: its type applied to its variables has its class's kind, and each
    /// class of its context is on a variable of that class's kind.
    fn instance(&mut self, d: &elmx_ir::InstanceDecl) {
        let params = self.params(d.head);
        let k = d.vars.len().min(params.len());
        let rest = &params[k..];
        let class = self.class_kind(d.class);
        let fits = self.solver.unify(class, Term::of(Kind::of_arity(rest.len() as u32)));
        if fits.is_err() || rest.iter().any(|&p| p != Term::STAR) {
            let rest: Vec<Kind> =
                rest.iter().map(|&p| self.solver.kind(p).unwrap_or(Kind::STAR)).collect();
            let vars: Vec<&str> = d.vars.iter().map(|&v| self.text(v)).collect();
            let head =
                [self.text(self.type_name(d.head))].into_iter().chain(vars).collect::<Vec<_>>();
            let msg = messages::instance_kind(
                self.class_text(d.class),
                &self.shown(class),
                &head.join(" "),
                &Kind::constructor(&rest),
            );
            return self.report(d.span, &msg);
        }
        self.enter(&d.vars, &params[..k]);
        for c in &d.context {
            let want = self.class_kind(c.class);
            let var = self.var(c.var);
            if self.solver.unify(var, want).is_err() {
                let msg = self.class_clash(c.class, c.var, var);
                self.report(c.span, &msg);
            }
        }
    }

    /// The kind of variable `name`: its scope's, or a new one (an annotation's own variable).
    fn var(&mut self, name: Symbol) -> Term {
        if let Some(&t) = self.scope.get(&name) {
            return t;
        }
        let t = self.solver.fresh();
        self.scope.insert(name, t);
        t
    }

    /// The kinds of type `g`'s parameters.
    fn params(&self, g: GlobalRef) -> Vec<Term> {
        if g == GlobalRef::LIST {
            return vec![Term::STAR];
        }
        let i = g.item.index() as usize;
        if g.module == self.input.hir.module {
            return match g.item.kind() {
                ItemKind::Union => self.kinds.unions[i].clone(),
                ItemKind::Alias => self.kinds.aliases[i].clone(),
                _ => unreachable!("not a type"),
            };
        }
        let iface = self.input.ifaces[&g.module];
        iface.param_kinds(g.item).iter().map(|&k| Term::of(k)).collect()
    }

    /// The kind of class `g`'s variable.
    fn class_kind(&self, g: GlobalRef) -> Term {
        let i = g.item.index() as usize;
        if g.module == self.input.hir.module {
            return self.kinds.classes[i];
        }
        Term::of(self.input.ifaces[&g.module].classes[i].kind)
    }

    /// The name of type `g`.
    fn type_name(&self, g: GlobalRef) -> Symbol {
        if g == GlobalRef::LIST {
            return Symbol::LIST;
        }
        let (i, alias) = (g.item.index() as usize, g.item.kind() == ItemKind::Alias);
        if g.module == self.input.hir.module {
            let hir = self.input.hir;
            return if alias { hir.aliases[i].name } else { hir.unions[i].name };
        }
        let iface = self.input.ifaces[&g.module];
        if alias { iface.aliases[i].name } else { iface.unions[i].name }
    }

    /// The name of class `g`.
    fn class_text(&self, g: GlobalRef) -> &'a str {
        let i = g.item.index() as usize;
        let name = if g.module == self.input.hir.module {
            self.input.hir.classes[i].name
        } else {
            self.input.ifaces[&g.module].classes[i].name
        };
        self.text(name)
    }

    /// The message for class `class` on variable `var` (of kind `has`) of another kind.
    fn class_clash(&mut self, class: GlobalRef, var: Symbol, has: Term) -> String {
        let want = self.class_kind(class);
        let (want, has) = (self.shown(want), self.shown(has));
        messages::class_kind(self.class_text(class), &want, self.text(var), &has)
    }

    /// Reports `subject`, of kind `has`, where kind `want` is needed.
    fn clash(&mut self, clash: Clash, at: ByteRange, subject: &str, has: Term, want: Term) {
        let msg = match clash {
            Clash::Infinite => messages::infinite_kind(subject),
            Clash::Differ => messages::kind_mismatch(subject, &self.shown(has), &self.shown(want)),
        };
        self.report(at, &msg);
    }

    /// `t` as a message writes it (`*` while unknown).
    fn shown(&mut self, t: Term) -> String {
        self.solver.kind(t).unwrap_or(Kind::STAR).to_string()
    }

    fn text(&self, s: Symbol) -> &'a str {
        self.input.interner.resolve(s)
    }

    fn report(&mut self, at: ByteRange, msg: &str) {
        let span = at.in_file(self.input.file);
        self.diags.push(Diagnostic::error(Phase::Types, codes::KIND_MISMATCH, span, msg));
    }
}
