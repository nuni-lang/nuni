-- expect: accept
-- expect-type: v10 : elm/core:Maybe.Maybe elm/core:String.String
-- expect-type: v11 : { a : elm/core:Basics.Int, b : elm/core:String.String }
-- expect-type: v12 : elm/core:Basics.Int
-- expect-type: v19 : { a : elm/core:Basics.Int, b : elm/core:String.String } -> elm/core:Maybe.Maybe elm/core:String.String -> elm/core:Maybe.Maybe elm/core:String.String
-- expect-type: v2 : t0 -> elm/core:List.List number1
-- expect-type: v5 : elm/core:String.String -> elm/core:String.String -> elm/core:Basics.Bool
-- expect-resolved: v10 = elm/core:Maybe.Just ;
-- expect-resolved: v11 = ;
-- expect-resolved: v12 = app:Main.A,app:Main.v10,elm/core:List.length,elm/core:Maybe.Just,elm/core:String.fromInt,elm/core:String.length ;
-- expect-resolved: v19 = app:Main.v10 ;
-- expect-resolved: v2 = elm/core:List.cons ; elm/core:List.cons(_,_)
-- expect-resolved: v5 = app:Main.B,elm/core:Basics.add,elm/core:Basics.and,elm/core:Basics.eq,elm/core:Basics.lt,elm/core:Basics.not,elm/core:List.length,elm/core:Maybe.Nothing ; elm/core:Basics.and(_,_) elm/core:Basics.and(_,_) elm/core:Basics.and(_,_) elm/core:Basics.eq(elm/core:Basics.add(_,_),elm/core:Basics.add(_,_)) elm/core:Basics.lt(_,_)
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
    (40 :: [])


v5 : String -> String -> Bool
v5 p3 p4 =
    case (B p4) of
        A n6 ->
            ((List.length []) < n6)

        B s7 ->
            case Nothing of
                Just x8 ->
                    ((37 + 5) == (32 + 99))

                Nothing ->
                    ((not True) && (not False))

        C ->
            let
                l9 =
                    (False && False)
            in
            (False && True)


v10 =
    (Just "s4")


v11 : R
v11 =
    { a = 96, b = ({ a = 94, b = "s8" }).b }


v12 : Int
v12 =
    case (Just "s0") of
        Just x13 ->
            let
                l14 =
                    (Just x13)
            in
            28

        Nothing ->
            let
                l15 =
                    (A (List.length []))
            in
            case v10 of
                Just x16 ->
                    ({ a = 37, b = "s52" }).a

                Nothing ->
                    (String.length (String.fromInt 11))


v19 : R -> Maybe String -> Maybe String
v19 p17 p18 =
    v10
