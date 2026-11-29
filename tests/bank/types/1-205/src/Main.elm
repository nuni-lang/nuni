-- expect: accept
-- expect-type: v12 : elm/core:Basics.Bool
-- expect-type: v14 : elm/core:Basics.Bool -> { a : elm/core:Basics.Int, b : elm/core:String.String }
-- expect-type: v3 : elm/core:Maybe.Maybe elm/core:String.String -> t0 -> elm/core:Maybe.Maybe elm/core:String.String
-- expect-type: v7 : elm/core:Basics.Bool
-- expect-type: v8 : elm/core:List.List number0
-- expect-resolved: v12 = app:Main.v7 ;
-- expect-resolved: v14 = elm/core:Basics.add,elm/core:String.fromInt ; elm/core:Basics.add(_,_)
-- expect-resolved: v3 = app:Main.A,elm/core:Basics.not,elm/core:Maybe.Just,elm/core:Maybe.Nothing,elm/core:String.length ;
-- expect-resolved: v7 = ;
-- expect-resolved: v8 = app:Main.B,elm/core:Basics.add,elm/core:List.cons,elm/core:List.map ; elm/core:Basics.add(_,_) elm/core:List.cons(elm/core:Basics.add(_,_),_)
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
    case (A (String.length "s63")) of
        A n4 ->
            if (not (not False)) then
                Nothing

            else
                p1

        B s5 ->
            p1

        C ->
            case (Just ({ a = 6, b = "s81" }).b) of
                Just x6 ->
                    Nothing

                Nothing ->
                    (Just "s97")


v7 =
    True


v8 =
    case (B ({ a = 92, b = "s73" }).b) of
        A n9 ->
            ((38 + 50) :: (List.map (\e11 -> e11) []))

        B s10 ->
            [ (59 + 78), 85 ]

        C ->
            []


v12 : Bool
v12 =
    v7


v14 : Bool -> R
v14 p13 =
    { a = (31 + 35), b = (String.fromInt 27) }
