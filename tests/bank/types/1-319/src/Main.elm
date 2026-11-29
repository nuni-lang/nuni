-- expect: accept
-- expect-type: v11 : t0 -> t1 -> elm/core:String.String
-- expect-type: v14 : t0 -> t1 -> number2
-- expect-type: v16 : { t0 | b : t1 } -> t1
-- expect-type: v19 : elm/core:Maybe.Maybe elm/core:String.String -> elm/core:List.List elm/core:Basics.Int -> elm/core:Maybe.Maybe elm/core:String.String
-- expect-type: v2 : elm/core:Basics.Int -> elm/core:List.List elm/core:Basics.Int
-- expect-type: v5 : t0 -> t1 -> elm/core:List.List number2
-- expect-type: v8 : elm/core:Basics.Bool -> elm/core:List.List elm/core:Basics.Int
-- expect-resolved: v11 = ;
-- expect-resolved: v14 = elm/core:Basics.add ; elm/core:Basics.add(_,elm/core:Basics.add(_,_))
-- expect-resolved: v16 = ;
-- expect-resolved: v19 = elm/core:Maybe.Just ;
-- expect-resolved: v2 = elm/core:Basics.and,elm/core:Basics.not ; elm/core:Basics.and(_,elm/core:Basics.and(_,_))
-- expect-resolved: v5 = elm/core:List.map ;
-- expect-resolved: v8 = app:Main.v2 ;
module Main exposing (..)


type U
    = A Int
    | B String
    | C


type alias R =
    { a : Int
    , b : String
    }


v2 : Int -> List Int
v2 p1 =
    if ((not True) && (False && True)) then
        [ p1, p1 ]

    else
        []


v5 p3 p4 =
    (List.map (\e6 -> ({ a = 55, b = "s11" }).a) [])


v8 : Bool -> List Int
v8 p7 =
    (v2 58)


v11 p9 p10 =
    ({ a = 95, b = "s42" }).b


v14 p12 p13 =
    (87 + (5 + 76))


v16 p15 =
    (p15).b


v19 : Maybe String -> List Int -> Maybe String
v19 p17 p18 =
    if True then
        (Just "s37")

    else
        p17
