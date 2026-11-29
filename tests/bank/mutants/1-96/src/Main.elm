-- expect: accept
-- expect-type: v1_ : elm/core:List.List number0
-- expect-type: v4 : app:Main.U
-- expect-type: v6 : t0 -> elm/core:String.String
-- expect-resolved: v1_ = elm/core:List.cons,elm/core:Maybe.Just ; elm/core:List.cons(_,_)
-- expect-resolved: v4 = app:Main.B,elm/core:String.fromInt ;
-- expect-resolved: v6 = ;
module Main exposing (..)


type U
    = A Int
    | B String
    | C


type alias R =
    { a : Int
    , b : String
    }


v1_ =
    let
        l2 =
            { a = 66, b = "s71" }
    in
    case (Just "s98") of
        Just x3 ->
            []

        Nothing ->
            (58 :: [ 32, 8 ])


v4 : U
v4 =
    (B (String.fromInt 92))


v6 p5 =
    "s94"
