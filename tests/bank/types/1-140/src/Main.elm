-- expect: accept
-- expect-type: v12 : { a : elm/core:Basics.Int, b : elm/core:String.String } -> elm/core:String.String
-- expect-type: v17 : elm/core:Maybe.Maybe elm/core:String.String -> elm/core:List.List elm/core:Basics.Int
-- expect-type: v3 : t0 -> t1 -> elm/core:Maybe.Maybe t2
-- expect-type: v6 : elm/core:Maybe.Maybe elm/core:String.String -> elm/core:Basics.Bool -> app:Main.U
-- expect-type: v7 : elm/core:String.String
-- expect-resolved: v12 = app:Main.C,app:Main.v7,elm/core:Basics.add,elm/core:Basics.lt,elm/core:String.fromInt,elm/core:String.length ; elm/core:Basics.lt(_,elm/core:Basics.add(_,_))
-- expect-resolved: v17 = app:Main.C,app:Main.v7,elm/core:List.cons,elm/core:List.map,elm/core:Maybe.Nothing,elm/core:String.length ; elm/core:List.cons(_,_)
-- expect-resolved: v3 = elm/core:Maybe.Nothing ;
-- expect-resolved: v6 = app:Main.A ;
-- expect-resolved: v7 = app:Main.v6,elm/core:Basics.append,elm/core:List.length,elm/core:Maybe.Nothing,elm/core:String.fromInt ; elm/core:Basics.append(_,_)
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
    Nothing


v6 : Maybe String -> Bool -> U
v6 p4 p5 =
    (A 84)


v7 =
    case Nothing of
        Just x8 ->
            "s13"

        Nothing ->
            case (v6 Nothing False) of
                A n9 ->
                    "s94"

                B s10 ->
                    (String.fromInt (List.length []))

                C ->
                    ((String.fromInt 81) ++ "s90")


v12 : R -> String
v12 p11 =
    if (97 < (19 + 37)) then
        let
            l13 =
                p11
        in
        case C of
            A n14 ->
                v7

            B s15 ->
                ({ a = 42, b = s15 }).b

            C ->
                (String.fromInt (String.length v7))

    else
        v7


v17 : Maybe String -> List Int
v17 p16 =
    case Nothing of
        Just x18 ->
            [ ({ a = 68, b = v7 }).a, 39 ]

        Nothing ->
            case C of
                A n19 ->
                    ((String.length "s24") :: [])

                B s20 ->
                    []

                C ->
                    (List.map (\e21 -> (String.length v7)) [ 33, 22 ])
