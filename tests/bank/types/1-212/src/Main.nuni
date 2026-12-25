-- expect: reject types
-- expect-region: 24:37-24:40
module Main exposing (..)


type U
    = A Int
    | B String
    | C


type alias R =
    { a : Int
    , b : String
    }


v1 =
    case (B ({ a = 3, b = "s29" }).b) of
        A n2 ->
            case (B (String.fromInt n2)) of
                A n4 ->
                    (A n2)

                B s5 ->
                    (A ({ a = (n2 + "x"), b = "s68" }).a)

                C ->
                    C

        B s3 ->
            C

        C ->
            let
                l6 =
                    Nothing
            in
            (A (String.length "s19"))


v7 : R
v7 =
    if ((66 < 25) && (33 < 22)) then
        if False then
            case (Just ("s83" ++ "s10")) of
                Just x8 ->
                    { a = 30, b = ("s48" ++ x8) }

                Nothing ->
                    { a = (String.length "s8"), b = (String.fromInt 7) }

        else
            case (A (String.length "s40")) of
                A n9 ->
                    { a = n9, b = ({ a = n9, b = "s44" }).b }

                B s10 ->
                    { a = 2, b = (String.fromInt 35) }

                C ->
                    { a = 64, b = ("s54" ++ "s26") }

    else
        if ((String.length "s6") < (List.length [])) then
            case v1 of
                A n11 ->
                    { a = n11, b = ("s18" ++ "s17") }

                B s12 ->
                    { a = (27 + 72), b = ({ a = 74, b = s12 }).b }

                C ->
                    { a = (String.length "s40"), b = (String.fromInt 27) }

        else
            if False then
                { a = ({ a = 80, b = "s18" }).a, b = ({ a = 9, b = "s14" }).b }

            else
                { a = (String.length "s45"), b = ("s65" ++ "s55") }


v13 =
    (v7).b


v16 : R -> Int -> Int
v16 p14 p15 =
    let
        l17 =
            False
    in
    (String.length v13)


v20 : Maybe String -> String -> Bool
v20 p18 p19 =
    (not False)
