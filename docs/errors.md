# Errors

What `nuni explain` says of each kind of error, by its code. The first example has the error, the second does not; a test checks both.

## 1001 SYNTAX ERROR

What is written here is no nuni. The message says what was expected at the place where reading stopped, but the mistake is often a little before it: a bracket left open, a missing `=` or `then`, or a line that begins too far left. A line that goes on with an expression has to be indented more than the definition it is in.

```nuni
total =
    List.sum [ 1, 2, 3
```

```nuni
total =
    List.sum [ 1, 2, 3 ]
```

## 1002 TAB

Indentation has a meaning, and a tab is not as wide everywhere. Use spaces, four to a level as `nuni format` writes them.

## 1003 NAME MISMATCH

A type annotation goes right above the definition it is of, under the same name.

```nuni
size : String -> Int
length text =
    String.length text
```

```nuni
size : String -> Int
size text =
    String.length text
```

## 1004 ENDLESS COMMENT

A comment that begins with `{-` goes on to its `-}`. Comments can be in each other, so each `{-` in one needs its own end.

```nuni
one =
    1
{- the rest
```

```nuni
one =
    1
{- the rest -}
```

## 1005 ENDLESS STRING

A string in single quotes marks ends on its line. For a text of several lines use `"""`, or `\n` for the line break.

```nuni
greeting =
    "Hello
```

```nuni
greeting =
    "Hello"
```

## 1006 UNEXPECTED CHARACTER

This character is part of no program. It often comes with text copied from a page: curly quotes, or spaces that only look like spaces. In a string any character is fine.

```nuni
price =
    3 # 4
```

```nuni
price =
    3 * 4
```

## 1008 MODULE NAME MISMATCH

A module is found by its name, so the name in its first line has to be its path in the source directory: `src/Page/Home.nuni` begins with `module Page.Home exposing (..)`. Rename one or the other.

## 1009 UNEXPECTED INDENTATION

A file begins in the first column, and so does each definition at its top level. What is indented belongs to the definition above it.

## 1010 MODULE NAME MISSING

A module in a source directory says its name and what others may use, in its first line: `module Shapes exposing (area)`.

## 1011 BAD NAME

Names of values and type variables begin with a small letter, those of types, constructors and modules with a capital. A name does not begin with `_`; for something you do not need write `_` alone.

```nuni
twice _n =
    2
```

```nuni
twice _ =
    2
```

## 1012 BAD NUMBER

A number does not begin with 0 unless it is hexadecimal (`0xff`) or a fraction (`0.5`), and has digits on both sides of its point.

```nuni
half =
    0.
```

```nuni
half =
    0.5
```

## 1013 UNKNOWN ESCAPE

In a string or a character, `\` begins one of `\n`, `\r`, `\t`, `\"`, `\'`, `\\` and `\u{1F600}`, a character by its code. For a `\` itself write `\\`.

```nuni
path =
    "C:\data"
```

```nuni
path =
    "C:\\data"
```

## 1014 BAD CHARACTER

Single quotes are for one character. A string has double quotes, even one of a single character.

```nuni
name =
    'Ada'
```

```nuni
name =
    "Ada"
```

## 1019 NOT UTF-8

Source files are in UTF-8. Save this one so; most editors can.

## 2001 MODULE NOT FOUND

No source directory of the project has a module of this name, and no package it depends on. Look for a typing mistake: the name is the file's path, capitals included. `Test`, `Expect` and `Benchmark` can be imported only by modules in `tests/` and `benchmarks/`. `nuni doc` lists what there is.

```nuni
import Jsn.Decode

one =
    Json.Decode.string
```

```nuni
import Json.Decode

one =
    Json.Decode.string
```

## 2002 AMBIGUOUS IMPORT

There is more than one module of this name: in two source directories, or in two packages, or the project has one with the name of a module that every module imports by itself, such as `List`. An import cannot say which it means, so one has to have another name. (One of the project comes before one of a package otherwise, and that before one of the library.) If two packages have it, `modules = { Shape = "…" }` in `nuni.toml` gives one of them another name for this project. That is 2004.

## 2005 IMPORT CYCLE

These modules import each other, so none of them can be compiled before the others. Usually a type or a function that both need belongs in a third module that imports neither. If the two are hard to tell apart, they may be one module.

## 2006 NOT CHECKED

This module imports one that has errors. It is checked once they are gone.

## 3001 UNKNOWN NAME

Nothing of this name is in scope here. It can be a typing mistake; a value of another module, which needs an import and, unless it is exposed there, the module's name before it (`String.length`); or a name of a `let` or a `case` branch, used outside it. The same goes for types and constructors (3008, 3026), type variables (3017) and classes (3037).

```nuni
size =
    lenght "nuni"
```

```nuni
size =
    String.length "nuni"
```

## 3002 SHADOWING

Here a name is given to something while the same name already stands for something else. A name has one meaning in all places where it can be used, so that nobody has to look up which of two is meant. Choose another name for one of them.

```nuni
name =
    "Ada"

greet name =
    "Hello, " ++ name
```

```nuni
name =
    "Ada"

greet someone =
    "Hello, " ++ someone
```

## 3004 CYCLIC VALUE

This value is defined through itself, so computing it would never end. A function can call itself, as it has an argument that changes; a value cannot.

```nuni
count =
    count + 1
```

```nuni
count n =
    if n == 0 then
        0

    else
        count (n - 1)
```

## 3005 NAME CLASH

Two things have the same name in the same place: two definitions of a module, two types, two constructors, two parameters or two parts of a pattern (3003, 3014, 3015, 3019). Rename one, or remove it if it is a copy.

```nuni
one =
    1

one =
    2
```

```nuni
one =
    1

two =
    2
```

## 3006 BAD EXPORT

What a module exposes has to be defined in it, and is named once. A type's constructors are exposed with `Shape(..)`; an alias has none, so it stands alone (3007, 3025).

```nuni
module Main exposing (one, two)

one =
    1
```

```nuni
module Main exposing (one)

one =
    1
```

## 3010 BAD IMPORT

The module does not expose this name: it can have another, or be private to that module. `nuni doc` with the module's name lists what it exposes. A constructor comes with its type, `Maybe(..)`, not by its own name (3011), and an alias has none to bring (3012). The methods of a class come with it too, `Shape(..)`, and not by their own names (3040), if its module exposes them (3034).

```nuni
import String exposing (size)

one =
    size "a"
```

```nuni
import String exposing (length)

one =
    length "a"
```

## 3013 AMBIGUOUS NAME

Two imports expose this name, so it could mean either. Write the module before it, or expose it from one of them only.

```nuni
import Dict exposing (map)
import Set exposing (map)

twice numbers =
    map (\n -> n * 2) numbers
```

```nuni
import Set exposing (map)

twice numbers =
    map (\n -> n * 2) numbers
```

## 3016 WRONG NUMBER OF ARGUMENTS

A type or a constructor has so many arguments, and gets another number here. `List` alone is no type: it is a `List` of something. A pattern names or ignores each of a constructor's arguments (3028).

```nuni
names : List
names =
    []
```

```nuni
names : List String
names =
    []
```

## 3018 ALIAS PROBLEM

The type variables an alias uses are its parameters, to the left of `=`: each that is used, and none that is not.

```nuni
type alias Named =
    { name : String, value : a }
```

```nuni
type alias Named a =
    { name : String, value : a }
```

## 3020 RECURSIVE ALIAS

An alias is another name for a type written out, and one that has itself in it could not be. Make it a type of its own with a constructor.

```nuni
type alias Comment =
    { text : String, answers : List Comment }
```

```nuni
type alias Comment =
    { text : String, answers : Answers }

type Answers
    = Answers (List Comment)
```

## 3021 DUPLICATE FIELD

A record has each field once.

```nuni
point =
    { x = 1, x = 2 }
```

```nuni
point =
    { x = 1, y = 2 }
```

## 3022 TUPLE TOO LARGE

A tuple has two or three parts. With more nobody remembers which is which: a record gives each a name.

```nuni
user =
    ( "Ada", 36, "London", True )
```

```nuni
user =
    { name = "Ada", age = 36, city = "London", active = True }
```

## 3027 UNKNOWN OPERATOR

There is no operator of this name, and programs cannot define their own. "Not equal" is `/=`, the rest of a division is `modBy`, a power is `^`, and texts are joined with `++`.

```nuni
rest =
    7 % 2
```

```nuni
rest =
    modBy 2 7
```

## 3029 BAD PATTERN

A record alias gives a function that makes such records, but it is not a constructor to match with. Take the fields by their names.

```nuni
type alias Point =
    { x : Int, y : Int }

left (Point x y) =
    x
```

```nuni
type alias Point =
    { x : Int, y : Int }

left { x } =
    x
```

## 3030 BAD ANNOTATION

The definition has more parameters than its type has arguments.

```nuni
add : Int -> Int
add a b =
    a + b
```

```nuni
add : Int -> Int -> Int
add a b =
    a + b
```

## 3031 PARENTHESES MISSING

These operators cannot follow each other without parentheses: there is no rule for which comes first. `a == b == c` compares what a comparison gives, which is rarely what is meant.

```nuni
same a b c =
    a == b == c
```

```nuni
same a b c =
    a == b && b == c
```

## 3032 DEBUG IN A PACKAGE

`Debug` is for a program while it is being written: it prints what nobody asked for, or stops the program. A package that others fetch cannot use it, so take it out before you give a version its tag. In a project of your own and in packages you use from a directory it is fine.

## 3038 BAD CONTEXT

What stands before `=>` says which classes the type variables have, so each part is a class and a variable of the type after it. A certain type needs no such promise: it has the instance or not.

```nuni
largest : Ord (List a) => List a -> List a -> List a
largest a b =
    max a b
```

```nuni
largest : Ord a => List a -> List a -> List a
largest a b =
    max a b
```

## 3039 BAD CLASS

The type of each method mentions the variable of its class: it is what chooses the instance. A method cannot ask for more classes of that variable; ask for them of the class, `class Eq a => Shape a`. A class cannot be needed by itself, directly or through others (3047).

```nuni
class Shape a where
    area : a -> Float
    unit : Float
```

```nuni
class Shape a where
    area : a -> Float

unit : Float
unit =
    1
```

## 3042 BAD INSTANCE

An instance defines each method of its class that has no default. It defines nothing else (3041), and no method twice (3043). It is for one type with variables as its arguments, such as `List a` and not `List Int` (3044). There is one for each class and type (3046), in the module of the class or in that of the type (3045), so that it is the same everywhere. If the class needs another one, `class Eq a => Shape a`, the type has an instance of that too (4010).

```nuni
class Shape a where
    area : a -> Float
    name : a -> String

type Square
    = Square Float

instance Shape Square where
    area (Square side) =
        side * side
```

```nuni
class Shape a where
    area : a -> Float
    name : a -> String

type Square
    = Square Float

instance Shape Square where
    area (Square side) =
        side * side

    name _ =
        "square"
```

## 3048 NOT USED

An import, or a name of its `exposing` list, that nothing in the module uses. It is no error: the program is as good with it. `nuni check` says so once there are no errors, and `nuni check --fix` removes it.

```nuni
module Main exposing (total)

import Dict exposing (Dict)

total : Int
total =
    List.sum [ 1, 2, 3 ]
```

```nuni
module Main exposing (total)

total : Int
total =
    List.sum [ 1, 2, 3 ]
```

## 3049 NAMES DIFFER

Several patterns with a `|` between them go to one branch, which uses the same names whichever of them matched. So each of them gives all of these names. Where one has nothing to give, it is a branch of its own.

```nuni
type Shape
    = Circle Int
    | Square Int
    | Dot


size : Shape -> Int
size shape =
    case shape of
        Circle n | Square n | Dot ->
            n
```

```nuni
type Shape
    = Circle Int
    | Square Int
    | Dot


size : Shape -> Int
size shape =
    case shape of
        Circle n | Square n ->
            n

        Dot ->
            0
```

## 4001 TYPE MISMATCH

A value is of one type where another is needed. The message shows both, and marks the place where the two first meet, which is not always where the mistake is: a function that gets a wrong argument may be the wrong function. Nothing is converted by itself: use `String.fromInt`, `toFloat`, `round` and the like. All branches of an `if` or a `case`, and all elements of a list, have the same type. With annotations on functions the message is nearer to the mistake.

```nuni
message =
    "There are " ++ 3 ++ " files"
```

```nuni
message =
    "There are " ++ String.fromInt 3 ++ " files"
```

## 4002 INFINITE TYPE

A type would have to contain itself. Usually a function gets itself or its own result as an argument, or a list is put in itself. An annotation helps to find where.

```nuni
push x list =
    if list == x then
        list

    else
        x :: list
```

```nuni
push x list =
    if List.member x list then
        list

    else
        x :: list
```

## 4003 TYPE TOO GENERAL

The annotation of this local definition says that it works for any type, but it uses something of one certain type from around it.

## 4004 BAD EXTENSION

An alias such as `Named r` adds fields to the record that is given to it. This type is no record, so there is nothing to add them to.

```nuni
type alias Named r =
    { r | name : String }

age : Named Int
age =
    1
```

```nuni
type alias Named r =
    { r | name : String }

person : Named { age : Int }
person =
    { name = "Ada", age = 36 }
```

## 4007 MISSING INSTANCE

What is done here needs a class that the type is not an instance of. All types can be compared with `==` but those with functions in them. Numbers, text, lists, and the tuples and records of such have an order; a type of your own gets one with `deriving (Ord)`, in the order of its constructors. For another class write the instance.

```nuni
type Level
    = Low
    | High

worst : List Level -> Maybe Level
worst levels =
    List.maximum levels
```

```nuni
type Level
    = Low
    | High
    deriving (Ord)

worst : List Level -> Maybe Level
worst levels =
    List.maximum levels
```

## 4008 MISSING CONTEXT

A type variable in an annotation can be any type, so the definition can do with it only what works for all. Say before the type which classes it needs, as in `Ord a => …`, or `(Num a, Ord a) => …` for several. `nuni check --fix` does it. The `comparable`, `number` and `appendable` of Elm are `Ord a`, `Num a` and `Append a` here.

```nuni
larger : a -> a -> a
larger x y =
    if x > y then
        x

    else
        y
```

```nuni
larger : Ord a => a -> a -> a
larger x y =
    if x > y then
        x

    else
        y
```

## 4009 AMBIGUOUS TYPE

The type decides which instance is used, and here nothing says what type it is: any with an instance would do. An annotation helps, or a value of a certain type. A number of which nothing is known is an `Int`.

```nuni
class Named a where
    name : a -> String

instance Named Int where
    name _ =
        "whole number"

instance Named a => Named (List a) where
    name _ =
        "list"

empty =
    name []
```

```nuni
class Named a where
    name : a -> String

instance Named Int where
    name _ =
        "whole number"

instance Named a => Named (List a) where
    name _ =
        "list"

none : List Int
none =
    []

empty =
    name none
```

## 4011 INCOMPLETE TYPE

A type like `Maybe` or `List` needs an argument to be the type of a value. A class can be of such types without their argument, and then all its instances are for such types, as a class of what can hold others, `class Box f`, with `put : a -> f a`.

```nuni
class Named a where
    name : a -> String

instance Named Maybe where
    name _ =
        "maybe"
```

```nuni
class Named a where
    name : a -> String

instance Named (Maybe a) where
    name _ =
        "maybe"
```

## 4012 BAD DERIVING

The compiler writes an instance for `deriving` if every part of the constructors has one. `Ord` can be derived; `Eq` too, but every type that can have it has it without asking. For any other class write the instance.

```nuni
class Named a where
    name : a -> String

type Job
    = Cook
    deriving (Named)
```

```nuni
class Named a where
    name : a -> String

type Job
    = Cook

instance Named Job where
    name Cook =
        "cook"
```

## 4013 OPEN VALUE

A definition in a `let` that has no parameters is evaluated once, where it stands. If that does some work, or needs a class, the value has the one type that it is used at, and an annotation cannot leave it open. With a parameter it is a function, which can be called at any type, and does its work each time.

```nuni
total : List Int -> List Float -> String
total counts prices =
    let
        add : Num a => List a -> a
        add =
            List.foldl (+) 0
    in
    String.fromInt (add counts) ++ ": " ++ String.fromFloat (add prices)
```

```nuni
total : List Int -> List Float -> String
total counts prices =
    let
        add : Num a => List a -> a
        add list =
            List.foldl (+) 0 list
    in
    String.fromInt (add counts) ++ ": " ++ String.fromFloat (add prices)
```

## 5001 REDUNDANT PATTERN

No value reaches this branch: those above it take all it would match. Remove it, or put it higher if it is a special case of one of them.

```nuni
describe n =
    case n of
        _ ->
            "some"

        0 ->
            "none"
```

```nuni
describe n =
    case n of
        0 ->
            "none"

        _ ->
            "some"
```

## 5002 MISSING PATTERNS

The `case` has no branch for some values, which the message shows. Add one for each. A last branch `_` takes all that is left, but then the compiler cannot tell you when the type gets another constructor.

```nuni
first list =
    case list of
        x :: _ ->
            x
```

```nuni
first list =
    case list of
        x :: _ ->
            Just x

        [] ->
            Nothing
```

## 5003 UNSAFE PATTERN

A parameter or a `let` has just one pattern, so it has to match every value there can be. Where others are possible use `case`, with a branch for them.

```nuni
value (Just x) =
    x
```

```nuni
value found =
    case found of
        Just x ->
            x

        Nothing ->
            0
```

## 6001 BAD MAIN

A program begins with `main` in the module that is built. It is a `Task String ()`, which is run, and whose failure is the message the program ends with; or a `String`, which is printed. It cannot be defined through itself (6003, 8003).

## 8005 GROWING TYPE

The compiler makes a copy of a function for each type it is used at, and here a function uses itself at a type that grows each time, so there would be no end to the copies. Use the same type in the inner use, or a type of your own that has the growing part inside.

## 9001 LIMIT

The program is nested too deep, or its types grow too large to work with. Programs written by hand do not get here; one that is generated may have to be split into more definitions (9002 to 9006).

## 9900 INTERNAL ERROR

This is a mistake in nuni, not in your program. Please report it with the source that shows it.
