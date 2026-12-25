//! Reads an object's fields before a call that is given one of them.
//!
//! `case tree of Node l x r -> node (insert l) x r` reads `x` and `r` where they are used, after
//! the call. The object would be kept until then, and hold `l` along with the call: `insert`
//! would never find itself its one holder, and copy the whole path down a tree no one else has.
//! With every field read first, the object is taken apart before the call.

use nuni_base::Idx;
use nuni_low::{Atom, BlockId, Low, Op, Stmt, VarId};

/// Moves the reads of `low`, not yet counted, up over such calls.
pub fn early(low: &mut Low) {
    for f in low.funcs.iter_mut() {
        let mut from: Vec<Option<VarId>> = vec![None; f.vars.len()];
        for s in &f.stmts {
            if let Stmt::Let { var, op: Op::Field(Atom::Var(of), _) } = *s {
                from[var.index()] = Some(of);
            }
        }
        for b in (0..f.blocks.len()).map(BlockId::from_usize) {
            let range = f.blocks[b].stmts.as_usize();
            let (start, end) = (range.start, range.end);
            let mut at = start;
            while at < end {
                if let Stmt::Let { op: Op::Call(_, args) | Op::Apply(_, args), .. } = f.stmts[at] {
                    let objects: Vec<VarId> = (args.of(&f.atoms).iter())
                        .filter_map(|&a| if let Atom::Var(v) = a { from[v.index()] } else { None })
                        .collect();
                    for i in at + 1..end {
                        match f.stmts[i] {
                            Stmt::Let { op: Op::Field(Atom::Var(of), _), .. } if objects.contains(&of) => {}
                            _ => continue,
                        }
                        f.stmts[at..=i].rotate_right(1);
                        // A block that saw the call but not the read sees both.
                        for block in f.blocks.iter_mut() {
                            if let Some((p, seen)) = &mut block.scope
                                && *p == b
                                && (at - start + 1..=i - start).contains(&(*seen as usize))
                            {
                                *seen += 1;
                            }
                        }
                        at += 1;
                    }
                }
                at += 1;
            }
        }
    }
}
