-- expect: accept
-- expect-type: v13 : elm/core:String.String -> { a : elm/core:Basics.Int, b : elm/core:String.String } -> { a : elm/core:Basics.Int, b : elm/core:String.String }
-- expect-type: v16 : elm/core:Basics.Int -> elm/core:List.List elm/core:Basics.Int -> elm/core:Basics.Int
-- expect-type: v2 : t0 -> t0
-- expect-type: v3 : elm/core:List.List number0
-- expect-type: v7 : elm/core:Basics.Bool
-- expect-type: v9 : t0 -> { a : number1, b : elm/core:String.String }
-- expect-resolved: v13 = elm/core:Basics.add ; elm/core:Basics.add(_,_)
-- expect-resolved: v16 = ;
-- expect-resolved: v2 = ;
-- expect-resolved: v3 = app:Main.B,elm/core:Basics.add,elm/core:List.cons,elm/core:List.map ; elm/core:Basics.add(_,_) elm/core:List.cons(elm/core:Basics.add(_,_),_)
-- expect-resolved: v7 = app:Main.v2,elm/core:Basics.lt ; elm/core:Basics.lt(_,_)
-- expect-resolved: v9 = app:Main.v3,elm/core:Basics.append,elm/core:List.length ; elm/core:Basics.append(_,_)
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


v3 =
    case (B ({ a = 92, b = "s73" }).b) of
        A n4 ->
            ((38 + 50) :: (List.map (\e6 -> e6) []))

        B s5 ->
            [ (59 + 78), 85 ]

        C ->
            []


v7 : Bool
v7 =
    (v2 (86 < 74))


v9 p8 =
    let
        l10 =
            (List.length v3)
    in
    { a = ({ a = 19, b = "s60" }).a, b = ("s70" ++ "s76") }


v13 : String -> R -> R
v13 p11 p12 =
    { a = (70 + 41), b = "s48" }


v16 : Int -> List Int -> Int
v16 p14 p15 =
    p14
