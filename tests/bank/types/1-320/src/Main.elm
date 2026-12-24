-- expect: accept
-- expect-type: v10 : app:Main.U
-- expect-type: v15 : elm/core:Basics.Bool
-- expect-type: v3 : { a : elm/core:Basics.Int, b : elm/core:String.String } -> elm/core:Basics.Bool -> elm/core:Basics.Int
-- expect-type: v5 : elm/core:Basics.Bool
-- expect-type: v7 : t0 -> app:Main.U
-- expect-type: v8 : elm/core:List.List elm/core:Basics.Int
-- expect-resolved: v10 = app:Main.B,app:Main.v8,elm/core:Basics.append,elm/core:List.map,elm/core:Maybe.Just,elm/core:String.fromInt ; elm/core:Basics.append(_,_)
-- expect-resolved: v15 = ;
-- expect-resolved: v3 = elm/core:List.length,elm/core:List.map ;
-- expect-resolved: v5 = ;
-- expect-resolved: v7 = app:Main.C ;
-- expect-resolved: v8 = app:Main.B,elm/core:String.length ;
module Main exposing (..)


type U
    = A Int
    | B String
    | C


type alias R =
    { a : Int
    , b : String
    }


v3 : R -> Bool -> Int
v3 p1 p2 =
    (List.length (List.map (\e4 -> 6) []))


v5 =
    True


v7 p6 =
    C


v8 : List Int
v8 =
    let
        l9 =
            (B ({ a = 17, b = "s38" }).b)
    in
    [ (String.length "s27"), 1 ]


v10 =
    let
        l11 =
            (List.map (\e12 -> 95) v8)
    in
    case (Just (String.fromInt 60)) of
        Just x13 ->
            (B x13)

        Nothing ->
            let
                l14 =
                    { a = ({ a = 84, b = "s4" }).a, b = "s13" }
            in
            (B ("s60" ++ "s67"))


v15 : Bool
v15 =
    True
