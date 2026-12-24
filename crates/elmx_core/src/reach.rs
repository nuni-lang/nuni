//! What the roots reach, in the order top-level values are evaluated, and the `Backend`
//! diagnostics for it.
//!
//! A global comes after its dependencies, depth first from the roots, the dependencies of one
//! global in the order of globals ([`Def::rank`]), each global once; every top-level value is
//! evaluated where it is added. A definition's dependencies are the definitions its code
//! reaches. The search keeps its own stack, since dependency chains are as long as
//! the program.
//!
//! [`Def::rank`]: crate::ir::Def::rank

use elmx_base::{Diagnostic, IndexVec, Phase, Span, codes};

use crate::ir::{Core, DefId, Expr, Reason};

/// The reached definitions, in order of evaluation, and what they hold that the backend
/// cannot run.
#[derive(Clone, Debug, Default)]
pub struct Reach {
    /// Every definition the roots reach, each after its dependencies.
    pub order: Vec<DefId>,
    /// One per [`Expr::Unsupported`] node of a reached definition, sorted.
    pub diagnostics: Vec<Diagnostic>,
}

/// What `roots` reach, in order of evaluation.
pub fn reach(core: &Core, roots: &[DefId]) -> Reach {
    struct Frame {
        def: DefId,
        deps: Vec<DefId>,
        next: usize,
    }
    let mut out = Reach::default();
    let mut seen: IndexVec<DefId, bool> = core.defs.iter().map(|_| false).collect();
    let mut stack: Vec<Frame> = Vec::new();
    let mut enter = |d: DefId, stack: &mut Vec<Frame>, out: &mut Reach| {
        if !std::mem::replace(&mut seen[d], true) {
            stack.push(Frame {
                def: d,
                deps: dependencies(core, d, &mut out.diagnostics),
                next: 0,
            });
        }
    };
    for &root in roots {
        enter(root, &mut stack, &mut out);
        while let Some(top) = stack.last_mut() {
            match top.deps.get(top.next) {
                Some(&d) => {
                    top.next += 1;
                    enter(d, &mut stack, &mut out);
                }
                None => out.order.push(stack.pop().expect("the top").def),
            }
        }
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
        Reason::Effect => "ports and effect managers need the Elm runtime, which elmx does not have",
    }
}
