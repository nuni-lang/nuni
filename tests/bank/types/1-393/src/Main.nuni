-- expect: accept
-- expect-type: v11 : elm/core:String.String -> elm/core:String.String -> elm/core:String.String
-- expect-type: v13 : { a : elm/core:Basics.Int, b : elm/core:String.String }
-- expect-type: v15 : elm/core:String.String -> elm/core:Maybe.Maybe elm/core:String.String
-- expect-type: v16 : elm/core:Basics.Int
-- expect-type: v19 : elm/core:String.String -> elm/core:Maybe.Maybe elm/core:String.String -> app:Main.U
-- expect-type: v3 : elm/core:String.String -> app:Main.U -> elm/core:List.List elm/core:Basics.Int
-- expect-resolved: v11 = elm/core:Basics.append ; elm/core:Basics.append(_,_)
-- expect-resolved: v13 = ;
-- expect-resolved: v15 = elm/core:Maybe.Nothing ;
-- expect-resolved: v16 = elm/core:String.length ;
-- expect-resolved: v19 = app:Main.B,app:Main.C,elm/core:Basics.and,elm/core:Basics.not,elm/core:String.fromInt ; elm/core:Basics.and(_,_)
-- expect-resolved: v3 = app:Main.A,elm/core:Basics.lt,elm/core:List.cons,elm/core:List.map,elm/core:String.length ; elm/core:Basics.lt(_,_) elm/core:List.cons(_,_) elm/core:List.cons(_,_) elm/core:List.cons(_,_)
module Main exposing (..)


type U
    = A Int
    | B String
    | C


type alias R =
    { a : Int
    , b : String
    }


v3 : String -> U -> List Int
v3 p1 p2 =
    case (A (String.length p1)) of
        A n4 ->
            if (n4 < n4) then
                (99 :: [ 93, n4 ])

            else
                []

        B s5 ->
            case p2 of
                A n6 ->
                    (93 :: [])

                B s7 ->
                    [ ({ a = 22, b = s7 }).a, 97 ]

                C ->
                    (List.map (\e8 -> 98) (85 :: []))

        C ->
            [ 59, ({ a = 68, b = p1 }).a ]


v11 : String -> String -> String
v11 p9 p10 =
    let
        l12 =
            p9
    in
    ("s21" ++ ({ a = 59, b = "s38" }).b)


v13 : R
v13 =
    { a = ({ a = 52, b = "s29" }).a, b = "s34" }


v15 : String -> Maybe String
v15 p14 =
    Nothing


v16 =
    (String.length "s49")


v19 : String -> Maybe String -> U
v19 p17 p18 =
    if ((not False) && True) then
        (B (String.fromInt 44))

    else
        C
