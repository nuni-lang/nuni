-- expect: accept
-- expect-type: v1 : elm/core:Basics.Bool
-- expect-type: v3 : t0 -> app:Main.U
-- expect-type: v4 : elm/core:List.List elm/core:Basics.Int
-- expect-type: v6 : app:Main.U
-- expect-resolved: v1 = ;
-- expect-resolved: v3 = app:Main.C ;
-- expect-resolved: v4 = app:Main.B,elm/core:Basics.add ; elm/core:Basics.add(_,_)
-- expect-resolved: v6 = app:Main.B,app:Main.v3,app:Main.v4,elm/core:Basics.add,elm/core:Basics.append,elm/core:Basics.lt,elm/core:List.length,elm/core:List.map,elm/core:Maybe.Just,elm/core:String.fromInt ; elm/core:Basics.append(_,_) elm/core:Basics.append(_,_) elm/core:Basics.lt(_,elm/core:Basics.add(_,_))
module Main exposing (..)


type U
    = A Int
    | B String
    | C


type alias R =
    { a : Int
    , b : String
    }


v1 =
    True


v3 p2 =
    C


v4 : List Int
v4 =
    let
        l5 =
            (B ({ a = 17, b = "s38" }).b)
    in
    [ (61 + 27), 1 ]


v6 =
    let
        l7 =
            (List.map (\e8 -> 95) v4)
    in
    case (Just (String.fromInt 60)) of
        Just x9 ->
            (B x9)

        Nothing ->
            let
                l10 =
                    { a = (List.length v4), b = ("s13" ++ "s16") }
            in
            if (60 < (93 + 48)) then
                (v3 ("s45" ++ "s82"))

            else
                (v3 "s16")
