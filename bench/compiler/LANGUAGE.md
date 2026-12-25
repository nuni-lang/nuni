# Sprig

A program is a sequence of unary function declarations. Functions are values.
A function can call itself or any earlier function. A program with no functions is valid.
Arguments and local bindings shadow outer names. A let binding is visible only in its body.

```
program  = { "fun" name "(" name ")" "=" expr ";" }
expr     = "let" name "=" expr "in" expr
         | "if" expr "then" expr "else" expr
         | cons
cons     = compare [ "::" cons ]
compare  = sum { "<" sum }
sum      = product { ("+" | "-" | "++") product }
product  = call { "*" call }
call     = atom { "(" expr ")" }
atom     = name | digits | string | "true" | "false"
         | "(" expr ")" | "[" [ expr { "," expr } ] "]"
```

Names match [A-Za-z_][A-Za-z_0-9]* except the eight keywords fun let in if then else true false.
Whitespace is space, tab, CR and LF. A # comment runs to the next LF or EOF.
Strings use double quotes and contain any Unicode scalars except double quote, backslash, LF and CR.
Backslash escapes are unsupported. Literals are unsigned decimal up to 2147483647 inclusive,
leading zeros allowed. Arithmetic uses wrapping signed 64-bit integers. ++ concatenates strings,
:: prepends to a homogeneous list. Only integers support arithmetic and <. Tests require Bool.

## Passes and first error

Lex the whole input, parse the whole token stream, resolve all names, infer types, fold constants,
then emit. Each pass reports its first error. Left to right throughout, including call target
before argument. Positions are 1-based Unicode scalar line and column. Only LF starts a new line.
EOF is one past the final character. The format is `line:column: message`.

- Lex errors are `unexpected character`, `integer too large` (first digit), `unterminated string`
  (opening quote, also for CR/LF), `unsupported escape` (backslash).
- Parse errors are `expected TOKEN` with literal token spelling, or `expected name`, `expected expression`.
  Examples include `expected fun`, `expected )`, `expected in`. Use the unexpected token's position.
- Resolve to a tree with global names and local indices. Depth 0 is the innermost local,
  initially the argument. Reject `duplicate function NAME` at the second declaration's name
  before visiting that body and `unknown name NAME` at a reference.
- Infer by unification, with substitution and occurs check. Each declaration starts with fresh
  argument and result variables and a monomorphic self of that arrow type. Generalize on completion.
  Local let generalizes variables free in the inferred value but not free in the enclosing environment
  after substitution. Here the latter are exactly those reachable from the monomorphic self type.
  Instantiate a scheme with fresh variables at every use. No value restriction.
  On mismatch report `type mismatch`, on occurs failure `infinite type`.
  Infer both operands before checking an operator, unify left then right at the operator.
  For :: unify the right type with List of the left at the operator. For calls unify the callee with
  argument -> fresh at the opening parenthesis. Unify arrow domains before ranges.
  For lists unify each element with a common fresh type at that element's root position
  (operators at operator, calls at opening parenthesis, lists at [, if/let at keyword, grouping
  has no node). Check the condition at if before inferring the branches, then unify branches
  at else. Unify the body with the declared result at the function name.
- Fold the resolved tree bottom up, including both branches, before replacing a literal Bool
  conditional by its selected arm. Fold integer + - * < and string ++ on literals only.
  Preserve all other nodes. No propagation or other simplifications.

## Bytecode

One instruction per line, no indentation, final LF on every line. No extra separator.
A function starts with `fn NAME` and ends with `end`. Expressions leave one value.
Emit postorder from left to right except as listed below.

- `int N`, `str "literal"` (raw, quotes included), `true`, `false`, `global NAME`, `load DEPTH`.
- `add`, `sub`, `mul`, `lt`, `cat`, `cons`, `call`, `list COUNT` after their operands.
- A let emits the bound expression, `bind` (pop into the local stack), the body and `unbind`.
- A conditional emits the test, `if`, then arm, `else`, else arm, `fi`.

## Generated workload

Start with the exact three lines below. Append the seven lines of the block for each i in 1..4000
inclusive. Replace I with decimal i, A with i % 97, B with i % 19, P with i-1.
All lines end with LF, including the last.

```
fun id(x) = x;
fun choose(x) = if true then x else x;
fun prev0(n) = ["start"];
fun pairI(x) = [x, choose(x)];
fun prevI(n) =
  let copy = id in
  let label = copy("row" ++ "I") in
  let base = copy(A + 2 * B) in
  let values = base :: pairI(n) in
  if n < 1 then label :: prevP(0) else prevI(n - 1);
```

The default main prints decimal checksum, a single space, decimal length and LF. Count Unicode
scalars and fold h = (31*h + scalar) % 1000000007 from 0 over bytecode including final LF.
An unexpected compilation error prints the diagnostic alone instead. For cross-checks, Rust and
Go support --source (raw generated input), --emit (full generated bytecode), and --stdin
(compile all stdin and print bytecode or diagnostic plus LF). A valid empty input emits zero bytes.
