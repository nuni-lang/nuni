-- expect: reject types
-- expect-region: 27:25-27:26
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
    (Just (String.fromInt 63))


v4 : Maybe String
v4 =
    let
        l5 =
            ((3 + 33) :: [])
    in
    if (98 < (List.length [])) then
        (Just ("s51" ++ 0))

    else
        if (0 < (String.length "s66")) then
            let
                l6 =
                    { a = 41, b = (String.fromInt 20) }
            in
            case (B "s87") of
                A n7 ->
                    (Just ("s6" ++ "s4"))

                B s8 ->
                    (Just "s47")

                C ->
                    (Just ("s14" ++ "s21"))

        else
            (Just ({ a = 95, b = "s8" }).b)


v11 : String -> List Int -> Bool
v11 p9 p10 =
    False


v13 p12 =
    (A 72)


v14 =
    True


v16 p15 =
    let
        l17 =
            ("s44" ++ (String.fromInt 70))
    in
    l17
