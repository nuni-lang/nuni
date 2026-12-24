-- expect: accept
-- expect-type: v11 : elm/core:Basics.Bool
-- expect-type: v13 : t0 -> app:Main.U
-- expect-type: v14 : elm/core:List.List elm/core:Basics.Int
-- expect-type: v17 : t0 -> elm/core:Basics.Int
-- expect-type: v3 : elm/core:Maybe.Maybe elm/core:String.String -> t0 -> elm/core:String.String
-- expect-type: v9 : { a : elm/core:Basics.Int, b : elm/core:String.String } -> elm/core:Basics.Bool -> elm/core:Basics.Int
-- expect-resolved: v11 = ;
-- expect-resolved: v13 = app:Main.C ;
-- expect-resolved: v14 = app:Main.B,elm/core:Basics.append ; elm/core:Basics.append(_,_)
-- expect-resolved: v17 = app:Main.C,app:Main.v11,app:Main.v14,app:Main.v3,app:Main.v9,elm/core:Basics.append,elm/core:Basics.lt,elm/core:List.length,elm/core:Maybe.Just,elm/core:Maybe.Nothing,elm/core:String.length ; elm/core:Basics.append(_,_) elm/core:Basics.lt(_,_)
-- expect-resolved: v3 = elm/core:Basics.append,elm/core:Maybe.Just,elm/core:String.fromInt ; elm/core:Basics.append(_,_) elm/core:Basics.append(elm/core:Basics.append(_,_),_)
-- expect-resolved: v9 = elm/core:List.length,elm/core:List.map ;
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
    case (Just "s83") of
        Just x4 ->
            case p1 of
                Just x5 ->
                    ((x4 ++ "s49") ++ (String.fromInt 7))

                Nothing ->
                    ({ a = 26, b = "s40" }).b

        Nothing ->
            case p1 of
                Just x6 ->
                    (x6 ++ "s67")

                Nothing ->
                    (String.fromInt 3)


v9 : R -> Bool -> Int
v9 p7 p8 =
    (List.length (List.map (\e10 -> 6) []))


v11 =
    True


v13 p12 =
    C


v14 : List Int
v14 =
    let
        l15 =
            (B ("s38" ++ "s87"))
    in
    []


v17 p16 =
    if True then
        (v9 { a = 14, b = "s18" } v11)

    else
        if False then
            let
                l18 =
                    ((List.length v14) < ({ a = 84, b = "s4" }).a)
            in
            if v11 then
                (String.length "s60")

            else
                (String.length ("s2" ++ "s14"))

        else
            let
                l19 =
                    (Just (v3 Nothing C))
            in
            (String.length (v3 Nothing C))
