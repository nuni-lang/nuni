-- expect: reject types
-- expect-region: 39:17-39:20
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
    (Just "s53")


v4 : U -> Bool
v4 p3 =
    let
        l5 =
            case (B ({ a = 3, b = "s29" }).b) of
                A n6 ->
                    ({ a = 22, b = "s16" }).a

                B s7 ->
                    ((List.length []) + (List.length []))

                C ->
                    80
    in
    ((l5 + l5) < l5)


v10 p8 p9 =
    if p8 then
        case (A "x") of
            A n11 ->
                (n11 :: [ 22, 29 ])

            B s12 ->
                []

            C ->
                (({ a = 83, b = "s8" }).a :: [])

    else
        (38 :: [ 8, 20 ])


v15 p13 p14 =
    ({ p13 | a = 40 }).b


v17 : List Int -> Maybe String
v17 p16 =
    let
        l18 =
            p16
    in
    (Just ("s3" ++ "s21"))
