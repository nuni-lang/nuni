-- expect: reject types
-- expect-region: 31:17-31:20
module Main exposing (..)


type U
    = A Int
    | B String
    | C


type alias R =
    { a : Int
    , b : String
    }


v3 : Int -> R -> U
v3 p1 p2 =
    case (Just (String.fromInt p1)) of
        Just x4 ->
            (A 26)

        Nothing ->
            if ((List.length []) < p1) then
                C

            else
                C


v7 p5 p6 =
    { a = (18 + "x"), b = p6 }


v8 : U
v8 =
    case (A 38) of
        A n9 ->
            (v3 ({ a = n9, b = "s45" }).a { a = 63, b = "s80" })

        B s10 ->
            (B "s95")

        C ->
            case C of
                A n11 ->
                    (v3 (26 + 91) (v7 "s27" "s16"))

                B s12 ->
                    (A 84)

                C ->
                    (v3 56 { a = 25, b = "s86" })


v15 : Bool -> Maybe String -> U
v15 p13 p14 =
    C


v16 =
    ((String.length "s16") == (String.length "s63"))


v17 : Maybe String
v17 =
    let
        l18 =
            ((3 + 33) :: [])
    in
    if v16 then
        (Just ({ a = 37, b = "s31" }).b)

    else
        (Just "s51")
