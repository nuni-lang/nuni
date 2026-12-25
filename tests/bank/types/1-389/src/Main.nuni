-- expect: accept
-- expect-type: v3 : t0 -> t1 -> app:Main.U
-- expect-type: v4 : app:Main.U
-- expect-type: v7 : elm/core:Maybe.Maybe elm/core:String.String -> elm/core:List.List elm/core:Basics.Int -> elm/core:Maybe.Maybe elm/core:String.String
-- expect-type: v8 : app:Main.U
-- expect-resolved: v3 = app:Main.C ;
-- expect-resolved: v4 = app:Main.A,elm/core:String.length ;
-- expect-resolved: v7 = elm/core:Maybe.Just ;
-- expect-resolved: v8 = app:Main.v3,elm/core:Basics.lt,elm/core:String.fromInt ; elm/core:Basics.lt(_,_)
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
    C


v4 =
    (A (String.length "s30"))


v7 : Maybe String -> List Int -> Maybe String
v7 p5 p6 =
    if True then
        (Just "s37")

    else
        p5


v8 : U
v8 =
    (v3 (String.fromInt 73) (94 < 8))
