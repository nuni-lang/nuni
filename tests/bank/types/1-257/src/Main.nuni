-- expect: accept
-- expect-type: v11 : elm/core:List.List elm/core:Basics.Int -> elm/core:Basics.Bool -> elm/core:Basics.Int
-- expect-type: v3 : elm/core:Basics.Int -> elm/core:List.List elm/core:Basics.Int -> elm/core:List.List elm/core:Basics.Int
-- expect-type: v8 : app:Main.U -> elm/core:Basics.Bool -> elm/core:Basics.Int
-- expect-resolved: v11 = app:Main.B,app:Main.v8,elm/core:Basics.eq,elm/core:Maybe.Just,elm/core:Maybe.Nothing,elm/core:String.fromInt,elm/core:String.length ; elm/core:Basics.eq(_,_)
-- expect-resolved: v3 = app:Main.B,elm/core:List.length,elm/core:String.fromInt ;
-- expect-resolved: v8 = app:Main.v3,elm/core:List.length ;
module Main exposing (..)


type U
    = A Int
    | B String
    | C


type alias R =
    { a : Int
    , b : String
    }


v3 : Int -> List Int -> List Int
v3 p1 p2 =
    case (B (String.fromInt 80)) of
        A n4 ->
            []

        B s5 ->
            [ (List.length p2), p1 ]

        C ->
            [ p1, 94 ]


v8 : U -> Bool -> Int
v8 p6 p7 =
    (List.length (v3 96 []))


v11 : List Int -> Bool -> Int
v11 p9 p10 =
    let
        l12 =
            (Just (String.fromInt 75))
    in
    let
        l13 =
            []
    in
    if (96 == ({ a = 86, b = "s47" }).a) then
        case Nothing of
            Just x14 ->
                37

            Nothing ->
                (v8 (B "s68") p10)

    else
        (String.length (String.fromInt 90))
