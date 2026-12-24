-- expect: accept
-- expect-type: v10 : t0 -> t1 -> elm/core:String.String
-- expect-type: v12 : t0 -> elm/core:Basics.Int
-- expect-type: v17 : t0 -> t1 -> elm/core:Basics.Bool
-- expect-type: v3 : elm/core:String.String -> elm/core:Maybe.Maybe elm/core:String.String -> elm/core:List.List elm/core:Basics.Int
-- expect-type: v6 : t0 -> elm/core:Maybe.Maybe t1 -> elm/core:Maybe.Maybe t1
-- expect-resolved: v10 = elm/core:String.fromInt,elm/core:String.length ;
-- expect-resolved: v12 = elm/core:List.length,elm/core:List.map,elm/core:Maybe.Just,elm/core:String.fromInt,elm/core:String.length ;
-- expect-resolved: v17 = elm/core:Basics.lt,elm/core:List.length ; elm/core:Basics.lt(_,_)
-- expect-resolved: v3 = elm/core:List.length,elm/core:String.length ;
-- expect-resolved: v6 = elm/core:Maybe.Nothing ;
module Main exposing (..)


type U
    = A Int
    | B String
    | C


type alias R =
    { a : Int
    , b : String
    }


v3 : String -> Maybe String -> List Int
v3 p1 p2 =
    [ (List.length []), (String.length "s76") ]


v6 p4 p5 =
    case p5 of
        Just x7 ->
            p5

        Nothing ->
            Nothing


v10 p8 p9 =
    (String.fromInt (String.length "s89"))


v12 p11 =
    case (Just "s74") of
        Just x13 ->
            (List.length (List.map (\e14 -> e14) []))

        Nothing ->
            (String.length (String.fromInt 75))


v17 p15 p16 =
    (45 < (List.length []))
