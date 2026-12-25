-- expect: reject types
-- expect-region: 21:29-21:32
module Main exposing (..)


type U
    = A Int
    | B String
    | C


type alias R =
    { a : Int
    , b : String
    }


v3 : Int -> Bool -> U
v3 p1 p2 =
    if ((not p2) && (not False)) then
        let
            l4 =
                { a = (31 + "x"), b = ("s58" ++ "s75") }
        in
        let
            l5 =
                (String.length "s79")
        in
        case (Just (String.fromInt 44)) of
            Just x6 ->
                C

            Nothing ->
                (A p1)

    else
        if (not p2) then
            let
                l7 =
                    { a = p1, b = "s71" }
            in
            case (Just "s98") of
                Just x8 ->
                    (A (List.length []))

                Nothing ->
                    C

        else
            case (Just "s32") of
                Just x9 ->
                    (B "s25")

                Nothing ->
                    (B (String.fromInt 37))


v10 =
    Nothing


v12 p11 =
    (List.map (\e13 -> (List.length [])) (List.map (\e14 -> 76) []))


v17 : R -> U -> Bool
v17 p15 p16 =
    (91 == (p15).a)


v20 : Int -> Bool -> Int
v20 p18 p19 =
    p18


v23 p21 p22 =
    case C of
        A n24 ->
            Nothing

        B s25 ->
            v10

        C ->
            if ((String.length p22) == ({ a = 37, b = "s83" }).a) then
                v10

            else
                v10
