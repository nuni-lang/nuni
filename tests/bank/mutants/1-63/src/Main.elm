-- expect: reject types
-- expect-region: 38:14-38:23
module Main exposing (..)


type U
    = A Int
    | B String
    | C


type alias R =
    { a : Int
    , b : String
    }


v3 : Maybe String -> Maybe String -> String
v3 p1 p2 =
    let
        l4 =
            (A 28)
    in
    let
        l5 =
            (A 50)
    in
    case (B "s24") of
        A n6 ->
            (String.fromInt (String.length "s63"))

        B s7 ->
            if (not (False && True)) then
                (s7 ++ s7)

            else
                "s78"

        C ->
            ({ a = 6 }).b


v10 : R -> Maybe String -> Int
v10 p8 p9 =
    (String.length ("s80" ++ "s97"))


v12 p11 =
    { p11 | a = ({ p11 | a = 61 }).a }


v15 p13 p14 =
    if (not True) then
        let
            l16 =
                C
        in
        case l16 of
            A n17 ->
                { a = n17, b = "s27" }

            B s18 ->
                { a = 86, b = "s86" }

            C ->
                (v12 { a = 27, b = "s82" })

    else
        { a = 23, b = (String.fromInt 39) }


v19 : Int
v19 =
    70


v22 : Bool -> String -> Bool
v22 p20 p21 =
    if ((not p20) && p20) then
        if ((v10 { a = v19, b = "s97" } Nothing) < ({ a = 55, b = "s91" }).a) then
            ((v10 { a = v19, b = "s9" } Nothing) == v19)

        else
            ((True && False) && (v19 == 68))

    else
        case (A v19) of
            A n23 ->
                (not (4 < 89))

            B s24 ->
                p20

            C ->
                p20


v26 p25 =
    (v22 (v22 False "s49") (v3 Nothing Nothing))
