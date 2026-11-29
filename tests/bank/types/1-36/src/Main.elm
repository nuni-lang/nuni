-- expect: accept
-- expect-type: v11 : t0 -> t1 -> elm/core:String.String
-- expect-type: v12 : elm/core:Basics.Bool
-- expect-type: v15 : elm/core:Basics.Int -> { a : elm/core:Basics.Int, b : elm/core:String.String }
-- expect-type: v16 : elm/core:Maybe.Maybe t0
-- expect-type: v18 : t0 -> elm/core:List.List number1
-- expect-type: v3 : elm/core:Basics.Bool -> elm/core:Basics.Int -> elm/core:List.List elm/core:Basics.Int
-- expect-resolved: v11 = ;
-- expect-resolved: v12 = app:Main.A,app:Main.v11,elm/core:Basics.eq,elm/core:Maybe.Nothing,elm/core:String.fromInt ; elm/core:Basics.eq(_,_)
-- expect-resolved: v15 = ;
-- expect-resolved: v16 = elm/core:Maybe.Nothing ;
-- expect-resolved: v18 = elm/core:List.map ;
-- expect-resolved: v3 = app:Main.A,elm/core:List.cons,elm/core:List.length,elm/core:List.map,elm/core:String.length ; elm/core:List.cons(_,_)
module Main exposing (..)


type U
    = A Int
    | B String
    | C


type alias R =
    { a : Int
    , b : String
    }


v3 : Bool -> Int -> List Int
v3 p1 p2 =
    case (A (List.length [])) of
        A n4 ->
            (79 :: [])

        B s5 ->
            (List.map (\e6 -> 20) [ 51, 65 ])

        C ->
            let
                l7 =
                    False
            in
            (List.map (\e8 -> (String.length "s89")) [])


v11 p9 p10 =
    "s80"


v12 : Bool
v12 =
    let
        l13 =
            if (53 == 19) then
                (String.fromInt 59)

            else
                (v11 (A 30) Nothing)
    in
    False


v15 : Int -> R
v15 p14 =
    { a = ({ a = p14, b = "s25" }).a, b = ({ a = 92, b = "s37" }).b }


v16 =
    Nothing


v18 p17 =
    (List.map (\e19 -> e19) [ 82, 73 ])
