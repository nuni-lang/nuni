-- expect: accept
-- expect-type: v1 : elm/core:Basics.Int
-- expect-type: v11 : t0 -> elm/core:Basics.Int
-- expect-type: v12 : { a : elm/core:Basics.Int, b : elm/core:String.String }
-- expect-type: v17 : app:Main.U -> elm/core:Basics.Int -> { a : elm/core:Basics.Int, b : elm/core:String.String }
-- expect-type: v19 : elm/core:List.List elm/core:Basics.Int -> app:Main.U
-- expect-type: v5 : elm/core:List.List elm/core:Basics.Int -> elm/core:List.List elm/core:Basics.Int
-- expect-type: v9 : elm/core:Basics.Bool
-- expect-resolved: v1 = app:Main.C,elm/core:Basics.add,elm/core:Basics.not,elm/core:List.length,elm/core:String.fromInt,elm/core:String.length ; elm/core:Basics.add(_,_)
-- expect-resolved: v11 = app:Main.v1 ;
-- expect-resolved: v12 = app:Main.B,app:Main.v1,app:Main.v11,app:Main.v9,elm/core:Basics.append,elm/core:Maybe.Nothing,elm/core:String.fromInt ; elm/core:Basics.append(_,_)
-- expect-resolved: v17 = app:Main.v12,elm/core:List.length ;
-- expect-resolved: v19 = app:Main.C ;
-- expect-resolved: v5 = app:Main.v1,elm/core:Basics.lt,elm/core:List.cons,elm/core:List.map,elm/core:Maybe.Just,elm/core:String.fromInt ; elm/core:Basics.lt(_,_) elm/core:List.cons(_,_)
-- expect-resolved: v9 = app:Main.v1,elm/core:Basics.eq ; elm/core:Basics.eq(_,_)
module Main exposing (..)


type U
    = A Int
    | B String
    | C


type alias R =
    { a : Int
    , b : String
    }


v1 : Int
v1 =
    if (not False) then
        18

    else
        case C of
            A n2 ->
                ({ a = 5, b = "s13" }).a

            B s3 ->
                (String.length (String.fromInt 25))

            C ->
                (({ a = 52, b = "s1" }).a + (List.length []))


v5 : List Int -> List Int
v5 p4 =
    if (95 < v1) then
        case (Just (String.fromInt v1)) of
            Just x6 ->
                (List.map (\e7 -> e7) (14 :: p4))

            Nothing ->
                p4

    else
        (List.map (\e8 -> v1) [ 66, v1 ])


v9 =
    (v1 == ({ a = v1, b = "s90" }).a)


v11 p10 =
    ({ a = v1, b = "s64" }).a


v12 : R
v12 =
    case (B (String.fromInt 75)) of
        A n13 ->
            { a = n13, b = "s23" }

        B s14 ->
            if v9 then
                { a = 56, b = "s23" }

            else
                { a = (v11 Nothing), b = "s38" }

        C ->
            { a = v1, b = ("s11" ++ "s47") }


v17 : U -> Int -> R
v17 p15 p16 =
    { v12 | a = (List.length []) }


v19 : List Int -> U
v19 p18 =
    C
