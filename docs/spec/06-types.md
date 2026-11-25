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
