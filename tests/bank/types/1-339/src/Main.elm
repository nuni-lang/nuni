-- expect: accept
-- expect-type: v1 : elm/core:Maybe.Maybe elm/core:String.String
-- expect-type: v11 : { a : elm/core:Basics.Int, b : elm/core:String.String } -> app:Main.U
-- expect-type: v4 : t0 -> t1 -> elm/core:List.List elm/core:Basics.Int
-- expect-type: v6 : elm/core:Maybe.Maybe elm/core:String.String
-- expect-type: v7 : elm/core:Basics.Bool
-- expect-resolved: v1 = elm/core:Maybe.Nothing ;
-- expect-resolved: v11 = app:Main.A,app:Main.C,app:Main.v6,elm/core:Maybe.Just,elm/core:String.length ;
-- expect-resolved: v4 = elm/core:List.cons,elm/core:List.length,elm/core:List.map ; elm/core:List.cons(_,_)
-- expect-resolved: v6 = app:Main.v1 ;
-- expect-resolved: v7 = app:Main.B,app:Main.v4,elm/core:Basics.append,elm/core:Basics.eq,elm/core:List.length ; elm/core:Basics.append(_,_) elm/core:Basics.eq(_,_) elm/core:Basics.eq(_,_)
module Main exposing (..)


type U
    = A Int
    | B String
    | C


type alias R =
    { a : Int
    , b : String
    }


v1 : Maybe String
v1 =
    Nothing


v4 p2 p3 =
    (List.map (\e5 -> (List.length [])) (55 :: []))


v6 : Maybe String
v6 =
    v1


v7 : Bool
v7 =
    let
        l8 =
            (v4 (23 == 0) (B "s42"))
    in
    let
        l9 =
            { a = (List.length []), b = ("s87" ++ "s37") }
    in
    (78 == 53)


v11 : R -> U
v11 p10 =
    case C of
        A n12 ->
            case (Just "s1") of
                Just x14 ->
                    C

                Nothing ->
                    C

        B s13 ->
            let
                l15 =
                    C
            in
            case v6 of
                Just x16 ->
                    (A (String.length s13))

                Nothing ->
                    C

        C ->
            C
