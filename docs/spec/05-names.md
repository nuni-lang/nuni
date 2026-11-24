# 5. Names

Canonicalization resolves every name of a module against its own declarations and its imports
(elm 0.19.1 `compiler/src/Canonicalize/`). Each rule here is a Names-phase rule: breaking it
rejects the module in the Names phase. Expressions and patterns follow in a later section.

## Imported names

<a id="names.import.exposing"></a>
**[names.import.exposing]** An import makes every name its module exposes available qualified,
by the module's alias or else its full name (`D.get`, `Dict.get`), and the names its `exposing`
list gives available unqualified (all of them with `(..)`). Each entry must name something the
module exposes: a value, a type (`Type` brings the type, and a record alias's constructor),
`Type(..)` (a union and its constructors; a union exposed without its constructors brings none),
or an operator. A constructor written as if it were a type (`exposing (Just)`) and an alias with
`(..)` are errors.

<a id="names.import.ambiguous"></a>
**[names.import.ambiguous]** An unqualified or qualified name may mean items of several imported
modules; that is an error only where the name is used, so two modules may expose a name the
importer never uses. The module's own declarations override imported names. An explicitly
exposed type or operator replaces any earlier import of that name instead of adding to it:
`import A exposing (T)` then `import B exposing (T)` makes `T` mean `B.T`, while both with
`exposing (..)` make it ambiguous.

<a id="names.list"></a>
**[names.list]** The type `List` is built in: every module has it unqualified, and no module
defines or exposes it, so `List.List` and `import List exposing (List)` are errors.

<a id="names.operator"></a>
**[names.operator]** An operator in an expression must be exposed by exactly one imported module
(`Basics` brings most through the default imports). A module's own `infix` declarations are not
in scope in that module, so elm/core's `List` writes `::` only in patterns.

## Declarations

<a id="names.decl.clash"></a>
**[names.decl.clash]** A module defines each value (definitions and ports), each type (unions
and aliases together) and each constructor (union constructors and record-alias constructors
together) at most once.

<a id="names.decl.union"></a>
**[names.decl.union]** A union's type parameters are distinct, and its constructors may use only
those; a parameter no constructor uses is allowed (`type Id a = Id String`).

<a id="names.decl.alias"></a>
**[names.decl.alias]** An alias's type parameters are distinct, and the aliased type uses
exactly those, each at least once. Aliases may not refer to themselves, directly or through
other aliases (unqualified references count). An alias of a record that is not extensible also
defines a constructor taking the fields in declaration order.

<a id="names.effects"></a>
**[names.effects]** An effect module (kernel packages only) names in its `where` clause unions
of the module itself (`command = MyCmd`, `subscription = MySub`), and defines `init`,
`onEffects` and `onSelfMsg`, plus `cmdMap` with a `command` and `subMap` with a
`subscription`. It gets the values `command` and `subscription` (`Effects.hs`).

<a id="names.type"></a>
**[names.type]** In a type, a name refers to a type of the module or one in scope from imports,
applied to exactly as many arguments as it has parameters. A record type names each field once,
and a tuple type has two or three parts.

<a id="names.port"></a>
**[names.port]** A port's type, after its aliases are expanded, is `payload -> Cmd msg` or
`(payload -> msg) -> Sub msg` with `msg` a type variable, where a payload is `Int`, `Float`,
`Bool`, `String`, `Json.Encode.Value`, `()`, `List`, `Maybe` or `Array` of a payload, a tuple of
payloads, or a record (not extensible) of payloads.

## Exports

<a id="names.export"></a>
**[names.export]** A module's `exposing` list names its own values, ports, types and operators,
each once. `Type(..)` must name a union (exposing its constructors); an alias is exposed without
`(..)`.

## Expressions and patterns

<a id="names.var"></a>
**[names.var]** A lower-case name in an expression is a local, else a value of the module (a
definition or a port), else an imported value; a qualified name is an imported value; a
capitalized name is a constructor (a union's, or a record alias's), looked up the same way. A
name that means nothing, or several imported items, is an error. `Elm.Kernel.M.x` is a kernel
value in kernel packages.

<a id="names.shadowing"></a>
**[names.shadowing]** A name bound by a parameter, a lambda, a `case` branch or a `let` may not
be bound already as a local or as a value of the module; imported names may be shadowed. Each
group of patterns (a definition's or a lambda's parameters, a branch's pattern, the names one
`let` binds) binds a name once.

<a id="names.pattern"></a>
**[names.pattern]** A constructor pattern names a union's constructor, with exactly its
arguments; a record alias's constructor is not a pattern. A tuple pattern has two or three
parts.

<a id="names.record"></a>
**[names.record]** A record expression or update gives each field once, and a tuple expression
has two or three parts.

<a id="names.operator.chain"></a>
**[names.operator.chain]** `a op b op c …` groups by precedence (higher first), then by
associativity: operators of equal precedence group only when both are left-associative (from
the left) or both right-associative (from the right). Otherwise, as for two non-associative
operators (`a == b == c`), the chain is an error; parentheses decide. `-e` binds tighter than
every operator.

<a id="names.cycle"></a>
**[names.cycle]** Definitions may refer to each other in a cycle only through functions. At the
top level, a cycle of values that use each other directly (not under a lambda) is an error; in
a `let`, any cycle that includes a value or a destructuring is, even through a lambda.

<a id="names.annotation"></a>
**[names.annotation]** An annotation has at least as many arrows as its definition has
parameters, after its aliases are expanded.
