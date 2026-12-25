-- expect: reject types
-- expect-region: 32:51-32:54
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
    case (A 78) of
        A n4 ->
            case (Just (String.fromInt 58)) of
                Just x6 ->
                    [ (n4 + n4), n4 ]

                Nothing ->
                    (99 :: [ 93, n4 ])

        B s5 ->
            (List.map (\e7 -> 40) [ 47, 93 ])

        C ->
            case (Just "s47") of
                Just x8 ->
                    ((List.map (\e9 -> e9) []) ++ "x")

                Nothing ->
                    []


v12 p10 p11 =
    (B ("s27" ++ "s62"))


v13 =
    (v3 { a = 19, b = "s18" } (B "s23"))


v14 : U
v14 =
    C


v16 p15 =
    C
