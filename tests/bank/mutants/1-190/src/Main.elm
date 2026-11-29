-- expect: accept
-- expect-type: v11 : number0 -> { a : number0, b : elm/core:String.String }
-- expect-type: v2 : t0 -> { a : number1, b : elm/core:String.String }
-- expect-type: v5 : app:Main.U -> t0 -> { a : elm/core:Basics.Int, b : elm/core:String.String }
-- expect-resolved: v11 = elm/core:Basics.add,elm/core:Maybe.Just,elm/core:Maybe.Nothing,elm/core:String.fromInt ; elm/core:Basics.add(_,_) elm/core:Basics.add(_,_)
-- expect-resolved: v2 = ;
-- expect-resolved: v5 = app:Main.B,elm/core:Basics.append,elm/core:String.length ; elm/core:Basics.append(_,_) elm/core:Basics.append(_,_)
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
    { a = 86, b = ({ a = 37, b = "s75" }).b }


v5 p3 p4 =
    let
        l6 =
            (String.length ({ a = 69, b = "s53" }).b)
    in
    case p3 of
        A n7 ->
            let
                l9 =
                    (B "s37")
            in
            { a = 84, b = ("s60" ++ "s86") }

        B s8 ->
            { a = l6, b = ("s24" ++ s8) }

        C ->
            { a = (String.length "s19"), b = "s38" }


v11 p10 =
    case (Just "s25") of
        Just x12 ->
                { a = (p10 + 85), b = x12 }

        Nothing ->
            case Nothing of
                Just x13 ->
                    { a = (p10 + 34), b = "s55" }

                Nothing ->
                    { a = ({ a = 48, b = "s41" }).a, b = (String.fromInt 40) }
