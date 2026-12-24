-- expect: reject types
-- expect-region: 29:44-29:45
module Main exposing (..)


type U
    = A Int
    | B String
    | C


type alias R =
    { a : Int
    , b : String
    }


v2 : List Int -> Bool
v2 p1 =
    let
        l3 =
            Nothing
    in
    case C of
        A n4 ->
            case (A (String.length "s5")) of
                A n6 ->
                    (89 == 78)

                B s7 ->
                    (({ a = 73, b = (s7 ++ 1) }).a < n4)

                C ->
                    (({ a = 63, b = "s97" }).a < n4)

        B s5 ->
            (not (not True))

        C ->
            case Nothing of
                Just x8 ->
                    (96 < (List.length p1))

                Nothing ->
                    False


v11 : Bool -> U -> Maybe String
v11 p9 p10 =
    (Just ({ a = 19, b = "s38" }).b)


v13 : Int -> R
v13 p12 =
    { a = (10 + p12), b = "s17" }
