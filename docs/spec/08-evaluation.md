# 8. Evaluation

What a program that passed every check of chapters 1 to 7 does. The rules here are tested by the programs in `tests/run` and
`tests/host`, which are run in every way there is.

## Order

What can tell when something is evaluated is what it does besides its result: `Debug.log`, a stop of the program, and the functions of
the library that read or change something at once, such as `Random.int` or `Instant.now`. A compiler MAY evaluate in another order,
or not at all, whatever does none of these. Never ending and using up the memory or the stack are not among them: what would do so and has
a result that nothing needs MAY be left out, and a program must not rely on either. A compiler never adds them.

<a id="eval.strict"></a>
**[eval.strict]** Evaluation is strict: what is written is evaluated, also if nothing uses its result. In `f e₁ … eₙ` that is `f`, then
each argument from left to right, then the call. An operator is a call of its function with its two operands, so
`x |> f` evaluates `x` first and `f <| x` evaluates `f` first. The parts of a list, a tuple and a record are evaluated in the order they are
written; `{ r | f = e }` evaluates `r` before its fields.

<a id="eval.branches"></a>
**[eval.branches]** `if` evaluates its conditions in order up to the first that is `True`, and then only that one's branch. `&&` and `||` evaluate the right
operand only if the left one does not decide, written between their operands or as `(&&) a b`; given to a function or a name, they are functions
as others, whose arguments are evaluated. `case` evaluates its value, once, and the branch of the first pattern that matches.

<a id="eval.conditions"></a>
**[eval.conditions]** If a branch has conditions, they are evaluated in order once its pattern matches, up to the first that does not hold: an expression holds if it is `True`,
and `p <- e` if `p` matches the value of `e`. If all hold, the branch is evaluated, and otherwise `case` goes on with the next one. A branch `p₁ | … | pₙ` is as
`n` branches in this order with the same conditions and body, and the same is so for a `|` within a pattern: with several, the one further left changes slowest.
So the conditions may be evaluated more than once, for each way in which the pattern matches.

<a id="eval.once"></a>
**[eval.once]** A definition in a `let` without parameters is evaluated once, where the `let` stands, also if nothing uses it. The definitions
come before the body, in the order they are written, but what one needs that is written later comes right before it, also in the order written.
What the definition's functions need counts as well. A function is evaluated at each
call and never before it has all its arguments: `f e₁` of a function with two parameters evaluates `f` and `e₁`, and nothing of the body.

<a id="eval.top"></a>
**[eval.top]** A definition of a module without parameters is evaluated before `main` runs, once for each type it is used at, after those that it
needs. A definition needs those it names, wherever it does, also in a branch that is not taken or a function that is not called, and those these
need. One that `main` does not need is not evaluated. Beyond that the order is not specified.

<a id="eval.tail"></a>
**[eval.tail]** A call of a function by itself as the last thing it does takes no space, however often it is done. Other recursion may, and
the program stops when the space is used up.

## Numbers

<a id="eval.int"></a>
**[eval.int]** An `Int` has 64 bits, with a sign. `+`, `-`, `*`, `^` and `negate` give the lowest 64 bits of the result, so they wrap. `x // 0`,
`modBy 0 x` and `remainderBy 0 x` stop the program; `//` drops the fraction, `modBy` has the sign of the divisor and `remainderBy` that of
the number divided. The smallest `Int` divided by −1 is itself. A negative power is the exact result without its fraction: `1 ^ n` is 1, `-1 ^ n` is 1 or −1,
and of any other number, 0 included, it is 0. `Bitwise` shifts by the lowest 6 bits of the count.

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
