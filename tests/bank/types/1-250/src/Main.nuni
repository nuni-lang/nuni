-- expect: accept
-- expect-type: v11 : t0 -> app:Main.U
-- expect-type: v12 : elm/core:List.List elm/core:Basics.Int
-- expect-type: v14 : app:Main.U
-- expect-type: v19 : elm/core:Basics.Bool
-- expect-type: v2 : t0 -> elm/core:Basics.Int
-- expect-type: v8 : { a : elm/core:Basics.Int, b : elm/core:String.String } -> elm/core:Basics.Bool -> elm/core:Basics.Int
-- expect-type: v9 : elm/core:Basics.Bool
-- expect-resolved: v11 = app:Main.C ;
-- expect-resolved: v12 = app:Main.B,elm/core:String.length ;
-- expect-resolved: v14 = app:Main.B,app:Main.v12,elm/core:Basics.append,elm/core:List.map,elm/core:Maybe.Just,elm/core:String.fromInt ; elm/core:Basics.append(_,_)
-- expect-resolved: v19 = ;
-- expect-resolved: v2 = app:Main.A,elm/core:Basics.and,elm/core:Basics.eq,elm/core:Basics.lt,elm/core:Basics.not,elm/core:Maybe.Just,elm/core:String.length ; elm/core:Basics.and(elm/core:Basics.lt(_,_),_) elm/core:Basics.eq(_,_)
-- expect-resolved: v8 = elm/core:String.fromInt,elm/core:String.length ;
-- expect-resolved: v9 = ;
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
    case (A 20) of
        A n3 ->
            if ((n3 < 33) && (not True)) then
                n3

            else
                ({ a = 8, b = p1 }).a

        B s4 ->
            if (not (34 == 8)) then
                ({ a = 8, b = "s77" }).a

            else
                (String.length ({ a = 26, b = "s40" }).b)

        C ->
            case (Just "s7") of
                Just x5 ->
                    ({ a = 44, b = "s92" }).a

                Nothing ->
                    ({ a = 7, b = p1 }).a


v8 : R -> Bool -> Int
v8 p6 p7 =
    (String.length (String.fromInt 6))


v9 =
    True


v11 p10 =
    C


v12 : List Int
v12 =
    let
        l13 =
            (B ({ a = 17, b = "s38" }).b)
    in
    [ (String.length "s27"), 1 ]


v14 =
    let
        l15 =
            (List.map (\e16 -> 95) v12)
    in
    case (Just (String.fromInt 60)) of
        Just x17 ->
            (B x17)

        Nothing ->
            let
                l18 =
                    { a = ({ a = 84, b = "s4" }).a, b = "s13" }
            in
            (B ("s60" ++ "s67"))


v19 : Bool
v19 =
    True
