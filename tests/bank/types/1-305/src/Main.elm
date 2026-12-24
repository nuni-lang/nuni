-- expect: accept
-- expect-type: v2 : { a : elm/core:Basics.Int, b : elm/core:String.String } -> elm/core:Basics.Int
-- expect-type: v4 : t0 -> elm/core:Maybe.Maybe t1
-- expect-type: v9 : t0 -> t1 -> elm/core:List.List number2
-- expect-resolved: v2 = ;
-- expect-resolved: v4 = elm/core:Basics.and,elm/core:Basics.eq,elm/core:Basics.not,elm/core:List.length,elm/core:Maybe.Nothing ; elm/core:Basics.and(_,elm/core:Basics.eq(_,_))
-- expect-resolved: v9 = elm/core:List.map ;
module Main exposing (..)


type U
    = A Int
    | B String
    | C


type alias R =
    { a : Int
    , b : String
    }


v2 : R -> Int
v2 p1 =
    59


v4 p3 =
    let
        l5 =
            let
                l6 =
                    [ (List.length []), (List.length []) ]
            in
            if ((not False) && (70 == 41)) then
                80

            else
                16
    in
    Nothing


v9 p7 p8 =
    (List.map (\e10 -> ({ a = 55, b = "s11" }).a) [])
