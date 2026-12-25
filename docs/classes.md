# Type classes

A class names functions that several types have, each its own way. It is the only thing nuni adds to Elm's language.

## Declaring and using

```elm
class Describe a where
    describe : a -> String

    -- Used by an instance that does not define it.
    describeAll : List a -> String
    describeAll list =
        String.join ", " (List.map describe list)


type Shape
    = Circle Float
    | Square Float


instance Describe Shape where
    describe shape =
        case shape of
            Circle _ ->
                "a circle"

            Square _ ->
                "a square"


instance Describe a => Describe (List a) where
    describe =
        describeAll


label : Describe a => a -> String
label a =
    "This is " ++ describe a
```

- What a function needs of a type stands before `=>`: `Describe a =>`, or several in parentheses,
  `(Describe a, Eq a) =>`.
- A type without annotation is inferred with its context. A definition that takes a value apart (`( a, b ) = …`) is
  the exception: its variables have one type each.
- A class may need another: `class Eq a => Ord a where`. Who has `Ord a` then has `Eq a`.
- A type has at most one instance of a class, in the module of the class or in that of the type, so it does not matter
  what a module imports. An instance is on a type and its parameters, `List a` or `Dict k v`, not on `List Int`.
- An annotation is needed where nothing says which type is meant, as in `Json.decodeString text |> Result.map f` with
  an `f` that takes anything.

A class costs nothing when the program runs: every function is compiled for each type it is used at, and the method
called there is known.

## The classes of the core library

| Class | What for | Who has it |
|---|---|---|
| `Eq` | `==`, `/=` | everything but functions, and what holds one; no `deriving` needed |
| `Ord` | `<`, `compare`, `List.sort`, the keys of a `Dict` | numbers, `Char`, `String`, lists, tuples, records (by their fields in the order of the names); types that derive it |
| `Num` | `+`, `-`, `*`, whole literals | `Int`, `Float` |
| `Power` | `^` | `Int`, `Float` |
| `Append` | `++` | `String`, `List a` |
| `Encode`, `Decode` | `Json.encode`, `Json.decode` | see below |

They are ordinary classes in `Basics` and `Codec`: a type can have an instance of its own of any, such as a `Vector` with
`+`. An `instance Eq T` written by hand replaces the automatic one.

`number`, `comparable` and `appendable` are now names of type variables like any other. `nuni check --fix` puts the
contexts into old annotations.

```elm
type Level
    = Low
    | Middle
    | High
    deriving (Ord)
```

`deriving` comes after the last constructor. It orders values by constructor, the first declared being the least, and
then by what they hold. `Ord`, `Encode` and `Decode` can be derived; `Eq` is there anyway.

## Writing and reading data

```elm
type Status
    = Draft
    | Published { by : String, at : Int }
    deriving (Encode, Decode)


type alias Post =
    { title : String, status : Status, note : Maybe String }


save : Post -> String
save post =
    Json.encode post


load : Bytes -> Result Json.Error Post
load bytes =
    Json.decode bytes
```

Records and tuples can be written and read if their parts can, without saying so. The names of fields and constructors
are those of the data:

| Elm | JSON |
|---|---|
| `{ b = 1, a = "x" }` | `{"a":"x","b":1}`, in the order of the names |
| `Draft` | `"Draft"` |
| `Circle 1.5` | `{"Circle":1.5}` |
| `Rect 2 3` | `{"Rect":[2,3]}` |
| `Nothing`, `Just 1`, `()` | `null`, `1`, `null` |
| lists, sets, tuples | arrays |
| `Dict String v` | an object |
| any other `Dict` | an array of pairs |
| `NaN` and the infinities | `null` |

Since `Just a` is written as `a`, `Just Nothing` comes back as `Nothing`.

When reading, fields the type does not have are ignored, and a missing `Maybe` field is `Nothing`. A name twice in an
object, and a number that does not fit, are errors. An error says where: `links[2].url: expected a string, but this is
a number`.

For a type that is another one with a condition, write the instance with `Codec.check` and `Codec.via`:

```elm
type Url
    = Url String


instance Encode Url where
    encode =
        Codec.via (\(Url text) -> text)


instance Decode Url where
    decode =
        Codec.check
            (\text ->
                if String.startsWith "https://" text then
                    Ok (Url text)

                else
                    Err "expected https://"
            )
```

JSON of a shape no type has is still for `Json.Decode` and `Json.Encode`; `Json.decoder` and `Json.value` use the
classes inside them.

### Other formats

`Encode` and `Decode` know nothing of JSON. A format is an instance of `Codec.Writer` and one of `Codec.Reader`, and
`library/core/src/Json.nuni` is an example of both. Nothing is built between a value and its text: the
code is compiled for the type and the format together.

## How it is compiled

- Type inference resolves the constraints (`nuni_types/src/infer/predicate.rs`), and the types of each use are kept.
- `Core` holds an instance as a set of definitions (`nuni_core/src/class.rs`), and monomorphization puts the right one
  in place of each method.
- `Eq` and `Ord` without an instance of the program's are the backend's structural comparison.
- The instances of `Encode` and `Decode` for records, tuples and derived types are written as Core
  (`nuni_core/src/codec.rs`), one for each set of field names in the program.

## Left out

Classes with several parameters, operators of your own, `Show` (`Debug.toString` takes anything), and `Functor` or
`Monad` in the library. Classes over types with parameters, such as `class Container f`, do work;
`Chain` in `Basics` is one, which [`do`](do.md) uses.
