-- expect: accept
-- expect-type: v2 : t0 -> elm/core:String.String
-- expect-type: v3 : elm/core:String.String
-- expect-type: v5 : t0 -> elm/core:Maybe.Maybe t1
-- expect-type: v8 : elm/core:Maybe.Maybe elm/core:String.String -> { a : elm/core:Basics.Int, b : elm/core:String.String } -> elm/core:Basics.Int
-- expect-resolved: v2 = ;
-- expect-resolved: v3 = app:Main.v2,elm/core:Basics.append,elm/core:String.fromInt ; elm/core:Basics.append(_,elm/core:Basics.append(_,_))
-- expect-resolved: v5 = elm/core:Maybe.Nothing ;
-- expect-resolved: v8 = elm/core:String.length ;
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
    ({ a = 30, b = "s4" }).b


v3 =
    if False then
        if True then
            "s37"

        else
            (v2 { a = 55, b = "s90" })

    else
        ((String.fromInt 73) ++ ("s8" ++ "s20"))


v5 p4 =
    Nothing


v8 : Maybe String -> R -> Int
v8 p6 p7 =
    (String.length "s62")
