-- expect: reject types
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
            [ (List.length []), 18 ]
    in
    let
        l4 =
            l3
    in
    let
        l5 =
            ({ a = 4, b = "s30" }).a
    in
    ({ p1 | a = 68 }).b


v8 : String -> U -> List int
v8 p6 p7 =
    case (A (String.length p6)) of
        A n9 ->
            if (n9 < n9) then
                (99 :: [ 93, n9 ])

            else
                []

        B s10 ->
            case p7 of
                A n11 ->
                    (93 :: [])

                B s12 ->
                    [ ({ a = 22, b = s12 }).a, 97 ]

                C ->
                    (List.map (\e13 -> 98) (85 :: []))

        C ->
            [ 59, ({ a = 68, b = p6 }).a ]


v16 : String -> String -> String
v16 p14 p15 =
    let
        l17 =
            p14
    in
    (v2 { a = 21, b = "s21" })
