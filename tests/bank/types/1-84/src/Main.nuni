-- expect: accept
-- expect-type: v1 : app:Main.U
-- expect-type: v10 : elm/core:Basics.Int
-- expect-type: v11 : elm/core:Basics.Int
-- expect-type: v7 : t0 -> elm/core:String.String
-- expect-type: v8 : elm/core:Basics.Int
-- expect-type: v9 : { a : elm/core:Basics.Int, b : elm/core:String.String }
-- expect-resolved: v1 = app:Main.A,app:Main.B,app:Main.C,elm/core:Basics.add,elm/core:Basics.append,elm/core:List.length,elm/core:Maybe.Just,elm/core:String.fromInt ; elm/core:Basics.add(_,_) elm/core:Basics.append(_,_)
-- expect-resolved: v10 = app:Main.v8 ;
-- expect-resolved: v11 = elm/core:String.length ;
-- expect-resolved: v7 = ;
-- expect-resolved: v8 = elm/core:Basics.append,elm/core:String.length ; elm/core:Basics.append(_,_)
-- expect-resolved: v9 = app:Main.v1,app:Main.v7,app:Main.v8,elm/core:Basics.add ; elm/core:Basics.add(_,_)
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
    if True then
        let
            l2 =
                (String.fromInt (List.length []))
        in
        case C of
            A n3 ->
                (B (l2 ++ l2))

            B s4 ->
                (A 98)

            C ->
                (A (78 + 95))

    else
        case (Just "s32") of
            Just x5 ->
                (B "s25")

            Nothing ->
                (B (String.fromInt 92))


v7 p6 =
    "s94"


v8 =
    (String.length ("s47" ++ "s65"))


v9 : R
v9 =
    { a = (32 + v8), b = (v7 v1) }


v10 : Int
v10 =
    v8


v11 : Int
v11 =
    (String.length "s57")
