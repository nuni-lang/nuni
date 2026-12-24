-- expect: reject types
-- expect-region: 22:35-22:36
module Main exposing (..)


type U
    = A Int
    | B String
    | C


type alias R =
    { a : Int
    , b : String
    }


v1 : Maybe String
v1 =
    case (Just "s14") of
        Just x2 ->
            let
                l3 =
                    (not (True && 1))
            in
            if l3 then
                (Just "s86")

            else
                (Just x2)

        Nothing ->
            (Just "s19")


v6 p4 p5 =
    80


v8 p7 =
    ({ a = 48, b = "s56" }).b
