-- expect: accept
-- expect-type: v3 : elm/core:Basics.Bool -> elm/core:Maybe.Maybe elm/core:String.String -> elm/core:Basics.Bool
-- expect-type: v4 : elm/core:Basics.Int
-- expect-type: v7 : t0 -> t1 -> elm/core:List.List elm/core:Basics.Int
-- expect-resolved: v3 = ;
-- expect-resolved: v4 = ;
-- expect-resolved: v7 = app:Main.v4,elm/core:Basics.add,elm/core:Basics.append,elm/core:Basics.eq,elm/core:List.length,elm/core:List.map,elm/core:Maybe.Just ; elm/core:Basics.add(_,_) elm/core:Basics.append(_,_) elm/core:Basics.eq(_,_)
module Main exposing (..)


type U
    = A Int
    | B String
    | C


type alias R =
    { a : Int
    , b : String
    }


v3 : Bool -> Maybe String -> Bool
v3 p1 p2 =
    True


v4 : Int
v4 =
    32


v7 p5 p6 =
    if (v4 == v4) then
        case (Just ("s17" ++ "s73")) of
            Just x8 ->
                (List.map (\e9 -> (List.length [])) (List.map (\e10 -> 76) []))

            Nothing ->
                (List.map (\e11 -> (v4 + e11)) (List.map (\e12 -> e12) []))

    else
        let l13 =
                v4
        in
        [ 99, ({ a = 13, b = "s62" }).a ]
