-- expect: accept
-- expect-type: v10 : t0 -> t1 -> elm/core:Basics.Bool
-- expect-type: v11 : elm/core:List.List elm/core:Basics.Int
-- expect-type: v15 : elm/core:Basics.Int
-- expect-type: v16 : elm/core:Basics.Int
-- expect-type: v17 : elm/core:Basics.Int
-- expect-type: v2 : elm/core:String.String -> elm/core:Basics.Int
-- expect-resolved: v10 = ;
-- expect-resolved: v11 = elm/core:List.map,elm/core:String.fromInt,elm/core:String.length ;
-- expect-resolved: v15 = app:Main.v2 ;
-- expect-resolved: v16 = app:Main.v15 ;
-- expect-resolved: v17 = app:Main.v11,elm/core:List.length ;
-- expect-resolved: v2 = app:Main.B,elm/core:Basics.lt,elm/core:List.length,elm/core:Maybe.Just,elm/core:String.length ; elm/core:Basics.lt(_,_)
module Main exposing (..)


type U
    = A Int
    | B String
    | C


type alias R =
    { a : Int
    , b : String
    }


v2 : String -> Int
v2 p1 =
    let
        l3 =
            (97 < 34)
    in
    case (B p1) of
        A n4 ->
            if l3 then
                (String.length p1)

            else
                55

        B s5 ->
            case (Just p1) of
                Just x6 ->
                    71

                Nothing ->
                    (List.length [])

        C ->
            case (Just "s16") of
                Just x7 ->
                    ({ a = 50, b = p1 }).a

                Nothing ->
                    ({ a = 72, b = "s56" }).a


v10 p8 p9 =
    False


v11 : List Int
v11 =
    let
        l12 =
            (String.length (String.fromInt 70))
    in
    (List.map (\e13 -> 82) (List.map (\e14 -> 16) []))


v15 =
    (v2 "s61")


v16 : Int
v16 =
    v15


v17 : Int
v17 =
    (List.length v11)
