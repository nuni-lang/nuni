-- expect: reject types
-- expect-region: 24:33-24:34
module Main exposing (..)


type U
    = A Int
    | B String
    | C


type alias R =
    { a : Int
    , b : String
    }


v2 : U -> Maybe String
v2 p1 =
    if (not True) then
        case (B "s24") of
            A n3 ->
                Nothing

            B s4 ->
                (Just ("s52" ++ 1))

            C ->
                (Just ({ a = 32, b = "s11" }).b)

    else
        (Just ({ a = 62, b = "s6" }).b)


v5 : List Int
v5 =
    []


v6 : Bool
v6 =
    if (not (False && False)) then
        case (v2 (B "s60")) of
            Just x7 ->
                (not False)

            Nothing ->
                ((String.length "s75") < (String.length "s45"))

    else
        ((70 < 65) && (44 < 80))


v8 : Bool
v8 =
    ((String.length "s58") == 41)
