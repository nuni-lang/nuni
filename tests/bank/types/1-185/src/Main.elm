-- expect: reject types
-- expect-region: 43:29-43:30
module Main exposing (..)


type U
    = A Int
    | B String
    | C


type alias R =
    { a : Int
    , b : String
    }


v3 : Maybe String -> U -> Maybe String
v3 p1 p2 =
    case p1 of
        Just x4 ->
            let
                l5 =
                    (B x4)
            in
            case (B "s35") of
                A n6 ->
                    (Just ({ a = 32, b = "s70" }).b)

                B s7 ->
                    (Just ({ a = 5, b = x4 }).b)

                C ->
                    p1

        Nothing ->
            p1


v9 p8 =
    Nothing


v10 =
    { a = 97, b = ("s46" ++ 1) }


v12 p11 =
    if False then
        (List.map (\e13 -> (70 + 55)) (61 :: p11))

    else
        [ (String.length "s58"), 41 ]
