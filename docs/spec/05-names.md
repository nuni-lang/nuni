# 5. Names

Canonicalization resolves every name of a module against its own declarations and its imports. Each
rule here is a Names-phase rule: breaking it rejects the module in the Names phase. Expressions and
patterns follow in a later section.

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
importer never uses. It means the nearest of them, whatever the order of the imports: the module's own declarations, then what an
`exposing` list names, then what an `exposing (..)` brings, and then what the default imports bring (imports.default). Only
several items of the nearest kind are ambiguous. A module that is imported as
`X` by a written import takes the name from the default imports: after `import Text as String`, `String.length` is that of `Text` or an error,
and `import String` beside it brings the library's back.

<a id="names.list"></a>
**[names.list]** The type `List` is built in: every module has it unqualified, and no module
defines or exposes it, so `List.List` and `import List exposing (List)` are errors.

<a id="names.operator"></a>
**[names.operator]** An operator in an expression must be exposed by exactly one imported module
(`Basics` brings most through the default imports). A module's own `infix` declarations are not
in scope in that module, so nuni/core's `List` writes `::` only in patterns.

## Declarations

<a id="names.decl.clash"></a>
**[names.decl.clash]** A module defines each value (definitions), each type (unions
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

## Exports

<a id="names.export"></a>
**[names.export]** A module's `exposing` list names its own values, types and operators,
each once. `Type(..)` must name a union (exposing its constructors); an alias is exposed without
`(..)`.

## Expressions and patterns

<a id="names.var"></a>
**[names.var]** A lower-case name in an expression is a local, else a value of the module, else an
imported value; a qualified name is an imported value; a capitalized name is a constructor (a
union's, or a record alias's), looked up the same way. A name that means nothing, or several
imported items, is an error. `Nuni.Kernel.M.x` is a kernel value in kernel packages.

<a id="names.shadowing"></a>
**[names.shadowing]** A name bound by a parameter, a lambda, a `case` branch or a `let` may not
be bound already as a local or as a value of the module; imported names may be shadowed. Each
group of patterns (a definition's or a lambda's parameters, a branch's pattern, the names one
`let` binds) binds a name once.

<a id="names.pattern"></a>
**[names.pattern]** A constructor pattern names a union's constructor, with exactly its
arguments; a record alias's constructor is not a pattern. A tuple pattern has two or three
parts. A record pattern names each field once. `{ x }` is `{ x = x }`, and binds `x`.

<a id="names.pattern.choice"></a>
**[names.pattern.choice]** Each pattern of `p₁ | … | pₙ` binds the same names, those of `as` too. A name that all of them bind is one
name. For names.shadowing, `p₁ | … | pₙ` binds each once.

<a id="names.condition"></a>
**[names.condition]** The names of a branch's pattern are in scope in its conditions and its body. Those that a condition `p <- e` binds
are in scope in the conditions after it and in the body, and not in `e`. They follow names.shadowing.

<a id="names.record"></a>
**[names.record]** A record expression or update gives each field once, and a tuple expression
has two or three parts. A field without a value, as in `{ name, age = 3 }`, has the value of the
variable of its name.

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

## Classes and instances

<a id="names.class"></a>
**[names.class]** A class declares one type variable. Its context, its superclasses, constrains
only that variable (`class Eq a => Ord a`). No class is its own superclass, directly or through
other classes (`class C a => C a`; `C` and `D` each the other's): a cycle is an error at its
first class (`SUPERCLASS_CYCLE`). Each method is an annotation whose type mentions the
variable and whose context constrains only the method's other variables (`CLASS_VARIABLE`); a
method with a default definition is checked as a definition with that annotation. Classes are
a namespace of their own: a class name means nothing as a type and a type name nothing as a
class, but no module declares a type and a class of one name (names.decl.clash).

<a id="names.context"></a>
**[names.context]** Each constraint of a context names a class, looked up as a type is
(names.type) but among classes (`UNKNOWN_CLASS`), applied to a type variable, maybe in
parentheses: `Eq Int =>` and `Eq (List a) =>` are errors (`CONTEXT_VARIABLE`). In an annotation
the variable occurs in the annotation's type; in a class's context it is the class's variable;
in an instance's, one of its head's variables.

<a id="names.deriving"></a>
**[names.deriving]** A deriving clause names classes, each looked up as a context's
(names.context).

<a id="names.instance.duplicate"></a>
**[names.instance.duplicate]** A program has at most one instance per class and type
constructor, whatever the head's variables (`DUPLICATE_INSTANCE`, at the second's head). By
names.instance.orphan two could only live in the class's module and the type's home, and one of
the two imports the other (an instance names its class and its type, and imports never form a
cycle), so the importing module reports it.

<a id="names.instance.global"></a>
**[names.instance.global]** Instances are global: no import or `exposing` list names one. A
module sees the instances of every module it depends on, directly or through others; by
names.instance.orphan, the one instance of a class for a type, if there is one, is among them
whenever the module can meet both the class and the type.

<a id="names.instance.head"></a>
**[names.instance.head]** An instance's head is its class, looked up as a context's
(names.context), applied to a type constructor (a union, a primitive type or `List`) applied to
distinct type variables, maybe fewer than its parameters (`Functor (Result e)`). It is never for
an alias, a record, a tuple, `()`, a function or a type variable, nor for a constructor applied
to anything but distinct variables (`INSTANCE_HEAD`); more arguments than parameters is
`TYPE_ARITY`. Its context constrains only the head's variables (names.context).

<a id="names.instance.methods"></a>
**[names.instance.methods]** An instance's definitions are its class's methods, each named as
the class names it, whether or not the module has the method in scope, and each defined at
most once (`NOT_A_METHOD`, `DUPLICATE_METHOD`). A method it leaves out takes the class's
default; leaving out one without a default is an error at the head (`MISSING_METHOD`). A
definition has no annotation (grammar.decl.instance): its type is its method's at the head.

<a id="names.instance.orphan"></a>
**[names.instance.orphan]** An instance lives in its class's module or in its type's home
(`ORPHAN_INSTANCE`): the module declaring the type, and the core library's module `List` for
`List`.

<a id="names.method"></a>
**[names.method]** A method is a value of its class's module: its name resolves as any value's
(names.var), and a method named like another value of its module is a clash
(names.decl.clash). `Class(..)` in an `exposing` list exposes the class and its methods;
`Class` exposes the class alone, for contexts, instance heads and deriving clauses. A method is
never exposed or imported alone: an `exposing` entry naming one is an error, in a header or an
import (`METHOD_BY_NAME`), and `import M exposing (C(..))` of a class `M` exposes without its
methods is one too (`IMPORT_CLOSED_CLASS`).

## Do

<a id="names.do"></a>
**[names.do]** The names a line of a `do` binds, by the pattern before `<-` or by its `let`, are
in scope in the lines after it and follow the rules of a lambda's parameters and of a `let`. A
`do` whose first line is `p <- e` is `andThen (\p -> rest) e`, where `rest` is the lines after it
and `andThen` is the method of `Basics`' class `Chain`, whatever that name means in the module; a
first line `e` is `() <- e`; a first line `let defs` is `let defs in rest`. `<-` anywhere else is
no operator.
