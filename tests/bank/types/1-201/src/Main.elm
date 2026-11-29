-- expect: accept
-- expect-type: v12 : app:Main.U -> elm/core:Basics.Bool -> elm/core:Basics.Int
-- expect-type: v13 : elm/core:Basics.Bool
-- expect-type: v3 : elm/core:Basics.Bool -> { a : elm/core:Basics.Int, b : elm/core:String.String } -> elm/core:List.List elm/core:Basics.Int
-- expect-resolved: v12 = app:Main.v3,elm/core:List.length ;
-- expect-resolved: v13 = app:Main.C,app:Main.v12,elm/core:Basics.eq ; elm/core:Basics.eq(_,_)
-- expect-resolved: v3 = app:Main.A,elm/core:Basics.add,elm/core:Basics.append,elm/core:Basics.lt,elm/core:Basics.not,elm/core:List.length,elm/core:Maybe.Just,elm/core:Maybe.Nothing,elm/core:String.length ; elm/core:Basics.add(_,_) elm/core:Basics.append(_,_) elm/core:Basics.append(_,_) elm/core:Basics.lt(_,_)
module Main exposing (..)


type U
    = A Int
    | B String
    | C


type alias R =
    { a : Int
    , b : String
    }


v3 : Bool -> R -> List Int
v3 p1 p2 =
    let
        l4 =
            Nothing
    in
    case (A (String.length "s63")) of
        A n5 ->
            if (not (not False)) then
                []

            else
                [ n5, n5 ]

        B s6 ->
            case (Just ("s58" ++ "s49")) of
                Just x7 ->
                    [ (List.length []), 21 ]

                Nothing ->
                    [ (String.length s6), (String.length "s15") ]

        C ->
            let
                l8 =
                    ((String.length "s44") < (String.length "s38"))
            in
            case (Just ("s79" ++ "s53")) of
                Just x9 ->
                    [ (59 + 78), 85 ]

                Nothing ->
                    [ (p2).a, (List.length []) ]


v12 : U -> Bool -> Int
v12 p10 p11 =
    (List.length (v3 False { a = 27, b = "s82" }))


v13 =
    (({ a = 19, b = "s60" }).a == (v12 C True))
