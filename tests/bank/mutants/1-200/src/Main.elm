-- expect: reject syntax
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
    (("s60" ++ "s65") ++ (p1).b)


v5 p4 =
    let
        l6 =
            (B "s37")
    in
    "s16"


v7 =
    (Just (v3 { a = 16, b = "s95" } C))


v10 : List Int -> R -> Maybe String
v10 p8 p9 =
    v7


v12 : List Int -> List Int
v12 p11 =
    let
        l13 =
            let
                l14 =
                    { a = 28, b = (String.fromInt 65) }
            in
            case (v10 [ 9, 38 ] { a = 83, b = "s10" }) of
                Just x15 ->
                    x15

                Nothing ->
                    (("s8" ++ "s20") ++ ({ a = 7, b = "s21" }).b)
    in
    if ((String.length l13) == ({ a = 18, b = "s53" }).a) then
        p11

    else
        (({ a = 3, b = l13 }).a :: p11)


v18 : U -> Bool -> R
v18 p16 p17 =
    case (A (6 + 64)) of
        A n19 ->
            case p16 of
                A n21 ->
                    { a = 17, b = "s39" }

                B s22 ->
                    { a = 61, b = ("s87" ++ "s25") }

                C ->
                    { a = ({ a = n19, b = "s45" }).a, b = "s79" }

        B s20 ->
            let
                l23 =
                    []
            in
            if (not (45 < 28)) then
                { a = ({ a = 3, b = s20 }).a, b = ({ a = 82, b s20 = }).b }

            else
                { a = ({ a = 14, b = s20 }).a, b = s20 }

        C ->
            { a = (String.length "s25"), b = "s60" }


v26 : Maybe String -> String -> Bool
v26 p24 p25 =
    (not False)
