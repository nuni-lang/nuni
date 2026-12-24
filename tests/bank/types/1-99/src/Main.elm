-- expect: reject types
-- expect-region: 26:76-26:79
module Main exposing (..)


type U
    = A Int
    | B String
    | C


type alias R =
    { a : Int
    , b : String
    }


v3 p1 p2 =
    if ((56 == 15) && True) then
        { a = (List.length []), b = p2 }

    else
        case Nothing of
            Just x4 ->
                { a = (37 + 5), b = p2 }

            Nothing ->
                { a = ({ a = 43, b = "s72" }).a, b = (String.fromInt (75 + "x")) }


v7 p5 p6 =
    case C of
        A n8 ->
            (not (True && False))

        B s9 ->
            case (A p6) of
                A n10 ->
                    False

                B s11 ->
                    True

                C ->
                    ((89 == p5) && (not True))

        C ->
            True


v13 : U -> U
v13 p12 =
    (A (List.length []))
