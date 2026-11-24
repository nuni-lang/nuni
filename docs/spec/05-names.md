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
