-- expect: accept
-- expect-type: v1 : elm/core:String.String
-- expect-type: v10 : elm/core:Basics.Bool
-- expect-type: v13 : elm/core:Basics.Int -> elm/core:String.String -> elm/core:Basics.Int
-- expect-type: v3 : elm/core:String.String -> elm/core:Basics.Int
-- expect-type: v7 : t0 -> elm/core:Maybe.Maybe elm/core:String.String
-- expect-resolved: v1 = elm/core:Basics.append ; elm/core:Basics.append(elm/core:Basics.append(_,_),_)
-- expect-resolved: v10 = elm/core:Basics.add,elm/core:Basics.lt ; elm/core:Basics.lt(_,elm/core:Basics.add(_,_))
-- expect-resolved: v13 = app:Main.B,app:Main.v1,elm/core:List.length,elm/core:String.length ;
-- expect-resolved: v3 = app:Main.v1,elm/core:Basics.add,elm/core:Basics.append,elm/core:Basics.not,elm/core:List.length,elm/core:Maybe.Nothing,elm/core:String.length ; elm/core:Basics.add(_,_) elm/core:Basics.append(_,_)
-- expect-resolved: v7 = app:Main.B,app:Main.v1,elm/core:Basics.append,elm/core:Maybe.Just,elm/core:Maybe.Nothing,elm/core:String.fromInt ; elm/core:Basics.append(_,_)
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
    (("s4" ++ "s70") ++ "s72")


v3 : String -> Int
v3 p2 =
    if (not (not False)) then
        (List.length [ 0, 31 ])

    else
        let
            l4 =
                (v1 ++ ({ a = 14, b = "s1" }).b)
        in
        case Nothing of
            Just x5 ->
                (String.length ({ a = 32, b = "s35" }).b)

            Nothing ->
                ((String.length "s63") + ({ a = 70, b = "s19" }).a)


v7 p6 =
    case (B v1) of
        A n8 ->
            if False then
                (Just ({ a = 6, b = "s58" }).b)

            else
                (Just ("s46" ++ v1))

        B s9 ->
            Nothing

        C ->
            if False then
                (Just ({ a = 39, b = "s73" }).b)

            else
                (Just (String.fromInt 80))


v10 : Bool
v10 =
    (79 < (41 + 36))


v13 : Int -> String -> Int
v13 p11 p12 =
    case (B v1) of
        A n14 ->
            (String.length v1)

        B s15 ->
            p11

        C ->
            (List.length [])
