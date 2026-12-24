-- expect: accept
-- expect-type: v10 : elm/core:Basics.Bool
-- expect-type: v12 : { a : elm/core:Basics.Int, b : elm/core:String.String } -> elm/core:Basics.Int
-- expect-type: v3 : elm/core:Basics.Int -> app:Main.U -> elm/core:Basics.Int
-- expect-type: v7 : t0 -> t1 -> number2
-- expect-type: v9 : elm/core:Maybe.Maybe elm/core:String.String -> app:Main.U
-- expect-resolved: v10 = elm/core:Basics.lt ; elm/core:Basics.lt(_,_)
-- expect-resolved: v12 = elm/core:Basics.add,elm/core:List.length ; elm/core:Basics.add(_,_)
-- expect-resolved: v3 = elm/core:Basics.add,elm/core:Basics.and,elm/core:Basics.append,elm/core:Basics.not,elm/core:Maybe.Nothing,elm/core:String.length ; elm/core:Basics.add(_,_) elm/core:Basics.and(_,_) elm/core:Basics.append(_,_)
-- expect-resolved: v7 = ;
-- expect-resolved: v9 = app:Main.B,elm/core:String.fromInt ;
module Main exposing (..)


type U
    = A Int
    | B String
    | C


type alias R =
    { a : Int
    , b : String
    }


v3 : Int -> U -> Int
v3 p1 p2 =
    case Nothing of
        Just x4 ->
            (p1 + (String.length "s63"))

        Nothing ->
            if (not (False && True)) then
                (String.length ("s88" ++ "s19"))

            else
                48


v7 p5 p6 =
    58


v9 : Maybe String -> U
v9 p8 =
    (B (String.fromInt 65))


v10 =
    (({ a = 92, b = "s73" }).a < ({ a = 81, b = "s44" }).a)


v12 : R -> Int
v12 p11 =
    ((List.length []) + 41)
