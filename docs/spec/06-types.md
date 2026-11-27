# 6. Types

Type inference assigns every definition and expression of a module a type, or rejects the
module in the Types phase (elm 0.19.1 `compiler/src/Type/`). Inference is Hindley–Milner with
let-polymorphism: a definition's type is generalized over the variables nothing outside it
fixes. This chapter grows with milestone 4; the forms not yet written here are still checked by
the earlier milestones' rules only.

## Expressions

<a id="types.if"></a>
**[types.if]** Every condition of an `if` has type `Bool`, and every branch, the final `else`
included, has the `if`'s type.

<a id="types.case"></a>
**[types.case]** Every branch's pattern has the type of the expression a `case` examines, and
every branch's body has the `case`'s type.

<a id="types.list"></a>
**[types.list]** A list literal `[e₁, …, eₙ]` has type `List t`, where every entry has type `t`;
the empty list `[]` has type `List a` for a fresh `a`.

<a id="types.tuple"></a>
**[types.tuple]** A tuple `(e₁, e₂)` or `(e₁, e₂, e₃)` has the tuple of its members' types.

<a id="types.negate"></a>
**[types.negate]** `-e` has the type of `e`, which is a `number` (`Int` or `Float`).

<a id="types.ctor"></a>
**[types.ctor]** A union constructor `C : t₁ -> … -> tₙ -> T a₁ … aₘ` used as a value has that
type with each parameter `aᵢ` replaced by a fresh variable, separately at every use; a parameter
named like a class (`type Box number = Box number`) stands only for what its class admits
(see types.class).

<a id="types.kernel"></a>
**[types.kernel]** A kernel value `Elm.Kernel.M.v` (in a kernel package) is unconstrained: every
use has a fresh type, so one value may be used at several types (`Constrain/Expression.hs`,
`VarKernel` is `CTrue`).

## Patterns

A pattern has a type, and the values it matches have that type; the variables it binds get
the types of the parts they stand for. A sub-pattern is checked against the type its position
gives it (`Constrain/Pattern.hs`).

<a id="types.pattern.literal"></a>
**[types.pattern.literal]** An integer pattern has type `Int` (never `Float`: unlike an integer
expression, it is not a `number`), a string pattern `String`, a character pattern `Char`.

<a id="types.pattern.tuple"></a>
**[types.pattern.tuple]** A tuple pattern has the tuple of its parts' types.

<a id="types.pattern.list"></a>
**[types.pattern.list]** A list pattern `[p₁, …, pₙ]` has type `List t` with every part of type
`t`; `p :: q` has type `List t` where `p` has type `t` and `q` has type `List t`.

<a id="types.pattern.alias"></a>
**[types.pattern.alias]** `p as x` has the type of `p`, and `x` is bound at that type.

<a id="types.pattern.unit"></a>
**[types.pattern.unit]** `()` has type `()`.

<a id="types.pattern.ctor"></a>
**[types.pattern.ctor]** `C p₁ … pₙ`, for `C : t₁ -> … -> tₙ -> T a₁ … aₘ`, has type
`T a₁ … aₘ` with each parameter replaced by a fresh variable (classed by its name, as in
types.ctor), and each `pᵢ` has the corresponding `tᵢ`.

## Let

<a id="types.let"></a>
**[types.let]** A `let`'s definitions are checked in groups of mutually dependent definitions,
in dependency order. The unannotated definitions of a group are checked first, each with one
type throughout their bodies, and then each is generalized over the type variables nothing outside it fixes, so later uses may instantiate
them differently (`let id a = a in ( id 1, id "s" )`). A variable fixed from outside, such as
the type of an enclosing function's parameter, is not generalized. The `let` has the type of
its body.

<a id="types.let.destructure"></a>
**[types.let.destructure]** A destructuring `p = e` checks `e` against the pattern's type, and
generalizes each variable `p` binds on its own:
`let ( f, _ ) = ( \a -> a, 0 ) in ( f 1, f "a" )` is accepted.

<a id="types.let.annotation"></a>
**[types.let.annotation]** An annotated `let` definition has its annotation's type, generalized
over the annotation's variables, from the start of its group (so its group's other members may
use it at several types), and its body is checked with those variables rigid, after the
group's unannotated members are generalized (so it may use them at several types too). The
same holds for top-level definitions. A
variable name an enclosing annotation already uses is that annotation's variable (rigid in the
enclosing body), not a new one, and is not generalized (`Constrain/Expression.hs`, the rigid
type variables in scope). An annotation whose variable would stand for a type from outside the
definition is a type error (elm 0.19.1 crashes there).

## Records

A record type lists fields with their types, and is either closed (`{ x : Int }`, exactly those
fields) or extensible (`{ r | x : Int }`, those fields and whatever `r` stands for). Two record
types are the same when they have the same fields with the same types and the same rest; the
order fields are written in does not matter.

<a id="types.record"></a>
**[types.record]** A record `{ f₁ = e₁, …, fₙ = eₙ }` has the closed type
`{ f₁ : t₁, …, fₙ : tₙ }` of its fields' types; `{}` has type `{}`.

<a id="types.record.access"></a>
**[types.record.access]** `e.f` has type `t` where `e` has type `{ r | f : t }` for some `r`:
`e` may have other fields. `.f` has type `{ r | f : t } -> t`.

<a id="types.record.update"></a>
**[types.record.update]** `{ r | f₁ = e₁, … }` requires `r` to have every field it names, each
of the type the new value has (an update never changes a field's type), and has `r`'s type.

<a id="types.record.pattern"></a>
**[types.record.pattern]** The pattern `{ a, b }` matches a record with at least the fields `a`
and `b`, and binds each to its field's type.

<a id="types.record.annotation"></a>
**[types.record.annotation]** In an annotation, `{ x : t }` is closed and `{ r | x : t }` is
extensible, `r` a type variable like any other (rigid in the annotated body). An alias whose
body is extensible may fill the extension with a record (the fields together, the written ones
first); filling it with anything else is a type error (elm 0.19.1 crashes there).

<a id="types.record.alias"></a>
**[types.record.alias]** An alias's name stands for its body, with its parameters replaced by
the arguments. An alias of a closed record also names a constructor: for
`type alias P a = { x : a, y : Int }`, `P : a -> Int -> P a`, its arguments the fields in the
order the alias declares them, its parameters fresh at every use (classed by name, as in
types.ctor).

## Imports

<a id="types.import"></a>
**[types.import]** Another module's value, constructor or alias has the type its module gives
it, instantiated afresh at every use exactly as a value of this module would be: a
polymorphic value may be used at several types, a constructor's parameters are fresh at every
use, an alias stands for its body.

## Ports and effect managers

<a id="types.port"></a>
**[types.port]** A port has the type its annotation gives, generalized over its variables, and
every use instantiates it afresh.

<a id="types.effects"></a>
**[types.effects]** An effect module whose command type is `MyCmd` gets
`command : MyCmd msg -> Cmd msg` (and for a subscription type `MySub`,
`subscription : MySub msg -> Sub msg`). Its manager functions must have these types, with one
state type `s` and one self-message type `self` throughout (`Constrain/Module.hs`
`constrainEffects`):

| Function | Type |
|---|---|
| `init` | `Task Never s` |
| `onEffects` | `Router msg self -> List (MyCmd msg) -> List (MySub msg) -> s -> Task Never s` (the lists the module declares) |
| `onSelfMsg` | `Router msg self -> self -> s -> Task Never s` |
| `cmdMap` | `(a -> b) -> MyCmd a -> MyCmd b` |
| `subMap` | `(a -> b) -> MySub a -> MySub b` |

## Constrained type variables

<a id="types.class"></a>
**[types.class]** A type variable named `number…`, `comparable…`, `appendable…` or
`compappend…` stands only for the types its class admits:

| Class | Admits |
|---|---|
| `number` | `Int`, `Float` |
| `comparable` | `Int`, `Float`, `Char`, `String`, `List c` and tuples of `c`, for `c` comparable |
| `appendable` | `String`, `List a` for any `a` |
| `compappend` | `String`, `List c` for `c` comparable |

Two classes meet in the more specific one where one exists (`number` with `comparable` is
`number`; `comparable` with `appendable` is `compappend`); otherwise the types are incompatible
(`Type/Unify.hs` `unifyFlexSuper`, `unifyFlexSuperStructure`).
