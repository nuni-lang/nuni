-- expect: reject types
-- expect-region: 18:21-18:22
module Main exposing (..)


type U
    = A Int
    | B String
    | C


type alias R =
    { a : Int
    , b : String
    }


v3 : R -> U -> Maybe String
v3 p1 p2 =
    (Just ("s37" ++ 1))


v5 : R -> List Int
v5 p4 =
    []


v7 p6 =
    ({ a = 19, b = "s24" }).a


v8 : R
v8 =
    case (A (v7 [])) of
        A n9 ->
            { a = (String.length "s9"), b = (String.fromInt 27) }

        B s10 ->
            let
                l11 =
                    C
            in
            case (Just s10) of
                Just x12 ->
                    { a = 8, b = ({ a = 8, b = "s77" }).b }

                Nothing ->
                    { a = (String.length "s26"), b = s10 }

        C ->
            { a = (String.length "s63"), b = ("s36" ++ "s92") }


v14 p13 =
    let
        l15 =
            (not True)
    in
    ((List.length []) < (v7 []))


v16 : Int
v16 =
    case (B (String.fromInt 59)) of
        A n17 ->
            case Nothing of
                Just x19 ->
                    12

                Nothing ->
                    61

        B s18 ->
            (String.length (String.fromInt 25))

        C ->
            (v8).a


v21 : String -> R
v21 p20 =
    { a = 95, b = p20 }
