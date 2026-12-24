-- expect: accept
-- expect-type: v11 : { a : elm/core:Basics.Int, b : elm/core:String.String } -> elm/core:Basics.Int
-- expect-type: v13 : { t0 | a : number1, b : elm/core:String.String } -> elm/core:Maybe.Maybe elm/core:String.String
-- expect-type: v2 : t0 -> elm/core:String.String
-- expect-type: v3 : elm/core:List.List number0
-- expect-type: v7 : elm/core:Basics.Bool
-- expect-type: v9 : { a : elm/core:Basics.Int, b : elm/core:String.String } -> elm/core:Basics.Bool
-- expect-resolved: v11 = ;
-- expect-resolved: v13 = app:Main.A,app:Main.v3,elm/core:Basics.not,elm/core:Maybe.Just,elm/core:Maybe.Nothing ;
-- expect-resolved: v2 = elm/core:Basics.append ; elm/core:Basics.append(_,_)
-- expect-resolved: v3 = app:Main.B,elm/core:Basics.add,elm/core:List.cons,elm/core:List.map,elm/core:String.fromInt ; elm/core:Basics.add(_,_) elm/core:List.cons(elm/core:Basics.add(_,_),_)
-- expect-resolved: v7 = elm/core:Basics.not ;
-- expect-resolved: v9 = app:Main.v7 ;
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
    (({ a = p1, b = "s21" }).b ++ "s80")


v3 =
    case (B (String.fromInt 73)) of
        A n4 ->
            ((38 + 50) :: (List.map (\e6 -> e6) []))

        B s5 ->
            [ (59 + 78), 85 ]

        C ->
            []


v7 : Bool
v7 =
    (not (not False))


v9 : R -> Bool
v9 p8 =
    v7


v11 : R -> Int
v11 p10 =
    59


v13 p12 =
    let
        l14 =
            let
                l15 =
                    v3
            in
            if (not False) then
                (p12).a

            else
                37
    in
    if True then
        case (A 41) of
            A n16 ->
                (Just ({ p12 | a = 55 }).b)

            B s17 ->
                (Just s17)

            C ->
                (Just "s55")

    else
        case Nothing of
            Just x18 ->
                Nothing

            Nothing ->
                Nothing
