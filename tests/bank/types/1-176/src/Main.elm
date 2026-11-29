-- expect: accept
-- expect-type: v11 : elm/core:List.List elm/core:Basics.Int -> app:Main.U -> elm/core:List.List elm/core:Basics.Int
-- expect-type: v15 : t0 -> t1 -> elm/core:List.List elm/core:Basics.Int
-- expect-type: v20 : t0 -> t1 -> elm/core:List.List t2
-- expect-type: v22 : t0 -> elm/core:String.String
-- expect-type: v3 : elm/core:String.String -> app:Main.U -> elm/core:List.List elm/core:Basics.Int
-- expect-type: v5 : elm/core:Basics.Bool -> { a : elm/core:Basics.Int, b : elm/core:String.String }
-- expect-type: v6 : app:Main.U
-- expect-resolved: v11 = elm/core:Basics.eq,elm/core:Basics.not,elm/core:List.cons ; elm/core:Basics.eq(_,_) elm/core:List.cons(_,_)
-- expect-resolved: v15 = app:Main.C,app:Main.v11,elm/core:Basics.add,elm/core:List.cons,elm/core:List.map,elm/core:Maybe.Just,elm/core:String.length ; elm/core:Basics.add(_,_) elm/core:List.cons(_,_)
-- expect-resolved: v20 = ;
-- expect-resolved: v22 = ;
-- expect-resolved: v3 = ;
-- expect-resolved: v5 = elm/core:List.length ;
-- expect-resolved: v6 = app:Main.B,app:Main.C,elm/core:Basics.lt,elm/core:String.fromInt,elm/core:String.length ; elm/core:Basics.lt(_,_)
module Main exposing (..)


type U
    = A Int
    | B String
    | C


type alias R =
    { a : Int
    , b : String
    }


v3 : String -> U -> List Int
v3 p1 p2 =
    []


v5 : Bool -> R
v5 p4 =
    { a = (List.length []), b = ({ a = 1, b = "s73" }).b }


v6 : U
v6 =
    if (({ a = 95, b = "s9" }).a < (String.length "s43")) then
        case C of
            A n7 ->
                (B ({ a = n7, b = "s49" }).b)

            B s8 ->
                (B (String.fromInt 29))

            C ->
                (B "s37")

    else
        C


v11 : List Int -> U -> List Int
v11 p9 p10 =
    if (not (95 == 37)) then
        let
            l12 =
                p9
        in
        []

    else
        (19 :: p9)


v15 p13 p14 =
    case (Just "s33") of
        Just x16 ->
            (v11 (27 :: []) C)

        Nothing ->
            if True then
                [ (34 + 8), ({ a = 49, b = "s8" }).a ]

            else
                (List.map (\e17 -> (String.length "s4")) [ 18, 11 ])


v20 p18 p19 =
    []


v22 p21 =
    "s3"
