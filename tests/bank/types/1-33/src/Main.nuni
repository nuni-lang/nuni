-- expect: reject types
-- expect-region: 27:22-27:25
module Main exposing (..)


type U
    = A Int
    | B String
    | C


type alias R =
    { a : Int
    , b : String
    }


v1 =
    let
        l2 =
            let
                l3 =
                    { a = (List.length []), b = "s15" }
            in
            "s28"
    in
    case (Just l2) of
        Just x4 ->
            (A (80 + "x"))

        Nothing ->
            if False then
                C

            else
                (B ({ a = 81, b = l2 }).b)


v7 p5 p6 =
    "s31"


v8 : Bool
v8 =
    ((False && False) && True)


v10 p9 =
    (40 :: [])


v13 : String -> String -> Bool
v13 p11 p12 =
    case (A 15) of
        A n14 ->
            v8

        B s15 ->
            let
                l16 =
                    (Just p11)
            in
            case v1 of
                A n17 ->
                    (n17 < ({ a = 78, b = "s41" }).a)

                B s18 ->
                    ((v8 && v8) && (not False))

                C ->
                    v8

        C ->
            v8


v19 =
    case (Just (v7 "s28" Nothing)) of
        Just x20 ->
            case v1 of
                A n21 ->
                    x20

                B s22 ->
                    x20

                C ->
                    (({ a = 19, b = "s98" }).b ++ x20)

        Nothing ->
            ({ a = 1, b = "s10" }).b


v25 : Bool -> R -> List Int
v25 p23 p24 =
    let
        l26 =
            Nothing
    in
    case (B ({ p24 | a = 49 }).b) of
        A n27 ->
            case (Just "s65") of
                Just x29 ->
                    []

                Nothing ->
                    []

        B s28 ->
            (v10 { a = 63, b = "s6" })

        C ->
            case C of
                A n30 ->
                    [ (String.length "s21"), 97 ]

                B s31 ->
                    []

                C ->
                    (({ p24 | a = 70 }).a :: (44 :: []))
