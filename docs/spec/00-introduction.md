# The nuni Language Specification — Introduction

This document specifies the nuni language. It is **normative**: when the specification and
the implementation disagree, either the implementation has a bug or the specification is
amended explicitly. Nothing in the implementation is part of the language unless a rule here
says so.

## Scope

The specification covers the static semantics of nuni: lexical structure, layout, grammar,
modules and imports, names and scope, types and type inference, and patterns and
exhaustiveness. How programs evaluate (strict evaluation, structural equality) is described
informatively until a backend exists (chapter 8). The appendix lists every diagnostic code with
its phase and Elm's title. Features kept only for parity with Elm — kernel
imports, effect modules and infix declarations — are specified only as far as checking
existing Elm code needs (chapter 3 marks them), and will be removed. Ports and GLSL are not part of the language.

<a id="limits.nesting"></a>
**[limits.nesting]** **Implementation limits.** A syntax tree deeper than 512 nodes, or a type
nested more than 10,000 levels, gives a `limit` diagnostic instead of a verdict. elm 0.19.1 has
no such limits, so it accepts some programs nuni refuses this way (600 nested parentheses,
say); no published package comes near them. The deviation is the ledger's `nesting-limit`.

## Relation to Elm

nuni starts as the language of elm 0.19.1, with a *deviations ledger*
(`parity/ledger.toml`, created with its first entry) that adopts bug fixes from later Elm releases and declines bugs that
no release fixed. Until nuni diverges, every rule here agrees with elm 0.19.1 plus the
ledger, and that agreement is tested: each rule's conformance tests are also judged by the
official compiler. Once parity is reached, the language changes here first.

## Conventions

**Normative wording.** "MUST", "MUST NOT", "SHOULD" and "MAY" are used as in RFC 2119.
Everything outside a rule is informative.

**Rules.** Every normative rule starts with a stable identifier in bold brackets, such as the
identifier `lex.comment.nested` of chapter 1, and has an HTML anchor of the same name. Identifiers are dotted,
lowercase, and never reused for a different rule. A rule is done only when conformance tests
in `tests/conformance/` cite it with a `-- nuni-test:` header and pass against both nuni and
the reference compiler; `nuni_parity spec-coverage` checks that every rule is cited and that
every cited rule exists.

**Grammar.** Grammar is written in W3C EBNF (as in the XML specification), in `ebnf` blocks.

**Typing rules.** Typing rules are written as inference rules in KaTeX math blocks (`$$ … $$`).

**Phases.** A program is rejected in exactly one phase, the earliest that reports an error,
in this order: syntax, imports, names, types, patterns, main. Each rule says which phase
enforces it.
