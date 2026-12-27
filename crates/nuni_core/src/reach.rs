//! What the roots reach, in the order top-level values are evaluated, and the `Backend`
//! diagnostics for it.
//!
//! A group comes after its dependencies, depth first from the roots, visiting the dependencies
//! of one global in the order of globals ([`Def::rank`]). A recursive group starts in rank order.
//! Within the group a read can initialize another value early. Each is evaluated once.
//! A method's use reaches every definition it may resolve to, each instance's and its class's
//! default: which of them it does resolve to is known only at a closed type.
//! The search keeps its own stack, since dependency chains are as long as the program.
//!
//! [`Def::rank`]: crate::ir::Def::rank

use nuni_base::{Diagnostic, IndexVec, Phase, Span, codes};

use crate::class::Base;
use crate::ir::{Core, DefId, Expr, Reason};

/// The reached definitions, in order of evaluation, and what they hold that the backend
/// cannot run.
#[derive(Clone, Debug, Default)]
pub struct Reach {
    /// Every definition the roots reach, each after the groups it depends on.
    pub order: Vec<DefId>,
    /// Definitions whose group can refer back to them during initialization.
    pub recursive: IndexVec<DefId, bool>,
    /// One per [`Expr::Unsupported`] node of a reached definition, sorted.
    pub diagnostics: Vec<Diagnostic>,
}

/// What `roots` reach, a program's `main` and then the values that are evaluated before it whatever it still reads, in the
/// order those are listed.
pub fn evaluated(core: &Core, roots: &[DefId]) -> Reach {
    let mut order = roots.to_vec();
    order.rotate_left(1.min(roots.len()));
    reach(core, &order)
}

/// What `roots` reach, in order of evaluation.
pub fn reach(core: &Core, roots: &[DefId]) -> Reach {
    // Vertex zero visits the roots in order. Build only reachable edges,
    // then visit entire recursive groups after their external dependencies.
    let mut out = Reach::default();
    let mut edges = vec![Vec::new(); core.defs.len() + 1];
    edges[0] = roots.iter().map(|d| d.0 + 1).collect();
    let mut seen: IndexVec<DefId, bool> = core.defs.iter().map(|_| false).collect();
    let mut pending = roots.to_vec();
    while let Some(d) = pending.pop() {
        if !std::mem::replace(&mut seen[d], true) {
            let deps = dependencies(core, d, &mut out.diagnostics);
            edges[d.0 as usize + 1] = deps.iter().map(|g| g.0 + 1).collect();
            pending.extend(deps);
        }
    }
    out.recursive = core.defs.iter().map(|_| false).collect();
    let groups = nuni_base::graph::sccs(&edges);
    for (i, group) in groups.iter().enumerate() {
        if group == [0] {
            break;
        }
        let start = out.order.len();
        for &vertex in group {
            let d = DefId(vertex - 1);
            out.recursive[d] = groups.cyclic(i);
            out.order.push(d);
        }
        out.order[start..].sort_unstable_by_key(|&d| (core.defs[d].rank, d));
    }
    out.diagnostics.sort_by(|a, b| a.sort_key().cmp(&b.sort_key()));
    out
}

/// The definitions `d`'s code reaches, in the order of globals; its unsupported nodes are
/// reported into `diagnostics`.
fn dependencies(core: &Core, d: DefId, diagnostics: &mut Vec<Diagnostic>) -> Vec<DefId> {
    let def = &core.defs[d];
    let mut deps = Vec::new();
    for e in def.body.walk() {
        match def.body.exprs[e] {
            Expr::Global(g, _) => deps.push(g),
            Expr::Method(m, _) => deps.extend(core.candidates(m)),
            // A comparison of a type's structure uses the instances written for its parts.
            Expr::Primitive(k) => {
                let class = Base::of_primitive(&core.primitives[k]).and_then(|b| core.class_of(b));
                let instances = core.instances.iter().filter(|((c, _), _)| Some(*c) == class);
                deps.extend(instances.flat_map(|(_, i)| i.methods.iter().flatten()));
            }
            Expr::Unsupported(reason) => {
                let at = def.body.spans[e];
                let span = Span::new(def.site.file, at.start, at.end);
                diagnostics.push(Diagnostic::error(
                    Phase::Backend,
                    codes::UNSUPPORTED,
                    span,
                    message(reason),
                ));
            }
            _ => {}
        }
    }
    deps.sort_unstable_by_key(|&g| (core.defs[g].rank, g));
    deps.dedup();
    deps
}

/// What an unsupported node's diagnostic says.
fn message(reason: Reason) -> &'static str {
    match reason {
        Reason::Error => "this code has an error, so it cannot run",
        Reason::RecursiveValue => {
            "a value defined through itself is not supported by the backend yet"
        }
        Reason::Missing => "this definition's module was not given to the backend",
    }
}
