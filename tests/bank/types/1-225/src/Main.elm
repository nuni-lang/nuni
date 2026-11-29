-- expect: reject types
-- expect-region: 22:26-22:27
module Main exposing (..)


type U
    = A Int
    | B String
    | C


type alias R =
    { a : Int
    , b : String
    }


v1 : Maybe String
v1 =
    Nothing


v2 =
    case (Just ("s63" ++ 1)) of
        Just x3 ->
            81

        Nothing ->
            case (Just ("s97" ++ "s46")) of
                Just x4 ->
                    21

                Nothing ->
                    (String.length ("s75" ++ "s87"))


v6 p5 =
    let
        l7 =
            case (B (String.fromInt 80)) of
                A n8 ->
                    (not (not True))

                B s9 ->
                    ((List.length []) == 36)

                C ->
                    True
    in
    { a = v2, b = "s42" }


v11 p10 =
    ((String.fromInt 31) ++ ({ a = 82, b = "s4" }).b)


v12 =
    if ((True && False) && True) then
        if ((not True) && (False && True)) then
            (v11 { a = v2, b = "s48" })

        else
            (v11 (v6 { a = v2, b = "s48" }))

    else
        case (A (String.length "s55")) of
            A n13 ->
                (v11 { a = n13, b = "s14" })

            B s14 ->
                s14

            C ->
                ({ a = v2, b = "s72" }).b


v17 : Bool -> R -> U
v17 p15 p16 =
    let
        l18 =
            { a = v2, b = (p16).b }
    in
    case (Just (String.fromInt v2)) of
        Just x19 ->
            if p15 then
                C

            else
                C

        Nothing ->
            let
                l20 =
                    C
            in
            case v1 of
                Just x21 ->
                    (A (l18).a)

                Nothing ->
                    (B ("s93" ++ v12))
