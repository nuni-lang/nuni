//! Termination of monomorphization (`language.md`, *Monomorphization and class resolution*;
//! `types.termination`): a static check, before any copy is made, that the program needs
//! finitely many copies. Lutze, Schuster and Brachthäuser ("The Simple Essence of
//! Monomorphization", OOPSLA 2025) find cycles in the flow of types; this is that check, with
//! instance resolution in the flow.
//!
//! A node is a type variable: a definition's quantifier, or a `let`-bound local's (variables
//! are unique in the program). Each use in a body gives the quantifiers of what it uses types
//! over the body's variables: a quantifier `w` *receives* `τ`, so every copy of the body, its
//! variables standing for closed types, demands `w` at `τ` with them substituted. That is an
//! edge from each variable `v` of `τ` to `w`, which *grows* when `v` sits under a constructor
//! in `τ` (its weight is how deep), and is the *same* type when `τ` is `v`. A copy's types are
//! exactly its ancestors' types under these edges, so if no cycle holds a growing edge, the
//! types are bounded in depth over the program's finitely many constructors: finitely many
//! copies. A cycle with a growing edge is reported at the use that grows.
//!
//! A method resolves on the type of its class's variable. Where that type has a head, it
//! resolves as monomorphization will ([`Core::resolve`]): the instance's quantifiers receive
//! the head's arguments. Where it is a variable (`show x` in `Show (List a)`), the
//! resolution waits on that variable: each type the variable receives is resolved in turn, and
//! a variable it receives passes the wait back to the variable it came from. So the instances
//! in the flow are exactly those the program's types can reach, and a method's resolution
//! never stands for more than it is: `Show (Dict k v)` showing `List ( k, v )` is no cycle,
//! though `show` on a list's elements could reach `Dict`'s instance, since no `Dict` flows
//! there. Definitions are walked as they are demanded, from the roots, so an instance nothing
//! resolves to adds nothing.
//!
//! Each variable receives finitely many types (substituting a received type for an applied
//! variable's head makes no deeper type), so the walk ends, in time about the uses times the
//! types each variable receives.

use std::borrow::Cow;

use nuni_base::graph::sccs;
use nuni_base::hash::{FxHashMap as HashMap, FxHashSet as HashSet};
use nuni_base::{Diagnostic, IndexVec, Interner, Phase, Span, Symbol, codes};

use crate::class::MethodId;
use crate::ir::{Core, DefId, Expr, ExprId, VarId};
use crate::types::{Type, TypeId, Types};

/// The diagnostics of the cycles of growing types among the definitions `roots` demand: one per
/// cycle, at a use that grows, sorted. `names` resolves symbols for messages.
pub fn termination(core: &Core, roots: &[DefId], names: &Interner) -> Vec<Diagnostic> {
    let mut flow = Flow::new(core);
    for &root in roots {
        flow.demand(root);
    }
    flow.run();
    flow.diagnostics(names)
}

/// A use in a body: where an edge comes from.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Debug)]
struct Use {
    def: DefId,
    expr: ExprId,
}

/// An edge's strongest instance: its weight, the use that gave it and the type its target
/// received there.
#[derive(Clone, Copy, Debug)]
struct Edge {
    weight: u32,
    at: Use,
    received: TypeId,
}

/// A method's resolution waiting on the variable that heads its class's variable's type.
#[derive(Clone, PartialEq, Eq, Hash, Debug)]
struct Wait {
    method: MethodId,
    /// The method's instantiation: its first type a variable or that variable applied.
    args: Box<[TypeId]>,
    at: Use,
}

enum Job {
    /// Walk a demanded definition's body.
    Walk(DefId),
    /// Variable `w` receives a type at a use.
    Receive(TypeId, TypeId, Use),
    /// A method at an instantiation, at a use.
    Method(MethodId, Box<[TypeId]>, Use),
}

/// The flow of types being built.
struct Flow<'c> {
    core: &'c Core,
    /// The program's types, and those resolution builds (an applied variable's head
    /// substituted).
    types: Cow<'c, Types>,
    walked: IndexVec<DefId, bool>,
    /// Each node's variable, and each variable's node.
    vars: Vec<TypeId>,
    nodes: HashMap<TypeId, u32>,
    /// Per node: what it quantifies (a definition, or a local of its body), the types it
    /// received and the resolutions waiting on it.
    owner: Vec<Option<(DefId, Option<VarId>)>>,
    received: Vec<Vec<TypeId>>,
    waits: Vec<Vec<Wait>>,
    seen_received: HashSet<(u32, TypeId)>,
    seen_waits: HashSet<(u32, Wait)>,
    edges: HashMap<(u32, u32), Edge>,
    jobs: Vec<Job>,
}

impl<'c> Flow<'c> {
    fn new(core: &'c Core) -> Self {
        Flow {
            core,
            types: Cow::Borrowed(&core.types),
            walked: core.defs.iter().map(|_| false).collect(),
            vars: Vec::new(),
            nodes: HashMap::default(),
            owner: Vec::new(),
            received: Vec::new(),
            waits: Vec::new(),
            seen_received: HashSet::default(),
            seen_waits: HashSet::default(),
            edges: HashMap::default(),
            jobs: Vec::new(),
        }
    }

    fn run(&mut self) {
        while let Some(job) = self.jobs.pop() {
            match job {
                Job::Walk(d) => self.walk(d),
                Job::Receive(w, t, at) => self.receive(w, t, at),
                Job::Method(m, args, at) => self.method(m, args, at),
            }
        }
    }

    /// Definition `d`, walked once.
    fn demand(&mut self, d: DefId) {
        if !std::mem::replace(&mut self.walked[d], true) {
            self.jobs.push(Job::Walk(d));
        }
    }

    /// Variable `v`'s node, added if new.
    fn node(&mut self, v: TypeId) -> u32 {
        *self.nodes.entry(v).or_insert_with(|| {
            self.vars.push(v);
            self.owner.push(None);
            self.received.push(Vec::new());
            self.waits.push(Vec::new());
            self.vars.len() as u32 - 1
        })
    }

    /// The uses of `d`'s body.
    fn walk(&mut self, d: DefId) {
        let core = self.core;
        let def = &core.defs[d];
        let body = &def.body;
        let quantifiers = def.quant.iter().map(|&q| (q, None));
        let locals = body.vars.iter_enumerated();
        let locals = locals.flat_map(|(v, b)| body.ids(b.quant).map(move |q| (q, Some(v))));
        for (q, local) in quantifiers.chain(locals) {
            let n = self.node(q);
            self.owner[n as usize] = Some((d, local));
        }
        for e in body.walk() {
            let at = Use { def: d, expr: e };
            match body.exprs[e] {
                Expr::Global(g, inst) => {
                    self.demand(g);
                    let quant = &core.defs[g].quant;
                    self.receive_all(quant, &body.instantiation(quant, inst), at);
                }
                Expr::Local(v, inst) if body.vars[v].quant.len > 0 => {
                    let quant: Vec<TypeId> = body.ids(body.vars[v].quant).collect();
                    self.receive_all(&quant, &body.instantiation(&quant, inst), at);
                }
                Expr::Method(m, inst) => {
                    let args = body.instantiation(&core.methods[m].quant, inst);
                    self.jobs.push(Job::Method(m, args.into(), at));
                }
                _ => {}
            }
        }
    }

    /// Each of `quant` receives its type of `args` at `at`.
    fn receive_all(&mut self, quant: &[TypeId], args: &[TypeId], at: Use) {
        let jobs = quant.iter().zip(args).map(|(&w, &t)| Job::Receive(w, t, at));
        self.jobs.extend(jobs);
    }

    /// Variable `w` receives `t` at `at`: an edge from each variable of `t`, and every
    /// resolution waiting on `w` resolved at `t`.
    fn receive(&mut self, w: TypeId, t: TypeId, at: Use) {
        let to = self.node(w);
        for (v, depth) in depths(&self.types, t) {
            let from = self.node(v);
            let edge = Edge { weight: depth, at, received: t };
            self.edges
                .entry((from, to))
                .and_modify(|e| {
                    if depth > e.weight {
                        *e = edge;
                    }
                })
                .or_insert(edge);
        }
        if self.seen_received.insert((to, t)) {
            self.received[to as usize].push(t);
            for wait in self.waits[to as usize].clone() {
                self.resume(&wait, t);
            }
        }
    }

    /// Method `m` at `args`, used at `at`: resolved where its class's variable's type has a
    /// head, else waiting on the variable that heads it.
    fn method(&mut self, m: MethodId, args: Box<[TypeId]>, at: Use) {
        let core = self.core;
        let head = args[0];
        let var = match &self.types[head] {
            Type::Var { .. } => Some(head),
            Type::VarApp(xs) => Some(xs[0]),
            _ => None,
        };
        if let Some(v) = var {
            let node = self.node(v);
            let wait = Wait { method: m, args, at };
            if self.seen_waits.insert((node, wait.clone())) {
                for t in self.received[node as usize].clone() {
                    self.resume(&wait, t);
                }
                self.waits[node as usize].push(wait);
            }
            return;
        }
        // No instance: monomorphization reports it.
        if let Some((d, inst)) = core.resolve(&self.types, m, &args) {
            self.demand(d);
            self.receive_all(&core.defs[d].quant, &inst, at);
        }
    }

    /// Waiting resolution `wait`, its variable having received `t`: the method at its
    /// instantiation with `t` for the variable.
    fn resume(&mut self, wait: &Wait, t: TypeId) {
        let mut args = wait.args.clone();
        args[0] = match &self.types[wait.args[0]] {
            Type::VarApp(xs) => {
                let applied = [&[t][..], &xs[1..]].concat();
                self.types.to_mut().intern(Type::VarApp(applied.into()))
            }
            _ => t,
        };
        self.jobs.push(Job::Method(wait.method, args, wait.at));
    }

    /// One diagnostic per cycle with a growing edge, at its first growing edge's use.
    fn diagnostics(&self, names: &Interner) -> Vec<Diagnostic> {
        let mut out: Vec<Vec<u32>> = vec![Vec::new(); self.vars.len()];
        let mut edges: Vec<(&(u32, u32), &Edge)> = self.edges.iter().collect();
        edges.sort_unstable_by_key(|&(&pair, _)| pair);
        for &(&(from, to), _) in &edges {
            out[from as usize].push(to);
        }
        let components = sccs(&out);
        let mut component = vec![0; self.vars.len()];
        for (c, members) in components.iter().enumerate() {
            for &v in members {
                component[v as usize] = c;
            }
        }
        let mut growing: Vec<Option<(u32, u32, Edge)>> = vec![None; components.len()];
        for (&(from, to), &edge) in edges {
            let c = component[from as usize];
            let earlier = growing[c].is_some_and(|(_, _, e)| e.at <= edge.at);
            if edge.weight > 0 && component[to as usize] == c && !earlier {
                growing[c] = Some((from, to, edge));
            }
        }
        let mut diagnostics: Vec<Diagnostic> =
            growing.into_iter().flatten().map(|g| self.diagnostic(g, names)).collect();
        diagnostics.sort_by(|a, b| a.sort_key().cmp(&b.sort_key()));
        diagnostics
    }

    /// The name of what a node quantifies: a definition's, or its local's.
    fn name(&self, owner: Option<(DefId, Option<VarId>)>) -> Symbol {
        let Some((d, local)) = owner else { return nuni_base::NO_NAME };
        let def = &self.core.defs[d];
        local.map_or(def.site.name, |v| def.body.vars[v].name)
    }

    /// The diagnostic of growing edge `from -> to`.
    fn diagnostic(&self, (from, to, edge): (u32, u32, Edge), names: &Interner) -> Diagnostic {
        let v = self.vars[from as usize];
        let mut lettered = vec![v];
        lettered.extend(depths(&self.types, edge.received).into_iter().map(|(x, _)| x));
        let show = |t| self.types.show_lettered(t, &self.core.unions, names, &lettered);
        let (f, g) = (self.owner[from as usize], self.owner[to as usize]);
        let (received, had) = (show(edge.received), show(v));
        let message = if f == g {
            let f = names.resolve(self.name(f));
            format!(
                "`{f}` needs a copy of itself at `{received}` for its copy at `{had}`, without \
                 end: it would need one for every size of that type; give it a type that does \
                 not grow"
            )
        } else {
            let (f, g) = (names.resolve(self.name(f)), names.resolve(self.name(g)));
            format!(
                "`{g}` is needed at `{received}` for a copy of `{f}` at `{had}`, and that leads \
                 back to `{f}` at a larger type, without end: they would need a copy for every \
                 size of it; give them types that do not grow"
            )
        };
        let def = &self.core.defs[edge.at.def];
        let at = def.body.spans[edge.at.expr];
        let span = Span::new(def.site.file, at.start, at.end);
        Diagnostic::error(Phase::Backend, codes::GROWING_TYPE, span, message)
    }
}

/// Each variable of `t` and the depth of its deepest occurrence: how many constructors it sits
/// under, an extensible record's variable at its record's own depth (its fields are the
/// record's) and an applied variable at its application's (its arguments are its image's).
fn depths(types: &Types, t: TypeId) -> Vec<(TypeId, u32)> {
    let mut deepest: HashMap<TypeId, u32> = HashMap::default();
    let mut out: Vec<(TypeId, u32)> = Vec::new();
    let mut index: HashMap<TypeId, usize> = HashMap::default();
    let mut stack = vec![(t, 0)];
    while let Some((t, depth)) = stack.pop() {
        if !types.open(t) || deepest.get(&t).is_some_and(|&d| d >= depth) {
            continue;
        }
        deepest.insert(t, depth);
        match &types[t] {
            Type::Var { .. } => match index.get(&t) {
                Some(&k) => out[k].1 = depth,
                None => {
                    index.insert(t, out.len());
                    out.push((t, depth));
                }
            },
            Type::VarApp(xs) => {
                stack.push((xs[0], depth));
                stack.extend(xs[1..].iter().map(|&x| (x, depth + 1)));
            }
            Type::Record(fields, parts) => {
                let (fields, row) = parts.split_at(fields.len());
                stack.extend(fields.iter().map(|&x| (x, depth + 1)));
                stack.extend(row.iter().map(|&r| (r, depth)));
            }
            node => stack.extend(node.children().iter().map(|&x| (x, depth + 1))),
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use nuni_base::Symbol;

    use super::*;
    use crate::types::UnionId;

    #[test]
    fn a_variable_is_as_deep_as_the_constructors_over_it() {
        let mut types = Types::default();
        let (a, b, r) = (types.var(), types.var(), types.var());
        let list_a = types.intern(Type::Union(UnionId::LIST, [a].into()));
        let pair = types.intern(Type::Fn([list_a, b]));
        let record = types.intern(Type::Record([Symbol::LIST].into(), [pair, r].into()));
        assert_eq!(depths(&types, a), [(a, 0)]);
        assert_eq!(depths(&types, record), [(r, 0), (b, 2), (a, 3)]);
        let applied = types.intern(Type::VarApp([b, a].into()));
        let both = types.intern(Type::Fn([applied, list_a]));
        let mut found = depths(&types, both);
        found.sort_unstable();
        assert_eq!(found, [(a, 2), (b, 1)]);
    }
}
