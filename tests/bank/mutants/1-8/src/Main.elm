-- expect: accept
-- expect-type: v17 : t0 -> elm/core:Basics.Int -> elm/core:String.String
-- expect-type: v19 : app:Main.U -> elm/core:Maybe.Maybe elm/core:String.String
-- expect-type: v21 : t0 -> elm/core:Basics.Bool
-- expect-type: v3 : t0 -> t1 -> elm/core:Basics.Bool
-- expect-type: v7 : elm/core:List.List number0 -> t1 -> elm/core:Maybe.Maybe elm/core:String.String
-- expect-resolved: v17 = elm/core:String.fromInt ;
-- expect-resolved: v19 = elm/core:Maybe.Nothing ;
-- expect-resolved: v21 = app:Main.C,app:Main.v17,app:Main.v3,app:Main.v7,elm/core:Basics.add,elm/core:Basics.and,elm/core:Basics.eq,elm/core:Basics.lt,elm/core:String.length ; elm/core:Basics.and(_,_) elm/core:Basics.eq(elm/core:Basics.add(_,_),_) elm/core:Basics.lt(_,elm/core:Basics.add(_,_))
-- expect-resolved: v3 = elm/core:Basics.add,elm/core:Basics.and,elm/core:Basics.eq ; elm/core:Basics.add(_,_) elm/core:Basics.and(elm/core:Basics.eq(_,_),elm/core:Basics.and(_,_))
-- expect-resolved: v7 = app:Main.A,app:Main.C,elm/core:Basics.add,elm/core:Maybe.Just,elm/core:Maybe.Nothing,elm/core:String.fromInt ; elm/core:Basics.add(_,_)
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
    let
        l4 =
            { a = (85 + 76), b = "s59" }
    in
    ((22 == 93) && (True && False))


v7 p5 p6 =
    let
        l8 =
            case (A ({ a = 18 }).a) of
                A n9 ->
                    p5

                B s10 ->
                    p5

                C ->
                    [ (3 + 18), ({ a = 3, b = "s67" }).a ]
    in
    case C of
        A n11 ->
            Nothing

        B s12 ->
            (Just (String.fromInt 53))

        C ->
            case C of
                A n13 ->
                    Nothing

                B s14 ->
                    (Just (String.fromInt 98))

                C ->
                    Nothing


v17 p15 p16 =
    (String.fromInt p16)


v19 : U -> Maybe String
v19 p18 =
    Nothing


v21 p20 =
    case (v7 [ 75, 16 ] (v17 50 79)) of
        Just x22 ->
            if ((String.length "s25") < (92 + 37)) then
                (v3 p20 [ 17, 73 ])

            else
                ((v3 C []) && (v3 C []))

        Nothing ->
            ((35 + 91) == ({ a = 97, b = "s79" }).a)
