-- expect: reject names
-- expect-region: 76:1-76:4
module Main exposing (..)


type U
    = A Int
    | B String
    | C


type alias R =
    { a : Int
    , b : String
    }


v3 : String -> String -> Bool
v3 p1 p2 =
    case (B p2) of
        A n4 ->
            ((List.length []) < n4)

        B s5 ->
            case Nothing of
                Just x6 ->
                    ((37 + 5) == (32 + 99))

                Nothing ->
                    ((not True) && (not False))

        C ->
            let
                l7 =
                    (False && False)
            in
            (False && True)


v8 =
    (Just "s4")


v9 : R
v9 =
    { a = 96, b = ({ a = 94, b = "s8" }).b }


v10 : Int
v10 =
    case (Just "s0") of
        Just x11 ->
            let
                l12 =
                    (Just x11)
            in
            28

        Nothing ->
            let
                l13 =
                    (A (List.length []))
            in
            case v8 of
                Just x14 ->
                    ({ a = 37, b = "s52" }).a

                Nothing ->
                    (String.length (String.fromInt 11))


v17 : R -> Maybe String -> Maybe String
v17 p15 p16 =
    v8


v17 : R -> Maybe String -> Maybe String
v17 p15 p16 =
    v8


v18 =
    v8
