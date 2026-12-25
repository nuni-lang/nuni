-- expect: reject types
-- expect-region: 27:24-27:27
module Main exposing (..)


type U
    = A Int
    | B String
    | C


type alias R =
    { a : Int
    , b : String
    }


v2 : R -> List Int
v2 p1 =
    []


v4 p3 =
    ({ a = 19, b = "s24" }).a


v5 : R
v5 =
    case (A (v4 ([] ++ "x"))) of
        A n6 ->
            { a = (String.length "s9"), b = (String.fromInt 27) }

        B s7 ->
            let
                l8 =
                    C
            in
            case (Just ("s48" ++ s7)) of
                Just x9 ->
                    { a = (55 + 77), b = ({ a = 41, b = "s26" }).b }

                Nothing ->
                    { a = 18, b = s7 }

        C ->
            let
                l10 =
                    []
            in
            { a = (v4 []), b = (String.fromInt 35) }


v11 : Bool
v11 =
    True


v14 : U -> Bool -> R
v14 p12 p13 =
    case (A (v4 [])) of
        A n15 ->
            if ((False && p13) && v11) then
                { a = n15, b = (String.fromInt n15) }

            else
                { a = n15, b = "s79" }

        B s16 ->
            let
                l17 =
                    []
            in
            if (not (45 < 28)) then
                { a = (v4 []), b = (v5).b }

            else
                { a = (v5).a, b = "s16" }

        C ->
            if (60 < (String.length "s48")) then
                v5

            else
                v5
