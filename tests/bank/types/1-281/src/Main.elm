-- expect: reject types
-- expect-region: 23:23-23:26
module Main exposing (..)


type U
    = A Int
    | B String
    | C


type alias R =
    { a : Int
    , b : String
    }


v3 : Int -> String -> Int
v3 p1 p2 =
    case (B p2) of
        A n4 ->
            (String.length "s74")

        B s5 ->
            if ((p1 + "x") == ({ a = 82, b = s5 }).a) then
                36

            else
                ({ a = 7, b = p2 }).a

        C ->
            if ((not True) && (False && True)) then
                (p1 + p1)

            else
                p1


v6 : Bool
v6 =
    ((List.length []) == (String.length "s55"))


v7 : Maybe String
v7 =
    (Just "s55")


v8 : Bool
v8 =
    let
        l9 =
            [ 91, 23 ]
    in
    if (not (not False)) then
        ((5 + 76) == 78)

    else
        case (Just ({ a = 58, b = "s73" }).b) of
            Just x10 ->
                True

            Nothing ->
                v6
