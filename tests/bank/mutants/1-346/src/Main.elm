-- expect: accept
-- expect-type: v10 : { a : elm/core:Basics.Int, b : elm/core:String.String } -> elm/core:Basics.Int -> elm/core:Basics.Int
-- expect-type: v14 : elm/core:Maybe.Maybe elm/core:String.String -> elm/core:String.String -> elm/core:Basics.Bool
-- expect-type: v17 : t0 -> t1 -> elm/core:List.List elm/core:Basics.Int
-- expect-type: v3 : app:Main.U -> app:Main.U -> elm/core:Basics.Bool
-- expect-type: v7 : t0 -> number1
-- expect-resolved: v10 = elm/core:String.length ;
-- expect-resolved: v14 = app:Main.C,app:Main.v3,elm/core:Basics.and ; elm/core:Basics.and(_,_)
-- expect-resolved: v17 = app:Main.A,app:Main.C,app:Main.v7,elm/core:Basics.append,elm/core:List.map,elm/core:Maybe.Just,elm/core:String.length ; elm/core:Basics.append(_,_)
-- expect-resolved: v3 = app:Main.A,elm/core:Basics.and,elm/core:Basics.lt,elm/core:String.length ; elm/core:Basics.and(_,elm/core:Basics.and(_,_)) elm/core:Basics.lt(_,_) elm/core:Basics.lt(_,_)
-- expect-resolved: v7 = ;
module Main exposing (..)


type U
    = A Int
    | B String
    | C


type alias R =
    { a : Int
    , b : String
    }


v3 : U -> U -> Bool
v3 p1 p2 =
    case (A 38) of
        A n4 ->
            ((String.length "s27") < n4)

        B s5 ->
            (True && (False && True))

        C ->
            (28 < 65)


v7 p6 =
    ({ a = 82, b = "s89" }).a


v10 : R -> Int -> Int
v10 p8 p9 =
    let
        l11 =
            False
    in
    (String.length "s60")


v14 : Maybe String -> String -> Bool
v14 p12 p13 =
    (True && (v3 C C))


v17 p15 p16 =
    let
        l18 =
            case (Just ("s77" ++ "s89")) of
                Just x19 ->
                    (A (v7 True))

                Nothing ->
                    C
    in
    (List.map (\e20 -> (String.length "s75")) [p16])
