-- expect: accept
-- expect-type: v3 : t0 -> t1 -> t1
-- expect-type: v4 : elm/core:Basics.Bool
-- expect-type: v7 : { a : elm/core:Basics.Int, b : elm/core:String.String } -> { a : elm/core:Basics.Int, b : elm/core:String.String }
-- expect-resolved: v3 = ;
-- expect-resolved: v4 = elm/core:Basics.lt,elm/core:Maybe.Nothing ; elm/core:Basics.lt(_,_)
-- expect-resolved: v7 = elm/core:Basics.add ; elm/core:Basics.add(_,_)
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
    p2


v4 =
    case Nothing of
        Just x5 ->
            True

        Nothing ->
            (91 < 23)


v7 : R -> R
v7 p6 =
    let
        l8 =
            { p6 | a = (87 + 37) }
    in
    { p6 | a = 53 }
