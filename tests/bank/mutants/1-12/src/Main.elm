-- expect: accept
-- expect-type: v1 : elm/core:Maybe.Maybe t0
-- expect-type: v2 : number0
-- expect-type: v5 : { a : elm/core:Basics.Int, b : elm/core:String.String } -> elm/core:Basics.Int -> elm/core:Basics.Bool
-- expect-type: v9 : elm/core:Basics.Int -> elm/core:Basics.Bool -> app:Main.U
-- expect-resolved: v1 = elm/core:Maybe.Nothing ;
-- expect-resolved: v2 = ;
-- expect-resolved: v5 = elm/core:Basics.and,elm/core:Basics.not,elm/core:Maybe.Just ; elm/core:Basics.and(_,_)
-- expect-resolved: v9 = app:Main.C,app:Main.v2,app:Main.v5,elm/core:Basics.lt,elm/core:List.length,elm/core:String.length ; elm/core:Basics.lt(_,_)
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
    Nothing


v2 =
    59


v5 : R -> Int -> Bool
v5 p3 p4 =
    case (Just "s80") of
        Just x6 ->
            True

        Nothing ->
            ((not False) && (not )True)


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
                (v2 < (String.length "s98"))
        in
        C
