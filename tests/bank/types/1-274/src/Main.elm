-- expect: accept
-- expect-type: v13 : app:Main.U
-- expect-type: v2 : t0 -> elm/core:Basics.Bool
-- expect-type: v20 : { a : elm/core:Basics.Int, b : elm/core:String.String } -> elm/core:String.String
-- expect-type: v23 : t0 -> t1 -> elm/core:Basics.Bool
-- expect-type: v6 : t0 -> elm/core:Maybe.Maybe elm/core:String.String
-- expect-type: v8 : elm/core:Basics.Bool -> app:Main.U
-- expect-resolved: v13 = app:Main.A,app:Main.B,app:Main.C,app:Main.v8,elm/core:Basics.append,elm/core:List.map,elm/core:Maybe.Just ; elm/core:Basics.append(_,_)
-- expect-resolved: v2 = elm/core:Basics.and,elm/core:Basics.append,elm/core:Basics.eq,elm/core:Basics.lt,elm/core:Basics.not,elm/core:Maybe.Just,elm/core:Maybe.Nothing ; elm/core:Basics.and(elm/core:Basics.and(_,_),elm/core:Basics.eq(_,_)) elm/core:Basics.and(elm/core:Basics.eq(_,_),elm/core:Basics.lt(_,_)) elm/core:Basics.append(_,_) elm/core:Basics.eq(_,_)
-- expect-resolved: v20 = ;
-- expect-resolved: v23 = app:Main.v2,elm/core:Basics.and,elm/core:Basics.eq,elm/core:Basics.lt ; elm/core:Basics.and(_,_) elm/core:Basics.and(_,elm/core:Basics.eq(_,_)) elm/core:Basics.lt(_,_)
-- expect-resolved: v6 = elm/core:Basics.append,elm/core:Maybe.Just ; elm/core:Basics.append(_,_)
-- expect-resolved: v8 = app:Main.A,app:Main.B,app:Main.C,app:Main.v2,elm/core:Basics.append,elm/core:String.fromInt ; elm/core:Basics.append(_,_)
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
    case Nothing of
        Just x3 ->
            case (Just ("s48" ++ x3)) of
                Just x4 ->
                    ((55 == 77) && (48 < 41))

                Nothing ->
                    (not (18 == 11))

        Nothing ->
            ((True && True) && (2 == 67))


v6 p5 =
    (Just ("s54" ++ "s26"))


v8 : Bool -> U
v8 p7 =
    case (B "s25") of
        A n9 ->
            C

        B s10 ->
            if (v2 [ 18, 17 ]) then
                C

            else
                (A 72)

        C ->
            case (B ("s38" ++ "s87")) of
                A n11 ->
                    (B (String.fromInt 27))

                B s12 ->
                    C

                C ->
                    C


v13 =
    let
        l14 =
            (List.map (\e15 -> e15) [ 45, 28 ])
    in
    case (Just ("s31" ++ "s26")) of
        Just x16 ->
            case (A 27) of
                A n17 ->
                    (B x16)

                B s18 ->
                    (v8 True)

                C ->
                    (B "s67")

        Nothing ->
            C


v20 : R -> String
v20 p19 =
    "s45"


v23 p21 p22 =
    if (False && (64 == 77)) then
        ((v2 []) && True)

    else
        (({ a = 65, b = "s75" }).a < 51)
