# 8. Evaluation (informative)

This chapter states no rules: it describes how a program that passed every check of chapters 1 to 7 runs.

## Order

Evaluation is strict. A function's arguments are evaluated before the call, left to right; a
`let`'s definitions before its body, in the order they are written unless one needs another (names.cycle forbids a value that
needs itself directly); a module's top-level values once, when the program starts, in
dependency order across modules. `if` evaluates one branch, `&&` and `||` their right operand
only when needed, and `case` tests its branches top to bottom and evaluates the first that
matches. A self-call in tail position runs as a loop, so it does not grow the stack; other recursion does.

## What the checks rule out

A well-typed program never applies a non-function, never reads a missing record field and
never meets a value of an unexpected shape. Exhaustiveness (chapter 7) means every `case`, and
every pattern in a parameter or a destructuring, matches the value it is given. `main` is a
value the runtime knows how to start (main.type).

## What they do not

Some operations can still fail or surprise at run time:

- `Debug.todo` stops the program, and so does `==` on two functions, which the types accept.
- `Int` has 64 bits: arithmetic past them wraps, and `Bitwise` works on all of them. `x // 0`, `modBy 0 x` and
  `remainderBy 0 x` are `0`.
- Recursion that is not a tail self-call can exhaust the stack, which stops the program.
- A `Dict` and a `Set` have their keys in no particular order.
