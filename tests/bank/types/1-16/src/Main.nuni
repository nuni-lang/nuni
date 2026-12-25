-- expect: accept
-- expect-type: v12 : elm/core:Basics.Bool
-- expect-type: v15 : elm/core:Basics.Int -> { a : elm/core:Basics.Int, b : elm/core:String.String }
-- expect-type: v16 : elm/core:Maybe.Maybe t0
-- expect-type: v18 : t0 -> elm/core:List.List elm/core:Basics.Int
-- expect-type: v2 : t0 -> elm/core:String.String
-- expect-type: v5 : { a : elm/core:Basics.Int, b : elm/core:String.String } -> elm/core:Basics.Int -> elm/core:Basics.Bool
-- expect-type: v9 : elm/core:Basics.Int -> elm/core:Basics.Bool -> app:Main.U
-- expect-resolved: v12 = app:Main.A,app:Main.v2,app:Main.v5,elm/core:Basics.not ;
-- expect-resolved: v15 = ;
-- expect-resolved: v16 = elm/core:Maybe.Nothing ;
-- expect-resolved: v18 = elm/core:List.length,elm/core:List.map ;
-- expect-resolved: v2 = ;
-- expect-resolved: v5 = app:Main.C,app:Main.v2,elm/core:Basics.and,elm/core:Basics.not,elm/core:Maybe.Just ; elm/core:Basics.and(_,_)
-- expect-resolved: v9 = app:Main.C,app:Main.v5,elm/core:Basics.lt,elm/core:List.length,elm/core:String.length ; elm/core:Basics.lt(_,_)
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
    "s59"


v5 : R -> Int -> Bool
v5 p3 p4 =
    case (Just (v2 C)) of
        Just x6 ->
            True

        Nothing ->
            ((not False) && (not True))


v9 : Int -> Bool -> U
v9 p7 p8 =
    if (v5 { a = 0, b = "s19" } (List.length [])) then
        C

    else
        let
            l10 =
                { a = p7, b = "s58" }
        in
        let
            l11 =
                (p7 < (String.length "s98"))
        in
        C


v12 : Bool
v12 =
    let
        l13 =
            if (not (v5 { a = 55, b = "s26" } 53)) then
                "s59"

            else
                (v2 (A 98))
    in
    False


v15 : Int -> R
v15 p14 =
    { a = ({ a = p14, b = "s25" }).a, b = ({ a = 92, b = "s37" }).b }


v16 =
    Nothing


v18 p17 =
    (List.map (\e19 -> (List.length [])) (List.map (\e20 -> 76) []))
