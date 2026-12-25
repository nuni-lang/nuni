-- expect: reject types
-- expect-region: 35:27-35:30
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
    (Just (String.fromInt 45))


v3 p2 =
    case C of
        A n4 ->
            True

        B s5 ->
            case Nothing of
                Just x6 ->
                    (92 == ({ p2 | a = 64 }).a)

                Nothing ->
                    (False && (False && True))

        C ->
            ((95 == (28 + "x")) && False)


v7 =
    ((String.length "s89") == 6)
