-- expect: reject syntax
module Main exposing (..)


type U
    = A Int
    | B String
    | C


type alias R =
    { a : Int
    , b : String
    }


v2 : R -> R
v2 p1 =
    p1


v5 : Maybe String -> R -> Int
v5 p3 p4 =
    (String.length "s27")


v6 =
    case (A 52) of
        A n7 ->
            case (A ({ a = 75, b = "s38" }).a) of
                A n9 ->
                    n7

                B s10 ->
                    n7

                C ->
                    n7

        B s8 ->
            case (B (String.fromInt 82)) of
                A n11 ->
                    (String.length (s8 ++ "s27"))

                B s12 ->
                    (String.length "s27")

                C ->
                    44

        C -
            (v5 (Just "s52") (v2 { a = 68, b = "s7" }))


v14 p13 =
    if ((20 + 44) == v6) then
        case C of
            A n15 ->
                (True && True)

            B s16 ->
                (v6 == 41)

            C ->
                True

    else
        (False && True)


v18 p17 =
    (A (List.length []))


v20 : Bool -> List Int
v20 p19 =
    []
