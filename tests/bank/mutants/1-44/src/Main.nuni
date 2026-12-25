-- expect: reject types
-- expect-region: 80:21-80:28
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
    if False then
        "s92"

    else
        case (Just "s19") of
            Just x4 ->
                (x4 ++ ({ a = p2, b = x4 }).b)

            Nothing ->
                ({ a = 53, b = "s89" }).b


v5 : Bool
v5 =
    case (B (v3 [] 92)) of
        A n6 ->
            False

        B s7 ->
            ((List.length []) < (String.length "s55"))

        C ->
            case (Just "s59") of
                Just x8 ->
                    ((List.length []) == (List.length []))

                Nothing ->
                    False


v11 p9 p10 =
    case (Just "s32") of
        Just x12 ->
            if v5 then
                (List.map (\e13 -> (37 + 22)) [])

            else
                []

        Nothing ->
            case (Just (v3 [] 0)) of
                Just x14 ->
                    (List.map (\e15 -> e15) (List.map (\e16 -> p10) []))

                Nothing ->
                    (List.map (\e17 -> (32 + e17)) [ p10, 13 ])


v19 p18 =
    51


v22 p20 p21 =
    case C of
        A n23 ->
            Nothing

        B s24 ->
            case (B "s92") of
                A n25 ->
                    (Just)

                B s26 ->
                    Nothing

                C ->
                    (Just ({ a = 83, b = "s9" }).b)

        C ->
            (Just "s61")


v28 p27 =
    ((String.fromInt 61) ++ p27)
