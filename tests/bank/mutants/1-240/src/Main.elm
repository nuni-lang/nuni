-- expect: reject types
-- expect-region: 37:17-37:25
module Main exposing (..)


type U
    = A Int
    | B String
    | C


type alias R =
    { a : Int
    , b : String
    }


v3 : List Int -> R -> Maybe String
v3 p1 p2 =
    Nothing


v5 p4 =
    ({ a = 19, b = "s24" }).a


v6 : R
v6 =
    case (A (v5 [])) of
        A n7 ->
            { a = (String.length "s9"), b = (String.fromInt 27) }

        B s8 ->
            let
                l9 =
                    C
            in
            case (Just) of
                Just x10 ->
                    { a = 8, b = ({ a = 8, b = "s77" }).b }

                Nothing ->
                    { a = (String.length "s26"), b = s8 }

        C ->
            { a = (String.length "s63"), b = ("s36" ++ "s92") }
