-- expect: reject types
-- expect-region: 47:26-47:31
module Main exposing (..)


type U
    = A Int
    | B String
    | C


type alias R =
    { a : Int
    , b : String
    }


v1 : U
v1 =
    case Nothing of
        Just x2 ->
            C

        Nothing ->
            case (Just "s17") of
                Just x3 ->
                    (A ({ a = 96, b = x3 }).a)

                Nothing ->
                    (A 24)


v6 : U -> Bool -> U
v6 p4 p5 =
    if p5 then
        case Nothing of
            Just x7 ->
                p4

            Nothing ->
                v1

    else
        p4


v8 : Int
v8 =
    (String.length (0 ++ "s30"))


v10 : Bool -> R
v10 p9 =
    { a = (1 + 86), b = "s86" }


v13 p11 p12 =
    let
        l14 =
            v1
    in
    (B "s49")
