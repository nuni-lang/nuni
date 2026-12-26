//! The wording of every Types, Patterns and Main diagnostic, one function or constant per
//! problem, and the bounds of every type a message prints (plan E6-D4, D23). Each function
//! takes what it prints already rendered and returns the text; the diagnostic codes stay at
//! the call sites. Rendering a type within the bounds lives here ([`show_type`]); freezing a
//! variable into a table to render stays in `Infer` (it needs the union-find). The depth
//! `Limit` keeps [`nuni_base::TYPE_DEPTH_MESSAGE`], shared with Names. Elm's texts for the same
//! problems are in `compiler/src/Reporting/Error/` (`Type.hs:169`, `Pattern.hs:23` and
//! `Main.hs:36`, each `toReport`); nuni's are shorter, one line each.

use nuni_base::Interner;
use nuni_ir::{CoreClass, TypeId, TypeTable};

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
    nuni_ir::display_type_within(table, ty, interner, MESSAGE_TYPE_NODES, MESSAGE_TYPE_BYTES)
}

// Types.

/// A deriving clause naming a class the compiler does not derive.
pub(crate) fn not_derivable(class: &str) -> String {
    format!("`{class}` cannot be derived: only `Eq`, `Ord`, `Encode` and `Decode` can; write the \
         instance")
}

/// A derived instance that would need a predicate on a type other than a parameter.
pub(crate) fn derived_context(class: &str, ty: &str) -> String {
    format!(
        "a derived `{class}` instance needs `{class}` on the type's parameters only, but this one \
         would need `{class} ({ty})`: write the instance"
    )
}

/// A type of one kind where another is needed (`subject` names it: "`Maybe`", "the type
/// variable `a`").
pub(crate) fn kind_mismatch(subject: &str, has: &str, needs: &str) -> String {
    format!("{subject} has kind `{has}`, where a type of kind `{needs}` is needed")
}

/// A type variable applied to more arguments than its kind takes.
pub(crate) fn over_applied(var: &str, kind: &str, n: u32) -> String {
    format!(
        "the type variable `{var}` has kind `{kind}`, so it cannot be applied to {}",
        arguments(n)
    )
}

/// A type variable, as a kind message's subject.
pub(crate) fn type_variable(var: &str) -> String {
    format!("the type variable `{var}`")
}

/// A type or a type variable applied to `n` arguments, as a kind message's subject.
pub(crate) fn applied(head: &str, n: u32) -> String {
    match n {
        0 => format!("`{head}`"),
        _ => format!("`{head}` applied to {}", arguments(n)),
    }
}

/// `n` arguments, in words.
fn arguments(n: u32) -> String {
    if n == 1 { "1 argument".to_owned() } else { format!("{n} arguments") }
}

/// A kind that would contain itself (`f f`).
pub(crate) fn infinite_kind(subject: &str) -> String {
    format!("{subject} would need a kind that contains itself")
}

/// An instance head of a kind other than its class's.
pub(crate) fn instance_kind(class: &str, class_kind: &str, head: &str, head_kind: &str) -> String {
    format!(
        "`{class}` is a class over types of kind `{class_kind}`, and `{head}` has kind \
         `{head_kind}`"
    )
}

/// A class constraint on a variable of another kind.
pub(crate) fn class_kind(class: &str, class_kind: &str, var: &str, var_kind: &str) -> String {
    format!(
        "`{class}` is a class over types of kind `{class_kind}`, and `{var}` has kind \
         `{var_kind}`"
    )
}

/// A predicate on a type no instance covers.
pub(crate) fn no_instance(class: &str, ty: &str) -> String {
    format!("`{ty}` has no `{class}` instance")
}

/// A predicate on an applied type variable, `f a`, which only an annotation fixing the type
/// can satisfy.
pub(crate) fn applied_variable(class: &str, ty: &str) -> String {
    format!(
        "this needs `{class} ({ty})`, which no context can give: a context constrains type \
         variables only, and `{ty}` is a variable applied to a type; add an annotation that \
         fixes the type"
    )
}

/// `Num` on a type that is not a number's.
pub(crate) fn not_a_number(ty: &str) -> String {
    let hint = match ty {
        "String" => "; `++` joins strings, and `String.fromInt` turns an `Int` into one",
        _ => "",
    };
    format!("this must be a number, and `{ty}` is not one: it has no `Num` instance{hint}")
}

/// `Ord` on a type whose values have no order.
pub(crate) fn not_ordered(ty: &str) -> String {
    format!(
        "values of type `{ty}` have no order: it has no `Ord` instance; a custom type gets one \
         with `deriving (Ord)`"
    )
}

/// `Eq` on a type whose values cannot be compared.
pub(crate) fn not_comparable(ty: &str) -> String {
    format!(
        "values of type `{ty}` cannot be compared with `==`: functions have no `Eq` instance, \
         nor has a type that holds one"
    )
}

/// [`not_a_number`], [`not_comparable`], [`not_ordered`] and the rest at length: what stands
/// above the source and what below it.
pub(crate) fn no_instance_at_length(
    core: Option<CoreClass>,
    class: &str,
    ty: &str,
) -> (String, String) {
    let (above, why) = match core {
        Some(CoreClass::Num) => (
            "This must be a number:".to_owned(),
            match ty {
                "String" => "Hint: `++` joins strings, and `String.toInt` reads a number from one.",
                _ => "Its type has no `Num` instance.",
            }
            .to_owned(),
        ),
        Some(CoreClass::Eq) => (
            "These values cannot be compared:".to_owned(),
            "Functions have no `Eq` instance, nor has a type that holds one.".to_owned(),
        ),
        Some(CoreClass::Ord) => (
            "These values have no order:".to_owned(),
            "Hint: A custom type gets one with `deriving (Ord)` after its last constructor."
                .to_owned(),
        ),
        Some(CoreClass::Encode | CoreClass::Decode) => (
            match core {
                Some(CoreClass::Encode) => "This cannot be written as JSON or the like:",
                _ => "This cannot be read from JSON or the like:",
            }
            .to_owned(),
            if ty.contains("->") {
                "Functions have no form outside the program.".to_owned()
            } else {
                format!("Hint: A custom type can with `deriving ({class})` after its last constructor.")
            },
        ),
        None if class == "Chain" => (
            "The lines of this `do` are no steps:".to_owned(),
            match ty {
                "List" => "Hint: `List.map` and `List.concatMap` do something for each item of a list.",
                _ => "A step is a `Task`, a `Result`, a `Maybe`, a decoder, or of another type with an \
                      `instance Chain`.",
            }
            .to_owned(),
        ),
        None => (
            format!("This needs a type with an instance of `{class}`:"),
            format!("There is no `instance {class}` for it."),
        ),
    };
    (above, format!("The type is:\n\n    {ty}\n\n{why}"))
}

/// [`missing_context`] at length.
pub(crate) fn missing_context_at_length(class: &str, var: &str) -> (String, String) {
    let below = format!(
        "But the annotation says that `{var}` can be any type.\n\n\
         Hint: Say what it needs before the type: `{class} {var} => …`."
    );
    (format!("This needs `{class} {var}`:"), below)
}

/// `Ord a`.
pub(crate) fn constraint(class: &str, var: &str) -> String {
    format!("{class} {var}")
}

/// A context of one constraint, before a type.
pub(crate) fn context_of(constraint: &str) -> String {
    format!("{constraint} => ")
}

/// A further constraint of a context.
pub(crate) fn next_in_context(constraint: &str) -> String {
    format!(", {constraint}")
}

/// The fix that adds a constraint to an annotation.
pub(crate) fn add_constraint(constraint: &str) -> String {
    format!("Add `{constraint}` to the annotation")
}

/// [`ambiguous`] at length.
pub(crate) fn ambiguous_at_length(class: &str) -> (String, String) {
    let below = format!(
        "It has to be one with an instance of `{class}`, but any of them would do here.\n\n\
         Hint: Add an annotation that says which."
    );
    ("Nothing says what type this works on:".to_owned(), below)
}

/// A predicate on a function type.
pub(crate) fn no_function_instance(class: &str, ty: &str) -> String {
    format!("`{ty}` is a function, and functions have no `{class}` instance")
}

/// A predicate of a class of the program on a record, a tuple or `()`.
pub(crate) fn no_structural_instance(class: &str, ty: &str) -> String {
    format!(
        "`{ty}` has no `{class}` instance: records, tuples and `()` have instances of `Eq` \
         and `Ord` only"
    )
}

/// A predicate on an annotation's variable that its context does not entail.
pub(crate) fn missing_context(class: &str, var: &str) -> String {
    format!(
        "this needs `{class} {var}`, which the annotation's context does not give: an \
         annotation states its full context"
    )
}

/// A predicate on a variable nothing fixes.
pub(crate) fn ambiguous(class: &str, var: &str) -> String {
    format!(
        "`{class} {var}` is ambiguous: nothing fixes the type `{var}` stands for; add an \
         annotation"
    )
}

/// A method whose class's variable is only an argument its type's aliases drop.
pub(crate) const PHANTOM_CLASS_VARIABLE: &str =
    "this method's type does not depend on its class's type variable once its aliases are \
     expanded, so no use could choose an instance";

/// An instance whose class's superclass has no instance at its head.
pub(crate) fn superclass_instance(class: &str, superclass: &str, head: &str) -> String {
    format!(
        "this `{class}` instance needs a `{superclass}` instance for `{head}`, since \
         `{superclass}` is a superclass of `{class}`"
    )
}

/// An instance whose context does not entail its superclass instance's.
pub(crate) fn superclass_context(superclass: &str, head: &str, needed: &str, var: &str) -> String {
    format!(
        "the `{superclass}` instance for `{head}` needs `{needed} {var}`, which this \
         instance's context does not give"
    )
}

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
pub(crate) fn ordinal(n: usize) -> String {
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
/// `BadType`), or nothing for a number.
pub(crate) fn bad_main_type(shown: Option<&str>) -> String {
    let shown = shown.map_or_else(|| "a number".to_owned(), |t| format!("`{t}`"));
    format!("`main` must be a `Task String ()` or a `String`, not {shown}")
}
