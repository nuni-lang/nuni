-- expect: accept
-- expect-type: v1 : { a : elm/core:Basics.Int, b : elm/core:String.String }
-- expect-type: v10 : elm/core:Basics.Bool
-- expect-type: v6 : elm/core:Basics.Int
-- expect-type: v9 : t0 -> t1 -> elm/core:Maybe.Maybe elm/core:String.String
-- expect-resolved: v1 = elm/core:Basics.append,elm/core:List.map,elm/core:Maybe.Just,elm/core:String.length ; elm/core:Basics.append(_,_)
-- expect-resolved: v10 = ;
-- expect-resolved: v6 = elm/core:Basics.append,elm/core:String.length ; elm/core:Basics.append(_,_)
-- expect-resolved: v9 = elm/core:Maybe.Just ;
module Main exposing (..)


type U
    = A Int
    | B String
    | C


type alias R =
    { a : Int
    , b : String
    }


v1 : R
v1 =
    case (Just "s19") of
        Just x2 ->
            { a = 32, b = "s65" }

        Nothing ->
            let
                l3 =
                    False
            in
            let
                l4 =
                    (List.map (\e5 -> (String.length "s89")) [])
            in
            { a = (String.length "s53"), b = ("s80" ++ "s92") }


v6 = (String.length ("s53" ++ "s53"))


v9 p7 p8 =
    (Just "s30")


v10 : Bool
v10 =
    False
