-- expect: reject types
-- expect-region: 58:21-58:22
module Main exposing (..)


type U
    = A Int
    | B String
    | C


type alias R =
    { a : Int
    , b : String
    }


v2 : Bool -> Bool
v2 p1 =
    p1


v4 : Int -> List Int
v4 p3 =
    []


v5 =
    False


v8 : U -> Bool -> Bool
v8 p6 p7 =
    if (v2 (not False)) then
        let
            l9 =
                p6
        in
        case C of
            A n10 ->
                (p7 && p7)

            B s11 ->
                True

            C ->
                v5

    else
        case Nothing of
            Just x12 ->
                (8 < (List.length []))

            Nothing ->
                p7


v15 : Bool -> U -> Maybe String
v15 p13 p14 =
    (Just ("s15" ++ 1))


v17 : U -> String
v17 p16 =
    case Nothing of
        Just x18 ->
            ({ a = 36, b = "s10" }).b

        Nothing ->
            case (v15 (v2 v5) (B "s49")) of
                Just x19 ->
                    ({ a = 94, b = "s49" }).b

                Nothing ->
                    ({ a = 73, b = "s58" }).b
