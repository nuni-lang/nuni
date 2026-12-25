# Errors

What `elmx explain` says of each kind of error, by its code. The first example has the error, the second does not; a test checks both.

## 1001 SYNTAX ERROR

What is written here is no Elm. The message says what was expected at the place where reading stopped, but the mistake is often a little before it: a bracket left open, a missing `=` or `then`, or a line that begins too far left. A line that goes on with an expression has to be indented more than the definition it is in.

```elm
total =
    List.sum [ 1, 2, 3
```

```elm
total =
    List.sum [ 1, 2, 3 ]
```

## 1002 TAB

Indentation has a meaning in Elm, and a tab is not as wide everywhere. Use spaces, four to a level as `elmx format` writes them.

## 1003 NAME MISMATCH

A type annotation goes right above the definition it is of, under the same name.

```elm
size : String -> Int
length text =
    String.length text
```

```elm
size : String -> Int
size text =
    String.length text
```

## 1004 ENDLESS COMMENT

A comment that begins with `{-` goes on to its `-}`. Comments can be in each other, so each `{-` in one needs its own end.

```elm
one =
    1
{- the rest
```

```elm
one =
    1
{- the rest -}
```

## 1005 ENDLESS STRING

A string in single quotes marks ends on its line. For a text of several lines use `"""`, or `\n` for the line break.

```elm
greeting =
    "Hello
```

```elm
greeting =
    "Hello"
```

## 1006 UNEXPECTED CHARACTER

This character is part of no Elm program. It often comes with text copied from a page: curly quotes, or spaces that only look like spaces. In a string any character is fine.

```elm
price =
    3 # 4
```

```elm
price =
    3 * 4
```

## 1008 MODULE NAME MISMATCH

A module is found by its name, so the name in its first line has to be its path in the source directory: `src/Page/Home.elm` begins with `module Page.Home exposing (..)`. Rename one or the other.

## 1009 UNEXPECTED INDENTATION

A file begins in the first column, and so does each definition at its top level. What is indented belongs to the definition above it.

## 1010 MODULE NAME MISSING

A module in a source directory says its name and what others may use, in its first line: `module Shapes exposing (area)`.

## 1011 BAD NAME

Names of values and type variables begin with a small letter, those of types, constructors and modules with a capital. A name does not begin with `_`; for something you do not need write `_` alone.

```elm
twice _n =
    2
```

```elm
twice _ =
    2
```

## 1012 BAD NUMBER

A number does not begin with 0 unless it is hexadecimal (`0xff`) or a fraction (`0.5`), and has digits on both sides of its point.

```elm
half =
    0.
```

```elm
half =
    0.5
```

## 1013 UNKNOWN ESCAPE

In a string or a character, `\` begins one of `\n`, `\r`, `\t`, `\"`, `\'`, `\\` and `\u{1F600}`, a character by its code. For a `\` itself write `\\`.

```elm
path =
    "C:\data"
```

```elm
path =
    "C:\\data"
```

## 1014 BAD CHARACTER

Single quotes are for one character. A string has double quotes, even one of a single character.

```elm
name =
    'Ada'
```

```elm
name =
    "Ada"
```

## 1015 PORT PROBLEM

Ports connect an Elm page to JavaScript. An elmx program is no page: it talks to the world with tasks, as `Http`, `File`, `Process` and `Console` give them.

## 1019 NOT UTF-8

Source files are in UTF-8. Save this one so; most editors can.

## 2001 MODULE NOT FOUND

No source directory of the project has a module of this name, and no package it depends on. Look for a typing mistake: the name is the file's path, capitals included. `Test`, `Expect` and `Benchmark` can be imported only by modules in `tests/` and `benchmarks/`. `elmx doc` lists what there is.

```elm
import Jsn.Decode

one =
    1
```

```elm
import Json.Decode

one =
    1
```

## 2002 AMBIGUOUS IMPORT

There is more than one module of this name: in two source directories, or in the project and a package. An import cannot say which it means, so one has to have another name.

## 2005 IMPORT CYCLE

These modules import each other, so none of them can be compiled before the others. Usually a type or a function that both need belongs in a third module that imports neither. If the two are hard to tell apart, they may be one module.

## 2006 NOT CHECKED

This module imports one that has errors. It is checked once they are gone.

## 3001 UNKNOWN NAME

Nothing of this name is in scope here. It can be a typing mistake; a value of another module, which needs an import and, unless it is exposed there, the module's name before it (`String.length`); or a name of a `let` or a `case` branch, used outside it. The same goes for types and constructors (3008, 3026) and type variables (3017).

```elm
size =
    lenght "elm"
```

```elm
size =
    String.length "elm"
```

## 3002 SHADOWING

Here a name is given to something while the same name already stands for something else. In Elm a name has one meaning in all places where it can be used, so that nobody has to look up which of two is meant. Choose another name for one of them.

```elm
name =
    "Ada"

greet name =
    "Hello, " ++ name
```

```elm
name =
    "Ada"

greet someone =
    "Hello, " ++ someone
```

## 3004 CYCLIC VALUE

This value is defined through itself, so computing it would never end. A function can call itself, as it has an argument that changes; a value cannot.

```elm
count =
    count + 1
```

```elm
count n =
    if n == 0 then
        0

    else
        count (n - 1)
```

## 3005 NAME CLASH

Two things have the same name in the same place: two definitions of a module, two types, two constructors, two parameters or two parts of a pattern (3003, 3014, 3015, 3019). Rename one, or remove it if it is a copy.

```elm
one =
    1

one =
    2
```

```elm
one =
    1

two =
    2
```

## 3006 BAD EXPORT

What a module exposes has to be defined in it, and is named once. A type's constructors are exposed with `Shape(..)`; an alias has none, so it stands alone (3007, 3025).

```elm
module Main exposing (one, two)

one =
    1
```

```elm
module Main exposing (one)

one =
    1
```

## 3010 BAD IMPORT

The module does not expose this name: it can have another, or be private to that module. `elmx doc` with the module's name lists what it exposes. A constructor comes with its type, `Maybe(..)`, not by its own name (3011), and an alias has none to bring (3012).

```elm
import String exposing (size)

one =
    1
```

```elm
import String exposing (length)

one =
    1
```

## 3013 AMBIGUOUS NAME

Two imports expose this name, so it could mean either. Write the module before it, or expose it from one of them only.

```elm
import Dict exposing (map)
import Set exposing (map)

twice numbers =
    map (\n -> n * 2) numbers
```

```elm
import Set exposing (map)

twice numbers =
    map (\n -> n * 2) numbers
```

## 3016 WRONG NUMBER OF ARGUMENTS

A type or a constructor has so many arguments, and gets another number here. `List` alone is no type: it is a `List` of something. A pattern names or ignores each of a constructor's arguments (3028).

```elm
names : List
names =
    []
```

```elm
names : List String
names =
    []
```

## 3018 ALIAS PROBLEM

The type variables an alias uses are its parameters, to the left of `=`: each that is used, and none that is not.

```elm
type alias Named =
    { name : String, value : a }
```

```elm
type alias Named a =
    { name : String, value : a }
```

## 3020 RECURSIVE ALIAS

An alias is another name for a type written out, and one that has itself in it could not be. Make it a type of its own with a constructor.

```elm
type alias Comment =
    { text : String, answers : List Comment }
```

```elm
type alias Comment =
    { text : String, answers : Answers }

type Answers
    = Answers (List Comment)
```

## 3021 DUPLICATE FIELD

A record has each field once.

```elm
point =
    { x = 1, x = 2 }
```

```elm
point =
    { x = 1, y = 2 }
```

## 3022 TUPLE TOO LARGE

A tuple has two or three parts. With more nobody remembers which is which: a record gives each a name.

```elm
user =
    ( "Ada", 36, "London", True )
```

```elm
user =
    { name = "Ada", age = 36, city = "London", active = True }
```

## 3027 UNKNOWN OPERATOR

Elm has no operator of this name, and programs cannot define their own. "Not equal" is `/=`, the rest of a division is `modBy`, a power is `^`, and texts are joined with `++`.

```elm
rest =
    7 % 2
```

```elm
rest =
    modBy 2 7
```

## 3029 BAD PATTERN

A record alias gives a function that makes such records, but it is not a constructor to match with. Take the fields by their names.

```elm
type alias Point =
    { x : Int, y : Int }

left (Point x y) =
    x
```

```elm
type alias Point =
    { x : Int, y : Int }

left { x } =
    x
```

## 3030 BAD ANNOTATION

The definition has more parameters than its type has arguments.

```elm
add : Int -> Int
add a b =
    a + b
```

```elm
add : Int -> Int -> Int
add a b =
    a + b
```

## 3031 PARENTHESES MISSING

These operators cannot follow each other without parentheses: there is no rule for which comes first. `a == b == c` compares what a comparison gives, which is rarely what is meant.

```elm
same a b c =
    a == b == c
```

```elm
same a b c =
    a == b && b == c
```

## 3032 DEBUG IN A PACKAGE

`Debug` is for a program while it is being written: it prints what nobody asked for, or stops the program. A package that others fetch cannot use it, so take it out before you give a version its tag. In a project of your own and in packages you use from a directory it is fine.

## 4001 TYPE MISMATCH

A value is of one type where another is needed. The message shows both, and marks the place where the two first meet, which is not always where the mistake is: a function that gets a wrong argument may be the wrong function. Elm converts nothing by itself: use `String.fromInt`, `toFloat`, `round` and the like. All branches of an `if` or a `case`, and all elements of a list, have the same type. With annotations on functions the message is nearer to the mistake.

```elm
message =
    "There are " ++ 3 ++ " files"
```

```elm
message =
    "There are " ++ String.fromInt 3 ++ " files"
```

## 4002 INFINITE TYPE

A type would have to contain itself. Usually a function gets itself or its own result as an argument, or a list is put in itself. An annotation helps to find where.

```elm
push x list =
    if list == x then
        list

    else
        x :: list
```

```elm
push x list =
    if List.member x list then
        list

    else
        x :: list
```

## 4003 TYPE TOO GENERAL

The annotation of this local definition says that it works for any type, but it uses something of one certain type from around it.

## 5001 REDUNDANT PATTERN

No value reaches this branch: those above it take all it would match. Remove it, or put it higher if it is a special case of one of them.

```elm
describe n =
    case n of
        _ ->
            "some"

        0 ->
            "none"
```

```elm
describe n =
    case n of
        0 ->
            "none"

        _ ->
            "some"
```

## 5002 MISSING PATTERNS

The `case` has no branch for some values, which the message shows. Add one for each. A last branch `_` takes all that is left, but then the compiler cannot tell you when the type gets another constructor.

```elm
first list =
    case list of
        x :: _ ->
            x
```

```elm
first list =
    case list of
        x :: _ ->
            Just x

        [] ->
            Nothing
```

## 5003 UNSAFE PATTERN

A parameter or a `let` has just one pattern, so it has to match every value there can be. Where others are possible use `case`, with a branch for them.

```elm
value (Just x) =
    x
```

```elm
value found =
    case found of
        Just x ->
            x

        Nothing ->
            0
```

## 6001 BAD MAIN

A program begins with `main` in the module that is built. It is a `Task String ()`, which is run, and whose failure is the message the program ends with; or a `String`, which is printed. It cannot be defined through itself (6003, 8003).

## 9001 LIMIT

The program is nested too deep, or its types grow too large to work with. Programs written by hand do not get here; one that is generated may have to be split into more definitions (9002 to 9006).

## 9900 INTERNAL ERROR

This is a mistake in elmx, not in your program. Please report it with the source that shows it.
