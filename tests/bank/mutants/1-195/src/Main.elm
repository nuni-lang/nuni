-- expect: reject names
-- expect-region: 44:9-44:16
module Main exposing (..)


type U
    = A Int
    | B String
    | C


type alias R =
    { a : Int
    , b : String
    }


v2 : Maybe String -> Bool
v2 p1 =
    True


v5 : Bool -> String -> Bool
v5 p3 p4 =
    if (not (v2 Nothing)) then
        case C of
            A n6 ->
                p3

            B s7 ->
                p3

            C ->
                p3

    else
        ((List.length []) == (String.length "s11"))


v8 : String
v8 =
    case C of
        A n9 ->
            ("s67" ++ (String.fromInt 53))

        B B s10 ->
            case (Just "s0") of
                Just x11 ->
                    ({ a = 4, b = s10 }).b

                Nothing ->
                    ({ a = 44, b = "s37" }).b

        C ->
            ({ a = 78, b = "s18" }).b
