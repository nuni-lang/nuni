-- expect: reject types
-- expect-region: 33:55-33:58
module Main exposing (..)


type U
    = A Int
    | B String
    | C


type alias R =
    { a : Int
    , b : String
    }


v2 p1 =
    ({ a = 19, b = "s24" }).a


v3 : R
v3 =
    case (A (v2 [])) of
        A n4 ->
            { a = (String.length "s9"), b = (String.fromInt 27) }

        B s5 ->
            let
                l6 =
                    C
            in
            case (Just ("s48" ++ s5)) of
                Just x7 ->
                    { a = (55 + 77), b = ({ a = (41 + "x"), b = "s26" }).b }

                Nothing ->
                    { a = 18, b = s5 }

        C ->
            let
                l8 =
                    []
            in
            { a = (v2 []), b = (String.fromInt 35) }


v9 : Bool
v9 =
    True


v12 : U -> Bool -> R
v12 p10 p11 =
    case (A (v2 [])) of
        A n13 ->
            if ((False && p11) && v9) then
                { a = n13, b = (String.fromInt n13) }

            else
                { a = n13, b = "s79" }

        B s14 ->
            let
                l15 =
                    []
            in
            if (not (45 < 28)) then
                { a = (v2 []), b = (v3).b }

            else
                { a = (v3).a, b = "s16" }

        C ->
            if (60 < (String.length "s48")) then
                v3

            else
                v3


v18 p16 p17 =
    if (v9 && (77 == 89)) then
        let
            l19 =
                [ 64, 78 ]
        in
        ((String.length "s75") < 51)

    else
        case Nothing of
            Just x20 ->
                v9

            Nothing ->
                False


v22 : R -> Int
v22 p21 =
    if False then
        (v3).a

    else
        case (Just "s6") of
            Just x23 ->
                29

            Nothing ->
                (v2 (List.map (\e24 -> 89) []))


v27 : R -> Int -> Int
v27 p25 p26 =
    if (86 == p26) then
        let
            l28 =
                "s4"
        in
        case C of
            A n29 ->
                (v3).a

            B s30 ->
                37

            C ->
                p26

    else
        case (B "s91") of
            A n31 ->
                p26

            B s32 ->
                (List.length (p26 :: []))

            C ->
                (List.length (List.map (\e33 -> 94) []))
