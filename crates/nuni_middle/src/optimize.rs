//! Optimization of monomorphic Core: [`specialize`] and [`simplify`] in turn, as each finds
//! work for the other, and [`fuse`] between them; then [`whole`], of what was not fused, [`same`], [`look`] and [`hollow`]. A function copied into its caller shows which functions the caller
//! passes on, and a specialized one is smaller and calls what it was given directly.

use nuni_core::{Core, DefId};

use crate::{fuse::{self, fuse}, hollow, look, same, simplify, simplify_last, specialize, whole};

/// How often the two run: a function passed through an object is known after the first.
const ROUNDS: usize = 3;

/// `core`, a monomorphic program, and `roots` in it, optimized. Debug builds check each step's
/// result (B-I1, B-I2).
pub fn optimize(core: &Core, roots: &[DefId]) -> (Core, Vec<DefId>) {
    let own = roots.len();
    // No pass may leave out a value that does something when it is evaluated. What is left of one may do nothing, though.
    let working = fuse::working(core, &nuni_core::reach(core, roots).order).into_iter().filter(|d| !roots.contains(d));
    let roots: Vec<DefId> = roots.iter().copied().chain(working).collect();
    let (mut core, mut roots) = checked("specialize", specialize(core, &roots));
    for _ in 1..ROUNDS {
        (core, roots) = checked("simplify", simplify(&core, &roots));
        (core, roots) = checked("fuse", fuse(&core, &roots));
        (core, roots) = checked("specialize", specialize(&core, &roots));
    }
    (core, roots) = checked("simplify", simplify(&core, &roots));
    (core, roots) = checked("whole", whole(&core, &roots));
    (core, roots) = checked("same", same(&core, &roots));
    (core, roots) = checked("simplify", simplify_last(&core, &roots));
    (core, roots) = checked("look", look(&core, &roots));
    (core, roots) = checked("hollow", hollow(&core, &roots));
    if roots.len() > own {
        let working = fuse::working(&core, &roots[own..]);
        roots.truncate(own);
        roots.extend(working);
        (core, roots) = checked("only", fuse::only(&core, &roots));
    }
    (core, roots)
}

fn checked(pass: &str, result: (Core, Vec<DefId>)) -> (Core, Vec<DefId>) {
    if cfg!(debug_assertions)
        && let Err(e) = nuni_core::check(&result.0).and(nuni_core::check_monomorphic(&result.0))
    {
        panic!("{pass} broke B-I1 or B-I2: {:?}", &e[..e.len().min(3)]);
    }
    result
}
