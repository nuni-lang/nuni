-- expect: accept
-- expect-type: v1 : elm/core:Basics.Bool
-- expect-type: v12 : elm/core:String.String
-- expect-type: v6 : elm/core:Maybe.Maybe elm/core:String.String -> app:Main.U
-- expect-type: v7 : { a : elm/core:Basics.Int, b : elm/core:String.String }
-- expect-resolved: v1 = app:Main.A,elm/core:Basics.and,elm/core:String.fromInt ; elm/core:Basics.and(elm/core:Basics.and(_,_),elm/core:Basics.and(_,_))
-- expect-resolved: v12 = app:Main.C,elm/core:Basics.append,elm/core:Maybe.Nothing,elm/core:String.fromInt ; elm/core:Basics.append(_,_)
-- expect-resolved: v6 = app:Main.A ;
-- expect-resolved: v7 = app:Main.B,elm/core:Basics.add,elm/core:Basics.lt ; elm/core:Basics.add(_,_) elm/core:Basics.lt(_,elm/core:Basics.add(_,_))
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
    let
        l2 =
            case (A 84) of
                A n3 ->
                    { a = 16, b = (String.fromInt 25) }

                B s4 ->
                    { a = ({ a = 36, b = s4 }).a, b = s4 }

                C ->
                    { a = 45, b = ({ a = 40, b = "s3" }).b }
    in
    ((False && False) && (True && True))


v6 : Maybe String -> U
v6 p5 =
    (A 64)


v7 : R
v7 =
    case (B ({ a = 75, b = "s50" }).b) of
        A n8 ->
            let
                l10 =
                    []
            in
            { a = n8, b = "s66" }

        B s9 ->
            let
                l11 =
                    { a = 41, b = ({ a = 89, b = "s71" }).b }
            in
            { l11 | a = 6 }

        C ->
            if (({ a = 21, b = "s5" }).a < (14 + 21)) then
                { a = (51 + 67), b = ({ a = 2, b = "s61" }).b }

            else
                { a = 20, b = "s67" }


v12 : String
v12 =
    case C of
        A n13 ->
            (String.fromInt n13)

        B s14 ->
            case Nothing of
                Just x15 ->
                    s14

                Nothing ->
                    "s85"

        C ->
            ((String.fromInt 13) ++ "s44")
