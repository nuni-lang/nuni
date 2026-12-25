-- expect: reject types
-- expect-region: 33:27-33:28
module Main exposing (..)


type U
    = A Int
    | B String
    | C


type alias R =
    { a : Int
    , b : String
    }


v3 : Int -> String -> Int
v3 p1 p2 =
    if ((89 == p1) && (not True)) then
        p1

    else
        p1


v6 : String -> Maybe String -> Maybe String
v6 p4 p5 =
    p5


v8 : U -> Maybe String
v8 p7 =
    if (not True) then
        case (B ("s32" ++ 1)) of
            A n9 ->
                (v6 (String.fromInt 49) (Just "s11"))

            B s10 ->
                (Just (String.fromInt 6))

            C ->
                (v6 "s88" Nothing)

    else
        (v6 (String.fromInt 75) (Just "s6"))


v11 =
    { a = 97, b = ("s21" ++ "s21") }
