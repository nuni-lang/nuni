-- expect: accept
-- expect-type: v1 : elm/core:Maybe.Maybe elm/core:String.String
-- expect-type: v10 : app:Main.U
-- expect-type: v3 : t0 -> elm/core:Maybe.Maybe t1
-- expect-type: v6 : { a : elm/core:Basics.Int, b : elm/core:String.String } -> elm/core:Maybe.Maybe elm/core:String.String -> elm/core:Basics.Int
-- expect-type: v7 : elm/core:Basics.Bool
-- expect-type: v9 : { a : elm/core:Basics.Int, b : elm/core:String.String } -> elm/core:Basics.Int
-- expect-resolved: v1 = elm/core:Maybe.Just ;
-- expect-resolved: v10 = app:Main.A ;
-- expect-resolved: v3 = elm/core:Maybe.Nothing ;
-- expect-resolved: v6 = elm/core:String.fromInt,elm/core:String.length ;
-- expect-resolved: v7 = elm/core:Basics.lt ; elm/core:Basics.lt(_,_)
-- expect-resolved: v9 = elm/core:Basics.add,elm/core:List.length ; elm/core:Basics.add(_,_)
module Main exposing (..)


type U
    = A Int
    | B String
    | C


type alias R =
    { a : Int
    , b : String
    }


v1 =
    (Just "s21")


v3 p2 =
    Nothing


v6 : R -> Maybe String -> Int
v6 p4 p5 =
    (String.length (String.fromInt 65))


v7 =
    (({ a = 92, b = "s73" }).a < ({ a = 81, b = "s44" }).a)


v9 : R -> Int
v9 p8 =
    ((List.length []) + 41)


v10 : U
v10 =
    (A 99)
