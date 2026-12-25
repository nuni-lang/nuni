-- expect: accept
-- expect-type: v12 : elm/core:Maybe.Maybe t0 -> { t1 | a : elm/core:Basics.Int } -> app:Main.U
-- expect-type: v16 : elm/core:Maybe.Maybe elm/core:String.String -> elm/core:String.String
-- expect-type: v19 : elm/core:Maybe.Maybe elm/core:String.String
-- expect-type: v3 : elm/core:Basics.Bool -> { a : elm/core:Basics.Int, b : elm/core:String.String } -> elm/core:Basics.Int
-- expect-type: v6 : t0 -> elm/core:Basics.Bool -> { a : elm/core:Basics.Int, b : elm/core:String.String }
-- expect-resolved: v12 = app:Main.A,app:Main.C,elm/core:Basics.add,elm/core:Basics.and,elm/core:String.length ; elm/core:Basics.add(_,_) elm/core:Basics.and(elm/core:Basics.and(_,_),elm/core:Basics.and(_,_))
-- expect-resolved: v16 = app:Main.B,app:Main.v3,elm/core:Basics.lt,elm/core:String.fromInt ; elm/core:Basics.lt(_,_)
-- expect-resolved: v19 = elm/core:Basics.append,elm/core:Maybe.Just ; elm/core:Basics.append(_,_)
-- expect-resolved: v3 = elm/core:String.fromInt,elm/core:String.length ;
-- expect-resolved: v6 = app:Main.C,app:Main.v3,elm/core:Basics.append,elm/core:Basics.eq,elm/core:Basics.not,elm/core:String.fromInt ; elm/core:Basics.append(_,_) elm/core:Basics.eq(_,_)
module Main exposing (..)


type U
    = A Int
    | B String
    | C


type alias R =
    { a : Int
    , b : String
    }


v3 : Bool -> R -> Int
v3 p1 p2 =
    (String.length (String.fromInt 61))


v6 p4 p5 =
    if (not True) then
        let
            l7 =
                C
        in
        case l7 of
            A n8 ->
                { a = n8, b = "s27" }

            B s9 ->
                { a = (v3 p5 { a = 86, b = "s31" }), b = (String.fromInt 27) }

            C ->
                { a = (v3 p5 { a = 36, b = "s75" }), b = (String.fromInt 19) }

    else
        if p5 then
            if (96 == ({ a = 86, b = "s47" }).a) then
                { a = 70, b = "s37" }

            else
                { a = 16, b = ("s68" ++ "s14") }

        else
            { a = 32, b = ({ a = 0, b = "s38" }).b }


v12 p10 p11 =
    let
        l13 =
            [ (p11).a, (String.length "s53") ]
    in
    case p10 of
        Just x14 ->
            if ((True && True) && (True && False)) then
                (A (5 + 76))

            else
                C

        Nothing ->
            C


v16 : Maybe String -> String
v16 p15 =
    case p15 of
        Just x17 ->
            if ((v3 False { a = 36, b = x17 }) < (v3 False { a = 88, b = x17 })) then
                x17

            else
                "s61"

        Nothing ->
            let
                l18 =
                    (B ({ a = 94, b = "s8" }).b)
            in
            (String.fromInt (v3 True { a = 97, b = "s50" }))


v19 =
    (Just ("s27" ++ "s62"))
