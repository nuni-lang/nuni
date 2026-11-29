-- expect: reject types
-- expect-region: 28:31-28:34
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
    Nothing


v3 p2 =
    if ((String.length "s41") < (List.length [])) then
        case C of
            A n4 ->
                (7 :: [ 44, 92 ])

            B s5 ->
                (({ a = (35 + "x"), b = s5 }).a :: (66 :: []))

            C ->
                [ (List.length []), (List.length []) ]

    else
        case (B "s44") of
            A n6 ->
                []

            B s7 ->
                (List.map (\e8 -> e8) [ 18, 17 ])

            C ->
                []


v11 p9 p10 =
    (List.length [])


v14 : String -> List Int -> Maybe String
v14 p12 p13 =
    v1


v17 p15 p16 =
    C
