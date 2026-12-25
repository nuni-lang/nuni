-- expect: reject types
-- expect-region: 27:24-27:25
module Main exposing (..)


type U
    = A Int
    | B String
    | C


type alias R =
    { a : Int
    , b : String
    }


v3 : Bool -> String -> Bool
v3 p1 p2 =
    if p1 then
        case (B "s8") of
            A n4 ->
                True

            B s5 ->
                p1

            C ->
                (p1 && 1)

    else
        ((String.length "s21") == (String.length "s26"))


v6 : R
v6 =
    { a = ({ a = 53, b = "s63" }).a, b = ("s36" ++ "s92") }


v8 p7 =
    let
        l9 =
            (not (v3 True "s41"))
    in
    case (Just ("s25" ++ "s44")) of
        Just x10 ->
            case (Just x10) of
                Just x11 ->
                    l9

                Nothing ->
                    l9

        Nothing ->
            if False then
                (({ a = 40, b = "s24" }).a < (v6).a)

            else
                l9


v12 : String
v12 =
    if (not (45 < 28)) then
        case (Just (String.fromInt 60)) of
            Just x13 ->
                ({ v6 | a = 27 }).b

            Nothing ->
                (String.fromInt (List.length []))

    else
        let
            l14 =
                (v8 Nothing)
        in
        if (not (48 < 66)) then
            (v6).b

        else
            if False then
                ({ a = 39, b = "s90" }).b

            else
                (String.fromInt 77)
