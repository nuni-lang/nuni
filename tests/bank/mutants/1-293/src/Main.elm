-- expect: accept
-- expect-type: v11 : t0 -> t1 -> elm/core:List.List number2
-- expect-type: v14 : elm/core:Basics.Bool -> elm/core:List.List elm/core:Basics.Int
-- expect-type: v2 : t0 -> elm/core:String.String
-- expect-type: v4 : { a : elm/core:Basics.Int, b : elm/core:String.String } -> elm/core:Basics.Int
-- expect-type: v6 : t0 -> elm/core:Maybe.Maybe t1
-- expect-resolved: v11 = elm/core:List.map ;
-- expect-resolved: v14 = app:Main.B,app:Main.v11 ;
-- expect-resolved: v2 = elm/core:Basics.append,elm/core:String.fromInt ; elm/core:Basics.append(_,_)
-- expect-resolved: v4 = ;
-- expect-resolved: v6 = elm/core:Basics.and,elm/core:Basics.eq,elm/core:Basics.not,elm/core:List.length,elm/core:Maybe.Nothing ; elm/core:Basics.and(_,elm/core:Basics.eq(_,_))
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
    ((String.fromInt 64) ++ "s35")


v4 : R -> Int
v4 p3 =
    59


v6 p5 =
    let
        l7 =
            let
                l8 =
                    [ (List.length []), (List.length []) ]
            in
            if ((not False) && (70 == 41)) then
                80

            else
                16
    in
    Nothing


v11 p9 p10 =
    (List.map (\e12 -> ({ a = 55 }).a) [])


v14 : Bool -> List Int
v14 p13 =
    (v11 False (B "s26"))
