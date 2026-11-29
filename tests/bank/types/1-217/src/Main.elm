-- expect: accept
-- expect-type: v10 : elm/core:Basics.Bool
-- expect-type: v12 : elm/core:Basics.Bool -> { a : elm/core:Basics.Int, b : elm/core:String.String }
-- expect-type: v3 : t0 -> { t1 | a : elm/core:Basics.Int } -> elm/core:Basics.Bool
-- expect-type: v5 : elm/core:Basics.Bool
-- expect-type: v6 : elm/core:List.List number0
-- expect-resolved: v10 = app:Main.v5 ;
-- expect-resolved: v12 = elm/core:Basics.add,elm/core:String.fromInt ; elm/core:Basics.add(_,_)
-- expect-resolved: v3 = elm/core:Basics.append,elm/core:Basics.eq,elm/core:Maybe.Just,elm/core:String.length ; elm/core:Basics.append(_,_) elm/core:Basics.eq(_,_)
-- expect-resolved: v5 = ;
-- expect-resolved: v6 = app:Main.B,elm/core:Basics.add,elm/core:List.cons,elm/core:List.map ; elm/core:Basics.add(_,_) elm/core:List.cons(elm/core:Basics.add(_,_),_)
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
    case (Just ("s58" ++ "s65")) of
        Just x4 ->
            False

        Nothing ->
            if False then
                (({ p2 | a = 58 }).a == (String.length "s23"))

            else
                False


v5 =
    True


v6 =
    case (B ({ a = 92, b = "s73" }).b) of
        A n7 ->
            ((38 + 50) :: (List.map (\e9 -> e9) []))

        B s8 ->
            [ (59 + 78), 85 ]

        C ->
            []


v10 : Bool
v10 =
    v5


v12 : Bool -> R
v12 p11 =
    { a = (31 + 35), b = (String.fromInt 27) }
