//! The wording of every Types, Patterns and Main diagnostic, one function or constant per
//! problem, and the bounds of every type a message prints (plan E6-D4, D23). Each function
//! takes what it prints already rendered and returns the text; the diagnostic codes stay at
//! the call sites. Rendering a type within the bounds lives here ([`show_type`]); freezing a
//! variable into a table to render stays in `Infer` (it needs the union-find). The depth
//! `Limit` keeps [`elmx_base::TYPE_DEPTH_MESSAGE`], shared with Names. Elm's texts for the same
//! problems are in `compiler/src/Reporting/Error/` (`Type.hs:169`, `Pattern.hs:23` and
//! `Main.hs:36`, each `toReport`); elmx's are shorter, one line each.

use elmx_base::Interner;
use elmx_ir::{TypeId, TypeTable};

use crate::patterns::Token;
use crate::patterns::space::{self, Space};

/// The most type nodes a message prints of each type it shows.
pub(crate) const MESSAGE_TYPE_NODES: usize = 60;

/// About the most bytes a message prints of each type it shows (a name is cut on a character
/// boundary, then `…`).
pub(crate) const MESSAGE_TYPE_BYTES: usize = 400;

/// `ty` as a message prints it: within [`MESSAGE_TYPE_NODES`] and [`MESSAGE_TYPE_BYTES`] (I5:
/// a message's size grows with neither the type nor its names), then `…`.
pub(crate) fn show_type(table: &TypeTable, ty: TypeId, interner: &Interner) -> String {
    elmx_ir::display_type_within(table, ty, interner, MESSAGE_TYPE_NODES, MESSAGE_TYPE_BYTES)
}

// Types.

/// Two types that had to be one (Elm: `Type.hs:649` `toExprReport`).
pub(crate) fn type_mismatch(found: &str, wanted: &str) -> String {
    format!("found `{found}` where `{wanted}` is expected")
}

/// The occurs check failed (Elm: `Type.hs:1595` `toInfiniteReport`).
pub(crate) const INFINITE_TYPE: &str = "this would need an infinite type";

/// `{ r | … }` where `r` is not a record type.
pub(crate) const BAD_EXTENSION: &str = "this record is extended by a type that is not a record";

/// An annotation variable bound to a type from an enclosing scope (the definition is less
/// general than it says).
pub(crate) const ESCAPED_TYPE_VARIABLE: &str = "this annotation's type variable stands for a \
     type from outside the definition, so the definition is less general than its annotation";

/// An effect manager's `cmdMap`/`subMap` that fixes `a` or `b` (Elm crashes instead).
pub(crate) const EFFECT_MAP_NOT_POLYMORPHIC: &str = "this map must work for any types `a` and `b`";

/// Inference's work budget is spent (I5; Elm has none).
pub(crate) const INFERENCE_WORK_LIMIT: &str = "type inference exceeded its work budget";

/// Freeze's backstop: a type the module records nested past the depth.
pub(crate) const RECORDED_TYPE_TOO_DEEP: &str =
    "a recorded type is nested more than 10,000 levels deep";

// Patterns.

/// The most missing values a message lists; one more than shown says there are more.
pub(crate) const SHOWN: usize = 4;

/// The `i`th pattern (from 1) is redundant (Elm: `Pattern.hs:26`).
pub(crate) fn redundant_pattern(i: usize) -> String {
    format!(
        "the {} pattern is redundant: a previous pattern handles every value of this shape",
        ordinal(i)
    )
}

/// `list` from [`missing_values`] (Elm: `Pattern.hs:76`, `BadCase`).
pub(crate) fn missing_branches(list: &str) -> String {
    format!("this `case` does not have branches for all possibilities: {list}")
}

/// `list` from [`missing_values`] (Elm: `Pattern.hs:40`, `BadArg`).
pub(crate) fn unsafe_argument(list: &str) -> String {
    format!("this pattern does not cover all possibilities, such as {list}")
}

/// `list` from [`missing_values`] (Elm: `Pattern.hs:56`, `BadDestruct`).
pub(crate) fn unsafe_destructure(list: &str) -> String {
    format!("this pattern does not cover all possible values, such as {list}")
}

/// The pattern checker's work budget is spent (I5; Elm has none).
pub(crate) const PATTERNS_WORK_LIMIT: &str = "checking patterns exceeded its work budget";

/// Up to [`SHOWN`] of `missing` (values in preorder tokens), each quoted, then `…` if there
/// are more (Elm lists them all, `Pattern.hs:99`; I5 bounds a message).
pub(crate) fn missing_values(space: &Space<'_>, missing: &[Vec<Token>]) -> String {
    let mut list: Vec<String> =
        missing.iter().take(SHOWN).map(|w| format!("`{}`", show(space, w))).collect();
    if missing.len() > SHOWN {
        list.push("…".to_owned());
    }
    list.join(", ")
}

/// `1st`, `2nd`, `3rd`, `4th`, … `11th`, `21st` (Elm's `Reporting/Doc.hs:227`
/// `intToOrdinal`).
fn ordinal(n: usize) -> String {
    let suffix = match (n % 100, n % 10) {
        (11..=13, _) => "th",
        (_, 1) => "st",
        (_, 2) => "nd",
        (_, 3) => "rd",
        _ => "th",
    };
    format!("{n}{suffix}")
}

/// Prints a missing value in Elm's pattern syntax (`Reporting/Error/Pattern.hs:112`
/// `patternToDoc`, `:180` `delist`): constructors unqualified, a finite list as `[_,_]`, its
/// entries in reverse as Elm prints them, a `::` chain parenthesized unless it stands alone.
fn show(space: &Space<'_>, tokens: &[Token]) -> String {
    // The tree: in preorder, a node's arguments follow it.
    let mut kids: Vec<Vec<usize>> = vec![Vec::new(); tokens.len()];
    let mut open: Vec<(usize, u32)> = Vec::new();
    for (i, &t) in tokens.iter().enumerate() {
        if let Some((parent, left)) = open.last_mut() {
            kids[*parent].push(i);
            *left -= 1;
        }
        let arity = match t {
            Token::Ctor(h) => space.arity(h),
            Token::Wild => 0,
        };
        if arity > 0 {
            open.push((i, arity));
        }
        while open.last().is_some_and(|&(_, left)| left == 0) {
            open.pop();
        }
    }
    let mut out = String::new();
    Printer { space, tokens, kids: &kids }.doc(0, Ctx::Plain, &mut out);
    out
}

/// Where a value is printed (Elm's `Context`, `Pattern.hs:105`).
#[derive(Clone, Copy, PartialEq, Eq)]
enum Ctx {
    /// A constructor's argument.
    Arg,
    /// The head of a `::`.
    Head,
    /// Anywhere else (Elm's `Unambiguous`).
    Plain,
}

/// A missing value's tokens and, per token, its arguments' tokens.
struct Printer<'a> {
    space: &'a Space<'a>,
    tokens: &'a [Token],
    kids: &'a [Vec<usize>],
}

impl Printer<'_> {
    /// Prints the value at token `n`: a list (`delist`'s three shapes) or a constructor.
    fn doc(&self, n: usize, ctx: Ctx, out: &mut String) {
        let is =
            |m: usize, tag| self.tokens[m] == Token::Ctor(space::Head { family: space::LIST, tag });
        let mut entries = Vec::new();
        let mut m = n;
        while is(m, 1) {
            entries.push(self.kids[m][0]);
            m = self.kids[m][1];
        }
        if is(m, 0) {
            out.push('[');
            for (i, &e) in entries.iter().rev().enumerate() {
                if i > 0 {
                    out.push(',');
                }
                self.doc(e, Ctx::Plain, out);
            }
            out.push(']');
            return;
        }
        if !entries.is_empty() {
            let paren = ctx != Ctx::Plain;
            if paren {
                out.push('(');
            }
            for &e in &entries {
                self.doc(e, Ctx::Head, out);
                out.push_str(" :: ");
            }
            self.doc(m, Ctx::Plain, out);
            if paren {
                out.push(')');
            }
            return;
        }
        let Token::Ctor(h) = self.tokens[n] else {
            out.push('_');
            return;
        };
        let args = &self.kids[n];
        match h.family {
            space::UNIT => out.push_str("()"),
            space::PAIR | space::TRIPLE => {
                out.push_str("( ");
                for (i, &a) in args.iter().enumerate() {
                    if i > 0 {
                        out.push_str(", ");
                    }
                    self.doc(a, Ctx::Plain, out);
                }
                out.push_str(" )");
            }
            family => {
                let paren = ctx == Ctx::Arg && !args.is_empty();
                if paren {
                    out.push('(');
                }
                let fam = &self.space.families[family as usize];
                match fam.names.get(h.tag as usize) {
                    Some(&name) => out.push_str(self.space.interner.resolve(name)),
                    None => out.push('_'),
                }
                for &a in args {
                    out.push(' ');
                    self.doc(a, Ctx::Arg, out);
                }
                if paren {
                    out.push(')');
                }
            }
        }
    }
}

// Main.

/// `main` in a cycle with itself (Elm: `Main.hs:54`, `BadCycle`).
pub(crate) const RECURSIVE_MAIN: &str = "`main` cannot be defined in terms of itself";

/// `why` the flags of a `Program` cannot come from JSON (Elm: `Main.hs:68`, `BadFlags`).
pub(crate) fn bad_flags(why: &str) -> String {
    format!("`main`'s flags: {why}")
}

/// `shown` from [`show_type`] (plan E6-D5: within the message bounds; Elm: `Main.hs:39`,
/// `BadType`).
pub(crate) fn bad_main_type(shown: &str) -> String {
    format!("`main` must be an `Html msg` or a `Program flags model msg`, not `{shown}`")
}
