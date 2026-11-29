-- expect: accept
-- expect-type: v14 : t0 -> elm/core:List.List number1
-- expect-type: v17 : app:Main.U -> elm/core:List.List elm/core:Basics.Int
-- expect-type: v2 : elm/core:List.List elm/core:Basics.Int -> elm/core:String.String
-- expect-type: v4 : t0 -> elm/core:Basics.Bool
-- expect-type: v9 : elm/core:Maybe.Maybe elm/core:String.String
-- expect-resolved: v14 = elm/core:List.cons,elm/core:List.map ; elm/core:List.cons(_,_)
-- expect-resolved: v17 = app:Main.v14,app:Main.v9 ;
-- expect-resolved: v2 = elm/core:String.fromInt ;
-- expect-resolved: v4 = app:Main.C,elm/core:Basics.and,elm/core:Basics.append,elm/core:Basics.lt,elm/core:Maybe.Just,elm/core:Maybe.Nothing ; elm/core:Basics.and(elm/core:Basics.and(_,_),elm/core:Basics.lt(_,_)) elm/core:Basics.append(_,_)
-- expect-resolved: v9 = elm/core:Basics.eq,elm/core:Maybe.Just,elm/core:Maybe.Nothing,elm/core:String.length ; elm/core:Basics.eq(_,_)
module Main exposing (..)


type U
    = A Int
    | B String
    | C


type alias R =
    { a : Int
    , b : String
    }


v2 : List Int -> String
v2 p1 =
    (String.fromInt ({ a = 6, b = "s45" }).a)


v4 p3 =
    case C of
        A n5 ->
            True

        B s6 ->
            case Nothing of
                Just x7 ->
                    ((True && True) && (2 < 76))

                Nothing ->
                    False

        C ->
            let
                l8 =
                    (Just ("s50" ++ "s46"))
            in
            False


v9 : Maybe String
v9 =
    case (Just "s14") of
        Just x10 ->
            let
                l11 =
                    ((String.length x10) == (String.length "s86"))
            in
            case (Just x10) of
                Just x12 ->
                    (Just "s47")

                Nothing ->
                    (Just "s31")

        Nothing ->
            Nothing


v14 p13 =
    (List.map (\e15 -> e15) (12 :: []))


v17 : U -> List Int
v17 p16 =
    (v14 v9)
