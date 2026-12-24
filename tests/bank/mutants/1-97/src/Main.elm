-- expect: reject patterns
-- expect-region: 62:17-62:24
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
    if (False && (83 < 59)) then
        if False then
            (B (String.fromInt 42))

        else
            C

    else
        case C of
            A n2 ->
                C

            B s3 ->
                (A (37 + 5))

            C ->
                (A 99)


v4 =
    (String.length (String.fromInt 75))


v7 p5 p6 =
    case C of
        A n8 ->
            case (B ("s97" ++ "s34")) of
                A n10 ->
                    False

                B s11 ->
                    False

                C ->
                    False

        B s9 ->
            case (Just s9) of
                Just x12 ->
                    (p5 < p5)

                Nothing ->
                    False

                Nothing ->
                    False

        C ->
            (not (not True))


v15 : String -> Maybe String -> Maybe String
v15 p13 p14 =
    p14


v17 : U -> Maybe String
v17 p16 =
    if (not (v7 7 v4)) then
        (Just ({ a = 63, b = "s32" }).b)

    else
        (Just ({ a = 6, b = "s5" }).b)


v20 p18 p19 =
    p19


v22 p21 =
    Nothing
