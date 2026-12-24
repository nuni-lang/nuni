-- expect: accept
-- expect-type: v17 : elm/core:Basics.Int
-- expect-type: v23 : t0 -> elm/core:Basics.Int
-- expect-type: v3 : app:Main.U -> { a : elm/core:Basics.Int, b : elm/core:String.String } -> elm/core:String.String
-- expect-type: v9 : t0 -> t1 -> elm/core:List.List elm/core:Basics.Int
-- expect-resolved: v17 = app:Main.A,elm/core:Basics.add,elm/core:String.length ; elm/core:Basics.add(_,_) elm/core:Basics.add(_,elm/core:Basics.add(_,_))
-- expect-resolved: v23 = elm/core:List.length ;
-- expect-resolved: v3 = elm/core:List.length,elm/core:List.map,elm/core:String.fromInt ;
-- expect-resolved: v9 = app:Main.A,elm/core:List.cons,elm/core:List.map,elm/core:Maybe.Just,elm/core:String.length ; elm/core:List.cons(_,_)
module Main exposing (..)


type U
    = A Int
    | B String
    | C


type alias R =
    { a : Int
    , b : String
    }


v3 : U -> R -> String
v3 p1 p2 =
    let
        l4 =
            let
                l5 =
                    (List.map (\e6 -> e6) [])
            in
            (String.fromInt (List.length []))
    in
    "s47"


v9 p7 p8 =
    case (A 78) of
        A n10 ->
            case (Just ({ a = n10, b = "s4" }).b) of
                Just x12 ->
                    [ n10, n10 ]

                Nothing ->
                    (99 :: [ 93, n10 ])

        B s11 ->
            (List.map (\e13 -> 40) [ 47, 93 ])

        C ->
            case (Just "s47") of
                Just x14 ->
                    (List.map (\e15 -> 6) (List.map (\e16 -> 75) []))

                Nothing ->
                    [ (String.length "s85"), 27 ]


v17 =
    case (A 52) of
        A n18 ->
            case (A ({ a = n18, b = "s75" }).a) of
                A n20 ->
                    82

                B s21 ->
                    (21 + (n18 + 52))

                C ->
                    84

        B s19 ->
            ({ a = 29, b = s19 }).a

        C ->
            ((String.length "s37") + ({ a = 9, b = "s44" }).a)


v23 p22 =
    (List.length [])
