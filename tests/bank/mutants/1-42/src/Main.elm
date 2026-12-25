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


v1 : String
v1 =
    let
        l2 =
            (91 :: [ 92, 98 ])
    in
    case Nothing of
        Just x3 ->
            (x3 ++ ({ a = 31 }).b)

        Nothing ->
            ({ a = 73, b = "s53" }).b


v4 =
    case (Just (String.fromInt 44)) of
        Just x5 ->
            if (not False) then
                { a = (String.length "s90"), b = x5 }

            else
                { a = (String.length x5), b = x5 }

        Nothing ->
            case (Just v1) of
                Just x6 ->
                    { a = (78 + 95), b = ("s8" ++ "s41") }

                Nothing ->
                    { a = (25 + 54), b = ("s22" ++ v1) }


v8 p7 =
    ({ v4 | a = 14 }).b


v11 p9 p10 =
    Nothing
