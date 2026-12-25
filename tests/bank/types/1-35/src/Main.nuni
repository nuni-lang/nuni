-- expect: reject types
-- expect-region: 22:32-22:35
module Main exposing (..)


type U
    = A Int
    | B String
    | C


type alias R =
    { a : Int
    , b : String
    }


v3 p1 p2 =
    (Just p1)


v4 : Maybe String
v4 =
    case (v3 "s61" { a = (46 + "x"), b = "s80" }) of
        Just x5 ->
            if False then
                Nothing

            else
                (v3 ({ a = 95, b = x5 }).b { a = 86, b = "s47" })

        Nothing ->
            Nothing


v8 : Bool -> String -> Bool
v8 p6 p7 =
    ((String.length "s63") < (13 + 12))


v10 : U -> List Int
v10 p9 =
    [ ({ a = 68, b = "s39" }).a, (String.length "s83") ]
