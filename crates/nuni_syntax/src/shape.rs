//! The declared shape of every CST node kind, and the matcher that holds trees to it.
//!
//! A kind's shape is a regular sequence of its *elements*, in source order: its significant
//! own tokens (trivia are not elements) and its children. Items are token sets or node-kind
//! sets; groups of items are sequences or alternatives; any item or group is required,
//! optional or repeated. [`SHAPES`] is the one table: the accessors, the matcher and the spec's
//! grammar paragraphs (`docs/spec/03-grammar.md`) agree with it.
//!
//! Each shape compiles to a Glushkov automaton: one position per leaf item, so every matched
//! element is bound to the item it matched. The table is deterministic read from the right
//! (tested): from any position, the items that may come just before it accept disjoint
//! elements, so a right-to-left walk, the O(1) direction on the postorder array, picks each
//! element's item from the element alone. One shape is exempt and counted instead: `ECall`'s
//! callee and arguments accept the same kinds, and the callee is the last element left.
//!
//! **Clean and recovered trees.** A clean node matches its shape exactly. Inside an item the
//! parser flagged [`Node::ERRORED`](crate::Node::ERRORED), a node the strict match rejects is
//! matched again leniently, left to right, the way the parser recovers: a `Missing` node stands
//! for any one item, any item may be absent, the match may stop anywhere, and a few
//! recovery-only items are accepted where the table writes them. Outside errored items no
//! `Missing` or `Error` node exists.
//!
//! The construction is Glushkov's (V. M. Glushkov, "The abstract theory of automata", 1961;
//! as presented by G. Berry and R. Sethi, "From regular expressions to deterministic
//! automata", 1986): positions are the leaves, linked by first, last and follow sets.

use std::sync::OnceLock;

use nuni_base::Idx;

use crate::ast::Syntax;
use crate::cst::{Node, NodeId, SyntaxKind as K, SyntaxTree};
use crate::lex::TokenKind as T;

/// One element of a node: a significant own token (its index) or a child.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Elem {
    /// An own token, by token index.
    Token(u32),
    /// A child node.
    Node(NodeId),
}

/// A node's elements, last first: own tokens between children are found from the children's
/// token ranges, so the walk is O(elements) and allocates nothing.
pub fn elements_rev(tree: &SyntaxTree, id: NodeId) -> impl Iterator<Item = Elem> + '_ {
    let first = tree.node(id).first_token;
    let mut cursor = tree.node(id).end_token;
    let mut children = Syntax::new(tree, id).children_rev().peekable();
    std::iter::from_fn(move || {
        let floor = children.peek().map_or(first, |&c| tree.node(c).end_token);
        while cursor > floor {
            cursor -= 1;
            if !tree.tokens.kind[cursor as usize].is_trivia() {
                return Some(Elem::Token(cursor));
            }
        }
        let child = children.next()?;
        cursor = tree.node(child).first_token;
        Some(Elem::Node(child))
    })
}

/// A set of node kinds, a bit per [`SyntaxKind`](K) ([`kind_bit`]): there are more kinds than
/// a `u64` holds. Token kinds fit one (`TokenKind as u64`).
pub(crate) type Kinds = u128;

/// The bit of node kind `kind` in a [`Kinds`].
pub(crate) const fn kind_bit(kind: K) -> Kinds {
    1 << kind as u32
}

const _: () = assert!((K::Eof as u32) < Kinds::BITS, "every node kind has a bit");
const _: () = assert!(T::COUNT as u32 <= u64::BITS, "every token kind has a bit");

/// What a leaf item accepts.
#[derive(Clone, Copy, Debug)]
enum Set {
    /// Own tokens of these kinds (bit `TokenKind as u64`).
    Tokens(u64),
    /// Children of these kinds.
    Nodes(Kinds),
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Rep {
    One,
    Opt,
    Star,
    Plus,
}

#[derive(Clone, Copy, Debug)]
enum Body {
    Leaf(Set),
    Seq(&'static [Item]),
    Alt(&'static [Item]),
}

/// An item of a shape: a leaf (a token or node set) or a group, with its repetition, a name
/// where an accessor reads it, and whether only recovery builds it.
#[derive(Clone, Copy, Debug)]
pub struct Item {
    name: &'static str,
    body: Body,
    rep: Rep,
    recovery: bool,
}

impl Item {
    const fn new(body: Body) -> Item {
        Item { name: "", body, rep: Rep::One, recovery: false }
    }
    /// An item only the parser's recovery builds: absent from the strict shape, matched
    /// leniently (inside errored items) where it is written.
    const fn recovery(self) -> Item {
        Item { recovery: true, ..self }
    }
    const fn named(self, name: &'static str) -> Item {
        Item { name, ..self }
    }
    const fn opt(self) -> Item {
        Item { rep: Rep::Opt, ..self }
    }
    const fn star(self) -> Item {
        Item { rep: Rep::Star, ..self }
    }
    const fn plus(self) -> Item {
        Item { rep: Rep::Plus, ..self }
    }
}

/// A kind's declared shape.
#[derive(Clone, Copy, Debug)]
pub struct Shape {
    /// The kind.
    pub kind: K,
    items: &'static [Item],
    /// `ECall`: the first item and the repetition after it accept the same kinds, so the
    /// first is the last element left (counted).
    counted: bool,
}

const fn shape(kind: K, items: &'static [Item]) -> Shape {
    Shape { kind, items, counted: false }
}

const fn toks(kinds: &[T]) -> u64 {
    let mut set = 0;
    let mut i = 0;
    while i < kinds.len() {
        set |= 1 << kinds[i] as u64;
        i += 1;
    }
    set
}

const fn kinds(kinds: &[K]) -> Kinds {
    let mut set = 0;
    let mut i = 0;
    while i < kinds.len() {
        set |= kind_bit(kinds[i]);
        i += 1;
    }
    set
}

/// One token kind.
const fn t(kind: T) -> Item {
    Item::new(Body::Leaf(Set::Tokens(1 << kind as u64)))
}
/// A set of token kinds.
const fn ts(set: u64) -> Item {
    Item::new(Body::Leaf(Set::Tokens(set)))
}
/// One node kind.
const fn n(kind: K) -> Item {
    Item::new(Body::Leaf(Set::Nodes(kind_bit(kind))))
}
/// A set of node kinds.
const fn ns(set: Kinds) -> Item {
    Item::new(Body::Leaf(Set::Nodes(set)))
}
const fn seq(items: &'static [Item]) -> Item {
    Item::new(Body::Seq(items))
}
const fn alt(items: &'static [Item]) -> Item {
    Item::new(Body::Alt(items))
}

/// Every operator character: [`T::is_op_char`]'s range, `Plus..=Bang`.
const OP: u64 = (1 << (T::Bang as u64 + 1)) - (1 << T::Plus as u64);
/// Every token kind.
const ANY_TOKEN: u64 = (1 << T::COUNT) - 1;
/// A name of a declaration or a module.
const UPPER: u64 = toks(&[T::UpperName, T::QualUpper]);

const DECL: Kinds = kinds(&[
    K::ValueDecl,
    K::TypeAlias,
    K::CustomType,
    K::PortDecl,
    K::ClassDecl,
    K::InstanceDecl,
]);
const EXPOSED: Kinds = kinds(&[K::ExposedName, K::ExposedOperator]);

/// What `type_term` builds: a type in an argument position.
const TYPE_TERM: Kinds = kinds(&[K::TCon, K::TVar, K::TUnit, K::TParen, K::TTuple, K::TRecord]);
/// What `type_app` builds: a part of a function type.
const TYPE_APP: Kinds = TYPE_TERM | kinds(&[K::TApp]);
/// What `tipe` builds.
const TYPE: Kinds = TYPE_APP | kinds(&[K::TArrow]);

/// What `pattern_term` builds (a `PCtor` without arguments among them).
const PATTERN_TERM: Kinds = kinds(&[
    K::PAnything,
    K::PVar,
    K::PCtor,
    K::PLiteral,
    K::PUnit,
    K::PParen,
    K::PTuple,
    K::PList,
    K::PRecord,
]);
/// What `pattern` builds.
const PATTERN: Kinds = PATTERN_TERM | kinds(&[K::PCons, K::PAs]);

/// What `term` builds before any field access: the record of an `EAccess`.
const ACCESSIBLE: Kinds = kinds(&[
    K::EVar,
    K::ERecord,
    K::ERecordUpdate,
    K::EParen,
    K::ETuple,
    K::EUnit,
    K::EOperatorRef,
    K::EAccess,
]);
/// What `term` builds.
const TERM: Kinds = ACCESSIBLE | kinds(&[K::ELiteral, K::EGlsl, K::EList, K::EAccessor]);
/// A callee or an argument: a term, or a negated term.
const ARG: Kinds = TERM | kinds(&[K::ENegate]);
/// What `application` builds: an operand of an operator chain.
const OPERAND: Kinds = ARG | kinds(&[K::ECall]);
/// What `block` builds.
const BLOCK: Kinds = kinds(&[K::ELet, K::EIf, K::ECase, K::ELambda, K::EDo]);
/// What `expr` builds.
const EXPR: Kinds = OPERAND | BLOCK | kinds(&[K::EBinOps]);

/// The shapes, indexed by [`SyntaxKind`](K) (checked by a test).
pub static SHAPES: [Shape; K::Eof as usize + 1] = [
    shape(
        K::File,
        &[
            seq(&[n(K::Error).star(), n(K::ModuleHeader).named("header")]).opt(),
            seq(&[n(K::Error).star(), n(K::Import).named("import")]).star(),
            seq(&[n(K::Error).star(), n(K::InfixDecl).named("infix")]).star(),
            ns(DECL | kinds(&[K::Error])).named("decl").star(),
            n(K::Eof),
        ],
    ),
    // ModuleHeader: `port module`, `module`, or `effect` (a lower name) `module` with a manager.
    shape(
        K::ModuleHeader,
        &[
            alt(&[
                seq(&[t(T::KwPort).opt(), t(T::KwModule), n(K::ModuleName).named("name")]),
                seq(&[
                    t(T::LowerName),
                    t(T::KwModule),
                    n(K::ModuleName).named("name"),
                    n(K::EffectManager).named("manager"),
                ]),
            ]),
            t(T::KwExposing),
            n(K::Exposing).named("exposing"),
            t(T::DocComment).named("doc").opt(),
        ],
    ),
    shape(K::ModuleName, &[ts(UPPER).named("name")]),
    shape(
        K::EffectManager,
        &[
            t(T::KwWhere),
            t(T::LBrace),
            seq(&[n(K::ManagerField).named("field"), t(T::Comma)]).opt(),
            n(K::ManagerField).named("field"),
            t(T::RBrace),
        ],
    ),
    // `command` or `subscription` (lower names), `=`, the type.
    shape(
        K::ManagerField,
        &[t(T::LowerName).named("name"), t(T::Equals), t(T::UpperName).named("tipe")],
    ),
    shape(
        K::Exposing,
        &[
            t(T::LParen),
            alt(&[
                n(K::ExposeAll).named("all"),
                seq(&[
                    seq(&[ns(EXPOSED).named("item"), t(T::Comma)]).star(),
                    ns(EXPOSED).named("item"),
                ]),
            ]),
            t(T::RParen),
        ],
    ),
    shape(K::ExposeAll, &[t(T::Dot), t(T::Dot)]),
    shape(
        K::ExposedName,
        &[alt(&[
            t(T::LowerName).named("name"),
            seq(&[
                t(T::UpperName).named("name"),
                seq(&[t(T::LParen).named("all"), t(T::Dot), t(T::Dot), t(T::RParen)]).opt(),
            ]),
        ])],
    ),
    shape(K::ExposedOperator, &[t(T::LParen), ts(OP).named("op").plus(), t(T::RParen)]),
    shape(
        K::Import,
        &[
            t(T::KwImport),
            n(K::ModuleName).named("name"),
            n(K::ImportAlias).named("alias").opt(),
            seq(&[t(T::KwExposing), n(K::Exposing).named("exposing")]).opt(),
        ],
    ),
    shape(K::ImportAlias, &[t(T::KwAs), t(T::UpperName).named("name")]),
    // `infix`, the associativity (lower names), the precedence digit, `(op)`, `=`, the function.
    shape(
        K::InfixDecl,
        &[
            t(T::LowerName),
            t(T::LowerName).named("associativity"),
            t(T::Int).named("precedence"),
            t(T::LParen),
            ts(OP).named("op").plus(),
            t(T::RParen),
            t(T::Equals),
            t(T::LowerName).named("function"),
        ],
    ),
    shape(
        K::Annotation,
        &[
            t(T::LowerName).named("name"),
            t(T::Colon),
            n(K::Context).named("context").opt(),
            ns(TYPE).named("tipe"),
        ],
    ),
    shape(
        K::ValueDecl,
        &[
            t(T::DocComment).named("doc").opt(),
            n(K::Annotation).named("annotation").opt(),
            // The parser's recovery: what follows an annotation's type and does not continue it.
            n(K::Error).recovery(),
            t(T::LowerName).named("name"),
            ns(PATTERN_TERM).named("param").star(),
            t(T::Equals),
            ns(EXPR).named("body"),
        ],
    ),
    // `type alias` (`alias` a lower name), the name, the variables, `=`, the type.
    shape(
        K::TypeAlias,
        &[
            t(T::DocComment).named("doc").opt(),
            t(T::KwType),
            t(T::LowerName),
            t(T::UpperName).named("name"),
            t(T::LowerName).named("var").star(),
            t(T::Equals),
            ns(TYPE).named("tipe"),
        ],
    ),
    shape(
        K::CustomType,
        &[
            t(T::DocComment).named("doc").opt(),
            t(T::KwType),
            t(T::UpperName).named("name"),
            t(T::LowerName).named("var").star(),
            t(T::Equals),
            seq(&[n(K::Variant).named("variant"), t(T::Bar)]).star(),
            n(K::Variant).named("variant"),
            n(K::Deriving).named("deriving").opt(),
        ],
    ),
    shape(K::Variant, &[t(T::UpperName).named("name"), ns(TYPE_TERM).named("arg").star()]),
    shape(
        K::PortDecl,
        &[
            t(T::DocComment).named("doc").opt(),
            t(T::KwPort),
            t(T::LowerName).named("name"),
            t(T::Colon),
            ns(TYPE).named("tipe"),
        ],
    ),
    shape(
        K::ClassDecl,
        &[
            t(T::DocComment).named("doc").opt(),
            t(T::KwClass),
            n(K::Context).named("context").opt(),
            t(T::UpperName).named("name"),
            t(T::LowerName).named("var"),
            seq(&[t(T::KwWhere), ns(kinds(&[K::Annotation, K::ValueDecl])).named("method").plus()])
                .opt(),
        ],
    ),
    shape(
        K::InstanceDecl,
        &[
            t(T::DocComment).named("doc").opt(),
            t(T::KwInstance),
            n(K::Context).named("context").opt(),
            n(K::Constraint).named("head"),
            seq(&[t(T::KwWhere), n(K::ValueDecl).named("method").plus()]).opt(),
        ],
    ),
    shape(
        K::Deriving,
        &[
            t(T::KwDeriving),
            t(T::LParen),
            seq(&[ts(UPPER).named("class"), t(T::Comma)]).star(),
            ts(UPPER).named("class"),
            t(T::RParen),
        ],
    ),
    shape(
        K::Context,
        &[
            alt(&[
                n(K::Constraint).named("constraint"),
                seq(&[
                    t(T::LParen),
                    seq(&[n(K::Constraint).named("constraint"), t(T::Comma)]).plus(),
                    n(K::Constraint).named("constraint"),
                    t(T::RParen),
                ]),
            ]),
            t(T::Equals),
            t(T::Gt),
        ],
    ),
    shape(K::Constraint, &[ts(UPPER).named("class"), ns(TYPE_TERM).named("arg")]),
    shape(K::PVar, &[t(T::LowerName).named("name")]),
    shape(K::PAnything, &[t(T::Underscore)]),
    shape(
        K::PLiteral,
        &[alt(&[
            ts(toks(&[T::Int, T::String, T::MultiString, T::Char])).named("literal"),
            t(T::Float).named("literal").recovery(),
        ])],
    ),
    shape(K::PCtor, &[ts(UPPER).named("name"), ns(PATTERN_TERM).named("arg").star()]),
    shape(K::PUnit, &[t(T::LParen), t(T::RParen)]),
    shape(K::PParen, &[t(T::LParen), ns(PATTERN).named("inner"), t(T::RParen)]),
    shape(
        K::PTuple,
        &[
            t(T::LParen),
            seq(&[ns(PATTERN).named("part"), t(T::Comma)]).plus(),
            ns(PATTERN).named("part"),
            t(T::RParen),
        ],
    ),
    shape(
        K::PList,
        &[
            t(T::LBracket),
            seq(&[
                seq(&[ns(PATTERN).named("item"), t(T::Comma)]).star(),
                ns(PATTERN).named("item"),
            ])
            .opt(),
            t(T::RBracket),
        ],
    ),
    shape(
        K::PCons,
        &[
            seq(&[ns(PATTERN_TERM).named("part"), t(T::Colon), t(T::Colon)]).plus(),
            ns(PATTERN_TERM).named("part"),
        ],
    ),
    shape(
        K::PAs,
        &[
            ns(PATTERN_TERM | kinds(&[K::PCons])).named("inner"),
            t(T::KwAs),
            t(T::LowerName).named("name"),
        ],
    ),
    shape(
        K::PRecord,
        &[
            t(T::LBrace),
            seq(&[
                seq(&[t(T::LowerName).named("field"), t(T::Comma)]).star(),
                t(T::LowerName).named("field"),
            ])
            .opt(),
            t(T::RBrace),
        ],
    ),
    shape(
        K::ELiteral,
        &[ts(toks(&[T::Int, T::Float, T::String, T::MultiString, T::Char])).named("literal")],
    ),
    shape(K::EVar, &[ts(UPPER | toks(&[T::LowerName, T::QualLower])).named("name")]),
    shape(
        K::ELambda,
        &[
            t(T::Backslash),
            ns(PATTERN_TERM).named("param").plus(),
            t(T::Minus),
            t(T::Gt),
            ns(EXPR).named("body"),
        ],
    ),
    Shape {
        counted: true,
        ..shape(K::ECall, &[ns(ARG).named("callee"), ns(ARG).named("arg").plus()])
    },
    shape(K::EParen, &[t(T::LParen), ns(EXPR).named("inner"), t(T::RParen)]),
    shape(K::ENegate, &[t(T::Minus), ns(TERM).named("inner")]),
    shape(
        K::EBinOps,
        &[
            seq(&[ns(OPERAND).named("operand"), n(K::Operator).named("op")]).plus(),
            ns(OPERAND | BLOCK).named("operand"),
        ],
    ),
    shape(
        K::EOperatorRef,
        &[
            t(T::LParen),
            ts(OP).named("op").plus(),
            // An operator not closed at once: the tokens up to `)`.
            ts(ANY_TOKEN).recovery().star(),
            t(T::RParen),
        ],
    ),
    shape(K::EAccess, &[ns(ACCESSIBLE).named("record"), t(T::Dot), t(T::LowerName).named("field")]),
    shape(K::EAccessor, &[t(T::Dot), t(T::LowerName).named("field")]),
    shape(
        K::EList,
        &[
            t(T::LBracket),
            seq(&[seq(&[ns(EXPR).named("item"), t(T::Comma)]).star(), ns(EXPR).named("item")])
                .opt(),
            t(T::RBracket),
        ],
    ),
    shape(
        K::ETuple,
        &[
            t(T::LParen),
            seq(&[ns(EXPR).named("part"), t(T::Comma)]).plus(),
            ns(EXPR).named("part"),
            t(T::RParen),
        ],
    ),
    shape(K::EUnit, &[t(T::LParen), t(T::RParen)]),
    shape(
        K::ERecord,
        &[
            t(T::LBrace),
            seq(&[
                seq(&[n(K::EField).named("field"), t(T::Comma)]).star(),
                n(K::EField).named("field"),
            ])
            .opt(),
            t(T::RBrace),
        ],
    ),
    shape(
        K::ERecordUpdate,
        &[
            t(T::LBrace),
            t(T::LowerName).named("record"),
            t(T::Bar),
            seq(&[n(K::EField).named("field"), t(T::Comma)]).star(),
            n(K::EField).named("field"),
            t(T::RBrace),
        ],
    ),
    shape(
        K::EIf,
        &[
            seq(&[
                t(T::KwIf),
                ns(EXPR).named("condition"),
                t(T::KwThen),
                ns(EXPR).named("then"),
                t(T::KwElse),
            ])
            .plus(),
            ns(EXPR).named("otherwise"),
        ],
    ),
    shape(
        K::ECase,
        &[
            t(T::KwCase),
            ns(EXPR).named("scrutinee"),
            t(T::KwOf),
            n(K::CaseBranch).named("branch").plus(),
        ],
    ),
    shape(
        K::ELet,
        &[
            t(T::KwLet),
            ns(kinds(&[K::ValueDecl, K::LetDestructure])).named("def").plus(),
            t(T::KwIn),
            ns(EXPR).named("body"),
        ],
    ),
    shape(
        K::EDo,
        &[
            t(T::KwDo),
            ns(EXPR | kinds(&[K::DoBind, K::DoLet])).named("line").plus(),
        ],
    ),
    shape(K::EGlsl, &[t(T::Glsl)]),
    shape(K::Operator, &[ts(OP).named("op").plus()]),
    shape(K::EField, &[t(T::LowerName).named("name"), t(T::Equals), ns(EXPR).named("value")]),
    shape(
        K::CaseBranch,
        &[ns(PATTERN).named("pattern"), t(T::Minus), t(T::Gt), ns(EXPR).named("body")],
    ),
    shape(
        K::LetDestructure,
        &[ns(PATTERN_TERM).named("pattern"), t(T::Equals), ns(EXPR).named("body")],
    ),
    shape(
        K::DoBind,
        &[ns(PATTERN).named("pattern"), t(T::Lt), t(T::Minus), ns(EXPR).named("step")],
    ),
    shape(
        K::DoLet,
        &[t(T::KwLet), ns(kinds(&[K::ValueDecl, K::LetDestructure])).named("def").plus()],
    ),
    shape(K::TVar, &[t(T::LowerName).named("name")]),
    shape(K::TCon, &[ts(UPPER).named("name"), ns(TYPE_TERM).named("arg").star()]),
    shape(K::TApp, &[t(T::LowerName).named("head"), ns(TYPE_TERM).named("arg").plus()]),
    shape(
        K::TArrow,
        &[
            seq(&[ns(TYPE_APP).named("part"), t(T::Minus), t(T::Gt)]).plus(),
            ns(TYPE_APP).named("part"),
        ],
    ),
    shape(K::TParen, &[t(T::LParen), ns(TYPE).named("inner"), t(T::RParen)]),
    shape(K::TUnit, &[t(T::LParen), t(T::RParen)]),
    shape(
        K::TTuple,
        &[
            t(T::LParen),
            seq(&[ns(TYPE).named("part"), t(T::Comma)]).plus(),
            ns(TYPE).named("part"),
            t(T::RParen),
        ],
    ),
    shape(
        K::TRecord,
        &[
            t(T::LBrace),
            seq(&[
                seq(&[t(T::LowerName).named("extends"), t(T::Bar)]).opt(),
                seq(&[n(K::TField).named("field"), t(T::Comma)]).star(),
                n(K::TField).named("field"),
            ])
            .opt(),
            t(T::RBrace),
        ],
    ),
    shape(K::TField, &[t(T::LowerName).named("name"), t(T::Colon), ns(TYPE).named("tipe")]),
    // Skipped tokens; a declaration's doc comment before its line's skipped rest (an `Error`).
    shape(K::Error, &[alt(&[ts(ANY_TOKEN), n(K::Error).recovery()]).star()]),
    shape(K::Missing, &[]),
    shape(K::Eof, &[]),
];

/// One position of an automaton: a leaf item.
#[derive(Clone, Copy, Debug)]
struct Leaf {
    name: &'static str,
    set: Set,
    /// Whether the item is required where it stands (not optional or starred itself): what a
    /// `Missing` stands for, by preference.
    required: bool,
}

/// A shape compiled to its Glushkov automaton (at most 64 positions).
#[derive(Debug)]
struct Automaton {
    /// Per position: its leaf.
    leaves: Vec<Leaf>,
    /// The positions an element sequence may start with, and end with.
    first: u64,
    last: u64,
    /// Whether the empty sequence matches.
    nullable: bool,
    /// Per position: the positions that may come next, and just before.
    follow: Vec<u64>,
    precede: Vec<u64>,
    /// Per token kind and per node kind: the positions that accept it.
    by_token: Vec<u64>,
    by_node: Vec<u64>,
}

/// The members of a set: positions, or token or node kinds.
fn bits(set: impl Into<u128>) -> impl Iterator<Item = usize> {
    let mut set = set.into();
    std::iter::from_fn(move || {
        (set != 0).then(|| {
            let p = set.trailing_zeros() as usize;
            set &= set - 1;
            p
        })
    })
}

impl Automaton {
    /// Compiles `items`; `lenient` makes every item and group optional (the parser may stop
    /// before any of them).
    fn new(items: &[Item], lenient: bool) -> Automaton {
        let mut a = Automaton {
            leaves: Vec::new(),
            first: 0,
            last: 0,
            nullable: true,
            follow: Vec::new(),
            precede: Vec::new(),
            by_token: vec![0; T::COUNT],
            by_node: vec![0; K::Eof as usize + 1],
        };
        (a.nullable, a.first, a.last) = a.seq(items, lenient);
        a.precede = vec![0; a.leaves.len()];
        for p in 0..a.leaves.len() {
            for q in bits(a.follow[p]) {
                a.precede[q] |= 1 << p;
            }
        }
        for (p, leaf) in a.leaves.iter().enumerate() {
            let (table, set) = match leaf.set {
                Set::Tokens(s) => (&mut a.by_token, Kinds::from(s)),
                Set::Nodes(s) => (&mut a.by_node, s),
            };
            for k in bits(set) {
                table[k] |= 1 << p;
            }
        }
        a
    }

    /// Every position of `from` may be followed by every position of `to`.
    fn link(&mut self, from: u64, to: u64) {
        for p in bits(from) {
            self.follow[p] |= to;
        }
    }

    /// A sequence: `(nullable, first, last)`.
    fn seq(&mut self, items: &[Item], lenient: bool) -> (bool, u64, u64) {
        let (mut nullable, mut first, mut last) = (true, 0, 0);
        for item in items {
            let (n, f, l) = self.item(item, lenient);
            self.link(last, f);
            if nullable {
                first |= f;
            }
            last = if n { last | l } else { l };
            nullable &= n;
        }
        (nullable, first, last)
    }

    fn item(&mut self, item: &Item, lenient: bool) -> (bool, u64, u64) {
        if item.recovery && !lenient {
            return (true, 0, 0);
        }
        let (n, f, l) = match item.body {
            Body::Leaf(set) => {
                let p = self.leaves.len();
                assert!(p < 64, "a shape has more than 64 leaf items");
                let required = matches!(item.rep, Rep::One | Rep::Plus);
                self.leaves.push(Leaf { name: item.name, set, required });
                self.follow.push(0);
                (false, 1 << p, 1 << p)
            }
            Body::Seq(items) => self.seq(items, lenient),
            Body::Alt(alts) => alts.iter().fold((false, 0, 0), |(n, f, l), alt| {
                let (an, af, al) = self.item(alt, lenient);
                (n || an, f | af, l | al)
            }),
        };
        match item.rep {
            Rep::One => (n || lenient, f, l),
            Rep::Opt => (true, f, l),
            Rep::Star | Rep::Plus => {
                self.link(l, f);
                (n || lenient || item.rep == Rep::Star, f, l)
            }
        }
    }

    /// The positions that accept `e`.
    fn accepting(&self, tree: &SyntaxTree, e: Elem) -> u64 {
        match e {
            Elem::Token(t) => self.by_token[tree.tokens.kind[t as usize] as usize],
            Elem::Node(c) => self.by_node[tree.node(c).kind as usize],
        }
    }
}

/// Kind `kind`'s compiled shape, strict or lenient, built on first use: a run compiles only
/// the shapes it matches (a clean tree's accessors mostly match none).
fn automaton(kind: K, lenient: bool) -> &'static Automaton {
    const N: usize = K::Eof as usize + 1;
    static ALL: [[OnceLock<Automaton>; N]; 2] = [const { [const { OnceLock::new() }; N] }; 2];
    ALL[lenient as usize][kind as usize]
        .get_or_init(|| Automaton::new(SHAPES[kind as usize].items, lenient))
}

/// Why a node does not match its shape: the element it stopped at, if any.
struct Stop(Option<Elem>);

/// Matches node `id` strictly, right to left: each element binds the one position that
/// accepts it among those that may come before the last one bound, and `f` sees each element
/// with its position (last first). In a counted shape (`ECall`) a tie goes to the repetition,
/// and the leftmost element, found at the end, is rebound to the first position.
fn strict(tree: &SyntaxTree, id: NodeId, mut f: impl FnMut(Elem, usize)) -> Result<(), Stop> {
    let kind = tree.node(id).kind;
    let a = automaton(kind, false);
    let counted = SHAPES[kind as usize].counted;
    // The last element bound, with the positions it could take: `f` sees it one step late,
    // once it is known whether it is the leftmost.
    let mut held: Option<(Elem, usize, u64)> = None;
    let mut cand = a.last;
    for e in elements_rev(tree, id) {
        let hits = cand & a.accepting(tree, e);
        let p = match hits.count_ones() {
            0 => return Err(Stop(Some(e))),
            1 => hits.trailing_zeros(),
            _ if counted => (hits & !a.first).trailing_zeros(),
            _ => unreachable!("the table is deterministic from the right (tested)"),
        } as usize;
        if let Some((he, hp, _)) = held.replace((e, p, hits)) {
            f(he, hp);
        }
        cand = a.precede[p];
    }
    match held {
        None if a.nullable => Ok(()),
        None => Err(Stop(None)),
        Some((e, p, _)) if a.first & 1 << p != 0 => {
            f(e, p);
            Ok(())
        }
        Some((e, _, hits)) if counted && hits & a.first != 0 => {
            f(e, (hits & a.first).trailing_zeros() as usize);
            Ok(())
        }
        Some(_) => Err(Stop(None)),
    }
}

/// Matches node `id` leniently, left to right (inside an errored item): `Missing` stands for
/// any one item, items may be absent, and the match may stop anywhere; recovery items count.
/// Leaves `id`'s elements in source order in `elems` and, per element, the positions it may
/// take (reached from the start) in `sets`.
fn lenient(
    tree: &SyntaxTree,
    id: NodeId,
    elems: &mut Vec<Elem>,
    sets: &mut Vec<u64>,
) -> Result<(), Stop> {
    let a = automaton(tree.node(id).kind, true);
    elems.clear();
    elems.extend(elements_rev(tree, id));
    elems.reverse();
    sets.clear();
    let mut cand = a.first;
    for &e in elems.iter() {
        let hits = if is_missing(tree, e) { cand } else { cand & a.accepting(tree, e) };
        if hits == 0 {
            return Err(Stop(Some(e)));
        }
        sets.push(hits);
        cand = bits(hits).fold(0, |next, p| next | a.follow[p]);
    }
    Ok(())
}

fn is_missing(tree: &SyntaxTree, e: Elem) -> bool {
    matches!(e, Elem::Node(c) if tree.node(c).kind == K::Missing)
}

/// Binds a leniently matched node's elements (`lenient` left them in `elems` and `sets`) and
/// gives each to `f` with its position, last first. Only positions from which the rest still
/// matches are taken (a backward pass narrows `sets`); then, left to right, an element takes
/// the earliest such position at or after the previous one's, and a `Missing` stands for what
/// the parser left out: never a repetition already begun, a required node item if one fits,
/// else a required token item (so `f x` with no `=`, `\x` with no `->` and a branch with no
/// `->` bind their `Missing` as the body).
fn bind_lenient(
    tree: &SyntaxTree,
    id: NodeId,
    elems: &[Elem],
    sets: &mut [u64],
    f: &mut impl FnMut(Elem, usize),
) {
    let a = automaton(tree.node(id).kind, true);
    for i in (0..sets.len().saturating_sub(1)).rev() {
        let next = bits(sets[i + 1]).fold(0, |acc, q| acc | a.precede[q]);
        sets[i] &= next;
    }
    let lowest = |set: u64| set.trailing_zeros() as usize;
    let (mut cand, mut prev) = (a.first, 0);
    let mut chosen = Vec::with_capacity(elems.len());
    for (i, &e) in elems.iter().enumerate() {
        let opts = sets[i] & cand;
        let ahead = opts & !((1u64 << prev) - 1);
        let p = if is_missing(tree, e) {
            let fresh = if i == 0 { opts } else { opts & !((2u64 << prev) - 1) };
            let fresh = if fresh != 0 { fresh } else { opts };
            let of = |want: fn(&Leaf) -> bool| {
                bits(fresh).filter(|&q| want(&a.leaves[q])).fold(0u64, |m, q| m | 1 << q)
            };
            let nodes = of(|l| l.required && matches!(l.set, Set::Nodes(_)));
            let tokens = of(|l| l.required && matches!(l.set, Set::Tokens(_)));
            lowest([nodes, tokens, fresh].into_iter().find(|&m| m != 0).unwrap_or(opts))
        } else {
            lowest(if ahead != 0 { ahead } else { opts })
        };
        chosen.push(p);
        cand = a.follow[p];
        prev = p;
    }
    for (&e, &p) in elems.iter().zip(&chosen).rev() {
        f(e, p);
    }
}

/// Items `names` of node kind `kind`'s shape, picked for one accessor. `kinds`: the node
/// kinds those items' leaves take in the strict shape, if no other node leaf of the shape
/// takes any of them; then, in a node that matches strictly, a child's kind alone binds it.
/// Computed when the accessor's `static` is built, so a hot accessor compares no names.
pub(crate) struct Pick {
    kind: K,
    names: &'static [&'static str],
    kinds: Option<Kinds>,
}

impl Pick {
    /// Items `names` of `kind`.
    pub(crate) const fn new(kind: K, names: &'static [&'static str]) -> Pick {
        let shape = &SHAPES[kind as usize];
        assert!(shape.kind as u16 == kind as u16, "SHAPES is indexed by kind");
        let (mut mine, mut others) = (0, 0);
        node_leaves(shape.items, names, &mut mine, &mut others);
        Pick { kind, names, kinds: if mine & others == 0 { Some(mine) } else { None } }
    }
}

/// A token-list item of one kind's shape, as an accessor names it, with the token kinds its
/// leaves take if no other token leaf of the shape takes any of them: then, in a node that
/// matches strictly, an own token's kind alone binds it (E5 guard: `Operator::ops_into`
/// through [`bind`] cost s5-chain +3.7% instructions).
pub(crate) struct TokensPick {
    kind: K,
    name: &'static str,
    kinds: Option<u64>,
}

impl TokensPick {
    /// Item `name` of `kind`.
    pub(crate) const fn new(kind: K, name: &'static str) -> TokensPick {
        let shape = &SHAPES[kind as usize];
        assert!(shape.kind as u16 == kind as u16, "SHAPES is indexed by kind");
        let (mut mine, mut others) = (0, 0);
        token_leaves(shape.items, name, &mut mine, &mut others);
        TokensPick { kind, name, kinds: if mine & others == 0 { Some(mine) } else { None } }
    }
}

/// A token item of one kind's shape, as an accessor names it. When every strict match of the
/// shape holds the item as its first own token (required, not a doc comment, after nothing but
/// an optional doc comment and optional nodes of kinds found nowhere later in the shape), a node
/// that matches strictly (no [`Node::IN_ERRORED`], or one [`strict_inside_errored`] admits)
/// holds it as its first significant token after its last such child:
/// the accessor then reads that token, with no match (E5 CP2: matching cost +2.2% instructions
/// on W1 for two reads).
pub(crate) struct TokenPick {
    kind: K,
    name: &'static str,
    /// Whether the item leads, as above.
    first: bool,
    /// The kinds of the optional nodes that may come before it (none for most).
    after: Kinds,
    /// How many required tokens come between those nodes and it (`type` before a union's
    /// name; none for most).
    skip: u32,
}

impl TokenPick {
    /// Item `name` of `kind`.
    pub(crate) const fn new(kind: K, name: &'static str) -> TokenPick {
        let shape = &SHAPES[kind as usize];
        assert!(shape.kind as u16 == kind as u16, "SHAPES is indexed by kind");
        match leads(shape.items, name) {
            Some((after, skip)) => TokenPick { kind, name, first: true, after, skip },
            None => TokenPick { kind, name, first: false, after: 0, skip: 0 },
        }
    }
}

/// Whether every strict match of `items` holds the token item `name` at a fixed place among
/// its first own tokens (a `const fn`): with the kinds of the optional nodes before it, which
/// must occur nowhere after it, so the last child of those kinds is the last one before it,
/// and the count of required tokens between them and it.
const fn leads(items: &[Item], name: &str) -> Option<(Kinds, u32)> {
    const DOC: u64 = 1 << T::DocComment as u64;
    let (mut i, mut after, mut skip) = (0, 0, 0);
    while i < items.len() {
        let item = &items[i];
        match (item.recovery, item.rep, item.body) {
            (true, _, _) => {}
            (false, Rep::Opt, Body::Leaf(Set::Nodes(kinds))) if skip == 0 => after |= kinds,
            (false, Rep::Opt, Body::Leaf(Set::Tokens(DOC))) if skip == 0 => {}
            (false, Rep::One, Body::Leaf(Set::Tokens(kinds)))
                if kinds & DOC == 0 && !is_one_of(item.name, &[name]) =>
            {
                skip += 1
            }
            _ => break,
        }
        i += 1;
    }
    if i == items.len() || !matches!(items[i].rep, Rep::One) {
        return None;
    }
    let item = &items[i];
    let leading = match item.body {
        Body::Leaf(Set::Tokens(kinds)) => {
            kinds & 1 << T::DocComment as u64 == 0 && is_one_of(item.name, &[name])
        }
        Body::Seq(inner) => matches!(leads(inner, name), Some((0, 0))),
        // Every strict arm leads with it.
        Body::Alt(arms) => {
            let (mut j, mut any) = (0, false);
            while j < arms.len() {
                if !arms[j].recovery {
                    if !matches!(leads(std::slice::from_ref(&arms[j]), name), Some((0, 0))) {
                        return None;
                    }
                    any = true;
                }
                j += 1;
            }
            any
        }
        Body::Leaf(Set::Nodes(_)) => false,
    };
    let (mut mine, mut later) = (0, 0);
    node_leaves(items.split_at(i + 1).1, &[], &mut mine, &mut later);
    if leading && later & after == 0 { Some((after, skip)) } else { None }
}

/// The token bound to the item `pick` names, if any.
#[inline]
pub(crate) fn token(tree: &SyntaxTree, id: NodeId, pick: &TokenPick) -> Option<u32> {
    debug_assert_eq!(tree.node(id).kind, pick.kind, "a pick serves its own kind");
    if pick.first && clean(tree, id) {
        return leading_token(tree, id, pick);
    }
    token_by_binding(tree, id, pick)
}

/// [`token`]'s item in a node that matches strictly, when it leads the shape: the significant
/// token `skip` places after the last child of the kinds that may come before it.
#[inline]
fn leading_token(tree: &SyntaxTree, id: NodeId, pick: &TokenPick) -> Option<u32> {
    let n = tree.node(id);
    let mut start = n.first_token;
    if pick.after != 0 {
        let mut before = Syntax::new(tree, id).children_rev().map(|c| tree.node(c));
        if let Some(c) = before.find(|c| pick.after & kind_bit(c.kind) != 0) {
            start = c.end_token;
        }
    }
    let mut t = tree.first_significant_in(start..n.end_token);
    for _ in 0..pick.skip {
        t = tree.first_significant_in(t? + 1..n.end_token);
    }
    debug_assert_eq!(t, binding(tree, id, pick.name), "the first token binds alone");
    t
}

/// [`token`] in a node with [`Node::IN_ERRORED`], or of an item that does not lead the shape.
#[inline(never)]
fn token_by_binding(tree: &SyntaxTree, id: NodeId, pick: &TokenPick) -> Option<u32> {
    // `token` took every clean node of a leading item, so here such a node has IN_ERRORED.
    if pick.first && strict_inside_errored(tree, id) {
        return leading_token(tree, id, pick);
    }
    binding(tree, id, pick.name)
}

/// The token bound to item `name` by [`bind`].
fn binding(tree: &SyntaxTree, id: NodeId, name: &str) -> Option<u32> {
    let mut found = None;
    bind(tree, id, |e, n| {
        if let (Elem::Token(t), true) = (e, n == name) {
            found = Some(t);
        }
    });
    found
}

/// Adds the node kinds of the strict leaves of `items` to `mine` if the leaf is named in
/// `names`, else to `others` (a `const fn`: the walk the strict automaton makes).
const fn node_leaves(items: &[Item], names: &[&str], mine: &mut Kinds, others: &mut Kinds) {
    let mut i = 0;
    while i < items.len() {
        let item = &items[i];
        i += 1;
        if item.recovery {
            continue;
        }
        match item.body {
            Body::Leaf(Set::Nodes(kinds)) if is_one_of(item.name, names) => *mine |= kinds,
            Body::Leaf(Set::Nodes(kinds)) => *others |= kinds,
            Body::Leaf(Set::Tokens(_)) => {}
            Body::Seq(inner) | Body::Alt(inner) => node_leaves(inner, names, mine, others),
        }
    }
}

/// The token kinds of the token leaves named `name` (`mine`) and of the others, recovery
/// items aside (as [`node_leaves`]).
const fn token_leaves(items: &[Item], name: &str, mine: &mut u64, others: &mut u64) {
    let mut i = 0;
    while i < items.len() {
        let item = &items[i];
        i += 1;
        if item.recovery {
            continue;
        }
        match item.body {
            Body::Leaf(Set::Tokens(kinds)) if is_one_of(item.name, &[name]) => *mine |= kinds,
            Body::Leaf(Set::Tokens(kinds)) => *others |= kinds,
            Body::Leaf(Set::Nodes(_)) => {}
            Body::Seq(inner) | Body::Alt(inner) => token_leaves(inner, name, mine, others),
        }
    }
}

/// Whether `name` is one of `names` (a `const fn`).
const fn is_one_of(name: &str, names: &[&str]) -> bool {
    let mut i = 0;
    while i < names.len() {
        let (a, b) = (name.as_bytes(), names[i].as_bytes());
        let mut same = a.len() == b.len();
        let mut j = 0;
        while same && j < a.len() {
            same = a[j] == b[j];
            j += 1;
        }
        if same {
            return true;
        }
        i += 1;
    }
    false
}

/// Gives `f` the children of node `id` bound to the items `pick` names, last first, until it
/// breaks: by kind alone on a node that matches strictly when the items' kinds are their own
/// ([`Pick`]; nothing else in the node is read), else by [`bind`]. Neither allocates.
/// The by-kind path is inlined into each accessor; the binding path is not.
#[inline]
pub(crate) fn nodes(tree: &SyntaxTree, id: NodeId, pick: &Pick, f: impl FnMut(NodeId) -> Flow) {
    debug_assert_eq!(tree.node(id).kind, pick.kind, "a pick serves its own kind");
    match pick.kinds {
        Some(kinds) if clean(tree, id) => nodes_by_kind(tree, id, pick, kinds, f),
        _ => nodes_by_binding(tree, id, pick, f),
    }
}

/// [`nodes`] in a node that matches strictly: by the children's kinds.
#[inline]
fn nodes_by_kind(
    tree: &SyntaxTree,
    id: NodeId,
    pick: &Pick,
    kinds: Kinds,
    f: impl FnMut(NodeId) -> Flow,
) {
    let mut by_kind =
        Syntax::new(tree, id).children_rev().filter(|&c| kinds & kind_bit(tree.node(c).kind) != 0);
    debug_assert!(by_kind.clone().eq(bound(tree, id, pick.names)), "kinds bind alone");
    let _ = by_kind.try_for_each(f);
}

/// Gives `f` the own tokens of node `id` bound to the item `pick` names, last first: by kind
/// alone on a node that matches strictly when the item's kinds are its own ([`TokensPick`]),
/// else by [`bind`].
#[inline]
pub(crate) fn tokens(tree: &SyntaxTree, id: NodeId, pick: &TokensPick, mut f: impl FnMut(u32)) {
    debug_assert_eq!(tree.node(id).kind, pick.kind, "a pick serves its own kind");
    match pick.kinds {
        Some(kinds) if clean(tree, id) || strict_inside_errored(tree, id) => {
            let by_kind = || {
                elements_rev(tree, id).filter_map(move |e| match e {
                    Elem::Token(t) if kinds & 1 << tree.tokens.kind[t as usize] as u64 != 0 => {
                        Some(t)
                    }
                    _ => None,
                })
            };
            debug_assert!(by_kind().eq(bound_tokens(tree, id, pick.name)), "kinds bind alone");
            by_kind().for_each(f);
        }
        _ => bind(tree, id, |e, n| {
            if let (Elem::Token(t), true) = (e, n == pick.name) {
                f(t);
            }
        }),
    }
}

/// The own tokens bound to item `name`, last first (for the debug checks).
fn bound_tokens(tree: &SyntaxTree, id: NodeId, name: &str) -> Vec<u32> {
    let mut out = Vec::new();
    bind(tree, id, |e, n| {
        if let (Elem::Token(t), true) = (e, n == name) {
            out.push(t);
        }
    });
    out
}

/// [`nodes`] in a node with [`Node::IN_ERRORED`]: by kind if it matches strictly all the same,
/// else through [`bind`].
#[inline(never)]
fn nodes_by_binding(tree: &SyntaxTree, id: NodeId, pick: &Pick, mut f: impl FnMut(NodeId) -> Flow) {
    if let Some(kinds) = pick.kinds
        && strict_inside_errored(tree, id)
    {
        return nodes_by_kind(tree, id, pick, kinds, f);
    }
    let mut going = true;
    bind(tree, id, |e, n| {
        if let (Elem::Node(c), true) = (e, going && pick.names.contains(&n)) {
            going = f(c).is_continue();
        }
    });
}

/// Whether [`nodes`] goes on.
pub(crate) type Flow = std::ops::ControlFlow<()>;

/// Whether node `id` lacks [`Node::IN_ERRORED`], so it matches its shape strictly. (A node
/// with it may match strictly all the same: [`strict_inside_errored`], off the hot path.)
fn clean(tree: &SyntaxTree, id: NodeId) -> bool {
    tree.node(id).flags & Node::IN_ERRORED == 0
}

/// Whether node `id`, with [`Node::IN_ERRORED`], matches its shape strictly. The first call
/// matches every such node once (a broken item's recovered nodes, few): a node read through
/// several accessors (a record type's fields and extension) is then matched no more.
#[inline(never)]
fn strict_inside_errored(tree: &SyntaxTree, id: NodeId) -> bool {
    let bits = tree.strict_in_errored.get_or_init(|| {
        let mut bits = vec![0u64; tree.nodes.len().div_ceil(64)];
        for (i, n) in tree.nodes.iter().enumerate() {
            let inside = n.flags & Node::IN_ERRORED != 0;
            if inside && strict(tree, NodeId::from_usize(i), |_, _| {}).is_ok() {
                bits[i / 64] |= 1 << (i % 64);
            }
        }
        bits.into()
    });
    bits[id.index() / 64] >> (id.index() % 64) & 1 != 0
}

/// The children bound to any of `names` by [`bind`], last first (for the debug check).
fn bound(tree: &SyntaxTree, id: NodeId, names: &[&str]) -> Vec<NodeId> {
    let mut out = Vec::new();
    bind(tree, id, |e, n| {
        if let (Elem::Node(c), true) = (e, names.contains(&n)) {
            out.push(c);
        }
    });
    out
}

/// Gives each element of node `id` to `f` with the name of the item it is bound to (`""` for
/// an unnamed one), last first: by the strict match, else by the lenient one (allocating on
/// that path only). A node that matches strictly (one without [`Node::IN_ERRORED`], or one
/// with it that [`strict_inside_errored`] finds matching) is bound in one pass. A node that
/// matches neither (only a tree that does not conform) binds nothing inside an errored item,
/// and, outside, what came before the mismatch (a debug build stops there).
pub(crate) fn bind(tree: &SyntaxTree, id: NodeId, mut f: impl FnMut(Elem, &'static str)) {
    let kind = tree.node(id).kind;
    // A node without IN_ERRORED matches strictly (`conforms`, asserted by `parse` in debug
    // builds), and one with it may all the same: one pass binds it.
    if clean(tree, id) || strict_inside_errored(tree, id) {
        let a = automaton(kind, false);
        let valid = strict(tree, id, |e, p| f(e, a.leaves[p].name));
        debug_assert!(valid.is_ok(), "a clean tree conforms");
        return;
    }
    let (mut elems, mut sets) = (Vec::new(), Vec::new());
    if lenient(tree, id, &mut elems, &mut sets).is_ok() {
        let a = automaton(kind, true);
        bind_lenient(tree, id, &elems, &mut sets, &mut |e, p| f(e, a.leaves[p].name));
    }
}

/// Checks every node of `tree` against its shape: strictly, or leniently inside an errored
/// item; and no `Missing` or `Error` node outside one. Names the first node that does not
/// conform.
pub fn conforms(tree: &SyntaxTree) -> Result<(), String> {
    let describe = |id: NodeId, why: &str| {
        let n = tree.node(id);
        format!("{:?} (tokens {}..{}) {why}", n.kind, n.first_token, n.end_token)
    };
    let stopped = |id: NodeId, stop: Stop| {
        let at = match stop.0 {
            Some(Elem::Token(t)) => {
                format!("at its token {t} ({:?})", tree.tokens.kind[t as usize])
            }
            Some(Elem::Node(c)) => format!("at its child {:?} ({})", tree.node(c).kind, c.0),
            None => "before its first item".to_string(),
        };
        describe(id, &format!("does not match its shape: stopped {at}"))
    };
    let root = tree.root();
    if tree.node(root).kind != K::File {
        return Err(describe(root, "is the root, which must be a File"));
    }
    strict(tree, root, |_, _| {}).map_err(|s| stopped(root, s))?;
    let (mut elems, mut sets) = (Vec::new(), Vec::new());
    for item in Syntax::new(tree, root).children_rev() {
        let errored = tree.node(item).errored();
        let first = item.0 + 1 - tree.node(item).subtree_size;
        for id in (first..=item.0).map(NodeId) {
            let kind = tree.node(id).kind;
            if !errored && matches!(kind, K::Missing | K::Error) {
                return Err(describe(id, "is outside an errored item"));
            }
            if let Err(stop) = strict(tree, id, |_, _| {}) {
                // Outside errored items, and inside one before its first error, the parser
                // built every node on its clean path.
                if !errored || tree.node(id).flags & Node::IN_ERRORED == 0 {
                    return Err(stopped(id, stop));
                }
                lenient(tree, id, &mut elems, &mut sets).map_err(|s| stopped(id, s))?;
            }
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    #[test]
    fn sum_views_are_the_tables_sets() {
        use crate::ast::{Decl, Expr, Pattern, Type};
        assert_eq!(Expr::KINDS, EXPR, "expressions");
        assert_eq!(Pattern::KINDS, PATTERN, "patterns");
        assert_eq!(Type::KINDS, TYPE, "types");
        // `File`'s items but `Error` (the hole) and `Eof`, read off its shape.
        let (mut items, mut none) = (0, 0);
        node_leaves(SHAPES[K::File as usize].items, &[], &mut none, &mut items);
        assert_eq!(Decl::KINDS, items & !kinds(&[K::Error, K::Eof]), "top-level items");
    }

    #[test]
    fn a_leading_token_is_read_directly() {
        for (kind, name) in [(K::EVar, "name"), (K::TVar, "name"), (K::ModuleName, "name")] {
            let pick = TokenPick::new(kind, name);
            assert!(pick.first && pick.after == 0, "{kind:?}'s {name}");
        }
        // Each strict arm of an alternative starts with it.
        assert!(TokenPick::new(K::PLiteral, "literal").first);
        // After an optional doc comment and an optional annotation.
        let name = TokenPick::new(K::ValueDecl, "name");
        assert!(name.first && name.after == kind_bit(K::Annotation));
        // After a fixed run of required tokens: `type`, `type alias`.
        let (union, alias) =
            (TokenPick::new(K::CustomType, "name"), TokenPick::new(K::TypeAlias, "name"));
        assert!(union.first && union.after == 0 && union.skip == 1, "CustomType's name");
        assert!(alias.first && alias.after == 0 && alias.skip == 2, "TypeAlias's name");
        // Optional, or a doc comment.
        for (kind, name) in [(K::ModuleHeader, "doc"), (K::ValueDecl, "doc")] {
            assert!(!TokenPick::new(kind, name).first, "{kind:?}'s {name}");
        }
    }

    use super::*;

    #[test]
    fn every_kind_has_its_shape_in_kind_order() {
        for (i, s) in SHAPES.iter().enumerate() {
            assert_eq!(s.kind as usize, i, "{:?} is at index {i}", s.kind);
        }
    }

    /// From any position (and from the end), the positions that may come just before accept
    /// disjoint elements, so the right-to-left walk is deterministic; in a counted shape an
    /// overlap is allowed only between a first position and one that is not.
    #[test]
    fn every_shape_is_deterministic_from_the_right() {
        for (s, a) in SHAPES.iter().map(|s| (s, automaton(s.kind, false))) {
            let starts = std::iter::once(a.last).chain(a.precede.iter().copied());
            for cand in starts {
                // Seen elements, by [token or node][a first position or not].
                let mut seen = [[0u128; 2]; 2];
                for p in bits(cand) {
                    let (side, set) = match a.leaves[p].set {
                        Set::Tokens(set) => (0, Kinds::from(set)),
                        Set::Nodes(set) => (1, set),
                    };
                    let first = usize::from(a.first & 1 << p != 0);
                    let same = set & seen[side][first];
                    let other = set & seen[side][1 - first];
                    assert!(
                        same == 0 && (other == 0 || s.counted),
                        "{:?}: item {p} ({:?}) overlaps another item before the same position",
                        s.kind,
                        a.leaves[p].name
                    );
                    seen[side][first] |= set;
                }
            }
        }
    }
}
