-- expect: reject types
-- expect-region: 39:43-39:46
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
        let
            l4 =
                ((82 + 89) < (89 + 7))
        in
        case Nothing of
            Just x5 ->
                "s80"

            Nothing ->
                ((String.fromInt 93) ++ ("s60" ++ "s67"))

    else
        "s48"


v6 : String
v6 =
    "s45"


v9 p7 p8 =
    if (({ a = 39, b = "s51" }).a < (56 + "x")) then
        ((3 + 33) < 80)

    else
        True


v12 p10 p11 =
    let
        l13 =
            p11
    in
    if (v9 C [ 95, p11 ]) then
        if False then
            { a = ({ a = l13, b = "s38" }).a, b = v6 }

        else
            if ((String.length "s89") < 21) then
                { a = ({ a = 95, b = "s2" }).a, b = (v3 True []) }

            else
                { a = p11, b = v6 }

    else
        if (v9 C []) then
            { a = l13, b = ({ a = l13, b = "s13" }).b }

        else
            case (Just v6) of
                Just x14 ->
                    { a = 98, b = (String.fromInt 89) }

                Nothing ->
                    { a = 55, b = "s77" }


v16 : String -> Maybe String
v16 p15 =
    let
        l17 =
            if (not (67 < 31)) then
                (List.length (2 :: []))

            else
                (String.length (String.fromInt 29))
    in
    Nothing


v20 : Int -> Maybe String -> R
v20 p18 p19 =
    { a = (String.length "s94"), b = (String.fromInt p18) }


v22 p21 =
    if (v9 (A 33) (p21 :: [])) then
        case (B v6) of
            A n23 ->
                (v16 ({ a = 59, b = "s0" }).b)

            B s24 ->
                (Just (v3 False []))

            C ->
                Nothing

    else
        (v16 v6)
