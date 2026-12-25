-- expect: reject patterns
-- expect-region: 72:9-72:14
module Main exposing (..)


type U
    = A Int
    | B String
    | C


type alias R =
    { a : Int
    , b : String
    }


v2 : List Int -> String
v2 p1 =
    if (not (55 == 82)) then
        case (Just "s30") of
            Just x3 ->
                (x3 ++ x3)

            Nothing ->
                (String.fromInt 37)

    else
        ((String.fromInt 55) ++ "s81")


v6 : Int -> U -> Maybe String
v6 p4 p5 =
    if False then
        Nothing

    else
        Nothing


v8 p7 =
    Nothing


v11 : Maybe String -> R -> Int
v11 p9 p10 =
    (String.length "s27")


v12 =
    case (A 52) of
        A n13 ->
            case (A ({ a = 75, b = "s38" }).a) of
                A n15 ->
                    n13

                B s16 ->
                    n13

                C ->
                    n13

        B s14 ->
            case (B ("s84" ++ "s17")) of
                A n17 ->
                    (v11 (Just "s0") { a = 37, b = "s27" })

                B s18 ->
                    44

                C ->
                    ({ a = 3, b = "s91" }).a

        B s14 ->
            case (B ("s84" ++ "s17")) of
                A n17 ->
                    (v11 (Just "s0") { a = 37, b = "s27" })

                B s18 ->
                    44

                C ->
                    ({ a = 3, b = "s91" }).a

        C ->
            68
