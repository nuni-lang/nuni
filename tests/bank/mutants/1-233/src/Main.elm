-- expect: accept
-- expect-type: v10 : elm/core:String.String
-- expect-type: v3_ : t0 -> t1 -> number2
-- expect-type: v5 : elm/core:Maybe.Maybe elm/core:String.String -> app:Main.U
-- expect-type: v6 : elm/core:Basics.Bool
-- expect-type: v8 : { a : elm/core:Basics.Int, b : elm/core:String.String } -> elm/core:Basics.Int
-- expect-type: v9 : app:Main.U
-- expect-resolved: v10 = elm/core:Basics.append ; elm/core:Basics.append(elm/core:Basics.append(_,_),elm/core:Basics.append(_,_))
-- expect-resolved: v3_ = ;
-- expect-resolved: v5 = app:Main.B,elm/core:String.fromInt ;
-- expect-resolved: v6 = elm/core:Basics.lt ; elm/core:Basics.lt(_,_)
-- expect-resolved: v8 = elm/core:Basics.add,elm/core:List.length ; elm/core:Basics.add(_,_)
-- expect-resolved: v9 = app:Main.B,elm/core:Basics.append ; elm/core:Basics.append(_,_)
module Main exposing (..)


type U
    = A Int
    | B String
    | C


type alias R =
    { a : Int
    , b : String
    }


v3_ p1 p2 =
    58


v5 : Maybe String -> U
v5 p4 =
    (B (String.fromInt 65))


v6 =
    (({ a = 92, b = "s73" }).a < ({ a = 81, b = "s44" }).a)


v8 : R -> Int
v8 p7 =
    ((List.length []) + 41)


v9 : U
v9 =
    (B ("s62" ++ "s66"))


v10 =
    (("s36" ++ "s86") ++ ("s35" ++ "s96"))
