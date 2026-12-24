-- expect: accept
-- expect-type: v11 : elm/core:String.String
-- expect-type: v12 : elm/core:List.List elm/core:Basics.Int
-- expect-type: v2 : elm/core:List.List elm/core:Basics.Int -> app:Main.U
-- expect-type: v5 : t0 -> { t1 | a : number2 } -> elm/core:List.List number2
-- expect-type: v8 : t0 -> t1 -> elm/core:String.String
-- expect-type: v9 : elm/core:Basics.Bool
-- expect-resolved: v11 = app:Main.v9 ;
-- expect-resolved: v12 = app:Main.v11,app:Main.v5,elm/core:Basics.add,elm/core:List.length,elm/core:List.map ; elm/core:Basics.add(_,_) elm/core:Basics.add(_,_)
-- expect-resolved: v2 = app:Main.B ;
-- expect-resolved: v5 = ;
-- expect-resolved: v8 = ;
-- expect-resolved: v9 = app:Main.A,app:Main.v8,elm/core:Basics.eq,elm/core:Basics.not,elm/core:Maybe.Just,elm/core:String.fromInt ; elm/core:Basics.eq(_,_)
module Main exposing (..)


type U
    = A Int
    | B String
    | C


type alias R =
    { a : Int
    , b : String
    }


v2 : List Int -> U
v2 p1 =
    (B "s32")


v5 p3 p4 =
    [ ({ p4 | a = 53 }).a, 97 ]


v8 p6 p7 =
    "s80"


v9 : Bool
v9 =
    let
        l10 =
            if (53 == 19) then
                (String.fromInt 59)

            else
                (v8 (A 98) (Just "s50"))
    in
    (not True)


v11 : String
v11 =
    if v9 then
        ({ a = 92, b = "s37" }).b

    else
        "s3"


v12 : List Int
v12 =
    let
        l13 =
            (({ a = 96, b = v11 }).a + (List.length []))
    in
    (List.map (\e14 -> (32 + e14)) (v5 { a = l13, b = "s97" } { a = 34, b = "s2" }))
