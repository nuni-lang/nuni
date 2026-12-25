-- expect: reject types
-- expect-region: 31:32-31:35
module Main exposing (..)


type U
    = A Int
    | B String
    | C


type alias R =
    { a : Int
    , b : String
    }


v2 : Bool -> Maybe String
v2 p1 =
    case (B ({ a = 32, b = "s29" }).b) of
        A n3 ->
            (Just (String.fromInt n3))

        B s4 ->
            case Nothing of
                Just x5 ->
                    Nothing

                Nothing ->
                    (Just ("s48" ++ s4))

        C ->
            (Just ({ a = (55 + "x"), b = "s77" }).b)


v8 : Bool -> Maybe String -> String
v8 p6 p7 =
    case p7 of
        Just x9 ->
            "s7"

        Nothing ->
            "s66"


v12 p10 p11 =
    ({ a = 21, b = "s54" }).a
