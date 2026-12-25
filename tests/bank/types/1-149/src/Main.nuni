-- expect: accept
-- expect-type: v11 : t0 -> elm/core:Basics.Bool
-- expect-type: v3 : t0 -> t1 -> elm/core:Basics.Bool
-- expect-type: v4 : elm/core:String.String
-- expect-type: v6 : elm/core:String.String -> elm/core:Basics.Int
-- expect-resolved: v11 = app:Main.v3,elm/core:List.cons,elm/core:String.fromInt ; elm/core:List.cons(_,_)
-- expect-resolved: v3 = ;
-- expect-resolved: v4 = elm/core:Basics.append ; elm/core:Basics.append(elm/core:Basics.append(_,_),_)
-- expect-resolved: v6 = app:Main.C,app:Main.v3,app:Main.v4,elm/core:Basics.add,elm/core:List.length,elm/core:List.map,elm/core:Maybe.Nothing ; elm/core:Basics.add(elm/core:Basics.add(_,_),_)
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
    False


v4 =
    (("s4" ++ "s70") ++ "s72")


v6 : String -> Int
v6 p5 =
    if (v3 [] v4) then
        (List.length (List.map (\e7 -> 18) []))

    else
        let
            l8 =
                C
        in
        case Nothing of
            Just x9 ->
                28

            Nothing ->
                ((1 + 10) + 50)


v11 p10 =
    (v3 (41 :: []) (String.fromInt 11))
