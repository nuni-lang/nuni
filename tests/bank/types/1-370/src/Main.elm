-- expect: accept
-- expect-type: v1 : elm/core:List.List elm/core:Basics.Int
-- expect-type: v11 : t0 -> number1
-- expect-type: v4 : elm/core:String.String -> t0 -> elm/core:Maybe.Maybe elm/core:String.String
-- expect-type: v6 : elm/core:List.List elm/core:Basics.Int -> elm/core:Basics.Int
-- expect-type: v8 : t0 -> { a : number1, b : t0 }
-- expect-type: v9 : elm/core:Basics.Bool
-- expect-resolved: v1 = elm/core:List.length ;
-- expect-resolved: v11 = app:Main.v8 ;
-- expect-resolved: v4 = elm/core:Basics.append,elm/core:Maybe.Just ; elm/core:Basics.append(_,_)
-- expect-resolved: v6 = ;
-- expect-resolved: v8 = elm/core:Basics.add ; elm/core:Basics.add(_,_)
-- expect-resolved: v9 = app:Main.v6,elm/core:Basics.eq ; elm/core:Basics.eq(_,_)
module Main exposing (..)


type U
    = A Int
    | B String
    | C


type alias R =
    { a : Int
    , b : String
    }


v1 : List Int
v1 =
    [ ({ a = 45, b = "s45" }).a, (List.length []) ]


v4 p2 p3 =
    (Just (p2 ++ "s89"))


v6 : List Int -> Int
v6 p5 =
    13


v8 p7 =
    { a = (93 + 48), b = p7 }


v9 =
    ((v6 []) == ({ a = 39, b = "s90" }).a)


v11 p10 =
    ((v8 "s64")).a
