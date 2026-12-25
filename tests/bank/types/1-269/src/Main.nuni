-- expect: reject types
-- expect-region: 30:43-30:46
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
    if (not True) then
        let
            l4 =
                C
        in
        case l4 of
            A n5 ->
                { a = n5, b = "s27" }

            B s6 ->
                { a = (String.length "s74"), b = ({ a = 31, b = "s96" }).b }

            C ->
                { a = (List.length ([] ++ "x")), b = ("s59" ++ "s23") }

    else
        { a = ({ a = 75, b = "s19" }).a, b = (String.fromInt 48) }


v9 : R -> Bool -> String
v9 p7 p8 =
    case Nothing of
        Just x10 ->
            ((v3 Nothing p8)).b

        Nothing ->
            if True then
                "s68"

            else
                (("s32" ++ "s48") ++ ({ p7 | a = 13 }).b)


v13 : String -> List Int -> R
v13 p11 p12 =
    case C of
        A n14 ->
            (v3 Nothing (False && False))

        B s15 ->
            case (Just "s0") of
                Just x16 ->
                    { a = ({ a = 4, b = s15 }).a, b = ({ a = 44, b = "s37" }).b }

                Nothing ->
                    { a = (78 + 18), b = ({ a = 58, b = "s13" }).b }

        C ->
            case (Just p11) of
                Just x17 ->
                    { a = 83, b = p11 }

                Nothing ->
                    (v3 (Just "s78") (55 < 90))


v19 p18 =
    case (Just (v9 { p18 | a = 20 } False)) of
        Just x20 ->
            x20

        Nothing ->
            ({ p18 | a = 61 }).b
