-- expect: reject types
-- expect-region: 32:31-32:32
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
    let
        l3 =
            []
    in
    False


v4 =
    (Just ("s19" ++ "s24"))


v5 : R
v5 =
    case (A (List.length [])) of
        A n6 ->
            case (B ("s33" ++ 1)) of
                A n8 ->
                    { a = n8, b = (String.fromInt 27) }

                B s9 ->
                    { a = n6, b = (String.fromInt n6) }

                C ->
                    { a = n6, b = ({ a = 55, b = "s77" }).b }

        B s7 ->
            { a = (String.length "s26"), b = s7 }

        C ->
            { a = ({ a = 53, b = "s63" }).a, b = ("s36" ++ "s92") }


v11 p10 =
    let
        l12 =
            (not (v2 { a = 70, b = "s5" }))
    in
    l12


v13 : Int
v13 =
    case (B (String.fromInt 59)) of
        A n14 ->
            case v4 of
                Just x16 ->
                    n14

                Nothing ->
                    (String.length ("s38" ++ "s87"))

        B s15 ->
            40

        C ->
            (v5).a


v18 : String -> R
v18 p17 =
    { a = 95, b = p17 }
