-- expect: reject types
-- expect-region: 22:21-22:22
module Main exposing (..)


type U
    = A Int
    | B String
    | C


type alias R =
    { a : Int
    , b : String
    }


v2 : List Int -> Maybe String
v2 p1 =
    let
        l3 =
            p1
    in
    (Just ("s67" ++ 1))


v5 p4 =
    (Just "s54")


v8 : U -> Bool -> R
v8 p6 p7 =
    case (A (6 + 64)) of
        A n9 ->
            case p6 of
                A n11 ->
                    { a = 17, b = "s39" }

                B s12 ->
                    { a = 61, b = ({ a = n9, b = "s46" }).b }

                C ->
                    { a = (String.length "s27"), b = "s1" }

        B s10 ->
            { a = ({ a = 80, b = s10 }).a, b = ("s95" ++ s10) }

        C ->
            if False then
                { a = 31, b = ({ a = 91, b = "s88" }).b }

            else
                { a = 27, b = (String.fromInt 7) }
