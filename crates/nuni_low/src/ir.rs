//! The Low IR (`language.md`, *Low IR and Perceus*): first-order functions in A-normal form,
//! each a tree of basic blocks with parameters.
//!
//! A block is a run of statements `let x = op(atoms)` ended by a `return`, a `jump` to a
//! block with arguments, or a `switch` on an integer. Join points are blocks with parameters
//! (Maurer et al., PLDI 2017), entered only by jumps, so code nests no deeper than one block
//! and the emitter writes each block as a label reached by `goto`. Block 0 is the function's
//! entry, whose parameters are the function's, so a self tail call is a jump to it.
//!
//! Every block but the entry is declared inside another, after a prefix of its statements:
//! it sees the variables bound there and in that block's own scope, as the Core node it
//! comes from saw them. Every variable has a layout; operands are atoms: variables and
//! literals.
//!
//! References are counted explicitly once Perceus has run (B-I6): a pointer-like variable
//! owns a reference to its object, but for the value of a `Field` or `Global`, which borrows
//! one from where it was read. Calls, applications, objects made, returns and jumps consume
//! their pointer-like operands, as do list writes, string append and string push
//! ([`Prim::consumes`]). Other primitives, `Field` and `Tag` borrow theirs. A `dup` adds a
//! reference and a `drop` gives one up.
//! A store consumes what it stores. A function borrows the parameters
//! [`Func::borrowed`] names: its caller keeps them. A `take` consumes an object whose
//! fields were read and gives the fields it lists a reference each; what it returns, a *token*,
//! is the object's memory if no one else held it, to be used once, by a `reuse` or a `free`.
//! Literals, constants and holes are never counted.
//!
//! A list is two values, a block and the position of its first element in it (`docs/list.md`):
//! `[]` is [`Atom::Imm`] 0 and 0. A variable that holds a block owns or borrows it as any object;
//! what [`Op::Item`] and [`Op::Next`] read borrows from it. [`Op::Cons`] and [`Op::Built`] consume
//! their operands and give both values of a list. A list being built from its front is a block no
//! one else holds, or `[]`'s immediate; [`Op::Add`] consumes it and gives it back. A
//! [`Stmt::Pass`] does for a list's first element what a `take` does for an object.
//!
//! An object may be made with a hole, a field a later store fills (tail recursion modulo cons):
//! the one mutation in Low, of an object no one has read yet.

use nuni_base::Range;
use nuni_base::Texts;
use nuni_base::{Idx, IndexVec, NO_NAME, Symbol, newtype_index};
use nuni_core::{Layout, LayoutId, Layouts, Prim, Site, StrId};

newtype_index!(
    /// A function of a [`Low`] program.
    pub struct FuncId;
);
newtype_index!(
    /// A top-level value of a [`Low`] program.
    pub struct GlobalId;
);
newtype_index!(
    /// A constant object of a [`Low`] program.
    pub struct ConstId;
);
newtype_index!(
    /// A block of a [`Func`].
    pub struct BlockId;
);
newtype_index!(
    /// A variable of a [`Func`]: bound once, by a block parameter or a statement.
    pub struct VarId;
);

impl BlockId {
    /// A function's entry block.
    pub const ENTRY: BlockId = BlockId(0);
}

/// A whole program in Low.
#[derive(Clone, Debug, Default)]
pub struct Low {
    /// Every function.
    pub funcs: IndexVec<FuncId, Func>,
    /// Every top-level value, in the order they are evaluated, before any root runs.
    pub globals: IndexVec<GlobalId, Global>,
    /// Every constant object, each after the constants it holds.
    pub consts: IndexVec<ConstId, Const>,
    /// What each root of the source program is.
    pub roots: Vec<Top>,
    /// Every layout a variable has.
    pub layouts: Layouts,
    /// String literals, decoded (UTF-8).
    pub strings: Texts<StrId>,
}

impl Low {
    /// The layout of atom `a` of function `f`.
    pub fn atom_layout(&self, f: &Func, a: Atom) -> Layout {
        a.layout(|v| self.layouts[f.vars[v].layout])
    }
}

/// A top-level definition of the source program, as Low holds it.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Top {
    /// A function.
    Func(FuncId),
    /// A value, evaluated once.
    Global(GlobalId),
}

/// An object built only from literals and constants: static data, never allocated (`rc == 0`).
#[derive(Clone, Debug)]
pub struct Const {
    /// What it is.
    pub kind: ConstKind,
    /// What it holds, literals and earlier constants: a constructor's fields in slot order,
    /// pointer-like first, or a list's elements one after another, each so.
    pub fields: Vec<Atom>,
}

/// What a constant is.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum ConstKind {
    /// An object of this constructor.
    Con(u32),
    /// A block of a list of such elements, going on with the constant list at position 0 of the
    /// atom: `[]`, or an earlier constant.
    List(Cell, Atom),
}

/// A top-level value: its function's result, stored once.
#[derive(Clone, Debug)]
pub struct Global {
    /// Where it comes from.
    pub site: Site,
    /// How it is held.
    pub layout: LayoutId,
    /// The function computing it, with no parameters.
    pub init: FuncId,
    /// Its initializer may be reached by a read inside its own recursive group.
    pub recursive: bool,
}

/// A function: its blocks, the entry first.
#[derive(Clone, Debug)]
pub struct Func {
    /// Where it comes from.
    pub site: Site,
    /// How many of the entry's parameters, the first ones, a closure of the function holds:
    /// its captured variables. The rest are its arguments.
    pub captured: u32,
    /// Which of the entry's parameters the function borrows, by position; past its end, none.
    /// Its caller keeps the reference it has, and gives none.
    pub borrowed: Vec<bool>,
    /// How many of the entry's parameters, the last ones, are tokens: memory its callers have to
    /// spare. A closure of the function gives [`Atom::NoToken`] for each.
    pub tokens: u32,
    /// How each of its results is held: at least one. A value of several parts
    /// ([`nuni_core::shape`]) is returned as that many results.
    pub ret: Vec<LayoutId>,
    /// Its variables.
    pub vars: IndexVec<VarId, Var>,
    /// Its blocks, [`BlockId::ENTRY`] first.
    pub blocks: IndexVec<BlockId, Block>,
    /// Statements, each block's a contiguous run.
    pub stmts: Vec<Stmt>,
    /// Operands of statements and block ends.
    pub atoms: Vec<Atom>,
    /// Block parameters.
    pub params: Vec<VarId>,
    /// Switch arms.
    pub arms: Vec<(i64, BlockId)>,
}

impl Func {
    /// The parameters of `b`.
    pub fn params(&self, b: BlockId) -> &[VarId] {
        self.blocks[b].params.of(&self.params)
    }

    /// Whether the function borrows its entry's parameter `i`.
    pub fn borrows(&self, i: usize) -> bool {
        self.borrowed.get(i).is_some_and(|&b| b)
    }

    /// `let x = op`, `x` held as `layout`, after its statements so far: `x`.
    pub fn bind(&mut self, op: Op, layout: LayoutId) -> Atom {
        let var = self.vars.push(Var { name: NO_NAME, layout });
        self.stmts.push(Stmt::Let { var, op });
        Atom::Var(var)
    }

    /// The statements of `b`.
    pub fn stmts(&self, b: BlockId) -> &[Stmt] {
        self.blocks[b].stmts.of(&self.stmts)
    }

    /// The atoms of `s`.
    pub fn atoms(&self, s: Range<Atom>) -> &[Atom] {
        s.of(&self.atoms)
    }

    /// The arms of `s`.
    pub fn arms(&self, s: Range<(i64, BlockId)>) -> &[(i64, BlockId)] {
        s.of(&self.arms)
    }

    /// The blocks `b` goes to: its jump's target, or its switch's arms and default.
    pub fn successors(&self, b: BlockId) -> impl Iterator<Item = BlockId> + '_ {
        let (jump, arms, default) = match self.blocks[b].end {
            End::Return(_) => (None, &[][..], None),
            End::Jump(to, _) => (Some(to), &[][..], None),
            End::Switch { arms, default, .. } => (None, self.arms(arms), default),
        };
        jump.into_iter().chain(arms.iter().map(|&(_, to)| to)).chain(default)
    }

    /// The blocks in an order that puts each after every block going to it, jumps to the
    /// entry (self tail calls) aside (Kahn's algorithm); none if control loops otherwise.
    /// Blocks nothing goes to come early, the entry first.
    pub fn forward(&self) -> Option<Vec<BlockId>> {
        let into_entry = |to: &BlockId| *to != BlockId::ENTRY;
        let mut into = vec![0u32; self.blocks.len()];
        for (b, _) in self.blocks.iter_enumerated() {
            for to in self.successors(b).filter(into_entry) {
                into[to.index()] += 1;
            }
        }
        let mut ready: Vec<BlockId> = (0..self.blocks.len())
            .rev()
            .map(BlockId::from_usize)
            .filter(|b| into[b.index()] == 0)
            .collect();
        let mut order = Vec::with_capacity(self.blocks.len());
        while let Some(b) = ready.pop() {
            order.push(b);
            for to in self.successors(b).filter(into_entry) {
                into[to.index()] -= 1;
                if into[to.index()] == 0 {
                    ready.push(to);
                }
            }
        }
        (order.len() == self.blocks.len()).then_some(order)
    }

    /// The one atom `b` returns, if it returns one.
    pub fn returned(&self, b: BlockId) -> Option<Atom> {
        match self.blocks[b].end {
            End::Return(atoms) => match self.atoms(atoms) {
                &[a] => Some(a),
                _ => None,
            },
            _ => None,
        }
    }

    /// Whether the call or application that is statement `i` of `b` is the last thing `b` does:
    /// `b` binds the rest of its results and returns them all, in order.
    pub fn tail_call(&self, b: BlockId, i: usize) -> bool {
        let End::Return(returned) = self.blocks[b].end else { return false };
        let results = self.stmts(b)[i..].iter().enumerate().map(|(k, &s)| match s {
            Stmt::Let { var, op: Op::Result(..) } if k > 0 => Some(Atom::Var(var)),
            Stmt::Let { var, .. } if k == 0 => Some(Atom::Var(var)),
            _ => None,
        });
        results.eq(self.atoms(returned).iter().map(|&a| Some(a)))
    }

    /// How many arguments the function takes after its captures, tokens aside.
    pub fn arity(&self) -> usize {
        let others = self.captured + self.tokens;
        (self.blocks[BlockId::ENTRY].params.len as usize).saturating_sub(others as usize)
    }
}

/// A variable.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Var {
    /// Its source name, or none for a temporary.
    pub name: Symbol,
    /// How it is held.
    pub layout: LayoutId,
}

/// A block: parameters, statements and how it ends.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Block {
    /// Its parameters.
    pub params: Range<VarId>,
    /// Its statements.
    pub stmts: Range<Stmt>,
    /// How it ends.
    pub end: End,
    /// The block it is declared in and how many of that block's statements it sees; none
    /// for the entry.
    pub scope: Option<(BlockId, u32)>,
}

/// How a block ends.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum End {
    /// Return the function's results.
    Return(Range<Atom>),
    /// Jump to a block, an argument per parameter.
    Jump(BlockId, Range<Atom>),
    /// Jump to the arm whose integer the atom is, or to the default.
    Switch {
        /// An integer.
        on: Atom,
        /// The arms, with distinct integers.
        arms: Range<(i64, BlockId)>,
        /// Where every other integer goes; none if the arms cover every value `on` has.
        default: Option<BlockId>,
    },
}

/// A statement.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Stmt {
    /// `let var = op`.
    Let {
        /// The variable bound.
        var: VarId,
        /// Its value.
        op: Op,
    },
    /// One more reference to the object a pointer-like variable holds.
    Dup(VarId),
    /// One reference fewer to it: the last frees it and drops what it held.
    Drop(VarId),
    /// Frees a token's memory, if it is any.
    Free(VarId),
    /// Fills the field at an address, made with an [`Atom::Hole`], with `value`: once, before the
    /// field is read. It consumes the value. The object must be alive: Low that Perceus counted
    /// keeps it in the structure a [`Op::Root`] holds, and the interpreter checks it.
    Store {
        /// The address ([`Layout::Slot`]).
        slot: VarId,
        /// What fills it: pointer-like.
        value: Atom,
    },
    /// Goes past an element of a list, consuming the list's block: the element's pointer-like
    /// words that `kept` names, each a variable reading its slot ([`Op::Item`]), are given a
    /// reference, and so is what follows, its last atom ([`Op::Next`]). A [`Atom::Hole`] is a word
    /// no one keeps. A block no one else holds moves them out uncounted.
    Pass {
        /// The block.
        block: VarId,
        /// The element's position.
        at: Atom,
        /// What the elements are like.
        cell: Cell,
        /// One atom per pointer-like word of the element, then what follows it.
        kept: Range<Atom>,
    },
}

/// An operation.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Op {
    /// A primitive, applied to as many atoms as it takes.
    Prim(Prim, Range<Atom>),
    /// A known function, applied to its entry's parameters: its captures, then its arguments. The
    /// value is its first result; an [`Op::Result`] for each of the others follows, in order,
    /// before anything else that gives results.
    Call(FuncId, Range<Atom>),
    /// Result `.1`, from 1, of the operation whose first the variable is: a call, or one that
    /// gives a list ([`Op::lists`]), whose position is result 1.
    Result(VarId, u32),
    /// Word `slot` of the element at a position of a list's block.
    Item {
        /// The block.
        block: Atom,
        /// The position.
        at: Atom,
        /// The word.
        slot: u32,
        /// What the elements are like.
        cell: Cell,
    },
    /// The block of the list after the element at position `.2` of block `.1`: often the same.
    Next(Cell, Atom, Atom),
    /// The position of that list's first element.
    After(Atom, Atom),
    /// A list with elements before it: the words of each, then the list's block and position.
    Cons(Cell, Range<Atom>),
    /// A list being built, with elements after its last: the list, then the words of each.
    Add(Cell, Range<Atom>),
    /// What a list being built has become: that, then the block and position of the list it goes on
    /// with.
    Built(Range<Atom>),
    /// Where element `.2`, counted from 0, of the list of block `.0` and position `.1` is, which it
    /// has: a block, borrowed from the list's, and the position in it.
    Seek(Atom, Atom, Atom),
    /// A list with another element in place of one it has: the list's block and position, the
    /// element's index, and the new one's words.
    Set(Cell, Range<Atom>),
    /// A list with one more element at its end: the list's block and position, and the element's
    /// words.
    Push(Cell, Range<Atom>),
    /// The elements of one list, then those of another: each list's block and position.
    Append(Cell, Range<Atom>),
    /// Whether a list, its block and position, is one block no one else holds, which can then be
    /// written in place: 1 or 0. If so, no element before the position is left.
    Lend(Atom, Atom),
    /// The tag of the list at a position of a block that is written in place: `[]`'s at the
    /// block's end.
    More(Atom, Atom),
    /// A pointer-like word of an element of such a block, moved out: it owns its reference, and is
    /// read once.
    Out {
        /// The block.
        block: Atom,
        /// The position.
        at: Atom,
        /// The word.
        slot: u32,
        /// What the elements are like.
        cell: Cell,
    },
    /// An element written into such a block, over one moved out: the block, borrowed, the position,
    /// and the element's words. The value is the next position.
    Put(Cell, Range<Atom>),
    /// What such a block has become: the block, the position after the last element written, and the
    /// block and position of the list it goes on with. What is after that position was moved out.
    Cut(Range<Atom>),
    /// An unknown function (a closure) applied to arguments, as many as there are: the
    /// runtime makes a partial application of too few and applies the result to the rest of
    /// too many.
    Apply(Atom, Range<Atom>),
    /// A closure of a function holding its captures, pointer-like ones first.
    Closure(FuncId, Range<Atom>),
    /// A heap object of constructor `tag`, its fields in slot order: pointer-like first.
    Con(u32, Range<Atom>),
    /// Field of a heap object.
    Field(Atom, Place),
    /// Takes apart an object a variable holds, consuming it: each variable here, by
    /// pointer-like slot, borrows that field and is given a reference, and a [`Atom::Hole`] is
    /// a field no one keeps. The result is a token: the object's memory, if this was its last
    /// reference.
    Take(VarId, Range<Atom>),
    /// [`Op::Con`] made in the memory of a token if it has any, whose object had as many fields.
    Reuse {
        /// The token, consumed.
        token: VarId,
        /// The constructor.
        tag: u32,
        /// Its fields.
        fields: Range<Atom>,
        /// Whether its tag or count of pointer-like fields is not the token's object's.
        header: bool,
    },
    /// The constructor tag of a pointer-like union value: an immediate's or a heap object's,
    /// which is the constructor given if it is the union's only one with fields.
    Tag(Atom, Option<u32>),
    /// Whether a pointer-like value is a heap object with one reference: 1 or 0.
    Sole(Atom),
    /// A place outside the heap holding a hole, by its address: what a structure is built into.
    Root,
    /// What fills a [`Op::Root`], once: its reference is moved out.
    Filled(Atom),
    /// The address of field `slot` of an object made with a hole there.
    Slot(VarId, u32),
    /// A top-level value.
    Global(GlobalId),
    /// The incomplete-match trap: it never returns.
    Fail,
}

impl Op {
    /// Whether its value is a block and a position in it ([`Op::Result`] 1).
    pub fn lists(self) -> bool {
        match self {
            Op::Cons(..) | Op::Built(_) | Op::Cut(_) | Op::Seek(..) | Op::Set(..) | Op::Push(..) | Op::Append(..) => true,
            Op::Prim(p, _) => p.info().result.is_list(),
            _ => false,
        }
    }
}

/// What the elements of a list are like in its blocks.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Cell {
    /// How many words each is.
    pub width: u32,
    /// How many of them, the first ones, are pointer-like.
    pub pointers: u32,
}

/// Where a field is.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Place {
    /// Its slot.
    pub slot: u32,
    /// What it is a field of.
    pub shape: Shape,
    /// Whether the field is there wherever the variable read is: the object's type has that
    /// constructor alone, and the variable is not a part of a sum that may be of another one.
    pub sure: bool,
}

/// What an object known to be of one constructor is like.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Shape {
    /// Its constructor.
    pub tag: u32,
    /// How many fields it has.
    pub fields: u32,
    /// How many of them, the first ones, are pointer-like.
    pub pointers: u32,
}

/// An operand.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Atom {
    /// A variable.
    Var(VarId),
    /// An integer: an `Int`, a `Char`'s code point, or the tag of a union whose constructors
    /// take no fields.
    Int(i64),
    /// A `Float`: its bits.
    Float(u64),
    /// Nullary constructor `k` of a union that also has constructors with fields: the
    /// immediate `(k << 1) | 1`.
    Imm(u32),
    /// A string literal: a static object.
    Str(StrId),
    /// A constant object.
    Const(ConstId),
    /// A pointer-like field of an object made, to be filled later ([`Stmt::Store`]): only an
    /// operand of [`Op::Con`] and [`Op::Reuse`]; in an [`Op::Take`], a field not kept. An
    /// immediate until filled, so it is never counted.
    Hole,
    /// No memory: an argument for a parameter that is a token ([`Func::tokens`]), and only that.
    NoToken,
}

impl Atom {
    /// Its layout, a variable's from `var`: the one rule of which atoms are pointer-like.
    pub fn layout(self, var: impl FnOnce(VarId) -> Layout) -> Layout {
        match self {
            Atom::Var(v) => var(v),
            Atom::Int(_) => Layout::Int,
            Atom::Float(_) => Layout::Float,
            Atom::Imm(_) | Atom::Str(_) | Atom::Const(_) | Atom::Hole | Atom::NoToken => Layout::Ptr,
        }
    }
}

/// How many of an object's slots, `layouts`, are pointer-like: its header's `scan`.
pub fn pointers(layouts: impl IntoIterator<Item = Layout>) -> usize {
    layouts.into_iter().filter(|&l| l == Layout::Ptr).count()
}
