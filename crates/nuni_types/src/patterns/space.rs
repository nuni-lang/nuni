//! How exhaustiveness sees a module's patterns (Elm's `Nitpick/PatternMatches.hs:54`
//! `simplify`): every pattern is a constructor of a family applied to argument patterns, or
//! anything. A variable, `_` and a record pattern match anything; `p as x` is `p`; a tuple,
//! `()` and a list are constructors of built-in families (Elm's unions `:117` `unit`, `:127`
//! `pair`, `:137` `triple`, `:147` `list`; `[a, b]` is `a :: b :: []`); a literal is one of
//! infinitely many argument-less constructors of its kind (Elm's `Literal`, `:43`).
//!
//! A pattern's head is decided once per module, so the matrix's hot loop reads one entry per
//! cell; a list literal is read in place, from an element on, rather than rebuilt as `::`s.

use nuni_base::hash::FxHashMap as HashMap;
use nuni_base::{Interner, ModuleId, Symbol};
use nuni_ir::{AnnKind, Hir, Interface, ItemKind, PatId, PatKind, PatLit};

/// A family of constructors: what one column of a well-typed matrix ranges over.
pub(crate) struct Family {
    /// Each constructor's number of arguments, by tag; empty for a literal kind.
    pub arity: Vec<u32>,
    /// A union's constructor names, by tag (built-in families print by shape).
    pub names: Vec<Symbol>,
    /// Whether the family has infinitely many constructors (a literal kind).
    pub infinite: bool,
}

// The built-in families, by ID; unions follow (from `BUILT_IN`).

/// `()`.
pub(crate) const UNIT: u32 = 0;
pub(crate) const PAIR: u32 = 1;
pub(crate) const TRIPLE: u32 = 2;
/// `[]` (tag 0) and `::` (tag 1).
pub(crate) const LIST: u32 = 3;
/// `Int` literals, tagged densely in first-occurrence order.
pub(crate) const INT: u32 = 4;
/// `Char` literals, tagged by their literal pool entry.
pub(crate) const CHAR: u32 = 5;
/// `String` literals, tagged by their literal pool entry.
pub(crate) const STR: u32 = 6;
const BUILT_IN: u32 = 7;
/// The family of a constructor of a union with an erroneous declaration: a poison pattern.
pub(crate) const POISON: u32 = u32::MAX;

/// A constructor: its family and its position in it.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) struct Head {
    pub family: u32,
    pub tag: u32,
}

/// A pattern of a matrix: a HIR pattern (a list pattern from its element `at` on), or
/// anything.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) struct Cell {
    pat: u32,
    at: u32,
}

impl Cell {
    /// Anything, standing for no HIR pattern: a reach's final row, and the arguments a row of
    /// anything takes in a constructor's kid.
    pub(crate) const WILD: Cell = Cell { pat: u32::MAX, at: 0 };

    /// The HIR pattern `p`, whole.
    pub(crate) fn of(p: PatId) -> Cell {
        Cell { pat: p.0, at: 0 }
    }

    /// A row's origin, stored in the cell before its patterns: the group's row it came from,
    /// and whether the matrix it is in may decide that row's reach.
    pub(crate) fn origin(row: u32, relevant: bool) -> Cell {
        Cell { pat: row, at: u32::from(relevant) }
    }

    /// An origin's group row.
    pub(crate) fn row(self) -> u32 {
        self.pat
    }

    /// Whether an origin's row may be marked reached in its matrix.
    pub(crate) fn relevant(self) -> bool {
        self.at == 1
    }
}

/// A module's patterns as constructors.
pub(crate) struct Space<'a> {
    hir: &'a Hir,
    /// For printing constructor names.
    pub interner: &'a Interner,
    /// By family ID: the built-in families, then each union a pattern names.
    pub families: Vec<Family>,
    /// Per pattern (`p as x` resolved), its head, decided once: a constructor, [`ANYTHING`]'s
    /// family for a pattern of anything, or [`LIST_OF`]'s with a list literal's length as
    /// its tag (a list cell's head depends on its offset). The hot loop reads one entry.
    pat_head: Vec<Head>,
    /// How many distinct `Int` literals the module's patterns have (their tags are dense).
    ints: usize,
}

/// [`Space::pat_head`]'s family for a pattern of anything.
const ANYTHING: u32 = u32::MAX - 1;
/// [`Space::pat_head`]'s family for a list literal, its tag the list's length.
const LIST_OF: u32 = u32::MAX - 2;

impl<'a> Space<'a> {
    /// The families and heads of `hir`'s patterns, unions read from the module itself or from
    /// `imports`.
    pub(crate) fn new(
        hir: &'a Hir,
        interner: &'a Interner,
        imports: &HashMap<ModuleId, &Interface>,
    ) -> Self {
        let module = hir.module;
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
        let own = hir.ctor_slots();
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
        // Each `Int` literal's tag, dense in first-occurrence order.
        let mut int_tag: HashMap<i64, u32> = HashMap::default();
        for p in hir.pats.iter() {
            if let PatKind::Literal(PatLit::Int(v)) = *p {
                let next = int_tag.len() as u32;
                int_tag.entry(v).or_insert(next);
            }
        }
        let own_head = |p: &PatKind| {
            let h = |family, tag| Head { family, tag };
            match *p {
                PatKind::Var(_)
                | PatKind::Anything
                | PatKind::Record(_)
                | PatKind::Error
                | PatKind::Alias(..) => h(ANYTHING, 0),
                PatKind::Literal(PatLit::Int(v)) => h(INT, int_tag[&v]),
                PatKind::Literal(PatLit::Char(id)) => h(CHAR, id),
                PatKind::Literal(PatLit::Str(id)) => h(STR, id),
                PatKind::Unit => h(UNIT, 0),
                PatKind::Tuple(r) => h(if r.len == 2 { PAIR } else { TRIPLE }, 0),
                PatKind::List(r) => h(LIST_OF, r.len),
                PatKind::Cons(..) => h(LIST, 1),
                PatKind::Ctor { head, .. } => ctor[head as usize],
            }
        };
        let pat_head = hir
            .pats
            .iter_enumerated()
            .map(|(p, _)| own_head(&hir.pats[unaliased(hir, p)]))
            .collect();
        Space { hir, interner, families, pat_head, ints: int_tag.len() }
    }

    /// The most tags any family uses (an upper bound on a column's distinct heads).
    pub(crate) fn max_tags(&self) -> usize {
        let finite = self.families.iter().map(|f| f.arity.len()).max().unwrap_or(0);
        finite.max(self.ints).max(self.hir.pat_texts.len())
    }

    /// The constructor `c` is, or `None` for anything. A poison pattern's family is
    /// [`POISON`].
    pub(crate) fn head(&self, c: Cell) -> Option<Head> {
        if c == Cell::WILD {
            return None;
        }
        let h = self.pat_head[c.pat as usize];
        match h.family {
            ANYTHING => None,
            // `[]` (tag 0) past the last element, `::` (tag 1) before it.
            LIST_OF => Some(Head { family: LIST, tag: u32::from(c.at < h.tag) }),
            _ => Some(h),
        }
    }

    /// Pushes the argument patterns of `c`, a constructor (never [`Cell::WILD`]).
    pub(crate) fn args(&self, c: Cell, out: &mut Vec<Cell>) {
        let hir = self.hir;
        let p = unaliased(hir, PatId(c.pat));
        match hir.pats[p] {
            PatKind::Tuple(r) | PatKind::Ctor { args: r, .. } => {
                out.extend(hir.ids(r).map(Cell::of));
            }
            PatKind::List(r) if c.at < r.len => {
                out.push(Cell::of(hir.at(r, c.at as usize)));
                out.push(Cell { pat: p.0, at: c.at + 1 });
            }
            PatKind::Cons(h, t) => out.extend([Cell::of(h), Cell::of(t)]),
            _ => {}
        }
    }

    /// A constructor's number of arguments (a literal's: none).
    pub(crate) fn arity(&self, h: Head) -> u32 {
        self.families[h.family as usize].arity.get(h.tag as usize).copied().unwrap_or(0)
    }
}

/// `p` with every `p as x` around it removed.
fn unaliased(hir: &Hir, mut p: PatId) -> PatId {
    while let PatKind::Alias(inner, _) = hir.pats[p] {
        p = inner;
    }
    p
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
    ctors.iter().any(|c| hir.ids(c.args).any(|a| ann_has_error(hir, a)))
}

/// Whether an annotation contains one that failed to canonicalize.
fn ann_has_error(hir: &Hir, root: nuni_ir::AnnId) -> bool {
    let mut stack = vec![root];
    while let Some(a) = stack.pop() {
        match hir.anns[a] {
            AnnKind::Error => return true,
            AnnKind::Var(_) | AnnKind::Unit => {}
            AnnKind::Arrow(x, y) => stack.extend([x, y]),
            AnnKind::App { args: r, .. } | AnnKind::VarApp { args: r, .. } | AnnKind::Tuple(r) => {
                stack.extend(hir.ids(r));
            }
            AnnKind::Record { fields, .. } => {
                stack.extend(hir.pairs(fields).map(|(_, a)| a));
            }
        }
    }
    false
}
