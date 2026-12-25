-- expect: reject types
-- expect-region: 34:26-34:27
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
    Nothing


v4 p3 =
    case (v2 p3) of
        Just x5 ->
            ((not False) && (71 == 41))

        Nothing ->
            ((List.length []) == (37 + 78))


v6 : U
v6 =
    case (Just "s17") of
        Just x7 ->
            (B ("s96" ++ 1))

        Nothing ->
            (B ("s24" ++ "s82"))


v10 : Bool -> Int -> R
v10 p8 p9 =
    if True then
        { a = 13, b = "s64" }

    else
        { a = p9, b = "s94" }


v13 : String -> U -> List Int
v13 p11 p12 =
    []


v15 : Bool -> R
v15 p14 =
    { a = (60 + 1), b = ("s97" ++ "s86") }
