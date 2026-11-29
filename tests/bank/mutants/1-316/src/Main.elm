-- expect: reject syntax
module Main exposing (..)


type U
    = A Int
    | B String
    | C


type R alias =
    { a : Int
    , b : String
    }


v2 p1 =
    (Just ("s54" ++ "s26"))


v4 : Bool -> U
v4 p3 =
    case (B "s25") of
        A n5 ->
            C

        B s6 ->
            if ((False && p3) && p3) then
                (B ("s87" ++ "s25"))

            else
                (A ({ a = 52, b = s6 }).a)

        C ->
            (B "s18")


v9 : R -> String -> Maybe String
v9 p7 p8 =
    let
        l10 =
            [ ({ p7 | a = 26 }).a, ({ p7 | a = 27 }).a ]
    in
    (Just p8)


v11 =
    { a = (String.length "s25"), b = "s60" }


v14 : Maybe String -> String -> Bool
v14 p12 p13 =
    (not False)
