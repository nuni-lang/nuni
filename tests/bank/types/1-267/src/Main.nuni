-- expect: accept
-- expect-type: v2 : elm/core:Basics.Bool -> elm/core:List.List elm/core:Basics.Int
-- expect-type: v4 : elm/core:Basics.Bool
-- expect-type: v6 : { a : elm/core:Basics.Int, b : elm/core:String.String } -> elm/core:Basics.Bool
-- expect-type: v8 : { a : elm/core:Basics.Int, b : elm/core:String.String } -> elm/core:Basics.Int
-- expect-resolved: v2 = elm/core:Basics.add,elm/core:Maybe.Just ; elm/core:Basics.add(_,_)
-- expect-resolved: v4 = elm/core:Basics.not ;
-- expect-resolved: v6 = app:Main.v4 ;
-- expect-resolved: v8 = ;
module Main exposing (..)


type U
    = A Int
    | B String
    | C


type alias R =
    { a : Int
    , b : String
    }


v2 : Bool -> List Int
v2 p1 =
    case (Just ({ a = 48, b = "s79" }).b) of
        Just x3 ->
            [ (59 + 78), 85 ]

        Nothing ->
            []


v4 : Bool
v4 =
    (not (not False))


v6 : R -> Bool
v6 p5 =
    v4


v8 : R -> Int
v8 p7 =
    59
