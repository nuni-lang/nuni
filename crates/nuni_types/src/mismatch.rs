//! A TYPE MISMATCH at length: which part of the program holds the two types, both of them in
//! full, and what usually solves it. Written only for the modules that have one
//! (`infer::explained`), from the types as they were before they were compared.

use nuni_base::Interner;
use nuni_base::similar::{did_you_mean, similar};
use nuni_ir::{TyCon, TypeId, TypeTable, TypeView};

use crate::messages::{ordinal, show_type};

/// Where two types meet, with the names a message needs.
#[derive(Clone, Debug)]
pub(crate) enum Site {
    /// Argument `index` of `of` calls' arguments.
    Argument { callee: Callee, index: usize, of: usize },
    /// Something called with `of` arguments that takes `taken`.
    Callee { callee: Callee, taken: usize, of: usize },
    /// Item `index` of a list, against those before it.
    Item { index: usize },
    Condition,
    /// A branch of an `if`, against those before it; the last is the `else`.
    IfBranch { index: usize, last: bool },
    /// A branch of a `case`, against those before it.
    CaseBranch { index: usize },
    /// A result, against the annotation of `name`.
    Result { name: String },
    /// What follows a minus sign.
    Negated,
    /// `record.field`.
    Access { field: String },
    /// The record of `{ record | field = … }`.
    Updated { fields: Vec<String> },
    /// The new value of a field in an update.
    NewValue { field: String },
    /// A pattern, against the value a `case` looks at.
    CasePattern,
    /// A pattern in another one, against what that one holds.
    InnerPattern,
    /// A parameter, against the annotation of `name`.
    Parameter { name: String },
    /// The value of `pattern = value`.
    Taken,
    /// A `do` block, against what is needed there.
    Block,
    /// A step of a `do`, or its last line, against the block.
    Step { last: bool },
    /// A pattern before `<-`, against what the step finds.
    Found,
    /// The `()` a line without `<-` stands for, against what its step finds.
    Alone,
    Other,
}

/// What is called.
#[derive(Clone, Debug)]
pub(crate) enum Callee {
    Named(String),
    /// An operator between its arguments.
    Operator(String),
    Unnamed,
}

impl Callee {
    fn text(&self) -> String {
        match self {
            Callee::Named(name) | Callee::Operator(name) => format!("`{name}`"),
            Callee::Unnamed => "this function".to_owned(),
        }
    }
}

/// What to say.
pub(crate) struct Said {
    /// The line said in place of "found … where … is expected".
    pub(crate) message: Option<String>,
    pub(crate) above: String,
    pub(crate) below: String,
    /// Names that may have been meant, for the part `at` the end of the place.
    pub(crate) instead: Vec<String>,
}

pub(crate) struct Types<'a> {
    pub(crate) table: &'a TypeTable,
    pub(crate) interner: &'a Interner,
}

/// The first difference between two types.
enum Difference {
    /// A record without fields the other needs, and the fields it has.
    Missing { fields: Vec<String>, has: Vec<String> },
    /// A record with fields the other does not allow.
    Extra { fields: Vec<String>, allowed: Vec<String> },
    /// Two parts that differ, inside this field if one.
    Parts { found: TypeId, wanted: TypeId, field: Option<String> },
}

/// Says that `found` is at `site`, where `wanted` is needed.
pub(crate) fn explain(types: &Types<'_>, site: &Site, found: TypeId, wanted: TypeId) -> Said {
    let two = |above: String, is: &str, but: &str, found, wanted| {
        let below = format!("{is}\n\n{}\n\n{but}\n\n{}", types.block(found), types.block(wanted));
        types.said(above, below, found, wanted)
    };
    let is = |above: String| Said {
        message: None,
        above,
        below: format!("It is:\n\n{}", types.block(found)),
        instead: Vec::new(),
    };
    let differs = |what: String, others: &str, rule: &str| {
        let but = format!("But {others}:");
        let above = format!("{what} has another type than those before it:");
        let (is, others) = (types.block(found), types.block(wanted));
        // Which of them is wrong is not known: no advice on how to turn one into the other.
        let below = format!("It is:\n\n{is}\n\n{but}\n\n{others}\n\n{rule}");
        Said { message: None, above, below, instead: Vec::new() }
    };
    match site {
        Site::Argument { callee: Callee::Operator(op), index, .. } => {
            let side = if *index == 0 { "left" } else { "right" };
            // `x |> f` and `f <| x`: about what is given to `f`.
            let piped = matches!((op.as_str(), index), ("|>", 1) | ("<|", 0));
            match (piped, types.view(found), types.view(wanted)) {
                (true, TypeView::Fn(takes, _), TypeView::Fn(given, _)) => two(
                    "This function does not take what it is given:".to_owned(),
                    "It is given:",
                    "But it takes:",
                    given,
                    takes,
                ),
                (true, ..) => is(format!("The {side} side of `{op}` must be a function:")),
                _ => {
                    let above = format!("The {side} side of `{op}` has the wrong type:");
                    let but = match types.view(wanted) {
                        TypeView::Var { number: true, .. } => {
                            format!("But `{op}` is for numbers:")
                        }
                        _ if *index == 0 => format!("But `{op}` needs:"),
                        _ => "But next to the left side it must be:".to_owned(),
                    };
                    let mut said = two(above, "It is:", &but, found, wanted);
                    let text = |t| types.is(t, TyCon::STRING);
                    if op == "+" && (text(found) || text(wanted)) {
                        let types = said.below.split("\n\nHint:").next().unwrap_or_default();
                        said.below = format!("{types}\n\nHint: `++` joins strings, `+` adds numbers.");
                    }
                    said
                }
            }
        }
        Site::Argument { callee, index, of } => {
            let which = match of {
                1 => "argument".to_owned(),
                _ => format!("{} argument", ordinal(index + 1)),
            };
            let callee = callee.text();
            let above = format!("The {which} of {callee} has the wrong type:");
            two(above, "It is:", &format!("But {callee} needs:"), found, wanted)
        }
        Site::Callee { callee, taken: 0, .. } => {
            let name = match callee {
                Callee::Unnamed => "This".to_owned(),
                named => named.text(),
            };
            let mut said = is(format!("{name} is not a function, but it is given arguments:"));
            said.below.push_str(
                "\n\nHint: a comma, an operator or parentheses may be missing before what follows it.",
            );
            said
        }
        Site::Callee { callee, taken, of } => {
            let name = match callee {
                Callee::Unnamed => "This function".to_owned(),
                named => named.text(),
            };
            let s = if *taken == 1 { "" } else { "s" };
            Said {
                message: Some(format!("{name} takes {taken} argument{s}, but it is given {of}")),
                above: format!("{name} takes {taken} argument{s}, but it is given {of}:"),
                below: "Hint: a comma, an operator or parentheses may be missing, or a line is indented too far and goes on with this one.".to_owned(),
                instead: Vec::new(),
            }
        }
        Site::Item { index } => differs(
            format!("The {} item of this list", ordinal(index + 1)),
            "the items before it are",
            "The items of a list all have one type.",
        ),
        Site::Condition => is("This condition must be a `Bool`:".to_owned()),
        Site::IfBranch { index, last } => differs(
            if *last {
                "The `else` branch".to_owned()
            } else {
                format!("The {} branch of this `if`", ordinal(index + 1))
            },
            "the branches before it are",
            "The branches of an `if` all have one type.",
        ),
        Site::CaseBranch { index } => differs(
            format!("The {} branch of this `case`", ordinal(index + 1)),
            "the branches before it are",
            "The branches of a `case` all have one type.",
        ),
        Site::Result { name } => two(
            format!("This does not match the annotation of `{name}`:"),
            "It is:",
            "But the annotation says it is:",
            found,
            wanted,
        ),
        Site::Negated => is("Only a number can be negated:".to_owned()),
        Site::Access { field } => {
            let TypeView::Record { fields, .. } = types.view(found) else {
                return is(format!("This is not a record, so it has no field `{field}`:"));
            };
            let has = types.names(fields);
            let above = format!("This record has no field `{field}`:");
            types.lacks(above, std::slice::from_ref(field), &has)
        }
        Site::Updated { fields: new } => {
            let TypeView::Record { fields, .. } = types.view(found) else {
                return is("Only a record can be updated:".to_owned());
            };
            let has = types.names(fields);
            let lacks: Vec<String> = new.iter().filter(|f| !has.contains(f)).cloned().collect();
            let above = format!("The record that is updated has no {}:", list("field", &lacks));
            types.lacks(above, &lacks, &has)
        }
        Site::NewValue { field } => two(
            format!("The new value of `{field}` has the wrong type:"),
            "It is:",
            "But the field is:",
            found,
            wanted,
        ),
        Site::CasePattern => two(
            "This pattern does not fit the value of the `case`:".to_owned(),
            "The pattern is for:",
            "But the value is:",
            found,
            wanted,
        ),
        Site::InnerPattern => two(
            "This part of the pattern has the wrong type:".to_owned(),
            "It is for:",
            "But here it finds:",
            found,
            wanted,
        ),
        Site::Parameter { name } => two(
            format!("This parameter does not match the annotation of `{name}`:"),
            "The pattern is for:",
            "But the annotation says it is:",
            found,
            wanted,
        ),
        Site::Taken => two(
            "This value does not fit the pattern before the `=`:".to_owned(),
            "It is:",
            "But the pattern is for:",
            found,
            wanted,
        ),
        Site::Block => Said {
            message: Some(format!(
                "a `do` gives something with steps, such as a `Task`, but here `{}` is needed",
                types.show(wanted)
            )),
            above: "A `do` gives something with steps, such as a `Task` or a `Result`:".to_owned(),
            below: format!("But here it must be:\n\n{}", types.block(wanted)),
            instead: Vec::new(),
        },
        Site::Step { last } => {
            let what = if *last { "The last line of this `do`" } else { "This step" };
            let mut said = two(
                format!("{what} is of another type than the `do` it is in:"),
                "It is:",
                "But in this `do` it must be:",
                found,
                wanted,
            );
            if let Some(hint) = types.as_step(found, wanted) {
                let types = said.below.split("\n\nHint:").next().unwrap_or_default();
                said.below = format!("{types}\n\nHint: {hint}");
            }
            said
        }
        Site::Found => two(
            "This pattern does not fit what the step finds:".to_owned(),
            "The pattern is for:",
            "But the step finds:",
            found,
            wanted,
        ),
        Site::Alone => Said {
            message: Some("nothing here uses what this step finds: write `_ <-` before it".to_owned()),
            above: "Nothing here uses what this step finds:".to_owned(),
            below: format!(
                "It finds:\n\n{}\n\nHint: Name it, as in `name <- …`, or say that it is of no use with `_ <- …`.",
                types.block(wanted)
            ),
            instead: Vec::new(),
        },
        Site::Other => two(
            "These two types should be one:".to_owned(),
            "Here it is:",
            "But elsewhere it is:",
            found,
            wanted,
        ),
    }
}

/// Which fields a record lacks.
fn missing(fields: &[String]) -> String {
    let are = if fields.len() == 1 { "is" } else { "are" };
    format!("the {} {are} missing", list("field", fields))
}

/// `field `a`` or `fields `a` and `b``.
fn list(what: &str, names: &[String]) -> String {
    let quoted: Vec<String> = names.iter().map(|n| format!("`{n}`")).collect();
    match quoted.as_slice() {
        [] => format!("such {what}"),
        [one] => format!("{what} {one}"),
        [most @ .., last] => format!("{what}s {} and {last}", most.join(", ")),
    }
}

impl<'a> Types<'a> {
    fn view(&self, t: TypeId) -> TypeView<'a> {
        self.table.view(t)
    }

    fn is(&self, t: TypeId, con: TyCon) -> bool {
        matches!(self.view(t), TypeView::App(c, _) if c == con)
    }

    /// How to make a step of type `found` one of a block whose steps are as `wanted`.
    fn as_step(&self, found: TypeId, wanted: TypeId) -> Option<String> {
        let name = |t| match self.view(t) {
            TypeView::App(c, args) => Some((self.interner.resolve(c.name), args)),
            _ => None,
        };
        let ((from, had), (to, needed)) = (name(found)?, name(wanted)?);
        match (from, to) {
            ("Result", "Task") => Some("`Task.fromResult` makes a `Result` a step of a task.".into()),
            ("Maybe", "Task") => Some("`Result.fromMaybe` makes a `Result` of a `Maybe`, and `Task.fromResult` a `Task` of that.".into()),
            ("Task", "Task") if self.show(had[0]) != self.show(needed[0]) => {
                Some("All steps fail with one type: `Task.mapError` changes a step's.".into())
            }
            ("Result", "Result") if self.show(had[0]) != self.show(needed[0]) => {
                Some("All steps fail with one type: `Result.mapError` changes a step's.".into())
            }
            _ => None,
        }
    }

    fn show(&self, t: TypeId) -> String {
        show_type(self.table, t, self.interner)
    }

    /// The type on lines of its own, a long record's fields each on one.
    fn block(&self, t: TypeId) -> String {
        let shown = self.show(t);
        let long = shown.chars().count() > 76 && shown.starts_with("{ ");
        if !long {
            return format!("    {shown}");
        }
        let (mut out, mut depth) = ("    ".to_owned(), 0);
        for c in shown.chars() {
            match c {
                '{' | '(' => depth += 1,
                '}' | ')' => depth -= 1,
                _ => {}
            }
            if (c == ',' && depth == 1) || (c == '}' && depth == 0 && out.len() > 5) {
                out.truncate(out.trim_end().len());
                out.push_str("\n    ");
            }
            out.push(c);
        }
        out
    }

    /// The fields' names, in alphabetical order.
    fn names(&self, fields: &[(nuni_base::Symbol, TypeId)]) -> Vec<String> {
        let mut names: Vec<String> =
            fields.iter().map(|f| self.interner.resolve(f.0).to_owned()).collect();
        names.sort_unstable();
        names
    }

    /// A record that has only the fields `has`, not `lacks`.
    fn lacks(&self, above: String, lacks: &[String], has: &[String]) -> Said {
        let instead: Vec<String> = match lacks {
            [one] => similar(one, has.iter().map(String::as_str)).into_iter().map(String::from).collect(),
            _ => Vec::new(),
        };
        let mut below = match has {
            [] => "It has no fields.".to_owned(),
            _ => format!("It has the {}.", list("field", &has[..has.len().min(12)])),
        };
        if has.len() > 12 {
            below = format!("{}, and {} more.", below.trim_end_matches('.'), has.len() - 12);
        }
        if let Some(meant) = did_you_mean(&instead) {
            below = format!("{below}\n\nHint: {meant}");
        }
        let message = Some(above.trim_end_matches(':').to_owned());
        Said { message, above, below, instead }
    }

    /// Both types said, with what is known of their difference.
    fn said(&self, above: String, mut below: String, found: TypeId, wanted: TypeId) -> Said {
        let difference = self.difference(found, wanted, None, 0);
        let message = match &difference {
            Some(Difference::Missing { fields, .. }) => Some(missing(fields)),
            _ => None,
        };
        if let Some(hint) = difference.and_then(|d| self.hint(d, found)) {
            below = format!("{below}\n\nHint: {hint}");
        }
        Said { message, above, below, instead: Vec::new() }
    }

    /// The first difference, outside in and left to right.
    fn difference(
        &self,
        found: TypeId,
        wanted: TypeId,
        field: Option<&str>,
        depth: u32,
    ) -> Option<Difference> {
        let all = |xs: &[TypeId], ys: &[TypeId]| {
            xs.iter().zip(ys).find_map(|(&x, &y)| self.difference(x, y, field, depth + 1))
        };
        let parts = || Some(Difference::Parts { found, wanted, field: field.map(String::from) });
        if found == wanted || depth > 100 {
            return None;
        }
        match (self.view(found), self.view(wanted)) {
            (TypeView::Var { number: true, .. }, v) | (v, TypeView::Var { number: true, .. })
                if !Self::may_be_number(&v) =>
            {
                parts()
            }
            (TypeView::Var { name: None, .. } | TypeView::Error, _)
            | (_, TypeView::Var { name: None, .. } | TypeView::Error) => None,
            (TypeView::App(c, xs), TypeView::App(d, ys)) if c == d => all(xs, ys),
            (TypeView::Tuple(xs), TypeView::Tuple(ys)) if xs.len() == ys.len() => all(xs, ys),
            (TypeView::Unit, TypeView::Unit) => None,
            (TypeView::Fn(a, b), TypeView::Fn(c, d)) => all(&[a, b], &[c, d]),
            (
                TypeView::Record { fields: has, ext: open, .. },
                TypeView::Record { fields: needs, ext: more, .. },
            ) => {
                let (has_names, need_names) = (self.names(has), self.names(needs));
                let without = |xs: &[String], ys: &[String]| -> Vec<String> {
                    xs.iter().filter(|x| !ys.contains(x)).cloned().collect()
                };
                let missing = without(&need_names, &has_names);
                if !missing.is_empty() && open.is_none() {
                    return Some(Difference::Missing { fields: missing, has: has_names });
                }
                let extra = without(&has_names, &need_names);
                if !extra.is_empty() && more.is_none() {
                    return Some(Difference::Extra { fields: extra, allowed: need_names });
                }
                let mut both: Vec<_> = has
                    .iter()
                    .filter_map(|&(f, x)| {
                        let &(_, y) = needs.iter().find(|n| n.0 == f)?;
                        Some((self.interner.resolve(f), x, y))
                    })
                    .collect();
                both.sort_unstable_by_key(|b| b.0);
                both.into_iter().find_map(|(f, x, y)| self.difference(x, y, Some(f), depth + 1))
            }
            (TypeView::Var { id: a, .. }, TypeView::Var { id: b, .. }) if a == b => None,
            _ => parts(),
        }
    }

    /// Whether a type may be `Int` or `Float`.
    fn may_be_number(v: &TypeView<'_>) -> bool {
        match v {
            TypeView::App(c, _) => *c == TyCon::INT || *c == TyCon::FLOAT,
            TypeView::Var { name, .. } => name.is_none(),
            _ => matches!(v, TypeView::Error),
        }
    }

    /// What usually solves it; `whole` is the type the difference was found in.
    fn hint(&self, difference: Difference, whole: TypeId) -> Option<String> {
        let (found, wanted, field) = match difference {
            Difference::Missing { fields, has } => {
                let meant = match fields.as_slice() {
                    [one] => similar(one, has.iter().map(String::as_str)),
                    _ => Vec::new(),
                };
                let slip = meant.first().map(|m| format!(" Is `{m}` a slip for it?"));
                return Some(format!("{}.{}", missing(&fields), slip.unwrap_or_default()));
            }
            Difference::Extra { fields, allowed } => {
                let meant = match fields.as_slice() {
                    [one] => similar(one, allowed.iter().map(String::as_str)),
                    _ => Vec::new(),
                };
                let slip = did_you_mean(&meant).map(|m| format!(" {m}"));
                return Some(format!(
                    "there should be no {}.{}",
                    list("field", &fields),
                    slip.unwrap_or_default()
                ));
            }
            Difference::Parts { found, wanted, field } => (found, wanted, field),
        };
        let advice = self.advice(found, wanted);
        if found == whole {
            return advice;
        }
        let place = field.map(|f| format!("in the field `{f}`, ")).unwrap_or_default();
        let (f, w) = (self.show(found), self.show(wanted));
        let differ = format!("{place}`{f}` should be `{w}`.");
        Some(match advice {
            Some(advice) => format!("{differ} {}", capital(&advice)),
            None => differ,
        })
    }

    /// What turns a `found` into a `wanted`.
    fn advice(&self, found: TypeId, wanted: TypeId) -> Option<String> {
        let is = |t, con| self.is(t, con);
        let number = |t| {
            is(t, TyCon::INT)
                || is(t, TyCon::FLOAT)
                || matches!(self.view(t), TypeView::Var { number: true, .. })
        };
        let text = |t| is(t, TyCon::STRING);
        // `Maybe x`, `Task e x` or `Result e x` holding a `t`.
        let holds = |outer, t| match self.view(outer) {
            TypeView::App(_, args) => args.last().is_some_and(|&x| x == t || self.may_be(x, t)),
            _ => false,
        };
        let named = |t, name: &str| match self.view(t) {
            TypeView::App(c, _) => self.interner.resolve(c.name) == name,
            _ => false,
        };
        let say = |s: &str| Some(s.to_owned());
        if is(found, TyCon::INT) && is(wanted, TyCon::FLOAT) {
            return say("`toFloat` turns an `Int` into a `Float`.");
        }
        if is(found, TyCon::FLOAT) && is(wanted, TyCon::INT) {
            return say("`round`, `floor`, `ceiling` and `truncate` turn a `Float` into an `Int`.");
        }
        if is(found, TyCon::FLOAT) && text(wanted) {
            return say("`String.fromFloat` turns a `Float` into a `String`.");
        }
        if number(found) && text(wanted) {
            return say("`String.fromInt` turns an `Int` into a `String`.");
        }
        if is(found, TyCon::STRING) && number(wanted) {
            return say(
                "`String.toInt` and `String.toFloat` read a number, and give `Nothing` if it is none.",
            );
        }
        if is(found, TyCon::CHAR) && is(wanted, TyCon::STRING) {
            return say("`String.fromChar` turns a `Char` into a `String`, and a string is in double quotes.");
        }
        if named(found, "Result") && named(wanted, "Task") {
            return say("`Task.fromResult` makes a `Task` of a `Result`.");
        }
        if is(found, TyCon::MAYBE) && named(wanted, "Task") {
            return say("`Result.fromMaybe` makes a `Result` of a `Maybe`, and `Task.fromResult` a `Task` of that.");
        }
        if is(found, TyCon::MAYBE) && holds(found, wanted) {
            return say("there may be `Nothing`: use a `case`, or `Maybe.withDefault` for a value in its place.");
        }
        if is(wanted, TyCon::MAYBE) && holds(wanted, found) {
            return say("`Just` makes a `Maybe` of a value.");
        }
        if named(found, "Result") && holds(found, wanted) {
            return say("there may be an `Err`: use a `case`, or `Result.withDefault`.");
        }
        if named(wanted, "Result") && holds(wanted, found) {
            return say("`Ok` makes a `Result` of a value.");
        }
        if named(found, "Task") && !named(wanted, "Task") {
            return say("a `Task` gives its value when it runs: go on from it with `Task.andThen` or `Task.map`.");
        }
        if named(wanted, "Task") && holds(wanted, found) {
            return say("`Task.succeed` makes a `Task` of a value.");
        }
        if is(wanted, TyCon::LIST) && holds(wanted, found) {
            return say("brackets make a list of one value: `[ x ]`.");
        }
        match (self.view(found), self.view(wanted)) {
            (TypeView::Fn(..), w) if !matches!(w, TypeView::Fn(..)) => {
                let (mut n, mut t) = (0, found);
                while let TypeView::Fn(_, r) = self.view(t) {
                    (n, t) = (n + 1, r);
                }
                let s = if n == 1 { "" } else { "s" };
                Some(format!("this is a function that still waits for {n} argument{s}."))
            }
            (_, TypeView::Var { name: Some(v), .. }) | (TypeView::Var { name: Some(v), .. }, _) => {
                let v = self.interner.resolve(v);
                Some(format!(
                    "the annotation says `{v}`, which stands for any type the caller chooses, so it cannot be a certain one here."
                ))
            }
            _ => None,
        }
    }

    /// Whether a `t` could be an `x` that is not known in full.
    fn may_be(&self, x: TypeId, t: TypeId) -> bool {
        match (self.view(x), self.view(t)) {
            (TypeView::Var { number: true, .. }, v) => Self::may_be_number(&v),
            (_, TypeView::Var { number: true, .. }) => Self::may_be_number(&self.view(x)),
            (TypeView::Var { name: None, .. }, _) => true,
            (TypeView::App(c, xs), TypeView::App(d, ys)) => {
                c == d && xs.len() == ys.len() && xs.iter().zip(ys).all(|(&x, &y)| self.may_be(x, y))
            }
            _ => x == t,
        }
    }
}

/// `module.name`.
pub(crate) fn qualified(module: &str, name: &str) -> String {
    format!("{module}.{name}")
}

fn capital(s: &str) -> String {
    let mut chars = s.chars();
    chars.next().map_or(String::new(), |c| c.to_uppercase().chain(chars).collect())
}
