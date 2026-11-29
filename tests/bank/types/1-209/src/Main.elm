-- expect: reject types
-- expect-region: 34:34-34:37
module Main exposing (..)


type U
    = A Int
    | B String
    | C


type alias R =
    { a : Int
    , b : String
    }


v2 p1 =
    case (A (List.length [])) of
        A n3 ->
            ((String.length "s58") :: [])

        B s4 ->
            []

        C ->
            [ (63 + 6), p1 ]


v6 p5 =
    case Nothing of
        Just x7 ->
            { a = 80, b = x7 }

        Nothing ->
            case (B ({ a = (92 + "x"), b = "s73" }).b) of
                A n8 ->
                    { a = (String.length "s44"), b = (String.fromInt n8) }

                B s9 ->
                    { a = (String.length s9), b = ("s36" ++ s9) }

                C ->
                    { a = (89 + 99), b = "s62" }


v11 p10 =
    p10
