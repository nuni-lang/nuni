-- expect: reject patterns
-- expect-region: 87:5-100:23
module Main exposing (..)


type U
    = A Int
    | B String
    | C


type alias R =
    { a : Int
    , b : String
    }


v3 : U -> Bool -> U
v3 p1 p2 =
    if p2 then
        case Nothing of
            Just x4 ->
                p1

            Nothing ->
                p1

    else
        p1


v5 : Int
v5 =
    (String.length ("s57" ++ "s30"))


v7 : Bool -> R
v7 p6 =
    { a = (1 + 86), b = "s86" }


v10 p8 p9 =
    let
        l11 =
            (v3 C (83 < v5))
    in
    case l11 of
        A n12 ->
            let
                l14 =
                    (B (p8 ++ p8))
            in
            (v3 (v3 C True) True)

        B s13 ->
            C

        C ->
            (B "s24")


v15 : R
v15 =
    case (B "s25") of
        A n16 ->
            { a = (n16 + 85), b = ("s83" ++ "s10") }

        B s17 ->
            if True then
                { a = 48, b = s17 }

            else
                { a = (String.length "s21"), b = ({ a = 5, b = s17 }).b }

        C ->
            { a = (String.length "s63"), b = ("s36" ++ "s92") }


v19 p18 =
    let
        l20 =
            (not True)
    in
    ((List.length []) < v5)


v21 : Int
v21 =
    case (v10 ("s18" ++ "s17") Nothing) of
        B s23 ->
            24

        C ->
            case C of
                A n25 ->
                    n25

                B s26 ->
                    63

                C ->
                    v5
