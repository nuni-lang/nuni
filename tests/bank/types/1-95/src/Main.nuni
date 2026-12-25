-- expect: reject types
-- expect-region: 47:33-47:36
module Main exposing (..)


type U
    = A Int
    | B String
    | C


type alias R =
    { a : Int
    , b : String
    }


v2 : Int -> U
v2 p1 =
    if (False && (59 < p1)) then
        C

    else
        C


v4 : Maybe String -> Bool
v4 p3 =
    True


v6 p5 =
    (p5).b


v8 p7 =
    { a = (List.length []), b = (String.fromInt 73) }


v9 =
    case C of
        A n10 ->
            ({ a = 63, b = "s97" }).a

        B s11 ->
            51

        C ->
            ((List.length []) + "x")


v12 : String
v12 =
    case Nothing of
        Just x13 ->
            if (90 < 58) then
                x13

            else
                (v6 { a = 19, b = "s98" })

        Nothing ->
            case Nothing of
                Just x14 ->
                    "s79"

                Nothing ->
                    ({ a = v9, b = "s1" }).b
