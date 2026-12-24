-- expect: accept
-- expect-type: v12 : t0 -> t1 -> elm/core:Basics.Bool
-- expect-type: v2 : t0 -> number1
-- expect-type: v3 : elm/core:Basics.Bool
-- expect-type: v6 : elm/core:Basics.Int -> elm/core:Basics.Bool -> app:Main.U
-- expect-resolved: v12 = app:Main.v3,elm/core:Basics.and,elm/core:Basics.append,elm/core:Basics.not,elm/core:Maybe.Just ; elm/core:Basics.and(_,_) elm/core:Basics.append(_,_)
-- expect-resolved: v2 = ;
-- expect-resolved: v3 = elm/core:Basics.and,elm/core:Basics.not ; elm/core:Basics.and(_,_)
-- expect-resolved: v6 = app:Main.B,app:Main.C,elm/core:Basics.and,elm/core:Basics.append,elm/core:Basics.lt,elm/core:Basics.not,elm/core:String.length ; elm/core:Basics.and(_,_) elm/core:Basics.append(_,_) elm/core:Basics.lt(_,_)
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
    80


v3 : Bool
v3 =
    ((not False) && (not True))


v6 : Int -> Bool -> U
v6 p4 p5 =
    if ((not p5) && (not False)) then
        let
            l7 =
                { a = p4, b = "s58" }
        in
        let
            l8 =
                (p4 < (String.length "s98"))
        in
        C

    else
        if p5 then
            (B ("s53" ++ "s53"))

        else
            let
                l9 =
                    (B "s59")
            in
            C


v12 p10 p11 =
    case (Just ("s58" ++ "s50")) of
        Just x13 ->
            (False && (not True))

        Nothing ->
            v3
