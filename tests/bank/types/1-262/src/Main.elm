-- expect: accept
-- expect-type: v12 : { a : elm/core:Basics.Int, b : elm/core:String.String } -> elm/core:Basics.Bool -> elm/core:Basics.Int
-- expect-type: v3 : t0 -> t1 -> app:Main.U
-- expect-type: v5 : t0 -> elm/core:Maybe.Maybe elm/core:String.String
-- expect-resolved: v12 = elm/core:List.length,elm/core:List.map ;
-- expect-resolved: v3 = app:Main.A,elm/core:String.length ;
-- expect-resolved: v5 = app:Main.B,app:Main.C,app:Main.v3,elm/core:Basics.lt,elm/core:Maybe.Just,elm/core:Maybe.Nothing ; elm/core:Basics.lt(_,_)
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
    (A (String.length "s9"))


v5 p4 =
    let
        l6 =
            if True then
                (v3 { a = 34, b = "s8" } (8 < 55))

            else
                (B ({ a = 4, b = "s26" }).b)
    in
    case C of
        A n7 ->
            Nothing

        B s8 ->
            case (Just s8) of
                Just x9 ->
                    Nothing

                Nothing ->
                    (Just "s67")

        C ->
            (Just "s3")


v12 : R -> Bool -> Int
v12 p10 p11 =
    (List.length (List.map (\e13 -> 6) []))
