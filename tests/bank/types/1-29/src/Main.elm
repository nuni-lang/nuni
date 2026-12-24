-- expect: reject types
-- expect-region: 37:31-37:32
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
    let
        l4 =
            let
                l5 =
                    (({ a = 15, b = "s44" }).b ++ "s28")
            in
            case p2 of
                Just x6 ->
                    Nothing

                Nothing ->
                    (Just (l5 ++ "s13"))
    in
    let
        l7 =
            case p2 of
                Just x8 ->
                    True

                Nothing ->
                    (False && 1)
    in
    ({ a = 5, b = "s80" }).a


v10 p9 =
    ({ a = 48, b = "s56" }).b


v11 =
    (A 40)


v14 p12 p13 =
    if ((56 == 15) && True) then
        { a = (List.length []), b = p13 }

    else
        case v11 of
            A n15 ->
                { a = (n15 + 87), b = ({ a = 89, b = "s31" }).b }

            B s16 ->
                { a = 78, b = s16 }

            C ->
                { a = ({ a = 67, b = "s63" }).a, b = "s44" }


v17 =
    (Just "s4")
