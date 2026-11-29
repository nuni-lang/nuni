-- expect: accept
-- expect-type: v1 : elm/core:List.List number0
-- expect-type: v5 : elm/core:Basics.Bool
-- expect-type: v7 : { a : elm/core:Basics.Int, b : elm/core:String.String } -> elm/core:Basics.Bool
-- expect-resolved: v1 = app:Main.B,elm/core:Basics.add,elm/core:List.cons,elm/core:List.map ; elm/core:Basics.add(_,_) elm/core:List.cons(elm/core:Basics.add(_,_),_)
-- expect-resolved: v5 = elm/core:Basics.not ;
-- expect-resolved: v7 = app:Main.v5 ;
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
    case (B ({ a = 92, b = "s73" }).b) of
        A n2 ->
            ((38 + 50) :: (List.map (\e4 -> e4) []))

        B s3 ->
            [ (59 + 78), 85 ]

        C ->
            []


v5 : Bool
v5 =
    (not (not False))


v7 : R -> Bool
v7 p6 =
    v5
