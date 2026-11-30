//! The typing walk over patterns (Elm's `Type/Constrain/Pattern.hs`).

use super::*;

impl Infer<'_> {
    /// A pattern's type (`Constrain/Pattern.hs`): sub-patterns are checked against the
    /// types their position gives, so a mismatch is reported at the sub-pattern.
    pub(super) fn pattern(&mut self, p: PatId) -> u32 {
        let hir = self.hir;
        let v = match hir.pats[p] {
            PatKind::Var(l) => {
                let v = self.fresh(Content::Flex(None));
                self.local_var[l] = v;
                v
            }
            PatKind::Anything => self.fresh(Content::Flex(None)),
            // An `Int` pattern is an `Int`, not a `number` (`PInt` is `T.int`).
            PatKind::Literal(PatLit::Int(_)) => self.app(TyCon::INT, &[]),
            PatKind::Literal(PatLit::Str(_)) => self.app(TyCon::STRING, &[]),
            PatKind::Literal(PatLit::Char(_)) => self.app(TyCon::CHAR, &[]),
            PatKind::Unit => self.unit_node,
            PatKind::Tuple(r) => {
                let xs: Vec<u32> = hir.ids(r).map(|x| self.pattern(x)).collect();
                let (start, len) = self.range(&xs);
                self.fresh(Content::Tuple(start, len))
            }
            PatKind::List(r) => {
                let elem = self.fresh(Content::Flex(None));
                for x in hir.ids(r) {
                    let xv = self.pattern(x);
                    self.expect(xv, elem, hir.pat_span[x]);
                }
                self.app(TyCon::LIST, &[elem])
            }
            // `h :: t` chains are a spine (architecture, "Spines"): the conses are walked
            // iteratively, each head against the element type, then the last tail and each
            // cons's tail against its list type, innermost first.
            PatKind::Cons(..) => {
                let mut conses: Vec<(PatId, u32)> = Vec::new();
                let mut q = p;
                while let PatKind::Cons(head, tail) = hir.pats[q] {
                    let elem = self.fresh(Content::Flex(None));
                    let list = self.app(TyCon::LIST, &[elem]);
                    let hv = self.pattern(head);
                    self.expect(hv, elem, hir.pat_span[head]);
                    conses.push((q, list));
                    q = tail;
                }
                let mut tv = self.pattern(q);
                let mut tail = q;
                for &(c, list) in conses.iter().rev() {
                    self.expect(tv, list, hir.pat_span[tail]);
                    // The outer conses record their types here; `p`'s is recorded below.
                    if c != p {
                        self.pat_var[c] = list;
                    }
                    tv = list;
                    tail = c;
                }
                tv
            }
            PatKind::Alias(inner, l) => {
                let v = self.pattern(inner);
                self.local_var[l] = v;
                v
            }
            PatKind::Ctor { head, args } => {
                let g = hir.heads[head as usize];
                match self.ctor_parts(g) {
                    Some((_, arg_types, result)) => {
                        for (a, &want) in hir.ids(args).zip(&arg_types) {
                            let av = self.pattern(a);
                            self.expect(av, want, hir.pat_span[a]);
                        }
                        result
                    }
                    None => {
                        // Still bind the arguments' locals (poisoned, like the pattern).
                        for a in hir.ids(args) {
                            let av = self.pattern(a);
                            self.poison(av);
                        }
                        self.fresh(Content::Error)
                    }
                }
            }
            // `{ a, b }`: `{ a : t, b : u | r }`, each local bound at its field's type.
            PatKind::Record(r) => {
                let fields: Vec<(Symbol, u32)> = hir
                    .ids(r)
                    .map(|l| {
                        let v = self.fresh(Content::Flex(None));
                        self.local_var[l] = v;
                        (hir.locals[l].0, v)
                    })
                    .collect();
                let ext = self.fresh(Content::Flex(None));
                self.record(fields, ext)
            }
            PatKind::Error => self.fresh(Content::Error),
        };
        self.pat_var[p] = v;
        v
    }

    /// The locals a pattern binds, in order.
    pub(super) fn pattern_locals(&self, p: PatId, out: &mut Vec<LocalId>) {
        let hir = self.hir;
        match hir.pats[p] {
            PatKind::Var(l) => out.push(l),
            PatKind::Alias(inner, l) => {
                self.pattern_locals(inner, out);
                out.push(l);
            }
            PatKind::Tuple(r) | PatKind::List(r) => {
                for x in hir.ids(r) {
                    self.pattern_locals(x, out);
                }
            }
            PatKind::Ctor { args, .. } => {
                for x in hir.ids(args) {
                    self.pattern_locals(x, out);
                }
            }
            PatKind::Cons(..) => {
                // Iteratively along the spine (architecture, "Spines").
                let mut q = p;
                while let PatKind::Cons(h, t) = hir.pats[q] {
                    self.pattern_locals(h, out);
                    q = t;
                }
                self.pattern_locals(q, out);
            }
            PatKind::Record(r) => out.extend(hir.ids(r)),
            PatKind::Anything | PatKind::Literal(_) | PatKind::Unit | PatKind::Error => {}
        }
    }
}
