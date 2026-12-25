-- expect: accept
-- expect-type: v10 : elm/core:Basics.Bool
-- expect-type: v12 : { a : elm/core:Basics.Int, b : elm/core:String.String } -> elm/core:Basics.Bool
-- expect-type: v14 : { a : elm/core:Basics.Int, b : elm/core:String.String } -> elm/core:Basics.Int
-- expect-type: v16 : { a : elm/core:Basics.Int, b : elm/core:String.String } -> elm/core:Maybe.Maybe elm/core:String.String
-- expect-type: v3 : elm/core:Basics.Int -> elm/core:Basics.Bool -> elm/core:String.String
-- expect-type: v9 : app:Main.U
-- expect-resolved: v10 = elm/core:Basics.not ;
-- expect-resolved: v12 = app:Main.v10 ;
-- expect-resolved: v14 = ;
-- expect-resolved: v16 = app:Main.v12,app:Main.v14,elm/core:Basics.not,elm/core:List.length,elm/core:List.map,elm/core:Maybe.Just ;
-- expect-resolved: v3 = app:Main.B,app:Main.C,elm/core:List.length,elm/core:Maybe.Just,elm/core:String.fromInt ;
-- expect-resolved: v9 = app:Main.C ;
module Main exposing (..)


type U
    = A Int
    | B String
    | C


type alias R =
    { a : Int
    , b : String
    }


v3 : Int -> Bool -> String
v3 p1 p2 =
    case C of
        A n4 ->
            (String.fromInt 46)

        B s5 ->
            case (B "s97") of
                A n6 ->
                    "s45"

                B s7 ->
                    ({ a = 73, b = "s65" }).b

                C ->
                    (String.fromInt (List.length []))

        C ->
            case (Just ({ a = p1, b = "s53" }).b) of
                Just x8 ->
                    x8

                Nothing ->
                    "s59"


v9 =
    C


v10 : Bool
v10 =
    (not (not False))


v12 : R -> Bool
v12 p11 =
    v10


v14 : R -> Int
v14 p13 =
    59


v16 p15 =
    let
        l17 =
            let
                l18 =
                    [ (List.length []), (List.length []) ]
            in
            if (not (v12 p15)) then
                (v14 p15)

            else
                (v14 { p15 | a = 0 })
    in
    case (Just ({ a = l17, b = "s93" }).b) of
        Just x19 ->
            (Just x19)

        Nothing ->
            let
                l20 =
                    (List.map (\e21 -> e21) [])
            in
            (Just ({ p15 | a = 47 }).b)
