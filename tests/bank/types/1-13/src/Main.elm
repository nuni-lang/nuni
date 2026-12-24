-- expect: accept
-- expect-type: v1 : elm/core:Basics.Int
-- expect-type: v11 : t0 -> t1 -> number2
-- expect-type: v6 : t0 -> t1 -> elm/core:Maybe.Maybe t0
-- expect-type: v7 : elm/core:Maybe.Maybe elm/core:String.String
-- expect-resolved: v1 = app:Main.C,elm/core:List.length ;
-- expect-resolved: v11 = ;
-- expect-resolved: v6 = elm/core:Maybe.Just ;
-- expect-resolved: v7 = app:Main.v6,elm/core:Maybe.Nothing ;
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
    case C of
        A n2 ->
            22

        B s3 ->
            ({ a = 67, b = "s86" }).a

        C ->
            (List.length [ 25, 91 ])


v6 p4 p5 =
    (Just p4)


v7 : Maybe String
v7 =
    case (v6 "s61" { a = 80, b = "s4" }) of
        Just x8 ->
            Nothing

        Nothing ->
            (v6 ({ a = 95, b = "s74" }).b { a = 86, b = "s19" })


v11 p9 p10 =
    1
