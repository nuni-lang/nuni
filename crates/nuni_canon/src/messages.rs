//! The wording of every Names diagnostic, one function per problem. Canonicalization reports
//! only these: each takes the names it prints, already as text, and returns the message; no
//! other module of the crate builds diagnostic text. The depth `Limit` keeps
//! [`nuni_base::TYPE_DEPTH_MESSAGE`], shared with inference. Elm's texts for the same problems:
//! `compiler/src/Reporting/Error/Canonicalize.hs` (nuni's are shorter, one line each).

use nuni_base::{DiagCode, codes};

/// What a name lookup was looking for: it decides the words and, when nothing is found, the
/// code.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Subject {
    Variable,
    Constructor,
    Type,
    Class,
}

impl Subject {
    fn word(self) -> &'static str {
        match self {
            Subject::Variable => "variable",
            Subject::Constructor => "constructor",
            Subject::Type => "type",
            Subject::Class => "class",
        }
    }

    /// The code of a name of this kind that nothing defines.
    pub(crate) fn missing_code(self) -> DiagCode {
        match self {
            Subject::Variable => codes::UNBOUND_VARIABLE,
            Subject::Constructor => codes::UNKNOWN_CTOR,
            Subject::Type => codes::UNKNOWN_TYPE,
            Subject::Class => codes::UNKNOWN_CLASS,
        }
    }
}

/// A type declaration's kind, as its messages name it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum TypeDecl {
    Union,
    Alias,
}

/// Why a port's type is not one a port may have (`Effects.hs` `checkPayload`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum PortProblem {
    Incoming,
    NoPayload,
    OutgoingCommand,
    OutgoingArity,
    NotCmdOrSub,
    /// The payload rule's own reason ([`nuni_ir::elm_compat::payload_ok`]).
    Payload(&'static str),
}

impl PortProblem {
    fn text(self) -> &'static str {
        match self {
            PortProblem::Incoming => "an incoming port must be `(payload -> msg) -> Sub msg`",
            PortProblem::NoPayload => "an outgoing port needs a payload: `payload -> Cmd msg`",
            PortProblem::OutgoingCommand => "an outgoing port's command must be `Cmd msg`",
            PortProblem::OutgoingArity => "an outgoing port takes one argument",
            PortProblem::NotCmdOrSub => "a port must produce a `Cmd` or a `Sub`",
            PortProblem::Payload(why) => why,
        }
    }
}

/// Whose context a constraint is in: it decides which variables it may constrain.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Constrained {
    /// An annotation's: a variable of its type.
    Annotation,
    /// A class's (its superclasses): the class's variable.
    Class,
    /// An instance's: a variable of its head.
    Instance,
}

/// `Q.name`, or `name` unqualified.
pub(crate) fn qualified(q: Option<&str>, name: &str) -> String {
    match q {
        Some(q) => format!("{q}.{name}"),
        None => name.to_owned(),
    }
}

fn plural(n: usize) -> &'static str {
    if n == 1 { "" } else { "s" }
}

fn quoted(names: &[&str]) -> String {
    names.iter().map(|n| format!("`{n}`")).collect::<Vec<_>>().join(", ")
}

// Lookups.

pub(crate) fn ambiguous(subject: Subject, name: &str, homes: &[String]) -> String {
    format!("`{name}` is ambiguous: it could be the {} of {}", subject.word(), homes.join(" or "))
}

pub(crate) fn not_found(subject: Subject, name: &str) -> String {
    format!("I cannot find a `{name}` {}", subject.word())
}

/// A qualified name whose prefix no import gives.
pub(crate) fn no_such_prefix(prefix: &str) -> String {
    format!("Nothing is imported as `{prefix}`.")
}

/// What to write, if `name` is the type a module of the library is named after.
pub(crate) fn type_missing(name: &str) -> Option<String> {
    let known = ["Bytes", "Cell", "Dict", "Queue", "Set", "Sink", "Stream", "Task"];
    known.contains(&name).then(|| format!("Is `import {name} exposing ({name})` missing?"))
}

/// What to write, if `prefix` is a module that was not imported.
pub(crate) fn import_missing(prefix: &str) -> String {
    if ["Cmd", "Platform", "Sub"].contains(&prefix) {
        return "`main` is a `Task`, which does things one after the other: there is no `Program`, `Cmd` or `Sub`."
            .to_owned();
    }
    format!("Is `import {prefix}` missing?")
}

/// `do` in a module of the library that does not import `Basics`.
pub(crate) const DO_WITHOUT_BASICS: &str = "`do` needs `import Basics`";

pub(crate) fn unknown_operator(op: &str) -> String {
    if op == "<-" {
        return "`<-` stands only in a line of a `do`, after a pattern: `name <- step`. The word `do` may be missing above, or this line is indented too far".to_owned();
    }
    let ours = match op {
        "!=" => "`/=`",
        "!==" => "`/=`",
        "===" => "`==`",
        "**" => "`^`",
        "<>" => "`++`",
        "%" => "`modBy`, as in `modBy 10 n`",
        _ => return format!("I cannot find a `{op}` operator"),
    };
    format!("there is no `{op}` operator: here it is {ours}")
}

pub(crate) fn ambiguous_operator(op: &str) -> String {
    format!("the `{op}` operator is ambiguous")
}

// Imports.

/// An exposing entry the module does not expose; `entry` as written, an operator without
/// its parentheses.
pub(crate) fn not_exposed(module: &str, entry: &str, operator: bool) -> String {
    let entry = if operator { format!("`({entry})`") } else { format!("`{entry}`") };
    format!("the `{module}` module does not expose {entry}")
}

/// A method named in an `exposing` list as if it were a value, in an import (`import`) or
/// the module's own header.
pub(crate) fn method_by_name(class: &str, import: bool) -> String {
    let verb = if import { "import" } else { "expose" };
    format!("this is a method of `{class}`: {verb} it as `{class}(..)`")
}

pub(crate) fn closed_class(name: &str) -> String {
    format!("`{name}` is exposed without its methods: import it as `{name}`")
}

pub(crate) fn ctor_by_name(union: &str) -> String {
    format!("this is a constructor of `{union}`: import it as `{union}(..)`")
}

pub(crate) const IMPORT_OPEN_ALIAS: &str = "a type alias has no constructors to expose with `(..)`";

// Declarations.

pub(crate) fn duplicate_value(name: &str) -> String {
    format!("there are multiple top-level definitions of `{name}`")
}

pub(crate) fn duplicate_type(name: &str) -> String {
    format!("there are multiple types named `{name}`")
}

pub(crate) fn duplicate_class(name: &str) -> String {
    format!("there are multiple types or classes named `{name}`")
}

/// `alias`: the second is a record's, which its `type alias` makes.
pub(crate) fn duplicate_ctor(name: &str, alias: bool) -> String {
    let why = if alias { ": the `type alias` of a record makes one of its name" } else { "" };
    format!("there are multiple constructors named `{name}`{why}")
}

pub(crate) fn duplicate_type_param(decl: TypeDecl, var: &str) -> String {
    let decl = match decl {
        TypeDecl::Union => "union",
        TypeDecl::Alias => "alias",
    };
    format!("this {decl} declares the type variable `{var}` twice")
}

pub(crate) fn recursive_alias(name: &str) -> String {
    format!("the type alias `{name}` refers to itself")
}

/// A class that is its own superclass, directly or through the classes `through`.
pub(crate) fn superclass_cycle(class: &str, through: &[&str]) -> String {
    if through.is_empty() {
        return format!("the class `{class}` is its own superclass");
    }
    let through: Vec<String> = through.iter().map(|c| format!("`{c}`")).collect();
    format!("the class `{class}` is its own superclass, through {}", through.join(", "))
}

pub(crate) fn union_unbound_var(union: &str, var: &str) -> String {
    format!("the type `{union}` uses a type variable `{var}` it does not declare")
}

/// An alias whose variables differ from its parameters; each list may be empty, not both.
pub(crate) fn alias_type_variables(alias: &str, unused: &[&str], undeclared: &[&str]) -> String {
    let detail: Vec<String> = [("unused:", unused), ("undeclared:", undeclared)]
        .into_iter()
        .filter(|(_, vs)| !vs.is_empty())
        .map(|(what, vs)| format!("{what} {}", quoted(vs)))
        .collect();
    format!(
        "the type alias `{alias}` must use exactly the type variables it declares ({})",
        detail.join("; ")
    )
}

pub(crate) fn bad_port(port: &str, why: PortProblem) -> String {
    format!("the port `{port}` has an unsupported type: {}", why.text())
}

pub(crate) fn effect_type_not_union(ty: &str) -> String {
    format!("the effect type `{ty}` must be a union type of this module")
}

pub(crate) fn effect_missing(function: &str) -> String {
    format!("an effect manager must define `{function}`")
}

pub(crate) fn cyclic_value(name: &str) -> String {
    format!("the `{name}` value is defined directly in terms of itself, causing an infinite loop")
}

pub(crate) const CYCLIC_LET: &str = "these `let` definitions refer to each other without a \
                                     function in between: the value would never be computed";

// Classes and contexts.

/// A constraint on `var`, which its context may not constrain.
pub(crate) fn context_variable(what: Constrained, var: &str) -> String {
    match what {
        Constrained::Annotation => {
            format!("`{var}` is constrained, but the annotation's type does not mention it")
        }
        Constrained::Class => {
            format!("a superclass constrains the class's own variable, not `{var}`")
        }
        Constrained::Instance => format!("`{var}` is not a variable of the instance's head"),
    }
}

pub(crate) const CONSTRAINT_NOT_VARIABLE: &str =
    "a constraint applies its class to a type variable";

pub(crate) fn method_without_class_var(method: &str, var: &str) -> String {
    format!("the type of the method `{method}` does not mention the class's variable `{var}`")
}

pub(crate) fn method_constrains_class_var(var: &str) -> String {
    format!("a method may not constrain the class's variable `{var}`: the class does")
}

// Instances.

pub(crate) const INSTANCE_HEAD: &str =
    "an instance is for a type constructor applied to distinct type variables";

pub(crate) const INSTANCE_HEAD_ALIAS: &str =
    "an instance is for a type constructor, never for a type alias";

pub(crate) fn not_a_method(name: &str, class: &str) -> String {
    format!("`{name}` is not a method of `{class}`")
}

pub(crate) fn duplicate_method(name: &str) -> String {
    format!("this instance defines `{name}` twice")
}

/// An instance of `class` without the methods `missing`, which have no default.
pub(crate) fn missing_methods(class: &str, missing: &[&str]) -> String {
    let (s, them) = if missing.len() == 1 { ("", "it has") } else { ("s", "they have") };
    format!("this instance of `{class}` lacks the method{s} {}: {them} no default", quoted(missing))
}

pub(crate) fn orphan_instance(class: &str, class_home: &str, ty: &str, type_home: &str) -> String {
    format!(
        "an instance of `{class}` for `{ty}` lives in `{class_home}` or `{type_home}`, the modules \
         of the class and of the type"
    )
}

pub(crate) fn duplicate_instance(class: &str, ty: &str, home: &str) -> String {
    format!("`{home}` already has an instance of `{class}` for `{ty}`")
}

// Exports.

pub(crate) fn exposed_twice(name: &str) -> String {
    format!("`{name}` is exposed more than once")
}

pub(crate) fn export_open_alias(name: &str) -> String {
    format!("`{name}` is a type alias: it has no constructors to expose")
}

pub(crate) fn export_not_found(name: &str) -> String {
    format!("this module exposes `{name}`, but it is not defined")
}

// Types.

pub(crate) fn type_arity(ty: &str, arity: usize, got: usize) -> String {
    format!("the `{ty}` type needs {arity} argument{}, but it got {got}", plural(arity))
}

pub(crate) const TUPLE_TYPE_TOO_LARGE: &str = "a tuple type has at most three parts; use a record";

pub(crate) fn duplicate_record_type_field(field: &str) -> String {
    format!("this record type has the field `{field}` twice")
}

// Values and patterns.

pub(crate) const TUPLE_TOO_LARGE: &str = "a tuple has at most three parts; use a record";

pub(crate) fn bound_twice(name: &str) -> String {
    format!("the name `{name}` is bound more than once here")
}

pub(crate) fn shadowing(name: &str) -> String {
    format!("the name `{name}` is first defined elsewhere; shadowing is not allowed")
}

pub(crate) fn pattern_record_ctor(name: &str) -> String {
    format!("`{name}` is a record's constructor: records are matched with `{{ … }}`")
}

pub(crate) fn pattern_arity(ctor: &str, arity: usize, got: usize) -> String {
    format!(
        "the `{ctor}` constructor takes {arity} argument{}, but this pattern gives it {got}",
        plural(arity)
    )
}

pub(crate) fn annotation_too_short(name: &str) -> String {
    format!("the annotation of `{name}` says it takes fewer arguments than it is defined with")
}

pub(crate) fn duplicate_field(field: &str) -> String {
    format!("the field `{field}` is given twice")
}

pub(crate) fn infix_conflict(left: &str, right: &str) -> String {
    format!(
        "`{left}` and `{right}` have the same precedence but cannot be grouped: add parentheses"
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    // Expected texts written out by hand from the pre-move call sites.
    #[test]
    fn composed_messages_read_as_before() {
        assert_eq!(
            alias_type_variables("A", &["x"], &["b", "a"]),
            "the type alias `A` must use exactly the type variables it declares \
             (unused: `x`; undeclared: `b`, `a`)"
        );
        assert_eq!(
            alias_type_variables("A", &[], &["a"]),
            "the type alias `A` must use exactly the type variables it declares (undeclared: `a`)"
        );
        assert_eq!(type_arity("Maybe", 1, 2), "the `Maybe` type needs 1 argument, but it got 2");
        assert_eq!(type_arity("T", 2, 0), "the `T` type needs 2 arguments, but it got 0");
        assert_eq!(not_exposed("List", "::", true), "the `List` module does not expose `(::)`");
        assert_eq!(not_exposed("A", "x", false), "the `A` module does not expose `x`");
        assert_eq!(
            CYCLIC_LET,
            "these `let` definitions refer to each other without a function in between: the \
             value would never be computed"
        );
        assert_eq!(
            pattern_record_ctor("R"),
            "`R` is a record's constructor: records are matched with `{ … }`"
        );
        assert_eq!(
            ambiguous(Subject::Type, "M.T", &["A".into(), "B".into()]),
            "`M.T` is ambiguous: it could be the type of A or B"
        );
    }
}
