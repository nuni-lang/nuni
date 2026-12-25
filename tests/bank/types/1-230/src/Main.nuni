-- expect: reject types
-- expect-region: 20:28-20:31
module Main exposing (..)


type U
    = A Int
    | B String
    | C


type alias R =
    { a : Int
    , b : String
    }


v2 : Maybe String -> List Int
v2 p1 =
    case Nothing of
        Just x3 ->
            ([ 79, 71 ] ++ "x")

        Nothing ->
            []


v4 =
    case C of
        A n5 ->
            ({ a = 24, b = "s38" }).a

        B s6 ->
            if ((List.length []) < (List.length [])) then
                (String.length "s22")

            else
                (String.length "s85")

        C ->
            83


v7 : U
v7 =
    (A 48)


v8 : List Int
v8 =
    let
        l9 =
            if ((4 + 5) < 11) then
                []

            else
                (List.map (\e10 -> 44) (v2 Nothing))
    in
    let
        l11 =
            Nothing
    in
    []


v12 : R
v12 =
    { a = (List.length []), b = (String.fromInt v4) }


v13 : Int
v13 =
    case v7 of
        A n14 ->
            17

        B s15 ->
            ({ a = 74, b = s15 }).a

        C ->
            v4
