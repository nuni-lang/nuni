-- expect: accept
-- expect-type: v14 : elm/core:Basics.Bool -> { a : elm/core:Basics.Int, b : elm/core:String.String } -> app:Main.U
-- expect-type: v15 : app:Main.U
-- expect-type: v16 : elm/core:String.String
-- expect-type: v3 : elm/core:String.String -> elm/core:List.List elm/core:Basics.Int -> { a : elm/core:Basics.Int, b : elm/core:String.String }
-- expect-resolved: v14 = app:Main.A ;
-- expect-resolved: v15 = app:Main.B,elm/core:Basics.append ; elm/core:Basics.append(_,_)
-- expect-resolved: v16 = elm/core:Basics.append ; elm/core:Basics.append(elm/core:Basics.append(_,_),elm/core:Basics.append(_,_))
-- expect-resolved: v3 = app:Main.A,app:Main.B,app:Main.C,elm/core:Basics.add,elm/core:List.length,elm/core:Maybe.Just,elm/core:Maybe.Nothing,elm/core:String.fromInt,elm/core:String.length ; elm/core:Basics.add(_,_)
module Main exposing (..)


type U
    = A Int
    | B String
    | C


type alias R =
    { a : Int
    , b : String
    }


v3 : String -> List Int -> R
v3 p1 p2 =
    let
        l4 =
            case (Just p1) of
                Just x5 ->
                    (Just (String.fromInt 38))

                Nothing ->
                    Nothing
    in
    case l4 of
        Just x6 ->
            let
                l7 =
                    (A (List.length p2))
            in
            case (B "s35") of
                A n8 ->
                    { a = (String.length "s63"), b = ({ a = 19, b = "s62" }).b }

                B s9 ->
                    { a = (String.length "s65"), b = p1 }

                C ->
                    { a = 21, b = ({ a = 63, b = "s6" }).b }

        Nothing ->
            case C of
                A n10 ->
                    { a = (46 + n10), b = p1 }

                B s11 ->
                    { a = 87, b = ({ a = 15, b = "s92" }).b }

                C ->
                    { a = (String.length "s81"), b = (String.fromInt 38) }


v14 : Bool -> R -> U
v14 p12 p13 =
    (A 41)


v15 : U
v15 =
    (B ("s62" ++ "s66"))


v16 =
    (("s36" ++ "s86") ++ ("s35" ++ "s96"))
