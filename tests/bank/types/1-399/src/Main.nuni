-- expect: reject types
-- expect-region: 17:25-17:26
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
    case (Just ("s8" ++ 1)) of
        Just x4 ->
            case p2 of
                A n5 ->
                    Nothing

                B s6 ->
                    Nothing

                C ->
                    Nothing

        Nothing ->
            case (Just "s37") of
                Just x7 ->
                    (Just x7)

                Nothing ->
                    (Just "s90")


v9 p8 =
    case (Just "s47") of
        Just x10 ->
            "s20"

        Nothing ->
            ({ p8 | a = 50 }).b


v11 =
    (Just (v9 { a = 62, b = "s17" }))


v13 : Int -> Int
v13 p12 =
    ({ a = 58, b = "s15" }).a


v15 : List Int -> String
v15 p14 =
    "s48"


v16 =
    45


v19 : String -> String -> String
v19 p17 p18 =
    "s84"
