-- expect: accept
-- expect-type: v11 : { t0 | b : t1 } -> t1
-- expect-type: v13 : t0 -> { a : elm/core:Basics.Int, b : elm/core:String.String }
-- expect-type: v14 : elm/core:List.List elm/core:Basics.Int
-- expect-type: v2 : t0 -> elm/core:Basics.Int
-- expect-type: v6 : t0 -> t1 -> elm/core:Basics.Int
-- expect-type: v7 : app:Main.U
-- expect-type: v9 : elm/core:Maybe.Maybe elm/core:String.String -> elm/core:Basics.Bool
-- expect-resolved: v11 = ;
-- expect-resolved: v13 = elm/core:Basics.append,elm/core:String.length ; elm/core:Basics.append(_,_)
-- expect-resolved: v14 = app:Main.B,app:Main.v11,app:Main.v2,elm/core:List.cons,elm/core:List.length,elm/core:List.map,elm/core:Maybe.Just ; elm/core:List.cons(_,_)
-- expect-resolved: v2 = elm/core:Basics.add,elm/core:Basics.append,elm/core:List.length,elm/core:Maybe.Just,elm/core:String.length ; elm/core:Basics.add(elm/core:Basics.add(_,_),_) elm/core:Basics.append(_,_)
-- expect-resolved: v6 = elm/core:String.fromInt,elm/core:String.length ;
-- expect-resolved: v7 = app:Main.C ;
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
    case (Just ("s74" ++ "s28")) of
        Just x3 ->
            if False then
                ({ a = 31, b = "s5" }).a

            else
                (String.length ({ a = 87, b = "s83" }).b)

        Nothing ->
            ((45 + 18) + (List.length []))


v6 p4 p5 =
    (String.length (String.fromInt 28))


v7 : U
v7 =
    C


v9 : Maybe String -> Bool
v9 p8 =
    True


v11 p10 =
    (p10).b


v13 p12 =
    { a = (String.length "s75"), b = ("s78" ++ "s81") }


v14 =
    case (B (v11 { a = 34, b = "s44" })) of
        A n15 ->
            let
                l17 =
                    n15
            in
            case (Just (v11 { a = 17, b = "s89" })) of
                Just x18 ->
                    []

                Nothing ->
                    (List.map (\e19 -> 58) [])

        B s16 ->
            ((v2 False) :: (List.map (\e20 -> 38) []))

        C ->
            [ 28, (List.length []) ]
