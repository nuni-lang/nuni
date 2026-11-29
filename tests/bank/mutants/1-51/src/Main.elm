-- expect: accept
-- expect-type: v1 : elm/core:Basics.Bool
-- expect-type: v3 : t0 -> elm/core:Basics.Int
-- expect-type: v7 : t0 -> t1 -> elm/core:Basics.Int
-- expect-resolved: v1 = elm/core:Basics.eq,elm/core:Basics.not ; elm/core:Basics.eq(_,_)
-- expect-resolved: v3 = elm/core:Basics.add,elm/core:Basics.append,elm/core:List.length,elm/core:Maybe.Just,elm/core:String.length ; elm/core:Basics.add(elm/core:Basics.add(_,_),_) elm/core:Basics.append(_,_)
-- expect-resolved: v7 = elm/core:String.fromInt,elm/core:String.length ;
module Main exposing (..)


type U
    = A Int
    | B String
    | C


type alias R =
    { a : Int
    , b : String
    }


v1 =
    (not (49 == 89))


v3 p2 =
    case (Just ("s74" ++ "s28")) of
        Just x4 ->
            if False then
                ({ a = 31, b = "s5" }).a

            else
                (String.length ({ a = 87, b = "s83" }).b)

        Nothing ->
            ((45 + {- c -} 18) + (List.length []))


v7 p5 p6 =
    (String.length (String.fromInt 28))
