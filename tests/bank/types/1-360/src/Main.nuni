-- expect: reject types
-- expect-region: 34:67-34:68
module Main exposing (..)


type U
    = A Int
    | B String
    | C


type alias R =
    { a : Int
    , b : String
    }


v2 : U -> Maybe String
v2 p1 =
    (Just "s79")


v3 : String
v3 =
    if (18 < (String.length "s45")) then
        if False then
            let
                l4 =
                    "s31"
            in
            ({ a = 89, b = "s16" }).b

        else
            case (A 84) of
                A n5 ->
                    (("s56" ++ "s58") ++ ({ a = n5, b = ("s67" ++ 1) }).b)

                B s6 ->
                    s6

                C ->
                    (({ a = 23, b = "s45" }).b ++ ({ a = 40, b = "s3" }).b)

    else
        ({ a = 63, b = "s31" }).b


v8 : Int -> U
v8 p7 =
    (B ({ a = 20, b = v3 }).b)
