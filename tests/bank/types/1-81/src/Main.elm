-- expect: accept
-- expect-type: v2 : t0 -> elm/core:List.List number1
-- expect-type: v5 : app:Main.U -> elm/core:List.List elm/core:Basics.Int
-- expect-type: v8 : elm/core:Basics.Bool -> t0 -> elm/core:String.String
-- expect-resolved: v2 = elm/core:List.cons,elm/core:List.map ; elm/core:List.cons(_,_)
-- expect-resolved: v5 = app:Main.v2,elm/core:Maybe.Just ;
-- expect-resolved: v8 = elm/core:Maybe.Just,elm/core:Maybe.Nothing ;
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
    (List.map (\e3 -> e3) (12 :: []))


v5 : U -> List Int
v5 p4 =
    (v2 (Just "s68"))


v8 p6 p7 =
    if p6 then
        "s18"

    else
        let
            l9 =
                (Just "s57")
        in
        case Nothing of
            Just x10 ->
                "s72"

            Nothing ->
                ({ a = 72, b = "s32" }).b
