-- expect: accept
-- expect-type: v1 : app:Main.U
-- expect-type: v10 : elm/core:List.List elm/core:Basics.Int -> elm/core:Basics.Int -> app:Main.U
-- expect-type: v19 : { a : elm/core:Basics.Int, b : elm/core:String.String } -> elm/core:String.String -> elm/core:Maybe.Maybe elm/core:String.String
-- expect-type: v2 : elm/core:Basics.Bool
-- expect-type: v4 : elm/core:String.String -> app:Main.U
-- expect-type: v7 : app:Main.U -> elm/core:Basics.Bool -> elm/core:Basics.Bool
-- expect-resolved: v1 = app:Main.A ;
-- expect-resolved: v10 = app:Main.B,app:Main.C,app:Main.v1,app:Main.v4 ;
-- expect-resolved: v19 = elm/core:Basics.append,elm/core:Maybe.Just ; elm/core:Basics.append(_,_)
-- expect-resolved: v2 = elm/core:Basics.add,elm/core:Basics.lt ; elm/core:Basics.lt(_,elm/core:Basics.add(_,_))
-- expect-resolved: v4 = app:Main.C ;
-- expect-resolved: v7 = app:Main.v2,elm/core:Basics.not ;
module Main exposing (..)


type U
    = A Int
    | B String
    | C


type alias R =
    { a : Int
    , b : String
    }


v1 : U
v1 =
    (A 38)


v2 : Bool
v2 =
    (({ a = 77, b = "s7" }).a < (41 + 4))


v4 : String -> U
v4 p3 =
    C


v7 : U -> Bool -> Bool
v7 p5 p6 =
    if False then
        p6

    else
        (not v2)


v10 : List Int -> Int -> U
v10 p8 p9 =
    case C of
        A n11 ->
            C

        B s12 ->
            case v1 of
                A n13 ->
                    v1

                B s14 ->
                    v1

                C ->
                    v1

        C ->
            case (B ({ a = 25, b = "s40" }).b) of
                A n15 ->
                    (v4 "s45")

                B s16 ->
                    C

                C ->
                    v1


v19 : R -> String -> Maybe String
v19 p17 p18 =
    let
        l20 =
            [ ({ p17 | a = 26 }).a, ({ p17 | a = 27 }).a ]
    in
    (Just (p18 ++ p18))
