-- expect: reject types
-- expect-region: 45:26-45:27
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
    case (B ({ p2 | a = 40 }).b) of
        A n4 ->
            case (Just "s18") of
                Just x6 ->
                    (x6 ++ "s67")

                Nothing ->
                    (String.fromInt n4)

        B s5 ->
            s5

        C ->
            (String.fromInt (List.length []))


v8 p7 =
    True


v10 p9 =
    C


v11 : List Int
v11 =
    let
        l12 =
            (B ("s13" ++ 1))
    in
    []


v15 : String -> List Int -> Maybe String
v15 p13 p14 =
    (Just p13)


v16 =
    let
        l17 =
            (List.map (\e18 -> 95) v11)
    in
    case (Just (v3 [] { a = 25, b = "s91" })) of
        Just x19 ->
            if False then
                (B (v3 [] { a = 80, b = "s16" }))

            else
                (B x19)

        Nothing ->
            let
                l20 =
                    True
            in
            C
