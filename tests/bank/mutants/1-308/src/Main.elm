-- expect: reject names
-- expect-region: 73:1-73:4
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
    if (({ a = 65, b = "s7" }).a == 3) then
        (54 :: [])

    else
        if ((String.length "s6") < (List.length [])) then
            case C of
                A n2 ->
                    []

                B s3 ->
                    (List.map (\e4 -> e4) [ 18, 17 ])

                C ->
                    []

        else
            let
                l5 =
                    C
            in
            ((List.length []) :: [])


v8 : String -> List Int -> Maybe String
v8 p6 p7 =
    (Just p6)


v9 =
    let
        l10 =
            (List.map (\e11 -> 95) v1)
    in
    case (Just ("s31" ++ "s26")) of
        Just x12 ->
            case (A 89) of
                A n13 ->
                    (A (List.length v1))

                B s14 ->
                    (A (56 + 58))

                C ->
                    (B "s67")

        Nothing ->
            C


v16 : R -> String
v16 p15 =
    "s45"


v16 : R -> String
v16 p15 =
    "s45"


v19 p17 p18 =
    if (({ a = 39, b = "s90" }).a < (64 + 77)) then
        ((String.length "s20") == 64)

    else
        True
