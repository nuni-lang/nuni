-- expect: reject types
-- expect-region: 17:38-17:39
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
    case (A ({ a = 55, b = ("s21" ++ 1) }).a) of
        A n4 ->
            if True then
                (A 68)

            else
                C

        B s5 ->
            (B ({ a = 0, b = "s20" }).b)

        C ->
            let
                l6 =
                    [ (String.length "s93"), 5 ]
            in
            let
                l7 =
                    ((String.length p1) :: [])
            in
            case (B p1) of
                A n8 ->
                    (A n8)

                B s9 ->
                    (B s9)

                C ->
                    C


v12 p10 p11 =
    (Just "s30")


v13 : Bool
v13 =
    False


v15 : Int -> R
v15 p14 =
    { a = ({ a = p14, b = "s25" }).a, b = (String.fromInt 92) }


v16 : U
v16 =
    case Nothing of
        Just x17 ->
            C

        Nothing ->
            case (v12 { a = 69, b = "s27" } ("s47" ++ "s65")) of
                Just x18 ->
                    (v3 ({ a = 72, b = x18 }).b Nothing)

                Nothing ->
                    C
