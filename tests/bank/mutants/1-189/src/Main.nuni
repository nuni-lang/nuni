-- expect: reject types
-- expect-region: 26:17-26:27
module Main exposing (..)


type U
    = A Int
    | B String
    | C


type alias R =
    { a : Int
    , b : String
    }


v1 : U
v1 =
    C


v3 : U -> Maybe String
v3 p2 =
    if (not True) then
        case (B "s24") of
            A n4 ->
                v8 Nothing

            B s5 ->
                (Just ({ a = 49, b = "s32" }).b)

            C ->
                (Just ({ a = 19, b = "s49" }).b)

    else
        case (Just ("s58" ++ "s65")) of
            Just x6 ->
                Nothing

            Nothing ->
                Nothing


v8 p7 =
    case (Just ({ a = 6, b = "s81" }).b) of
        Just x9 ->
            case (Just x9) of
                Just x10 ->
                    { a = 21, b = x9 }

                Nothing ->
                    { a = 87, b = ({ a = 15, b = "s92" }).b }

        Nothing ->
            case (B (String.fromInt 80)) of
                A n11 ->
                    { a = 50, b = ({ a = n11, b = "s53" }).b }

                B s12 ->
                    { a = 41, b = s12 }

                C ->
                    { a = (89 + 99), b = "s62" }


v14 p13 =
    p13


v17 p15 p16 =
    let
        l18 =
            (List.length [ 59, 23 ])
    in
    { a = ({ a = 7, b = p15 }).a, b = (String.fromInt l18) }


v20 : String -> String
v20 p19 =
    p19


v21 : List Int
v21 =
    if (68 == (26 + 41)) then
        (List.map (\e22 -> (List.length [])) (55 :: []))

    else
        []
