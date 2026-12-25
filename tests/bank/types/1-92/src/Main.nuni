-- expect: accept
-- expect-type: v10 : t0 -> elm/core:List.List elm/core:Basics.Int
-- expect-type: v15 : { a : elm/core:Basics.Int, b : elm/core:String.String } -> app:Main.U -> elm/core:Basics.Bool
-- expect-type: v2 : { a : elm/core:Basics.Int, b : elm/core:String.String } -> elm/core:Maybe.Maybe elm/core:String.String
-- expect-resolved: v10 = elm/core:List.length,elm/core:List.map ;
-- expect-resolved: v15 = elm/core:Basics.eq ; elm/core:Basics.eq(_,_)
-- expect-resolved: v2 = app:Main.B,app:Main.C,elm/core:Basics.append,elm/core:Basics.not,elm/core:Maybe.Just,elm/core:Maybe.Nothing ; elm/core:Basics.append(_,_)
module Main exposing (..)


type U
    = A Int
    | B String
    | C


type alias R =
    { a : Int
    , b : String
    }


v2 : R -> Maybe String
v2 p1 =
    case C of
        A n3 ->
            let
                l5 =
                    (B "s59")
            in
            Nothing

        B s4 ->
            let
                l6 =
                    (not False)
            in
            case (Just ("s50" ++ s4)) of
                Just x7 ->
                    (Just s4)

                Nothing ->
                    (Just ({ p1 | a = 78 }).b)

        C ->
            case Nothing of
                Just x8 ->
                    Nothing

                Nothing ->
                    Nothing


v10 p9 =
    (List.map (\e11 -> (List.length [])) (List.map (\e12 -> 76) []))


v15 : R -> U -> Bool
v15 p13 p14 =
    (91 == (p13).a)
