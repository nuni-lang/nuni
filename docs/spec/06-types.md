# 6. Types

Type inference assigns every definition and expression of a module a type, or rejects the module in
the Types phase. Inference is Hindley–Milner with let-polymorphism: a definition's type is
generalized over the variables nothing outside it fixes. A type error rejects the module; the rules
below say which types each form requires and gives.

## Expressions

<a id="types.literal"></a>
**[types.literal]** An integer literal has a type `a` with `Num a` (types.class), a float literal `Float`, a string literal `String`, a character literal `Char`, and
`()` has type `()`.

<a id="types.var"></a>
**[types.var]** A variable has the type of what it names. A top-level or `let` definition's
type is generalized (types.def, types.let), and every use instantiates its variables afresh, so
one definition may be used at several types; a variable a pattern binds (a function's or a
lambda's parameter, a `case` branch's) has one type throughout its scope.

<a id="types.lambda"></a>
**[types.lambda]** `\p₁ … pₙ -> e` has type `t₁ -> … -> tₙ -> t`, where each pattern `pᵢ` has
type `tᵢ` and `e` has type `t`. A definition `f p₁ … pₙ = e` is the lambda's type the same way.

<a id="types.call"></a>
**[types.call]** In `f e₁ … eₙ`, `f` must have a function type taking at least `n` arguments,
and each argument `eᵢ` the type of the corresponding parameter; the call has the type of what
is left, a function type itself when `f` takes more arguments. Calling a value that is not a
function is a type error. The parameter's type is a fresh variable `tᵢ`, the argument checked
against it (so a failing argument poisons that variable, shared with whatever else met it).
The arguments are taken one at a time: `f` against `tᵢ -> rᵢ`, then `eᵢ` against `tᵢ`.

<a id="types.operator"></a>
**[types.operator]** `a op b` calls the operator's function with `a` and `b` (types.call), the
operators grouped by their precedence and associativity (names.operator): `1 + 2 * 3` is
`(+) 1 ((*) 2 3)`. `(op)` is the function itself.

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
**[types.negate]** `-e` has the type of `e`, which must have an instance of `Num`.

<a id="types.ctor"></a>
**[types.ctor]** A union constructor `C : t₁ -> … -> tₙ -> T a₁ … aₘ` used as a value has that
type with each parameter `aᵢ` replaced by a fresh variable, separately at every use.

<a id="types.kernel"></a>
**[types.kernel]** A kernel value `Nuni.Kernel.M.v` (in a kernel package) is unconstrained: every
use has a fresh type, so one value may be used at several types.

## Patterns

A pattern has a type, and the values it matches have that type; the variables it binds get
the types of the parts they stand for. A sub-pattern is checked against the type its position
gives it.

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

<a id="types.pattern.choice"></a>
**[types.pattern.choice]** All patterns of `p₁ | … | pₙ` have one type, which is that of the whole, and a name has the same type in each.

<a id="types.pattern.beginning"></a>
**[types.pattern.beginning]** `"a" ++ rest` has type `String`, and so has `rest`.

<a id="types.condition"></a>
**[types.condition]** A condition `e` of a branch has type `Bool`. In `p <- e`, `p` has the type of `e`, which is not made general.

<a id="types.pattern.ctor"></a>
**[types.pattern.ctor]** `C p₁ … pₙ`, for `C : t₁ -> … -> tₙ -> T a₁ … aₘ`, has type
`T a₁ … aₘ` with each parameter replaced by a fresh variable (classed by its name, as in
types.ctor), and each `pᵢ` has the corresponding `tᵢ`.

## Definitions

<a id="types.def"></a>
**[types.def]** A module's top-level definitions are checked in groups of mutually dependent
definitions, in dependency order, exactly as a `let`'s (types.let, types.let.annotation): an
unannotated group's members have one type each throughout the group and are generalized after
it, so a later definition may use them at several types; an annotated definition has its
annotation's type.

<a id="types.infinite"></a>
**[types.infinite]** A type never contains itself: a unification that would make a variable
stand for a type containing it (`f x = x x`) is a type error.

<a id="types.error"></a>
**[types.error]** Once a part of a definition fails to check, it has an error type that agrees
with every other type, so it adds no further error of its own; a later mismatch between other
parts is still an error (`[ [ 1, "a" ], "b" ]` has two).

## Let

<a id="types.let"></a>
**[types.let]** A `let`'s definitions are checked in groups of mutually dependent definitions,
in dependency order. An annotated definition has the type its annotation says from the start, so needing one makes nobody wait: definitions
that need each other only through an annotated one are not of one group. The unannotated definitions of a group are checked together, each with one
type throughout their bodies, and then each is generalized over the type variables nothing outside it fixes, so later uses may instantiate
them differently (`let id a = a in ( id 1, id "s" )`). A variable fixed from outside, such as
the type of an enclosing function's parameter, is not generalized. The `let` has the type of
its body.

<a id="types.let.once"></a>
**[types.let.once]** A definition without parameters is evaluated once (eval.once), so what its type may be later cannot make
several of it. It is generalized only if evaluating it calls nothing, and never over a variable a predicate is on. Calling nothing are a
literal, a name, a lambda and an accessor, and a list, a tuple, a record or a constructor's call made of such. Of any other the
variables are the enclosing definition's, and what it is used as fixes them: in `let c = Cell.new [] in …` every use of `c` has
one type. If such a definition has an annotation with a type variable of its own, that is a type error.

<a id="types.let.destructure"></a>
**[types.let.destructure]** A destructuring `p = e` checks `e` against the pattern's type, and
generalizes each variable `p` binds on its own:
`let ( f, _ ) = ( \a -> a, 0 ) in ( f 1, f "a" )` is accepted.

<a id="types.let.annotation"></a>
**[types.let.annotation]** An annotated `let` definition has its annotation's type, generalized over
the annotation's variables, from the start (so whatever needs it may use it at
several types), and its body is checked with those variables rigid, after the unannotated definitions it
needs are generalized (so it may use them at several types too). Its own body uses it at that
rigid type, not an instance: `f : a -> Int` may not call `f [ x ]`, though it may call another
definition that does (its rigid variables are not generic while its body is solved). The
same holds for top-level definitions. A variable name an enclosing annotation already uses is that
annotation's variable (rigid in the enclosing body), not a new one, and is not generalized. An
annotation whose variable would stand for a type from outside the definition is a type error.

## Do

<a id="types.do"></a>
**[types.do]** A `do` has the type of what it is written for (names.do): each line's step and the
last line are of one type `m`, with an instance of `Chain`, applied to what each finds; the pattern
before `<-` is for what its step finds, and a line that is a step alone finds `()`. The lines are
checked from the first to the last, so a problem is reported at the line that differs from those
above it.

## Records

A record type lists fields with their types, and is either closed (`{ x : Int }`, exactly those
fields) or extensible (`{ r | x : Int }`, those fields and whatever `r` stands for). Two record
types are the same when they have the same fields with the same types and the same rest; the
order fields are written in does not matter.

<a id="types.record"></a>
**[types.record]** A record `{ f₁ = e₁, …, fₙ = eₙ }` has the closed type
`{ f₁ : t₁, …, fₙ : tₙ }` of its fields' types; `{}` has type `{}`.

<a id="types.record.unify"></a>
**[types.record.unify]** Two record types agree when their shared fields agree, compared in
field-name order and each compared even after one fails, and the fields only one side has fit
the other side's extension: a closed record has no room for them, so `{ a : Int }` and
`{ b : Int }` do not agree, while `{ r | a : Int }` and `{ a : Int, b : Int }` do, `r` being
`{ b : Int }`.

<a id="types.record.access"></a>
**[types.record.access]** `e.f` has type `t` where `e` has type `{ r | f : t }` for some `r`:
`e` may have other fields. `.f` has type `{ r | f : t } -> t`.

<a id="types.record.update"></a>
**[types.record.update]** `{ r | f₁ = e₁, … }` requires `r` to have every field it names, each
of the type the new value has (an update never changes a field's type), and has `r`'s type.

<a id="types.record.pattern"></a>
**[types.record.pattern]** The pattern `{ a, b }` matches a record with at least the fields `a`
and `b`, and binds each to its field's type. In `{ a = p }`, `p` has the type of the field `a`.

<a id="types.record.annotation"></a>
**[types.record.annotation]** In an annotation, `{ x : t }` is closed and `{ r | x : t }` is
extensible, `r` a type variable like any other (rigid in the annotated body). An alias whose
body is extensible may fill the extension with a record (the fields together, the written ones
first); filling it with anything else is a type error.

<a id="types.record.alias"></a>
**[types.record.alias]** An alias's name stands for its body, with its parameters replaced by
the arguments. An alias of a closed record also names a constructor: for
`type alias P a = { x : a, y : Int }`, `P : a -> Int -> P a`, its arguments the fields in the
order the alias declares them, its parameters fresh at every use.

## Imports

<a id="types.import"></a>
**[types.import]** Another module's value, constructor or alias has the type its module gives
it, instantiated afresh at every use exactly as a value of this module would be: a
polymorphic value may be used at several types, a constructor's parameters are fresh at every
use, an alias stands for its body.

## Classes

<a id="types.class"></a>
**[types.class]** `class C a where` gives each of its methods the type its annotation says, with
`C a` in its context; every use of a method, or of a definition with a context, needs the
context's constraints at the types it is used at. A constraint on a type constructor holds if
the class has an instance for it and the constraints of the instance's context hold; one on a
variable, if the annotation's context gives it, directly or as a superclass. Otherwise it is an
error. No type variable has a constraint by its name.

<a id="types.predicate"></a>
**[types.predicate]** A use of a definition, a `let`-bound local or a method whose scheme has a
context needs each of its predicates at the use's instantiation: `label : Describe a => a ->
String` used at `Color` needs `Describe Color`. A method's scheme is its annotation's with its
class on the class's variable first in its context (`describe : Describe a => a -> String`).

<a id="types.context"></a>
**[types.context]** A definition without an annotation gets the predicates left on the variables
it is generalized over as its context (`twice2 x = twice x` is `Describe a => a -> String`). A
predicate on a variable an enclosing definition fixes passes to that definition.

<a id="types.context.annotation"></a>
**[types.context.annotation]** An annotation states its full context: a predicate needed on one
of its variables must follow from the context it writes, a class written there or one of its
superclasses, directly or not (`Fancy a` gives `Describe a` when `class Describe a => Fancy a`);
anything else is a type error where it is needed. An annotated definition's context is its
annotation's.

<a id="types.restriction"></a>
**[types.restriction]** A definition in a `let` that has no parameters, by a pattern (`( a, b ) = …`) too, generalizes no variable a
predicate is on: such a predicate passes to the enclosing definition, which fixes it. Every other
definition is generalized over them, and so is one of the module without parameters (`d = describe` is `Describe a =>
a -> String`), which is evaluated once for each type it is used at.

<a id="types.ambiguity"></a>
**[types.ambiguity]** A predicate on a variable nothing fixes, one none of its group's types has,
is a type error asking for an annotation (`describe []` needs `Describe a` for no `a`). There is
one exception, defaulting: the variable becomes `Int` if one of its predicates is `Num` and `Int`
has an instance of every class on it (`describe 7` with `instance Describe Int` is `describe` at
`Int`), and `()` if every predicate is of `Eq`, `Ord` or `Encode` (`[] == []`).

<a id="types.method"></a>
**[types.method]** A default method's definition is checked against its method's scheme, its
class on the class's variable given. An instance's definition of a method is checked against the
method's scheme at the instance's head, its context given (the head's variables rigid, as an
annotation's): the class's variable replaced by the head, a partial application for a class
over type constructors (`cmap : (a -> b) -> Result e a -> Result e b` in `instance Container
(Result e)`).

<a id="types.instance"></a>
**[types.instance]** A predicate on a type constructor applied to types, `C (T t₁ … tₙ)`, holds
when the program has an instance `C (T a₁ … aₙ)`, and then needs the instance's context with
each `aᵢ` replaced by `tᵢ` (`Describe (List Color)` through `instance Describe a => Describe
(List a)` needs `Describe Color`). For a class over type constructors n is fewer than `T`'s
parameters: `Container (Result String)` holds through `instance Container (Result e)`.
Instances are global: a module sees those of every module it
depends on, directly or not. A predicate on a type constructor without an instance, on a
function type, or on a record, a tuple or `()` of a class without structural instances
(types.structural) is a type error where it is needed, naming the class and the type. So is a
predicate on a type variable applied to types, `C (f a)`, once nothing can make `f` a type
constructor: no instance covers it and a context constrains type variables only, so only an
annotation that fixes the type satisfies it (`g x = show (map (\y -> y + 1) x)` needs one).

<a id="types.instance.superclass"></a>
**[types.instance.superclass]** An instance `C (T a…)` needs, for each superclass `S` of `C`, an
instance `S (T a…)` whose context follows from its own (types.context.annotation): with `class
Describe a => Fancy a`, `instance Fancy Color` needs `instance Describe Color`. Otherwise it is a
type error at the instance's head.

<a id="types.structural"></a>
**[types.structural]** The core classes `Eq` and `Ord` (`Basics`') and `Encode` and `Decode`
(`Codec`'s) have built-in instances for every record, tuple and `()`: `C` on a tuple needs `C` on
each part, on a record `C` on each field's type, on `()` nothing (`Ord { age : Int, name : String
}` holds). No other class has instances for them, a class of the program included. A custom type
without an instance of `Eq` written or derived has one if its constructors' arguments have.

<a id="types.structural.row"></a>
**[types.structural.row]** On an extensible record, `C { r | x : t }` needs `C t` and `C r`, a
predicate on the row variable `r`: all of the fields `r` stands for (Gaster and Jones, "A
Polymorphic Type System for Extensible Records and Variants", 1996). It is generalized and
written as any predicate on a variable (`same : Eq r => { r | x : Int } -> { r | x : Int } ->
Bool`), and holds where `r` is instantiated when each field it stands for has `C` (a closed row,
`{}`, has every core class).

<a id="types.deriving"></a>
**[types.deriving]** A custom type's deriving clause gives it an instance of each class it
names, which must be one of `Eq`, `Ord`, `Encode` and `Decode` (`BAD_DERIVING` at the class otherwise): `type
Tree a = Leaf | Node (Tree a) a (Tree a) deriving (Ord)` gives `Ord a => Ord (Tree a)`. A
derived instance meets types.instance.superclass as a written one does.

<a id="types.deriving.context"></a>
**[types.deriving.context]** A derived instance's context is inferred: the class on each
constructor field's type, reduced by the instances the module sees (types.instance,
types.structural), leaves predicates on the type's parameters, which are the context. The
module's derived instances are solved together, each context the least that suffices (`type Swap
a b = Done a | More (Swap b a) deriving (Ord)` is `(Ord a, Ord b) => Ord (Swap a b)`). A field the
class does not hold on is an error at the class in the clause (`NO_INSTANCE`: a function field,
a type without the instance), and so is a predicate left on anything but a parameter
(`BAD_DERIVING`: `Ord (f Int)` for `type Wrap f = Wrap (f Int)`); such a type writes the
instance.

<a id="types.termination"></a>
**[types.termination]** A program needs one copy of each definition per type it is used at
(`docs/classes.md`), so a cycle of uses that gives a definition a larger type
each time round, which only an instance can make (types.instance: `size` in `instance Size a =>
Size (List a)` using `size [ xs ]`, at `List (List a)`), is an error where it is built, reported
for what `main` reaches (`GROWING_TYPE`). The check follows types as they flow from `main`
through every use: a method on a variable's type stands for the instances of the types that
reach that variable, so an instance nothing resolves to adds nothing, and `Describe (Dict k v)`
describing `List ( k, v )` is no cycle. A use at the same type, or at a part of its type, never
grows.


<a id="types.var-app"></a>
**[types.var-app]** A type variable applied to arguments, `f t₁ … tₙ`, stands for a type
constructor's application. Against `T u₁ … uₘ` with m ≥ n, `f` stands for the partial
application `T u₁ … uₘ₋ₙ` and each `tᵢ` for `uₘ₋ₙ₊ᵢ`; against a variable's application
`g u₁ … uₘ` likewise; a function, a tuple, a record or `()` is never one, and neither is a type
applied to fewer arguments than n (`double : Container f => f Int -> f Int` used at `Box Int`
has `f` stand for `Box`, at `Result String Int` for `Result String`; at `Int` it is a type
mismatch). Once `f` stands for a type, `f t₁ … tₙ` is that type applied to `t₁ … tₙ`.

<a id="types.kind"></a>
**[types.kind]** A type declaration's parameters get their kinds from their uses in its
constructors' arguments (a union) or its body (an alias), all of the module's type declarations
together; a parameter nothing constrains is `*`, and a primitive type's parameters are `*`. An
imported type's parameters have the kinds its module gave them. A type variable is applied to
types only, so its kind is `*` or `* -> … -> *`; a type's parameter may have such a kind, which
makes the type's own kind higher (`type T f = T (f Int)` takes `f : * -> *`, and `T` has kind
`(* -> *) -> *`).

<a id="types.kind.annotation"></a>
**[types.kind.annotation]** Every type an annotation writes (a value's or a method's annotation,
a constructor's argument, an alias's body) has the kind its place needs: `*` for an annotation's
whole type, a function's parts, a tuple's parts, a record's fields and its extension, and a type
variable's arguments; a type's argument has the kind of that type's parameter. A union or a
primitive type written as another type's argument may be applied to fewer arguments than it
takes (`T Maybe`, `T (Result String)`, a partial application), and then has the kind of the rest
of its parameters, which must all be `*`; anywhere else it has all of them (names.type), and an
alias always has all of them. A variable's kind comes from its uses and from the classes its
context puts on it (types.kind.class); an annotation inside a definition sees the enclosing
annotation's variables at their kinds, and a variable nothing constrains is `*`. A type of
another kind (`f a` and `f` alone, or `Int a`) is a kind mismatch at it. One in a declaration
(a type, a class or an instance) stops the module at Types; an annotation with one has no type,
so nothing else is reported against it.

<a id="types.kind.class"></a>
**[types.kind.class]** A class's variable has the kind its methods' annotations and its
superclasses give it, all of the module's classes together (`class Container f where cmap :
(a -> b) -> f a -> f b` is a class over `* -> *`; methods that give the variable two kinds are a
kind mismatch). A class in a context (an annotation's, a class's or an instance's) is on a
variable of the class's kind.

<a id="types.kind.instance"></a>
**[types.kind.instance]** An instance's head `C (T a₁ … aₖ)` has `C`'s kind: `T`'s parameters
after the first k are `*`, as many as `C`'s kind has arrows (`Container Box` and `Container
(Result e)` for a class over `* -> *`; `Container (Result e a)`, of kind `*`, is a kind
mismatch at the head).
