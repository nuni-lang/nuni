-- expect: reject types
-- expect-region: 40:42-40:43
module Main exposing (..)


type U
    = A Int
    | B String
    | C


type alias R =
    { a : Int
    , b : String
    }


v3 : String -> R -> String
v3 p1 p2 =
    case C of
        A n4 ->
            let
                l6 =
                    (B p1)
            in
            (p2).b

        B s5 ->
            case (Just ("s50" ++ p1)) of
                Just x7 ->
                    (({ p2 | a = 92 }).b ++ "s22")

                Nothing ->
                    p1

        C ->
            case (Just "s73") of
                Just x8 ->
                    (p2).b

                Nothing ->
                    (("s82" ++ "s73") ++ 1)


v9 : Bool
v9 =
    if False then
        case Nothing of
            Just x10 ->
                False

            Nothing ->
                (64 < 3)

    else
        False


v13 p11 p12 =
    case C of
        A n14 ->
            Nothing

        B s15 ->
            case (B "s92") of
                A n16 ->
                    (Just (String.fromInt 86))

                B s17 ->
                    Nothing

                C ->
                    (Just ({ a = 83, b = "s9" }).b)

        C ->
            (Just "s61")


v19 p18 =
    ((String.fromInt 61) ++ p18)


v20 : Bool
v20 =
    True


v22 : U -> R
v22 p21 =
    { a = 79, b = ("s58" ++ "s24") }
