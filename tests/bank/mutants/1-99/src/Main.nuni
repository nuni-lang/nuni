-- expect: reject patterns
-- expect-region: 72:17-72:22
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
            let
                l3 =
                    ({ a = 28, b = "s56" }).a
            in
            "s42"
    in
    ((not False) && True)


v5 p4 =
    (p4).b


v7 p6 =
    { a = (List.length []), b = (String.fromInt 73) }


v8 =
    case C of
        A n9 ->
            ({ a = 63, b = "s97" }).a

        B s10 ->
            51

        C ->
            (List.length [ 4, 70 ])


v13 p11 p12 =
    if (not v1) then
        ({ a = 31, b = "s15" }).a

    else
        case (Just (v5 { a = v8, b = "s28" })) of
            Just x14 ->
                (List.length (List.map (\e15 -> 18) []))

            Nothing ->
                p11


v18 p16 p17 =
    case (A (70 + 19)) of
        A n19 ->
            case (A v8) of
                A n21 ->
                    p16

                B s22 ->
                    Nothing

                B s22 ->
                    Nothing

                C ->
                    Nothing

        B s20 ->
            case (Just (v5 { a = v8, b = "s23" })) of
                Just x23 ->
                    Nothing

                Nothing ->
                    p16

        C ->
            Nothing


v24 =
    case (B (String.fromInt 70)) of
        A n25 ->
            ((List.length []) :: (List.map (\e27 -> 33) []))

        B s26 ->
            if (not True) then
                []

            else
                [ (v13 v8 C), 94 ]

        C ->
            (74 :: (31 :: []))
