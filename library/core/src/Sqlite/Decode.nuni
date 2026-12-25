module Sqlite.Decode exposing
    ( Decoder, string, int, float, bool, bytes, nullable
    , required, field
    , succeed, fail, andThen
    , map, map2, map3, map4, map5, map6, map7, map8
    )

{-| Read the rows of `Sqlite.query`.

    type alias Link =
        { id : Int, url : String, note : Maybe String }

    link : Decoder Link
    link =
        succeed Link
            |> required "id" int
            |> required "url" string
            |> required "note" (nullable string)

A row of one column needs no name: `int` reads that of `select count(*) from links`.


# Values

@docs Decoder, string, int, float, bool, bytes, nullable


# Columns

@docs required, field


# Conditions

@docs succeed, fail, andThen


# Combinations

@docs map, map2, map3, map4, map5, map6, map7, map8

-}

import Basics exposing (..)
import Elm.Kernel.Host
import Host exposing (SqlDecoder(..), SqlMistake(..))
import Maybe exposing (Maybe(..))
import Result exposing (Result(..))
import String exposing (String)


{-| How to read a row, or one value of it.
-}
type alias Decoder a =
    SqlDecoder a



-- A decoder is given the rows (runtime/src/sqlite.c), where the row starts, and a column of it, which is
-- -1 for the row as a whole.


expected : String -> String -> Int -> Int -> Result SqlMistake a
expected what rows start column =
    let
        found =
            case kindOf rows (start + max 0 column) of
                0 ->
                    "null"

                1 ->
                    "a whole number"

                2 ->
                    "a number with a fraction"

                3 ->
                    "text"

                4 ->
                    "bytes"

                _ ->
                    "text that is not UTF-8"
    in
    Err (SqlMistake (nameOf rows (max 0 column)) ("expected " ++ what ++ ", but this is " ++ found))


nameOf : String -> Int -> String
nameOf rows column =
    if column < 0 then
        ""

    else
        textAt rows column


{-| -}
string : Decoder String
string =
    SqlDecoder
        (\rows start column ->
            if kindOf rows (start + max 0 column) == 3 then
                Ok (textAt rows (start + max 0 column))

            else
                expected "text" rows start column
        )


{-| -}
int : Decoder Int
int =
    SqlDecoder
        (\rows start column ->
            if kindOf rows (start + max 0 column) == 1 then
                Ok (intAt rows (start + max 0 column))

            else
                expected "a whole number" rows start column
        )


{-| Any number.
-}
float : Decoder Float
float =
    SqlDecoder
        (\rows start column ->
            let
                kind =
                    kindOf rows (start + max 0 column)
            in
            if kind == 2 then
                Ok (floatAt rows (start + max 0 column))

            else if kind == 1 then
                Ok (toFloat (intAt rows (start + max 0 column)))

            else
                expected "a number" rows start column
        )


{-| 1 is `True` and 0 `False`.
-}
bool : Decoder Bool
bool =
    SqlDecoder
        (\rows start column ->
            let
                cell =
                    start + max 0 column
            in
            if kindOf rows cell == 1 && (intAt rows cell == 0 || intAt rows cell == 1) then
                Ok (intAt rows cell == 1)

            else if kindOf rows cell == 1 then
                Err (SqlMistake (nameOf rows (max 0 column)) ("expected 0 or 1, but this is " ++ String.fromInt (intAt rows cell)))

            else
                expected "0 or 1" rows start column
        )


{-| -}
bytes : Decoder Host.Bytes
bytes =
    SqlDecoder
        (\rows start column ->
            if kindOf rows (start + max 0 column) >= 4 then
                Ok (Host.Bytes (textAt rows (start + max 0 column)))

            else
                expected "bytes" rows start column
        )


{-| `Nothing` for `null`.
-}
nullable : Decoder a -> Decoder (Maybe a)
nullable (SqlDecoder run) =
    SqlDecoder
        (\rows start column ->
            if kindOf rows (start + max 0 column) == 0 then
                Ok Nothing

            else
                Result.map Just (run rows start column)
        )


{-| A column, as the next argument of a function: see the example above.
-}
required : String -> Decoder a -> Decoder (a -> b) -> Decoder b
required name decoder function =
    apply (field name decoder) function


{-| One column.
-}
field : String -> Decoder a -> Decoder a
field name (SqlDecoder run) =
    SqlDecoder
        (\rows start _ ->
            let
                column =
                    find rows name
            in
            if column >= 0 then
                run rows start column

            else if column == -1 then
                Err (SqlMistake name "there is no column of this name")

            else
                Err (SqlMistake name "more than one column has this name: give each its own with `as`")
        )


{-| Some value, whatever the row.
-}
succeed : a -> Decoder a
succeed a =
    SqlDecoder (\_ _ _ -> Ok a)


{-| An error of your own.
-}
fail : String -> Decoder a
fail reason =
    SqlDecoder (\rows _ column -> Err (SqlMistake (nameOf rows column) reason))


{-| Go on as the value says, to check it or to choose by it.

    color : Decoder Color
    color =
        string
            |> andThen
                (\name ->
                    case name of
                        "red" ->
                            succeed Red

                        _ ->
                            fail "no such color"
                )

-}
andThen : (a -> Decoder b) -> Decoder a -> Decoder b
andThen next (SqlDecoder run) =
    SqlDecoder
        (\rows start column ->
            case run rows start column of
                Ok a ->
                    let
                        (SqlDecoder then_) =
                            next a
                    in
                    then_ rows start column

                Err mistake ->
                    Err mistake
        )


apply : Decoder a -> Decoder (a -> b) -> Decoder b
apply (SqlDecoder run) (SqlDecoder function) =
    SqlDecoder
        (\rows start column ->
            case function rows start column of
                Ok f ->
                    case run rows start column of
                        Ok a ->
                            Ok (f a)

                        Err mistake ->
                            Err mistake

                Err mistake ->
                    Err mistake
        )


{-| -}
map : (a -> b) -> Decoder a -> Decoder b
map f (SqlDecoder run) =
    SqlDecoder
        (\rows start column ->
            case run rows start column of
                Ok a ->
                    Ok (f a)

                Err mistake ->
                    Err mistake
        )


{-| Several decoders of the same row.

    map2 Tuple.pair (field "url" string) (field "visits" int)

-}
map2 : (a -> b -> c) -> Decoder a -> Decoder b -> Decoder c
map2 f a b =
    apply b (map f a)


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



-- THE ROWS


find : String -> String -> Int
find =
    Elm.Kernel.Host.sqlFind


{-| 0 null, 1 an Int, 2 a Float, 3 text, 4 bytes, 5 text that is not UTF-8.
-}
kindOf : String -> Int -> Int
kindOf =
    Elm.Kernel.Host.sqlKind


intAt : String -> Int -> Int
intAt =
    Elm.Kernel.Host.sqlInt


floatAt : String -> Int -> Float
floatAt =
    Elm.Kernel.Host.sqlFloat


textAt : String -> Int -> String
textAt =
    Elm.Kernel.Host.sqlText
