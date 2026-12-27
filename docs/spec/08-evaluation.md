# 8. Evaluation

What a program that passed every check of chapters 1 to 7 does. The rules here are tested by the programs in `tests/run` and
`tests/host`, which are run in every way there is.

## Order

What can tell when something is evaluated is what it does besides its result: `Debug.log`, a stop of the program, and the functions of
the library that read or change something at once, such as `Random.int` or `Instant.now`. A compiler MAY evaluate in another order,
or not at all, whatever does none of these.

<a id="eval.strict"></a>
**[eval.strict]** Evaluation is strict: what is written is evaluated, also if nothing uses its result. In `f e₁ … eₙ` that is `f`, then
each argument from left to right, then the call. An operator is a call of its function with its two operands, so
`x |> f` evaluates `x` first and `f <| x` evaluates `f` first. The parts of a list, a tuple and a record are evaluated in the order they are
written; `{ r | f = e }` evaluates `r` before its fields.

<a id="eval.branches"></a>
**[eval.branches]** `if` evaluates its conditions in order up to the first that is `True`, and then only that one's branch. `&&` and `||` evaluate the right
operand only if the left one does not decide. `case` evaluates its value, once, and the branch of the first pattern that matches.

<a id="eval.once"></a>
**[eval.once]** A definition in a `let` without parameters is evaluated once, where the `let` stands, also if nothing uses it. The definitions
come before the body, in the order they are written, but for one that needs a later one: that comes first. A function is evaluated at each
call and never before it has all its arguments: `f e₁` of a function with two parameters evaluates `f` and `e₁`, and nothing of the body.

<a id="eval.top"></a>
**[eval.top]** A definition of a module without parameters is evaluated before `main` runs, once for each type it is used at, after those that it
needs. One that `main` does not need, directly or through others, is not evaluated. Beyond that the order is not specified.

<a id="eval.tail"></a>
**[eval.tail]** A call of a function by itself as the last thing it does takes no space, however often it is done. Other recursion does, and
the program stops when the space is used up.

## Numbers

<a id="eval.int"></a>
**[eval.int]** An `Int` has 64 bits, with a sign. `+`, `-`, `*`, `^` and `negate` give the lowest 64 bits of the result, so they wrap. `x // 0`,
`modBy 0 x` and `remainderBy 0 x` stop the program; `//` drops the fraction, `modBy` has the sign of the divisor and `remainderBy` that of
the number divided. The smallest `Int` divided by −1 is itself.

<a id="eval.float"></a>
**[eval.float]** A `Float` is a binary64 of IEEE 754, and `+`, `-`, `*`, `/` and `sqrt` give the nearest one to the exact result, ties to
even. None of them stops the program: `1 / 0` is an infinity and `0 / 0` is not a number (NaN).

<a id="eval.float.order"></a>
**[eval.float.order]** `==`, `<`, `compare` and all that uses them have one order of the `Float`s, unlike IEEE 754: that of the numbers, with the
infinities at its ends, in which `0` and `-0` are equal; and after all of them NaN, which is equal to itself. A `Dict` and a `Set` find a key by this equality.

## What the checks rule out

A well-typed program never applies a non-function, never reads a missing record field and
never meets a value of an unexpected shape. Exhaustiveness (chapter 7) means every `case`, and
every pattern in a parameter or a destructuring, matches the value it is given. `main` is a
value the runtime knows how to start (main.type).

## What they do not

Some operations can still fail or surprise at run time:

- `Debug.todo` stops the program, and so does dividing an `Int` by zero, also where nothing uses the result.
- Recursion that is not a tail self-call can exhaust the stack, which stops the program.
- A `Dict` and a `Set` have their keys in no particular order.
