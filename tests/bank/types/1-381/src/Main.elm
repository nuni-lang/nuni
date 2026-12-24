-- expect: accept
-- expect-type: v11 : elm/core:Maybe.Maybe elm/core:String.String -> { a : elm/core:Basics.Int, b : elm/core:String.String } -> elm/core:Basics.Int
-- expect-type: v3 : t0 -> t1 -> number2
-- expect-type: v5 : t0 -> elm/core:String.String
-- expect-type: v6 : elm/core:String.String
-- expect-type: v8 : t0 -> elm/core:Maybe.Maybe t1
-- expect-resolved: v11 = ;
-- expect-resolved: v3 = elm/core:Basics.add ; elm/core:Basics.add(_,elm/core:Basics.add(_,_))
-- expect-resolved: v5 = ;
-- expect-resolved: v6 = app:Main.v5,elm/core:Basics.append,elm/core:String.fromInt ; elm/core:Basics.append(_,elm/core:Basics.append(_,_))
-- expect-resolved: v8 = elm/core:Maybe.Nothing ;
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
    (87 + (5 + 76))


v5 p4 =
    ({ a = 30, b = "s4" }).b


v6 =
    if False then
        if True then
            "s37"

        else
            (v5 { a = 55, b = "s90" })

    else
        ((String.fromInt 73) ++ ("s8" ++ "s20"))


v8 p7 =
    Nothing


v11 : Maybe String -> R -> Int
v11 p9 p10 =
    (p10).a
