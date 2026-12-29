# 3. Grammar

The grammar is given over tokens (chapter 1). A top-level item (the header, an import, a
declaration) starts at column 1 of a fresh line, and every other token of it is past column
1 (chapter 2). Operator characters are single tokens (`lex.name.field`, chapter 1); a
punctuation word such as `->`, `..` or `::` is written with its characters touching.

Each section ends with the syntax tree's node kinds for its constructs (`nuni dump cst`). The
exact shape of every kind (its own tokens and children, in order, and which may repeat or be
absent) is declared once, in `nuni_syntax::shape::SHAPES`; every tree the parser builds
matches it, and inside a declaration with a syntax error it matches leniently, as recovery
leaves it.

Infix declarations are only for the library.

## 3.1 Modules

```ebnf
Module   ::= Header? Import* Infix* Decl+
Header   ::= "module" ModName "exposing" Exposing DocComment?
Exposing ::= "(" ( ".." | Item ( "," Item )* ) ")"
Item     ::= lower | "(" Operator ")" | Upper ( "(" ".." ")" )?
Import   ::= "import" ModName ( "as" Upper )? ( "exposing" Exposing )?
```

<a id="grammar.module.header"></a>
**[grammar.module.header]** A module starts with its header: `module`, the module name, and `exposing` with its list. An exposed type may be followed
by `(..)` to expose its constructors, with or without spaces (`Maybe(..)`, `Maybe ( .. )`); an
exposed operator is written in parentheses with no spaces (`(+)`).

<a id="grammar.module.name"></a>
**[grammar.module.name]** A module in a source directory must have a header, and its name must
match its path: `src/A/B.nuni` is `module A.B`. A file checked on its own (outside the source
directories) may omit the header and is then `Main`.

<a id="grammar.module.doc"></a>
**[grammar.module.doc]** The first documentation comment after the header, on a fresh line, is
the module's documentation, even when a documented declaration follows it.

<a id="grammar.module.import"></a>
**[grammar.module.import]** Imports come after the header and before every declaration, each
on its own lines: `import` a module name, an optional `as` alias, and an optional exposing
list. An import after a declaration is a syntax error.

<a id="grammar.module.declarations"></a>
**[grammar.module.declarations]** A module has at least one declaration.

Node kinds: `File`, `ModuleHeader`, `ModuleName`, `Exposing`,
`ExposeAll`, `ExposedName`, `ExposedOperator`, `Import`, `ImportAlias`.

## 3.2 Declarations

```ebnf
Decl       ::= DocComment? ( Value | TypeAlias | Custom | Class | Instance )
Value      ::= ( lower ":" Qualified )? lower PatternTerm* "=" Expr
TypeAlias  ::= "type" "alias" Upper lower* "=" Type
Custom     ::= "type" Upper lower* "=" Variant ( "|" Variant )* Deriving?
Variant    ::= Upper TypeTerm*
Deriving   ::= "deriving" "(" Upper ( "," Upper )* ")"
Class      ::= "class" ( Context "=>" )? Upper lower ( "where" ( Value | lower ":" Qualified )+ )?
Instance   ::= "instance" ( Context "=>" )? Constraint ( "where" Value+ )?
Qualified  ::= ( Context "=>" )? Type
Context    ::= Constraint | "(" Constraint ( "," Constraint )+ ")"
Constraint ::= Upper TypeTerm
Infix      ::= "infix" ( "left" | "right" | "non" ) Digit "(" Operator ")" "=" lower
```

<a id="grammar.decl.doc"></a>
**[grammar.decl.doc]** A documentation comment before a declaration documents it; the
declaration must start on a fresh line after it. A documentation comment followed by anything
other than a declaration is a syntax error.

<a id="grammar.decl.annotation"></a>
**[grammar.decl.annotation]** A type annotation `name : type` must be followed, on a fresh
line, by the definition of the same name; nothing else may come between them, not even a
documentation comment. A different name, or no definition, is a syntax error.

<a id="grammar.decl.type"></a>
**[grammar.decl.type]** `type alias Name a … = type` names a type; `type Name a … = Ctor … |
…` declares a custom type with its constructors.

<a id="grammar.decl.deriving"></a>
**[grammar.decl.deriving]** A `deriving` clause after the last constructor lists the classes the
compiler writes instances of, always in parentheses. It may be on a line of its own.

<a id="grammar.decl.class"></a>
**[grammar.decl.class]** The members of a class are a block after `where` (layout.block): each
method is an annotation, which its default definition may follow. A class without methods leaves
out `where`.

<a id="grammar.decl.instance"></a>
**[grammar.decl.instance]** `instance` declares an instance: an optional context, its head (a
class applied to one type, written like a constraint: `Eq Int`, `Eq (Result e a)`,
`Functor (Result e)`), then `where` and its methods' definitions as a block. A method has no
annotation: its type comes from the class, so an annotation is a syntax error. An instance that
defines no method leaves out `where`, and a `where` that no definition follows is a syntax
error.

<a id="grammar.decl.infix"></a>
**[grammar.decl.infix]** An infix declaration gives an operator its function, associativity
and precedence (a single digit). Infix declarations are allowed only in nuni's own
packages, `nuni/core` and `nuni/test`, after the imports and before the other declarations; elsewhere
`infix …` is read as a value declaration (and fails as one).

Node kinds: `ValueDecl` (with its `Annotation` inside), `TypeAlias`, `CustomType` with
`Variant` children and a `Deriving`, `ClassDecl`, `InstanceDecl`, `InfixDecl`; `Error` and `Missing` mark recovery.

## 3.3 Types

```ebnf
Type     ::= TypeApp ( "->" TypeApp )*
TypeApp  ::= ( Upper | lower ) TypeTerm* | TypeTerm
TypeTerm ::= Upper | lower | "()" | "(" Type ( "," Type )* ")" | "{" Record? "}"
Record   ::= ( lower "|" )? field ":" Type ( "," field ":" Type )*     /* field: lower or any word */
```

<a id="grammar.type.unit"></a>
**[grammar.type.unit]** The unit type is `()`, with nothing between the parentheses; `( )` is a
syntax error in a type.

<a id="grammar.type.application"></a>
**[grammar.type.application]** A type variable followed by type terms is the variable applied to
them (`f a`, `m (List b)`), wherever a named type may take arguments; as an argument a variable
stands alone, so `T f a` applies `T` to `f` and to `a`.

<a id="grammar.type.context"></a>
**[grammar.type.context]** A context is a list of constraints and `=>`, in front of an
annotation's type (`member : Eq a => a -> List a -> Bool`) and of a class's or an instance's
head (3.2). A constraint is a class name applied to one type term (`Eq a`, `Functor (Result e)`).
One constraint stands alone; several are in parentheses, separated by commas
(`(Eq a, Describe b) =>`), and a single constraint in parentheses is a syntax error. A context is
recognized by its `=>`, which is never an operator.

Node kinds: `TVar`, `TCon` (with its arguments), `TArrow` (flat), `TParen`, `TUnit`,
`TTuple`, `TRecord` with `TField` children.

## 3.4 Patterns

```ebnf
Pattern     ::= Choice ( "|" Choice )*
Choice      ::= Beginning ( "::" Beginning )* ( "as" lower )?
Beginning   ::= String "++" ( lower | "_" ) | PatternPart
PatternPart ::= Upper PatternTerm* | PatternTerm
PatternTerm ::= "_" | lower | Upper | "-"? Int | String | Char      /* the "-" touching the number */
              | "(" ")" | "(" Pattern ( "," Pattern )* ")" | "[" ( Pattern ( "," Pattern )* )? "]"
              | "{" ( PatternField ( "," PatternField )* )? "}"
PatternField ::= field "=" Pattern | lower
```

<a id="grammar.pattern.literal"></a>
**[grammar.pattern.literal]** Integer, string and character literals are patterns; a float
literal is a syntax error in a pattern. Unit may be written `()` or `( )` in a pattern.

<a id="grammar.pattern.record"></a>
**[grammar.pattern.record]** A field with a pattern may have the name of a reserved word, as in a record; one alone may not.

<a id="grammar.pattern.choice"></a>
**[grammar.pattern.choice]** `|` binds loosest, so `a :: b | [] as x` is `(a :: b) | ([] as x)`. A `|` at the column of the
branches does not continue the pattern (layout.case).

<a id="grammar.pattern.beginning"></a>
**[grammar.pattern.beginning]** What follows `++` in a pattern is a name or `_`, and what comes before it is one string literal.
`"a" ++ rest` as the argument of a constructor stands in parentheses.

Node kinds: `PVar`, `PAnything`, `PLiteral`, `PCtor` (with its arguments), `PCons` (flat),
`PAs`, `PUnit`, `PParen`, `PTuple`, `PList`, `PRecord`, `PChoice` (flat), `PBeginning`.

## 3.5 Expressions

```ebnf
Expr     ::= Let | If | Case | Lambda | Do
           | Operand ( Operator Operand )* ( Operator ( Let | If | Case | Lambda | Do ) )?
Operand  ::= NegTerm ( Term | NegArg )*
NegTerm  ::= "-" Term | Term                 /* the "-" touching the term */
Term     ::= ( Var | Record | Paren ) ( "." field )* | String | Number | Char | List | "." field
Paren    ::= "()" | "(" Operator ")" | "(" Expr ( "," Expr )* ")"
Record   ::= "{" "}" | "{" ( lower "|" )? Field ( "," Field )* "}"
Field    ::= field "=" Expr | lower
Let      ::= "let" ( Def | PatternTerm "=" Expr )+ "in" Expr
If       ::= "if" Expr "then" Expr "else" Expr
Case     ::= "case" Expr "of" ( Pattern ( "if" Condition ( "," Condition )* )? "->" Expr )+
Condition ::= Pattern "<-" Expr | Expr
Lambda   ::= "\" PatternTerm+ "->" Expr
Do       ::= "do" ( Pattern "<-" Expr | "let" ( Def | PatternTerm "=" Expr )+ | Expr )* Expr
```

<a id="grammar.expr.do"></a>
**[grammar.expr.do]** The last line of a `do` is an expression. A line is a `Pattern "<-" Expr`
when `<-` follows what can stand in a pattern. A `let` whose definitions `in` follows is an
expression. Each line is a level of nesting deeper than the one before it. Node kinds: `EDo`,
`DoBind`, `DoLet`.

<a id="grammar.expr.operator"></a>
**[grammar.expr.operator]** After an operand, an operator is the longest run of touching
operator characters, so `a =- b` uses the operator `=-` and `1 ::-- c` the operator `::--`.
After the punctuation of a definition, a lambda or a `case` (`=`, `->`), the next character may
start an expression: `x=-1`, `\y->-y` and `g=.name` are definitions. The runs `=`, `|`, `->`,
`:` and `.` are never operators. Between operands a `.` always starts an accessor, so an
operator whose name starts with `.` can be named only in parentheses: `a .| b` and `a .. b` are
syntax errors, and `(..)` is an operator name, which no module defines.

<a id="grammar.expr.negation"></a>
**[grammar.expr.negation]** A `-` touching the term after it negates that term where an
expression starts, after an operator, and right after `(`. In an application, `a -b` (a space
before the `-` and none after it) passes `-b` as an argument, while `a - b` and `a-b` subtract.
Such a `-` must be followed by a term: `f -if …` and `f -\x -> x` are syntax errors. Positions
ignore carriage returns, so `f -\r1` passes `-1`, while `-\r1` (the `-` not touching) is an error.

<a id="grammar.expr.access"></a>
**[grammar.expr.access]** `r.field` accesses a field of a variable, record or parenthesized
expression: the `.` touches the expression and the field name touches the `.` (`r. f` is a
syntax error). With a space before it, `.field` is an accessor function (`f .x` applies `f` to
the accessor).

<a id="grammar.expr.paren"></a>
**[grammar.expr.paren]** Right after `(`, with nothing in between: `()` is unit and `(+)` is an
operator as a function, its characters and `)` touching. With anything in between, the
parentheses hold an expression or a tuple, so `( )` and `( + )` are syntax errors. A carriage
return counts as nothing in between.

Node kinds: `ELiteral`, `EVar` (qualified or not), `ENegate`, `ECall` (function, then
arguments), `EBinOps` (operands with `Operator` nodes between them, flat; precedence is resolved
later), `EOperatorRef`, `EAccess` (record, then the field token), `EAccessor`, `EList`,
`ETuple`, `EUnit`, `EParen`, `ERecord` and `ERecordUpdate` (with `EField` children), `EIf` (flat:
conditions and branches alternating, then the final `else`), `ECase` (scrutinee, then
`CaseBranch` nodes), `ELet` (`ValueDecl` and `LetDestructure` nodes, then the body), `ELambda`.
