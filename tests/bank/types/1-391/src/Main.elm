-- expect: accept
-- expect-type: v10 : t0 -> t1 -> app:Main.U
-- expect-type: v12 : { a : elm/core:Basics.Int, b : elm/core:String.String } -> { a : elm/core:Basics.Int, b : elm/core:String.String }
-- expect-type: v15 : elm/core:Maybe.Maybe elm/core:String.String -> { a : elm/core:Basics.Int, b : elm/core:String.String } -> elm/core:Basics.Int
-- expect-type: v2 : { a : elm/core:Basics.Int, b : elm/core:String.String } -> elm/core:Basics.Bool
-- expect-type: v4 : { a : elm/core:Basics.Int, b : elm/core:String.String } -> app:Main.U
-- expect-resolved: v10 = app:Main.C ;
-- expect-resolved: v12 = ;
-- expect-resolved: v15 = elm/core:String.length ;
-- expect-resolved: v2 = ;
-- expect-resolved: v4 = app:Main.B,app:Main.C,elm/core:Basics.append,elm/core:Maybe.Just ; elm/core:Basics.append(_,_)
module Main exposing (..)


type U
    = A Int
    | B String
    | C


type alias R =
    { a : Int
    , b : String
    }


v2 : R -> Bool
v2 p1 =
    False


v4 : R -> U
v4 p3 =
    case C of
        A n5 ->
            case (Just ("s1" ++ "s48")) of
                Just x7 ->
                    C

                Nothing ->
                    C

        B s6 ->
            if True then
                (B (p3).b)

            else
                (B s6)

        C ->
            C


v10 p8 p9 =
    C


v12 : R -> R
v12 p11 =
    p11


v15 : Maybe String -> R -> Int
v15 p13 p14 =
    (String.length "s27")
