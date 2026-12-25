-- expect: reject types
-- expect-region: 42:37-42:38
module Main exposing (..)


type U
    = A Int
    | B String
    | C


type alias R =
    { a : Int
    , b : String
    }


v2 : U -> R
v2 p1 =
    { a = 80, b = "s16" }


v3 : U
v3 =
    C


v4 : U
v4 =
    (A ({ a = 13, b = "s55" }).a)


v5 : Maybe String
v5 =
    (Just "s55")


v6 : Bool
v6 =
    let
        l7 =
            [ 91, 23 ]
    in
    if ((True && True) && ((True && 1) && False)) then
        if False then
            case (A 78) of
                A n8 ->
                    False

                B s9 ->
                    ((not False) && True)

                C ->
                    (1 == 4)

        else
            let
                l10 =
                    C
            in
            False

    else
        (not (55 < 90))


v12 p11 =
    case (Just "s47") of
        Just x13 ->
            "s20"

        Nothing ->
            ({ p11 | a = 50 }).b


v14 =
    (Just (v12 { a = 62, b = "s17" }))
