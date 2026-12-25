-- expect: reject types
-- expect-region: 31:41-31:42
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
    78


v4 p2 p3 =
    v1


v6 p5 =
    ((String.fromInt 31) ++ ({ a = 82, b = "s4" }).b)


v7 =
    if ((True && False) && True) then
        if ((not True) && (False && True)) then
            (v6 { a = v1, b = ("s48" ++ 1) })

        else
            (v6 { a = v1, b = "s41" })

    else
        ({ a = 15, b = "s13" }).b


v10 : String -> List Int -> R
v10 p8 p9 =
    case C of
        A n11 ->
            { a = n11, b = (p8 ++ p8) }

        B s12 ->
            if ((True && True) && (True && False)) then
                { a = 37, b = ("s18" ++ "s24") }

            else
                { a = (String.length "s4"), b = s12 }

        C ->
            if False then
                { a = 76, b = "s99" }

            else
                { a = 93, b = p8 }


v15 : Int -> U -> Maybe String
v15 p13 p14 =
    if False then
        Nothing

    else
        Nothing
