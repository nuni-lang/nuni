//! How exhaustiveness sees a module's patterns (Elm's `simplify`): every pattern is a
//! constructor of a family applied to argument patterns, or anything. A variable, `_` and a
//! record pattern match anything; `p as x` is `p`; a tuple, `()` and a list are constructors
//! of built-in families (`[a, b]` is `a :: b :: []`); a literal is one of infinitely many
//! argument-less constructors of its kind.

use nuni_base::hash::FxHashMap as HashMap;
use nuni_base::{Interner, ModuleId, Symbol};
use nuni_ir::{AnnKind, Hir, Interface, ItemKind, PatId, PatKind, PatLit};

/// A family of constructors: what one column of a well-typed matrix ranges over.
pub(super) struct Family {
    /// Each constructor's number of arguments, by tag; empty for a literal kind.
    pub arity: Vec<u32>,
    /// A union's constructor names, by tag (built-in families print by shape).
    pub names: Vec<Symbol>,
    /// Whether the family has infinitely many constructors (a literal kind).
    pub infinite: bool,
}

/// The built-in families, by ID; unions follow.
pub(super) const UNIT: u32 = 0;
pub(super) const PAIR: u32 = 1;
pub(super) const TRIPLE: u32 = 2;
/// `[]` (tag 0) and `::` (tag 1).
pub(super) const LIST: u32 = 3;
pub(super) const INT: u32 = 4;
pub(super) const CHAR: u32 = 5;
pub(super) const STR: u32 = 6;
const BUILT_IN: u32 = 7;
/// The family of a constructor of a union with an erroneous declaration: a poison pattern.
pub(super) const POISON: u32 = u32::MAX;

/// A constructor: its family and its position in it.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(super) struct Head {
    pub family: u32,
    pub tag: u32,
}

/// A pattern of a matrix: a HIR pattern (a list pattern from its element `at` on), or
/// anything.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(super) struct Cell {
    pat: u32,
    at: u32,
}

impl Cell {
    pub const WILD: Cell = Cell { pat: u32::MAX, at: 0 };

    pub fn of(p: PatId) -> Cell {
        Cell { pat: p.0, at: 0 }
    }

    /// A row's origin, stored in the cell before its patterns: the group's row it came from,
    /// and whether the matrix it is in may decide that row's reach.
    pub fn origin(row: u32, relevant: bool) -> Cell {
        Cell { pat: row, at: u32::from(relevant) }
    }

    pub fn row(self) -> u32 {
        self.pat
    }

    pub fn relevant(self) -> bool {
        self.at == 1
    }
}

/// A module's patterns as constructors.
pub(super) struct Space<'a> {
    pub hir: &'a Hir,
    /// For printing constructor names.
    pub interner: &'a Interner,
    pub families: Vec<Family>,
    /// Per [`Hir::heads`] entry that a constructor pattern uses: its constructor.
    ctor: Vec<Head>,
    /// Each `Int` literal's tag, dense in first-occurrence order.
    int_tag: HashMap<i64, u32>,
}

impl<'a> Space<'a> {
    pub fn new(
        hir: &'a Hir,
        interner: &'a Interner,
        module: ModuleId,
        imports: &HashMap<ModuleId, &Interface>,
    ) -> Self {
        let built_in = |arity: Vec<u32>| Family { arity, names: Vec::new(), infinite: false };
        let literal = || Family { arity: Vec::new(), names: Vec::new(), infinite: true };
        let mut families = vec![
            built_in(vec![0]),
            built_in(vec![2]),
            built_in(vec![3]),
            built_in(vec![0, 2]),
            literal(),
            literal(),
            literal(),
        ];
        debug_assert_eq!(families.len() as u32, BUILT_IN);
        // The module's own constructor `k` (unions in source order) is (union, tag).
        let own: Vec<(u32, u32)> = (hir.unions.iter().enumerate())
            .flat_map(|(u, d)| (0..d.ctors.len() as u32).map(move |t| (u as u32, t)))
            .collect();
        let mut family_of: HashMap<(ModuleId, u32), u32> = HashMap::default();
        let mut ctor = vec![Head { family: POISON, tag: 0 }; hir.heads.len()];
        for (i, g) in hir.heads.iter().enumerate() {
            if g.item.kind() != ItemKind::Ctor {
                continue;
            }
            let k = g.item.index() as usize;
            let (union, tag) = if g.module == module {
                match own.get(k) {
                    Some(&(u, tag)) => (u, tag),
                    None => continue,
                }
            } else {
                match imports.get(&g.module).and_then(|i| i.ctors.get(k)) {
                    Some(c) => (c.union, c.tag),
                    None => continue,
                }
            };
            // Each union's family once (a union of 20,000 constructors has as many heads).
            let family = *family_of.entry((g.module, union)).or_insert_with(|| {
                families.push(match imports.get(&g.module) {
                    Some(iface) if g.module != module => imported(iface, union),
                    _ if erroneous(hir, union) => return POISON,
                    _ => local(hir, union),
                });
                families.len() as u32 - 1
            });
            ctor[i] = Head { family, tag };
        }
        let mut int_tag = HashMap::default();
        for p in hir.pats.iter() {
            if let PatKind::Literal(PatLit::Int(v)) = *p {
                let next = int_tag.len() as u32;
                int_tag.entry(v).or_insert(next);
            }
        }
        Space { hir, interner, families, ctor, int_tag }
    }

    /// The most tags any family uses (an upper bound on a column's distinct heads).
    pub fn max_tags(&self) -> usize {
        let finite = self.families.iter().map(|f| f.arity.len()).max().unwrap_or(0);
        finite.max(self.int_tag.len()).max(self.hir.literal_ends.len())
    }

    /// `c` with every `p as x` around it removed.
    fn resolve(&self, mut c: Cell) -> Cell {
        while c != Cell::WILD
            && let PatKind::Alias(inner, _) = self.hir.pats[PatId(c.pat)]
        {
            c = Cell::of(inner);
        }
        c
    }

    /// The constructor `c` is, or `None` for anything. A poison pattern's family is
    /// [`POISON`].
    pub fn head(&self, c: Cell) -> Option<Head> {
        let c = self.resolve(c);
        if c == Cell::WILD {
            return None;
        }
        let h = |family, tag| Some(Head { family, tag });
        match self.hir.pats[PatId(c.pat)] {
            PatKind::Var(_) | PatKind::Anything | PatKind::Record(_) | PatKind::Error => None,
            PatKind::Alias(..) => unreachable!("resolved"),
            PatKind::Literal(PatLit::Int(v)) => h(INT, self.int_tag[&v]),
            PatKind::Literal(PatLit::Char(id)) => h(CHAR, id),
            PatKind::Literal(PatLit::Str(id)) => h(STR, id),
            PatKind::Unit => h(UNIT, 0),
            PatKind::Tuple(r) => h(if r.len == 2 { PAIR } else { TRIPLE }, 0),
            PatKind::List(r) => h(LIST, u32::from(c.at < r.len)),
            PatKind::Cons(..) => h(LIST, 1),
            PatKind::Ctor { head, .. } => Some(self.ctor[head as usize]),
        }
    }

    /// Pushes the argument patterns of `c`, a constructor.
    pub fn args(&self, c: Cell, out: &mut Vec<Cell>) {
        let c = self.resolve(c);
        let hir = self.hir;
        match hir.pats[PatId(c.pat)] {
            PatKind::Tuple(r) | PatKind::Ctor { args: r, .. } => {
                out.extend(hir.extra(r).iter().map(|&q| Cell::of(PatId(q))));
            }
            PatKind::List(r) if c.at < r.len => {
                out.push(Cell::of(PatId(hir.extra(r)[c.at as usize])));
                out.push(Cell { pat: c.pat, at: c.at + 1 });
            }
            PatKind::Cons(h, t) => out.extend([Cell::of(h), Cell::of(t)]),
            _ => {}
        }
    }

    /// A constructor's number of arguments.
    pub fn arity(&self, h: Head) -> u32 {
        self.families[h.family as usize].arity.get(h.tag as usize).copied().unwrap_or(0)
    }
}

/// The family of the module's own union `u`.
fn local(hir: &Hir, u: u32) -> Family {
    let ctors = &hir.unions[u as usize].ctors;
    Family {
        arity: ctors.iter().map(|c| c.args.len).collect(),
        names: ctors.iter().map(|c| c.name).collect(),
        infinite: false,
    }
}

/// The family of union `u` of an imported interface.
fn imported(iface: &Interface, u: u32) -> Family {
    let ctors: Vec<_> =
        iface.unions[u as usize].ctors.iter().map(|&j| &iface.ctors[j as usize]).collect();
    Family {
        arity: ctors.iter().map(|c| c.args.len() as u32).collect(),
        names: ctors.iter().map(|c| c.name).collect(),
        infinite: false,
    }
}

/// Whether the module's own union `u` has a constructor argument that failed to
/// canonicalize: its constructors are poison patterns.
fn erroneous(hir: &Hir, u: u32) -> bool {
    let ctors = &hir.unions[u as usize].ctors;
    ctors.iter().any(|c| hir.extra(c.args).iter().any(|&a| ann_has_error(hir, nuni_ir::AnnId(a))))
}

/// Whether an annotation contains one that failed to canonicalize.
fn ann_has_error(hir: &Hir, root: nuni_ir::AnnId) -> bool {
    let mut stack = vec![root];
    while let Some(a) = stack.pop() {
        match hir.anns[a] {
            AnnKind::Error => return true,
            AnnKind::Var(_) | AnnKind::Unit => {}
            AnnKind::Arrow(x, y) => stack.extend([x, y]),
            AnnKind::App { args: r, .. } | AnnKind::Tuple(r) => {
                stack.extend(hir.extra(r).iter().map(|&x| nuni_ir::AnnId(x)));
            }
            AnnKind::Record { fields, .. } => {
                stack.extend(
                    hir.extra(fields)
                        .chunks(2)
                        .filter_map(|p| p.get(1))
                        .map(|&x| nuni_ir::AnnId(x)),
                );
            }
        }
    }
    false
}
