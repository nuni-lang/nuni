# The nuni Language Specification — Introduction

This document specifies the nuni language. It is **normative**: when the specification and
the implementation disagree, either the implementation has a bug or the specification is
amended explicitly. Nothing in the implementation is part of the language unless a rule here
says so.

## Scope

The specification covers the static semantics of nuni: lexical structure, layout, grammar, modules
and imports, names and scope, types and type inference, and patterns and exhaustiveness; and how
programs evaluate (chapter 8). The appendix lists every diagnostic code
with its phase. Kernel imports and infix declarations are what nuni's own library is written with,
and no other package may use them (chapters 3 and 4).

<a id="limits.nesting"></a>
**[limits.nesting]** **Implementation limits.** A syntax tree deeper than 512 nodes, or a type
nested more than 10,000 levels, gives a `limit` diagnostic instead of a verdict. No program written
by hand comes near them.

## Relation to Elm

nuni began as the language of Elm 0.19.1, and most of its syntax and types come from there. It has since gone its own
way, with type classes, `do` and keywords that are names elsewhere, and compatibility is no goal: the rules here decide.

## Conventions

**Normative wording.** "MUST", "MUST NOT", "SHOULD" and "MAY" are used as in RFC 2119.
Everything outside a rule is informative.

**Rules.** Every normative rule starts with a stable identifier in bold brackets, such as the
identifier `lex.comment.nested` of chapter 1, and has an HTML anchor of the same name. Identifiers are dotted,
lowercase, and never reused for a different rule. A rule is done only when conformance tests
in `tests/conformance/` cite it with a `-- nuni-test:` header and pass, or for chapter 8 programs in `tests/run` and `tests/host`.

**Grammar.** Grammar is written in W3C EBNF (as in the XML specification), in `ebnf` blocks.

**Typing rules.** Typing rules are written as inference rules in KaTeX math blocks (`$$ … $$`).

**Phases.** A program is rejected in exactly one phase, the earliest that reports an error,
in this order: syntax, imports, names, types, patterns, main. Each rule says which phase
enforces it.
