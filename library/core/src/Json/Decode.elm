module Json.Decode exposing
    ( Decoder, Error(..), decodeString, decodeBytes, errorToString
    , string, int, float, bool, null, nullable, value
    , list, dict, keyValuePairs, index
    , required, optional, field, at
    , maybe, oneOf, lazy, succeed, fail, andThen
    , map, map2, map3, map4, map5, map6, map7, map8
    )

{-| Read JSON.

    type alias Link =
        { url : String, tags : List String }

    link : Decoder Link
    link =
        succeed Link
            |> required "url" string
            |> optional "tags" (list string) []

    decodeString link """{ "url": "https://elm-lang.org" }"""
        == Ok { url = "https://elm-lang.org", tags = [] }


# Reading

@docs Decoder, Error, decodeString, decodeBytes, errorToString


# Values

@docs string, int, float, bool, null, nullable, value


# Arrays and objects

@docs list, dict, keyValuePairs, index


# Fields

@docs required, optional, field, at


# Choices and conditions

@docs maybe, oneOf, lazy, succeed, fail, andThen


# Combinations

@docs map, map2, map3, map4, map5, map6, map7, map8

-}

import Basics exposing (..)
import Char
import Dict exposing (Dict)
import Elm.Kernel.Bytes
import Elm.Kernel.Host
import Elm.Kernel.String
import Host exposing (Json(..))
import List exposing ((::))
import Maybe exposing (Maybe(..))
import Result exposing (Result(..))
import String exposing (String)


{-| How to read a value of JSON.

It is given the text, its index (runtime/src/json.c), and the node of the value there.

-}
type Decoder a
    = Decoder (String -> String -> Int -> Result Problem a)


{-| Where in the value, and what.
-}
type Problem
    = Problem String String


{-| The text is not JSON, or it is but not what the decoder reads: then with the way to the place, such as
`links[2].url`, or `links[2]["a.b"]` for a name that is not just letters and digits.
-}
type Error
    = Malformed { line : Int, column : Int, reason : String }
    | Mismatch { path : String, reason : String }


{-| Read a text.

It is JSON as RFC 8259 has it, but that an object may not have a name twice, no number is above the largest
`Float`, and arrays and objects are at most 500 deep in each other.

-}
decodeString : Decoder a -> String -> Result Error a
decodeString (Decoder run) text =
    let
        nodes =
            parse text
    in
    if size nodes == 0 then
        Err (Malformed { line = problemAt 0, column = problemAt 1, reason = problemIs 0 })

    else
        case run text nodes 0 of
            Ok result ->
                Ok result

            Err (Problem path reason) ->
                Err (Mismatch { path = dropDot path, reason = reason })


{-| Read bytes, such as the body of a request, which have to be UTF-8.
-}
decodeBytes : Decoder a -> Host.Bytes -> Result Error a
decodeBytes decoder (Host.Bytes text) =
    let
        valid =
            validBytes text
    in
    if valid == size text then
        decodeString decoder text

    else
        let
            before =
                String.split "\n" (sliceBytes text 0 valid)
        in
        Err
            (Malformed
                { line = List.length before
                , column = 1 + List.foldl (\line _ -> String.length line) 0 before
                , reason = "a byte that is not UTF-8"
                }
            )


dropDot : String -> String
dropDot path =
    if String.startsWith "." path then
        String.dropLeft 1 path

    else
        path


{-| An error in words.

    line 1, column 9: a comma or ] is expected

    links[2].url: expected a string, but this is a number

-}
errorToString : Error -> String
errorToString error =
    case error of
        Malformed { line, column, reason } ->
            "line " ++ String.fromInt line ++ ", column " ++ String.fromInt column ++ ": " ++ reason

        Mismatch { path, reason } ->
            if path == "" then
                reason

            else
                path ++ ": " ++ reason


expected : String -> String -> Int -> Result Problem a
expected what nodes node =
    let
        found =
            case kindOf nodes node of
                0 ->
                    "null"

                1 ->
                    "a boolean"

                2 ->
                    "a number"

                3 ->
                    "a number"

                6 ->
                    "an array"

                7 ->
                    "an object"

                _ ->
                    "a string"
    in
    Err (Problem "" ("expected " ++ what ++ ", but this is " ++ found))


{-| -}
string : Decoder String
string =
    Decoder
        (\text nodes node ->
            let
                kind =
                    kindOf nodes node
            in
            if kind == 4 || kind == 5 then
                Ok (textOf text nodes node)

            else
                expected "a string" nodes node
        )


{-| A whole number, written without a point or an exponent. One that is not an `Int` of 64 bits is an error.
-}
int : Decoder Int
int =
    Decoder
        (\text nodes node ->
            if kindOf nodes node == 2 then
                if fits text nodes node then
                    Ok (intOf text nodes node)

                else
                    Err (Problem "" "this number is too large for an Int")

            else if kindOf nodes node == 3 then
                Err (Problem "" "expected a whole number")

            else
                expected "a whole number" nodes node
        )


{-| Any number, as the nearest `Float`.
-}
float : Decoder Float
float =
    Decoder
        (\text nodes node ->
            let
                kind =
                    kindOf nodes node
            in
            if kind == 2 || kind == 3 then
                Ok (floatOf text nodes node)

            else
                expected "a number" nodes node
        )


{-| -}
bool : Decoder Bool
bool =
    Decoder
        (\_ nodes node ->
            if kindOf nodes node == 1 then
                Ok (boolOf nodes node)

            else
                expected "a boolean" nodes node
        )


{-| `null`, as some value.
-}
null : a -> Decoder a
null result =
    Decoder
        (\_ nodes node ->
            if kindOf nodes node == 0 then
                Ok result

            else
                expected "null" nodes node
        )


{-| `Nothing` for `null`.
-}
nullable : Decoder a -> Decoder (Maybe a)
nullable (Decoder run) =
    Decoder
        (\text nodes node ->
            if kindOf nodes node == 0 then
                Ok Nothing

            else
                Result.map Just (run text nodes node)
        )


{-| Any JSON, as it is.
-}
value : Decoder Json
value =
    Decoder (\text nodes node -> Ok (valueOf text nodes node))


valueOf : String -> String -> Int -> Json
valueOf text nodes node =
    case kindOf nodes node of
        0 ->
            JsonNull

        1 ->
            JsonBool (boolOf nodes node)

        2 ->
            if fits text nodes node then
                JsonInt (intOf text nodes node)

            else
                JsonFloat (floatOf text nodes node)

        3 ->
            JsonFloat (floatOf text nodes node)

        6 ->
            JsonList (valuesFrom text nodes (node + 1) (after nodes node) [])

        7 ->
            JsonObject (entriesFrom text nodes (node + 1) (after nodes node) [])

        _ ->
            JsonString (textOf text nodes node)


valuesFrom : String -> String -> Int -> Int -> List Json -> List Json
valuesFrom text nodes node end done =
    if node == end then
        done

    else
        valuesFrom text nodes (after nodes node) end (List.push (valueOf text nodes node) done)


entriesFrom : String -> String -> Int -> Int -> List ( String, Json ) -> List ( String, Json )
entriesFrom text nodes node end done =
    if node == end then
        done

    else
        entriesFrom text nodes (after nodes (node + 1)) end (List.push ( textOf text nodes node, valueOf text nodes (node + 1) ) done)


{-| An array of values that are all alike.
-}
list : Decoder a -> Decoder (List a)
list (Decoder run) =
    Decoder
        (\text nodes node ->
            if kindOf nodes node == 6 then
                listFrom run text nodes (node + 1) (after nodes node) []

            else
                expected "an array" nodes node
        )


listFrom : (String -> String -> Int -> Result Problem a) -> String -> String -> Int -> Int -> List a -> Result Problem (List a)
listFrom run text nodes node end done =
    if node == end then
        Ok done

    else
        case run text nodes node of
            Ok element ->
                listFrom run text nodes (after nodes node) end (List.push element done)

            Err problem ->
                Err (inside ("[" ++ String.fromInt (List.length done) ++ "]") problem)


inside : String -> Problem -> Problem
inside way (Problem path reason) =
    Problem (way ++ path) reason


{-| The way into a field: in quotes and brackets if its name could be taken for something else.
-}
step : String -> String
step name =
    if name /= "" && String.all (\c -> Char.isAlphaNum c || c == '_' || c == '-' || c == '$') name then
        "." ++ name

    else
        "[" ++ pushString "" name ++ "]"


{-| An object of any names, whose values are all alike.
-}
dict : Decoder a -> Decoder (Dict String a)
dict decoder =
    map Dict.fromList (keyValuePairs decoder)


{-| The same, in the order of the text.
-}
keyValuePairs : Decoder a -> Decoder (List ( String, a ))
keyValuePairs (Decoder run) =
    Decoder
        (\text nodes node ->
            if kindOf nodes node == 7 then
                pairsFrom run text nodes (node + 1) (after nodes node) []

            else
                expected "an object" nodes node
        )


pairsFrom : (String -> String -> Int -> Result Problem a) -> String -> String -> Int -> Int -> List ( String, a ) -> Result Problem (List ( String, a ))
pairsFrom run text nodes node end done =
    if node == end then
        Ok done

    else
        case run text nodes (node + 1) of
            Ok element ->
                pairsFrom run text nodes (after nodes (node + 1)) end (List.push ( textOf text nodes node, element ) done)

            Err problem ->
                Err (inside (step (textOf text nodes node)) problem)


{-| One element of an array, the first being 0.
-}
index : Int -> Decoder a -> Decoder a
index i (Decoder run) =
    Decoder
        (\text nodes node ->
            if kindOf nodes node == 6 then
                let
                    found =
                        elementAt nodes i (node + 1) (after nodes node)
                in
                if i < 0 || found < 0 then
                    Err (Problem "" ("expected an element " ++ String.fromInt i))

                else
                    Result.mapError (inside ("[" ++ String.fromInt i ++ "]")) (run text nodes found)

            else
                expected "an array" nodes node
        )


elementAt : String -> Int -> Int -> Int -> Int
elementAt nodes i node end =
    if node == end then
        -1

    else if i <= 0 then
        node

    else
        elementAt nodes (i - 1) (after nodes node) end


{-| A field that has to be there, the next argument of a function: see the example above.
-}
required : String -> Decoder a -> Decoder (a -> b) -> Decoder b
required name (Decoder run) (Decoder function) =
    Decoder
        (\text nodes node ->
            case function text nodes node of
                Ok f ->
                    case runField name run text nodes node of
                        Ok a ->
                            Ok (f a)

                        Err problem ->
                            Err problem

                Err problem ->
                    Err problem
        )


{-| A field that may be missing or `null`, and what it is then. If it is there it has to be right.
-}
optional : String -> Decoder a -> a -> Decoder (a -> b) -> Decoder b
optional name (Decoder run) default (Decoder function) =
    Decoder
        (\text nodes node ->
            case function text nodes node of
                Ok f ->
                    if kindOf nodes node == 7 then
                        let
                            found =
                                find text nodes node name
                        in
                        if found < 0 || kindOf nodes found == 0 then
                            Ok (f default)

                        else
                            case run text nodes found of
                                Ok a ->
                                    Ok (f a)

                                Err problem ->
                                    Err (inside (step name) problem)

                    else
                        expected "an object" nodes node

                Err problem ->
                    Err problem
        )


{-| A field of an object.
-}
field : String -> Decoder a -> Decoder a
field name (Decoder run) =
    Decoder (runField name run)


runField : String -> (String -> String -> Int -> Result Problem a) -> String -> String -> Int -> Result Problem a
runField name run text nodes node =
    if kindOf nodes node == 7 then
        let
            found =
                find text nodes node name
        in
        if found < 0 then
            Err (Problem "" ("expected a field " ++ pushString "" name))

        else
            case run text nodes found of
                Ok a ->
                    Ok a

                Err problem ->
                    Err (inside (step name) problem)

    else
        expected "an object" nodes node


{-| A field in a field: `at [ "user", "name" ] string`.
-}
at : List String -> Decoder a -> Decoder a
at names decoder =
    List.foldr field decoder names


{-| `Nothing` if the decoder fails, for whatever reason. To tell a field that is missing from one that is wrong,
use `optional` or `nullable`.
-}
maybe : Decoder a -> Decoder (Maybe a)
maybe (Decoder run) =
    Decoder
        (\text nodes node ->
            case run text nodes node of
                Ok a ->
                    Ok (Just a)

                Err _ ->
                    Ok Nothing
        )


{-| The first of some decoders that does not fail.
-}
oneOf : List (Decoder a) -> Decoder a
oneOf decoders =
    Decoder (\text nodes node -> tryAll decoders [] text nodes node)


tryAll : List (Decoder a) -> List String -> String -> String -> Int -> Result Problem a
tryAll decoders failed text nodes node =
    case decoders of
        [] ->
            Err (Problem "" ("none of the choices fits: " ++ String.join "; " failed))

        (Decoder run) :: rest ->
            case run text nodes node of
                Ok a ->
                    Ok a

                Err (Problem path reason) ->
                    tryAll rest (List.push (errorToString (Mismatch { path = dropDot path, reason = reason })) failed) text nodes node


{-| A decoder made when it is needed, for a type that has itself in it.

    comment : Decoder Comment
    comment =
        succeed Comment
            |> required "text" string
            |> required "replies" (list (lazy (\_ -> comment)))

-}
lazy : (() -> Decoder a) -> Decoder a
lazy make =
    Decoder
        (\text nodes node ->
            let
                (Decoder run) =
                    make ()
            in
            run text nodes node
        )


{-| Some value, whatever the JSON.
-}
succeed : a -> Decoder a
succeed a =
    Decoder (\_ _ _ -> Ok a)


{-| An error of your own.
-}
fail : String -> Decoder a
fail reason =
    Decoder (\_ _ _ -> Err (Problem "" reason))


{-| Go on as the value says, to check it or to choose by it.

    port_ : Decoder Int
    port_ =
        int
            |> andThen
                (\n ->
                    if n > 0 && n < 65536 then
                        succeed n

                    else
                        fail "no such port"
                )

-}
andThen : (a -> Decoder b) -> Decoder a -> Decoder b
andThen next (Decoder run) =
    Decoder
        (\text nodes node ->
            case run text nodes node of
                Ok a ->
                    let
                        (Decoder then_) =
                            next a
                    in
                    then_ text nodes node

                Err problem ->
                    Err problem
        )


{-| -}
map : (a -> b) -> Decoder a -> Decoder b
map f (Decoder run) =
    Decoder
        (\text nodes node ->
            case run text nodes node of
                Ok a ->
                    Ok (f a)

                Err problem ->
                    Err problem
        )


{-| Several decoders of the same value, such as of its fields.

    map2 Point (field "x" float) (field "y" float)

-}
map2 : (a -> b -> c) -> Decoder a -> Decoder b -> Decoder c
map2 f a b =
    apply b (map f a)


apply : Decoder a -> Decoder (a -> b) -> Decoder b
apply (Decoder run) (Decoder function) =
    Decoder
        (\text nodes node ->
            case function text nodes node of
                Ok f ->
                    case run text nodes node of
                        Ok a ->
                            Ok (f a)

                        Err problem ->
                            Err problem

                Err problem ->
                    Err problem
        )


{-| -}
map3 : (a -> b -> c -> d) -> Decoder a -> Decoder b -> Decoder c -> Decoder d
map3 f a b c =
    apply c (map2 f a b)


{-| -}
map4 : (a -> b -> c -> d -> e) -> Decoder a -> Decoder b -> Decoder c -> Decoder d -> Decoder e
map4 f a b c d =
    apply d (map3 f a b c)


{-| -}
map5 : (a -> b -> c -> d -> e -> f) -> Decoder a -> Decoder b -> Decoder c -> Decoder d -> Decoder e -> Decoder f
map5 f a b c d e =
    apply e (map4 f a b c d)


{-| -}
map6 : (a -> b -> c -> d -> e -> f -> g) -> Decoder a -> Decoder b -> Decoder c -> Decoder d -> Decoder e -> Decoder f -> Decoder g
map6 f a b c d e g =
    apply g (map5 f a b c d e)


{-| -}
map7 : (a -> b -> c -> d -> e -> f -> g -> h) -> Decoder a -> Decoder b -> Decoder c -> Decoder d -> Decoder e -> Decoder f -> Decoder g -> Decoder h
map7 f a b c d e g h =
    apply h (map6 f a b c d e g)


{-| -}
map8 : (a -> b -> c -> d -> e -> f -> g -> h -> i) -> Decoder a -> Decoder b -> Decoder c -> Decoder d -> Decoder e -> Decoder f -> Decoder g -> Decoder h -> Decoder i
map8 f a b c d e g h i =
    apply i (map7 f a b c d e g h)



-- THE INDEX


size : String -> Int
size =
    Elm.Kernel.String.byteLength


validBytes : String -> Int
validBytes =
    Elm.Kernel.Bytes.valid


sliceBytes : String -> Int -> Int -> String
sliceBytes =
    Elm.Kernel.Bytes.slice


parse : String -> String
parse =
    Elm.Kernel.Host.jsonParse


problemAt : Int -> Int
problemAt =
    Elm.Kernel.Host.jsonProblem


problemIs : Int -> String
problemIs =
    Elm.Kernel.Host.jsonReason


{-| 0 null, 1 a Bool, 2 a whole number, 3 another, 4 a string, 5 one with escapes, 6 an array, 7 an object.
-}
kindOf : String -> Int -> Int
kindOf =
    Elm.Kernel.Host.jsonKind


after : String -> Int -> Int
after =
    Elm.Kernel.Host.jsonNext


find : String -> String -> Int -> String -> Int
find =
    Elm.Kernel.Host.jsonFind


textOf : String -> String -> Int -> String
textOf =
    Elm.Kernel.Host.jsonText


boolOf : String -> Int -> Bool
boolOf =
    Elm.Kernel.Host.jsonBool


fits : String -> String -> Int -> Bool
fits =
    Elm.Kernel.Host.jsonFits


intOf : String -> String -> Int -> Int
intOf =
    Elm.Kernel.Host.jsonInt


pushString : String -> String -> String
pushString =
    Elm.Kernel.Host.jsonPushString


floatOf : String -> String -> Int -> Float
floatOf =
    Elm.Kernel.Host.jsonFloat
