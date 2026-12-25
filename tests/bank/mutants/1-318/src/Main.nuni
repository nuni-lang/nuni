-- expect: reject patterns
-- expect-region: 47:17-47:18
module Main exposing (..)


type U
    = A Int
    | B String
    | C


type alias R =
    { a : Int
    , b : String
    }


v3 : R -> Bool -> R
v3 p1 p2 =
    p1


v5 : U -> Maybe String
v5 p4 =
    (Just "s79")


v6 : String
v6 =
    if (18 < (String.length "s45")) then
        if False then
            let
                l7 =
                    "s31"
            in
            ({ a = 89, b = "s16" }).b

        else
            case (A 84) of
                A n8 ->
                    (("s56" ++ "s58") ++ ({ a = n8, b = "s67" }).b)

                B s9 ->
                    s9

                C ->
                    (({ a = 23, b = "s45" }).b ++ ({ a = 40, b = "s3" }).b)

                C ->
                    (({ a = 23, b = "s45" }).b ++ ({ a = 40, b = "s3" }).b)

    else
        ({ a = 31, b = "s39" }).b


v11 : List Int -> R
v11 p10 =
    { a = ({ a = 33, b = v6 }).a, b = v6 }
