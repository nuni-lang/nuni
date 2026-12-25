-- expect: reject types
-- expect-region: 21:36-21:39
module Main exposing (..)


type U
    = A Int
    | B String
    | C


type alias R =
    { a : Int
    , b : String
    }


v2 p1 =
    let
        l3 =
            case (A ({ a = 18, b = p1 }).a) of
                A n4 ->
                    ([ 79, n4 ] ++ "x")

                B s5 ->
                    (List.map (\e6 -> 20) [ 32, 51 ])

                C ->
                    ((String.length p1) :: [])
    in
    (B ({ a = 89, b = p1 }).b)


v9 : Maybe String -> String -> U
v9 p7 p8 =
    C


v10 : Bool
v10 =
    let
        l11 =
            if (53 == 19) then
                (String.fromInt ({ a = 59, b = "s66" }).a)

            else
                "s71"
    in
    case (Just l11) of
        Just x12 ->
            case (Just ("s50" ++ l11)) of
                Just x13 ->
                    (True && (25 == 54))

                Nothing ->
                    (78 == 3)

        Nothing ->
            True


v14 =
    (String.length (String.fromInt 70))
