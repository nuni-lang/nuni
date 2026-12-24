# 8. Evaluation (informative)

elmx has no backend yet, so this chapter states no rules: it describes how elm 0.19.1's
compiled JavaScript evaluates a program that passed every check of chapters 1 to 7, so that
the checks' guarantees are clear. A future backend will be specified here.

## Order

Evaluation is strict. A function's arguments are evaluated before the call, left to right; a
`let`'s definitions before its body, in dependency order (names.cycle forbids a value that
needs itself directly); a module's top-level values once, when the program starts, in
dependency order across modules. `if` evaluates one branch, `&&` and `||` their right operand
only when needed, and `case` tests its branches top to bottom and evaluates the first that
matches. A self-call in tail position runs as a loop, so it does not grow the stack; other
recursion does.

## What the checks rule out

A well-typed program never applies a non-function, never reads a missing record field and
never meets a value of an unexpected shape. Exhaustiveness (chapter 7) means every `case`, and
every pattern in a parameter or a destructuring, matches the value it is given. `main` is a
value the runtime knows how to start (main.type), and its flags can be decoded from JSON
(main.flags).

## What they do not

Some operations can still fail or surprise at run time:

- `Debug.todo` stops the program, and so does `modBy 0`.
- `==` on two functions stops the program; it is accepted by the types.
- `Int` is a JavaScript number: arithmetic past 2^53 loses precision rather than wrapping,
  bitwise operations work on 32 bits, `x // 0` is `0` and `remainderBy 0 x` is `NaN`.
- Recursion that is not a tail self-call can exhaust the stack.

These are properties of elm 0.19.1's runtime, recorded here so that a elmx backend decides
each one deliberately.
