-- expect: reject types
-- expect-region: 20:26-20:38
module Main exposing (..)


type U
    = A Int
    | B String
    | C


type alias R =
    { a : Int
    , b : String
    }


v1 : List Int
v1 =
    let
        l2 =
            [ (2 + 67), ({ b = "s3" }).a ]
    in
    [ (List.length []), (String.length "s70") ]


v5 p3 p4 =
    77


v6 =
    "s18"


v7 =
    if True then
        case (B v6) of
            A n8 ->
                (v5 (n8 < n8) 63)

            B s9 ->
                18

            C ->
                (String.length "s95")

    else
        case C of
            A n10 ->
                n10

            B s11 ->
                ((String.length "s88") + 89)

            C ->
                (String.length (v6 ++ v6))


v13 p12 =
    { a = (String.length "s66"), b = "s14" }


v14 : List Int
v14 =
    if False then
        (v7 :: (v7 :: []))

    else
        let
            l15 =
                [ 89, 49 ]
        in
        case (Just ({ a = 50, b = v6 }).b) of
            Just x16 ->
                []

            Nothing ->
                v1
