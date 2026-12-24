-- expect: accept
-- expect-type: v2 : t0 -> { a : number1, b : elm/core:String.String }
-- expect-type: v3 : elm/core:Basics.Bool
-- expect-type: v5 : t0 -> elm/core:Basics.Int
-- expect-type: v9 : elm/core:List.List elm/core:Basics.Int -> elm/core:Basics.Bool -> elm/core:Basics.Int
-- expect-resolved: v2 = elm/core:Basics.add ; elm/core:Basics.add(_,_)
-- expect-resolved: v3 = elm/core:Basics.eq,elm/core:Basics.not ; elm/core:Basics.eq(_,_)
-- expect-resolved: v5 = elm/core:Basics.add,elm/core:Basics.append,elm/core:Maybe.Just,elm/core:String.length ; elm/core:Basics.add(_,_) elm/core:Basics.append(_,_) elm/core:Basics.append(_,_)
-- expect-resolved: v9 = ;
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
    { a = (95 + 28), b = "s55" }


v3 =
    (not (49 == 89))


v5 p4 =
    case (Just ("s74" ++ "s28")) of
        Just x6 ->
            if False then
                ({ a = 87, b = x6 }).a

            else
                ((String.length "s33") + ({ a = 48, b = "s13" }).a)

        Nothing ->
            if True then
                (String.length ("s96" ++ "s51"))

            else
                39


v9 : List Int -> Bool -> Int
v9 p7 p8 =
    86
