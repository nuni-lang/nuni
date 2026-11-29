-- expect: accept
-- expect-type: v10 : elm/core:Basics.Bool
-- expect-type: v12 : t0 -> app:Main.U
-- expect-type: v13 : elm/core:List.List elm/core:Basics.Int
-- expect-type: v15 : app:Main.U
-- expect-type: v3 : app:Main.U -> { a : elm/core:Basics.Int, b : elm/core:String.String } -> elm/core:Maybe.Maybe elm/core:String.String
-- expect-type: v8 : { a : elm/core:Basics.Int, b : elm/core:String.String } -> elm/core:Basics.Bool -> elm/core:Basics.Int
-- expect-resolved: v10 = ;
-- expect-resolved: v12 = app:Main.C ;
-- expect-resolved: v13 = app:Main.B,elm/core:String.length ;
-- expect-resolved: v15 = app:Main.A,app:Main.B,app:Main.C,app:Main.v12,app:Main.v13,elm/core:Basics.add,elm/core:Basics.append,elm/core:List.map,elm/core:Maybe.Just ; elm/core:Basics.add(_,_) elm/core:Basics.append(_,_)
-- expect-resolved: v3 = elm/core:Maybe.Just,elm/core:Maybe.Nothing,elm/core:String.fromInt ;
-- expect-resolved: v8 = elm/core:List.length,elm/core:List.map ;
module Main exposing (..)


type U
    = A Int
    | B String
    | C


type alias R =
    { a : Int
    , b : String
    }


v3 : U -> R -> Maybe String
v3 p1 p2 =
    case (Just "s18") of
        Just x4 ->
            let
                l5 =
                    []
            in
            Nothing

        Nothing ->
            if True then
                (Just (String.fromInt 35))

            else
                Nothing


v8 : R -> Bool -> Int
v8 p6 p7 =
    (List.length (List.map (\e9 -> 6) []))


v10 =
    True


v12 p11 =
    C


v13 : List Int
v13 =
    let
        l14 =
            (B ({ a = 17, b = "s38" }).b)
    in
    [ (String.length "s27"), 1 ]


v15 =
    let
        l16 =
            (List.map (\e17 -> 95) v13)
    in
    case (Just ("s31" ++ "s26")) of
        Just x18 ->
            case (A 27) of
                A n19 ->
                    (B x18)

                B s20 ->
                    (v12 "s58")

                C ->
                    (A (93 + 48))

        Nothing ->
            C
