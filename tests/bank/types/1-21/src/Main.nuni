-- expect: accept
-- expect-type: v1 : elm/core:String.String
-- expect-type: v2 : elm/core:Basics.Bool
-- expect-type: v6 : t0 -> t1 -> elm/core:String.String
-- expect-resolved: v1 = elm/core:Basics.append ; elm/core:Basics.append(_,_)
-- expect-resolved: v2 = elm/core:Maybe.Just ;
-- expect-resolved: v6 = app:Main.v1 ;
module Main exposing (..)


type U
    = A Int
    | B String
    | C


type alias R =
    { a : Int
    , b : String
    }


v1 : String
v1 =
    (({ a = 67, b = "s49" }).b ++ ({ a = 64, b = "s25" }).b)


v2 =
    case (Just "s46") of
        Just x3 ->
            False

        Nothing ->
            True


v6 p4 p5 =
    ({ a = p5, b = v1 }).b
