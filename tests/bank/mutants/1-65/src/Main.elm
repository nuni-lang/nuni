-- expect: accept
-- expect-type: v12 : elm/core:Basics.Int -> t0 -> elm/core:Basics.Int
-- expect-type: v2 : elm/core:Maybe.Maybe elm/core:String.String -> elm/core:Basics.Bool
-- expect-type: v4 : { t0 | b : t1 } -> t1
-- expect-type: v6 : t0 -> { a : elm/core:Basics.Int, b : elm/core:String.String }
-- expect-type: v7 : elm/core:Basics.Int
-- expect-resolved: v12 = app:Main.v2,app:Main.v4,app:Main.v7,elm/core:Basics.not,elm/core:List.length,elm/core:List.map,elm/core:Maybe.Just,elm/core:Maybe.Nothing ;
-- expect-resolved: v2 = ;
-- expect-resolved: v4 = ;
-- expect-resolved: v6 = elm/core:List.length,elm/core:String.fromInt ;
-- expect-resolved: v7 = app:Main.C,elm/core:List.length ;
module Main exposing (..)


type U
    = A Int
    | B String
    | C


type alias R =
    { a : Int
    , b : String
    }


v2 : Maybe String -> Bool
v2 p1 =
    True


v4 p3 =
    (p3).b


v6 p5 =
    { a = (List.length []), b = (String.fromInt 73) }


v7 =
    case C of
        A n8 ->
            ({ a = 63, b = "s97" }).a

        B s9 ->
            51

        C ->
            (List.length [ 4, 70 ])


v12 p10 p11 =
    if (not (v2 Nothing)) then
        ({ a = 31, b = "s15" }).a

    else
        case (Just (v4 { a = v7, b = "s28" })) of
            Just x13 ->
                 (List.length (List.map (\e14 -> 18) []))

            Nothing ->
                p10
