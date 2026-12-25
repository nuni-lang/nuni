//! A split whose result can be represented by borrowed fields for a local match.

use elmx_base::Idx;
use elmx_core::Prim;

use crate::{Atom, End, Func, Op, Stmt, VarId};

impl Func {
    /// Find a split whose block is dropped in this invocation and whose fields
    /// are only inspected. Limit the stack space to one such split per function.
    pub fn local_split(&self) -> Option<VarId> {
        let root = self.stmts.iter().find_map(|&stmt| match stmt {
            Stmt::Let { var, op: Op::Prim(Prim::StrSplit, _) } => Some(var),
            _ => None,
        })?;
        let mut local = vec![false; self.vars.len()];
        local[root.index()] = true;
        // Next and Item borrow from the original block. B-I6 keeps it alive
        // through their uses. Reject all other ways to pass on a reference,
        // including jumps, so the next loop iteration may reuse the space.
        for b in self.forward()? {
            for &stmt in self.stmts(b) {
                let here = |a| matches!(a, Atom::Var(v) if local[v.index()]);
                let uses = |args| self.atoms(args).iter().copied().any(here);
                let escapes = match stmt {
                    Stmt::Dup(v) | Stmt::Free(v) => local[v.index()],
                    Stmt::Drop(v) => v != root && local[v.index()],
                    Stmt::Store { value, .. } => here(value),
                    Stmt::Pass { block, kept, .. } => local[block.index()] || uses(kept),
                    Stmt::Let { var, op } => match op {
                        Op::Item { block, .. } | Op::Next(_, block, _) => {
                            local[var.index()] = here(block);
                            false
                        }
                        Op::After(..)
                        | Op::Tag(..)
                        | Op::Global(_)
                        | Op::Root
                        | Op::Fail
                        | Op::Result(..) => false,
                        Op::Prim(
                            Prim::StrEq
                            | Prim::StrCompare
                            | Prim::StrLength
                            | Prim::StrContains
                            | Prim::StrStartsWith
                            | Prim::StrEndsWith
                            | Prim::ParseInt
                            | Prim::ParseFloat,
                            _,
                        ) => false,
                        Op::Prim(_, a)
                        | Op::Call(_, a)
                        | Op::Closure(_, a)
                        | Op::Con(_, a)
                        | Op::Cons(_, a)
                        | Op::Add(_, a)
                        | Op::Built(a)
                        | Op::Set(_, a)
                        | Op::Push(_, a)
                        | Op::Append(_, a)
                        | Op::Put(_, a)
                        | Op::Cut(a) => uses(a),
                        Op::Apply(fun, a) => here(fun) || uses(a),
                        Op::Take(v, a) | Op::Reuse { token: v, fields: a, .. } => {
                            local[v.index()] || uses(a)
                        }
                        Op::Slot(v, _) => local[v.index()],
                        Op::Seek(a, ..)
                        | Op::Out { block: a, .. }
                        | Op::Lend(a, _)
                        | Op::More(a, _)
                        | Op::Field(a, _)
                        | Op::Sole(a)
                        | Op::Filled(a) => here(a),
                    },
                };
                if escapes {
                    return None;
                }
            }
            if let End::Return(args) | End::Jump(_, args) = self.blocks[b].end {
                if self.atoms(args).iter().any(|&a| matches!(a, Atom::Var(v) if local[v.index()])) {
                    return None;
                }
            }
        }
        Some(root)
    }
}
