-- expect: accept
-- expect-type: v13 : t0 -> elm/core:Basics.Bool
-- expect-type: v16 : { a : elm/core:Basics.Int, b : elm/core:String.String } -> elm/core:Maybe.Maybe elm/core:String.String -> elm/core:Maybe.Maybe elm/core:String.String
-- expect-type: v17 : elm/core:Maybe.Maybe elm/core:String.String
-- expect-type: v2 : t0 -> t0
-- expect-type: v5 : t0 -> t1 -> elm/core:Basics.Bool
-- expect-type: v6 : elm/core:String.String
-- expect-type: v8 : elm/core:String.String -> elm/core:Basics.Int
-- expect-resolved: v13 = app:Main.v5,elm/core:List.cons,elm/core:String.fromInt ; elm/core:List.cons(_,_)
-- expect-resolved: v16 = ;
-- expect-resolved: v17 = app:Main.v16,elm/core:Maybe.Nothing ;
-- expect-resolved: v2 = ;
-- expect-resolved: v5 = ;
-- expect-resolved: v6 = elm/core:Basics.append ; elm/core:Basics.append(elm/core:Basics.append(_,_),_)
-- expect-resolved: v8 = app:Main.C,app:Main.v5,app:Main.v6,elm/core:Basics.add,elm/core:List.length,elm/core:List.map,elm/core:Maybe.Nothing ; elm/core:Basics.add(elm/core:Basics.add(_,_),_)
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
    p1


v5 p3 p4 =
    False


v6 =
    (("s4" ++ "s70") ++ "s72")


v8 : String -> Int
v8 p7 =
    if (v5 [] v6) then
        (List.length (List.map (\e9 -> 18) []))

    else
        let
            l10 =
                C
        in
        case Nothing of
            Just x11 ->
                28

            Nothing ->
                ((1 + 10) + 50)


v13 p12 =
      (v5 (41 :: []) (String.fromInt 11))


v16 : R -> Maybe String -> Maybe String
v16 p14 p15 =
    p15


v17 =
    (v16 { a = 12, b = "s63" } (v16 { a = 58, b = "s49" } Nothing))
