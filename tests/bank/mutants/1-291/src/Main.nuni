-- expect: accept
-- expect-type: v10 : { a : elm/core:Basics.Int, b : elm/core:String.String } -> app:Main.U
-- expect-type: v18 : t0 -> t1 -> app:Main.U
-- expect-type: v3 : t0 -> t1 -> elm/core:List.List elm/core:Basics.Int
-- expect-type: v5 : elm/core:Maybe.Maybe elm/core:String.String
-- expect-type: v6 : elm/core:Basics.Bool
-- expect-resolved: v10 = app:Main.A,app:Main.C,app:Main.v5,elm/core:Maybe.Just,elm/core:String.length ;
-- expect-resolved: v18 = app:Main.C ;
-- expect-resolved: v3 = elm/core:List.cons,elm/core:List.length,elm/core:List.map ; elm/core:List.cons(_,_)
-- expect-resolved: v5 = elm/core:Maybe.Just ;
-- expect-resolved: v6 = app:Main.B,app:Main.v3,elm/core:Basics.append,elm/core:Basics.eq,elm/core:List.length ; elm/core:Basics.append(_,_) elm/core:Basics.eq(_,_) elm/core:Basics.eq(_,_)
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
    (List.map (\e4 -> (List.length [])) (55 :: []))


v5 : Maybe String
v5 =
    (Just "s55")


v6 : Bool
v6 =
    let
        l7 =
            (v3 (B "s42") (23 == 0))
    in
    let
        l8 =
            { a = (List.length []), b = ("s87" ++ "s37") }
    in
    (78 == 53)


v10 : R -> U
v10 p9 =
    case C of
        A n11 ->
            case (Just "s1") of
                Just x13 ->
                    C

                Nothing ->
                    C

        B s12 ->
            let
                l14 =
                    C
            in
            case v5 of
                Just x15 ->
                    (A (String.length s12))

                Nothing ->
                    C

        C ->
            C


v18 p16 p17 =
    C
