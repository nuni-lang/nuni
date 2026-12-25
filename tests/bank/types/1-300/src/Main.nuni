-- expect: accept
-- expect-type: v10 : t0 -> t1 -> elm/core:Basics.Int
-- expect-type: v13 : elm/core:String.String -> elm/core:List.List elm/core:Basics.Int -> elm/core:Maybe.Maybe elm/core:String.String
-- expect-type: v14 : app:Main.U
-- expect-type: v2 : elm/core:String.String -> app:Main.U
-- expect-type: v22 : elm/core:List.List elm/core:Basics.Int -> elm/core:Maybe.Maybe elm/core:String.String -> app:Main.U
-- expect-type: v5 : elm/core:List.List elm/core:Basics.Int -> app:Main.U -> { a : elm/core:Basics.Int, b : elm/core:String.String }
-- expect-type: v7 : app:Main.U -> { a : elm/core:Basics.Int, b : elm/core:String.String }
-- expect-resolved: v10 = elm/core:List.length ;
-- expect-resolved: v13 = elm/core:Maybe.Just ;
-- expect-resolved: v14 = app:Main.A,app:Main.B,app:Main.C,app:Main.v2,elm/core:Basics.add,elm/core:Basics.append,elm/core:List.map,elm/core:Maybe.Just ; elm/core:Basics.add(_,_) elm/core:Basics.append(_,_)
-- expect-resolved: v2 = app:Main.C ;
-- expect-resolved: v22 = app:Main.B,app:Main.v13,app:Main.v14,elm/core:String.fromInt ;
-- expect-resolved: v5 = elm/core:Basics.append,elm/core:Basics.eq,elm/core:List.length,elm/core:String.length ; elm/core:Basics.append(_,_) elm/core:Basics.eq(_,_)
-- expect-resolved: v7 = ;
module Main exposing (..)


type U
    = A Int
    | B String
    | C


type alias R =
    { a : Int
    , b : String
    }


v2 : String -> U
v2 p1 =
    C


v5 : List Int -> U -> R
v5 p3 p4 =
    if (({ a = 65, b = "s7" }).a == 3) then
        { a = (List.length []), b = "s36" }

    else
        { a = (String.length "s6"), b = ("s25" ++ "s44") }


v7 : U -> R
v7 p6 =
    { a = 18, b = "s90" }


v10 p8 p9 =
    (List.length [])


v13 : String -> List Int -> Maybe String
v13 p11 p12 =
    (Just p11)


v14 =
    let
        l15 =
            (List.map (\e16 -> e16) [ 45, 28 ])
    in
    case (Just ("s31" ++ "s26")) of
        Just x17 ->
            case (A 27) of
                A n18 ->
                    (B x17)

                B s19 ->
                    (v2 "s58")

                C ->
                    (A (93 + 48))

        Nothing ->
            C


v22 : List Int -> Maybe String -> U
v22 p20 p21 =
    if False then
        (B "s39")

    else
        case (v13 ({ a = 32, b = "s3" }).b p20) of
            Just x23 ->
                v14

            Nothing ->
                (B (String.fromInt 65))
