-- expect: reject types
-- expect-region: 28:34-28:35
module Main exposing (..)


type U
    = A Int
    | B String
    | C


type alias R =
    { a : Int
    , b : String
    }


v1 : Bool
v1 =
    let
        l2 =
            if (53 == 19) then
                (String.fromInt ({ a = 59, b = "s66" }).a)

            else
                "s71"
    in
    case (Just l2) of
        Just x3 ->
            case (Just ("s78" ++ 1)) of
                Just x4 ->
                    True

                Nothing ->
                    ((71 == 41) && (56 < 25))

        Nothing ->
            (78 == 3)


v5 : List Int
v5 =
    let
        l6 =
            (({ a = 96, b = "s70" }).a + (String.length "s14"))
    in
    (List.map (\e7 -> (l6 + e7)) (List.map (\e8 -> e8) []))


v11 : Int -> Int -> Bool
v11 p9 p10 =
    v1
