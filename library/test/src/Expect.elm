module Expect exposing
    ( Expectation, pass, fail, onFail, all
    , equal, notEqual
    , lessThan, atMost, greaterThan, atLeast
    , FloatingPointTolerance(..), within, notWithin
    , ok, err
    )

{-| What a test finds.

The value a test is about comes last, so it can be piped in:

    String.length "four" |> Expect.equal 4


# Expectations

@docs Expectation, pass, fail, onFail, all


# Equality

@docs equal, notEqual


# Order

@docs lessThan, atMost, greaterThan, atLeast


# Floating point

@docs FloatingPointTolerance, within, notWithin


# Results

@docs ok, err

-}

import Test.Expectation exposing (Expectation(..))


{-| What a test has to give: that it passes, or how it fails.
-}
type alias Expectation =
    Test.Expectation.Expectation


{-| Passes, whatever is found.
-}
pass : Expectation
pass =
    Pass


{-| Fails with a message.

    case Decode.decodeString user text of
        Ok found ->
            found.name |> Expect.equal "Ada"

        Err error ->
            Expect.fail (Decode.errorToString error)

-}
fail : String -> Expectation
fail message =
    Fail message


{-| Says something else if the expectation fails.

    Expect.lessThan 100 size
        |> Expect.onFail "the page is too large"

-}
onFail : String -> Expectation -> Expectation
onFail message expectation =
    case expectation of
        Pass ->
            Pass

        Fail _ ->
            Fail message


{-| Passes if every one of the expectations passes for a value. Shows each that fails.

    response
        |> Expect.all
            [ \r -> r.status |> Expect.equal 200
            , \r -> r.body |> Expect.equal "hello"
            ]

-}
all : List (subject -> Expectation) -> subject -> Expectation
all expectations subject =
    case List.filterMap (\expectation -> failure (expectation subject)) expectations of
        [] ->
            Pass

        failures ->
            Fail (String.join "\n\n" failures)


failure : Expectation -> Maybe String
failure expectation =
    case expectation of
        Pass ->
            Nothing

        Fail message ->
            Just message


{-| Passes if the value is the one expected.

    List.reverse [ 1, 2 ] |> Expect.equal [ 2, 1 ]

-}
equal : a -> a -> Expectation
equal expected found =
    if found == expected then
        Pass

    else
        compared "Expect.equal" (Debug.toString expected) (Debug.toString found)


{-| Passes if the value is any but this one.
-}
notEqual : a -> a -> Expectation
notEqual unexpected found =
    if found /= unexpected then
        Pass

    else
        compared "Expect.notEqual" (Debug.toString unexpected) (Debug.toString found)


{-| Passes if the value is less than the one given first.

    1 |> Expect.lessThan 2

-}
lessThan : comparable -> comparable -> Expectation
lessThan limit found =
    if found < limit then
        Pass

    else
        compared "Expect.lessThan" (Debug.toString limit) (Debug.toString found)


{-| Passes if the value is not greater than the one given first.
-}
atMost : comparable -> comparable -> Expectation
atMost limit found =
    if found <= limit then
        Pass

    else
        compared "Expect.atMost" (Debug.toString limit) (Debug.toString found)


{-| Passes if the value is greater than the one given first.
-}
greaterThan : comparable -> comparable -> Expectation
greaterThan limit found =
    if found > limit then
        Pass

    else
        compared "Expect.greaterThan" (Debug.toString limit) (Debug.toString found)


{-| Passes if the value is not less than the one given first.
-}
atLeast : comparable -> comparable -> Expectation
atLeast limit found =
    if found >= limit then
        Pass

    else
        compared "Expect.atLeast" (Debug.toString limit) (Debug.toString found)


{-| How far a `Float` may be from another: by an amount, by a part of it, or by the larger of
the two.
-}
type FloatingPointTolerance
    = Absolute Float
    | Relative Float
    | AbsoluteOrRelative Float Float


{-| Passes if the value is as near the expected one as asked.

    0.1 + 0.2 |> Expect.within (Expect.Absolute 1.0e-9) 0.3

-}
within : FloatingPointTolerance -> Float -> Float -> Expectation
within tolerance expected found =
    if near tolerance expected found then
        Pass

    else
        compared ("Expect.within " ++ Debug.toString tolerance) (String.fromFloat expected) (String.fromFloat found)


{-| Passes if the value is further from the other one than that.
-}
notWithin : FloatingPointTolerance -> Float -> Float -> Expectation
notWithin tolerance unexpected found =
    if near tolerance unexpected found then
        compared ("Expect.notWithin " ++ Debug.toString tolerance) (String.fromFloat unexpected) (String.fromFloat found)

    else
        Pass


near : FloatingPointTolerance -> Float -> Float -> Bool
near tolerance a b =
    let
        by amount =
            a == b || abs (a - b) <= amount

        part ratio =
            ratio * max (abs a) (abs b)
    in
    case tolerance of
        Absolute amount ->
            by amount

        Relative ratio ->
            by (part ratio)

        AbsoluteOrRelative amount ratio ->
            by (max amount (part ratio))


{-| Passes if the result is an `Ok`.
-}
ok : Result x a -> Expectation
ok result =
    case result of
        Ok _ ->
            Pass

        Err _ ->
            Fail (Debug.toString result ++ "\n╷\n│ Expect.ok\n╵")


{-| Passes if the result is an `Err`.
-}
err : Result x a -> Expectation
err result =
    case result of
        Err _ ->
            Pass

        Ok _ ->
            Fail (Debug.toString result ++ "\n╷\n│ Expect.err\n╵")


{-| What was found, how it was compared, and what with.
-}
compared : String -> String -> String -> Expectation
compared how expected found =
    Fail (String.join "\n" [ found, "╷", "│ " ++ how, "╵", expected ])
