-- expect: accept
-- expect-type: v14 : elm/core:Basics.Bool
-- expect-type: v17 : elm/core:String.String -> elm/core:Maybe.Maybe elm/core:String.String -> elm/core:List.List elm/core:Basics.Int
-- expect-type: v24 : elm/core:Basics.Bool -> elm/core:String.String
-- expect-type: v3 : elm/core:Basics.Int -> app:Main.U -> elm/core:Maybe.Maybe elm/core:String.String
-- expect-type: v6 : elm/core:List.List elm/core:Basics.Int -> elm/core:List.List elm/core:Basics.Int -> elm/core:List.List elm/core:Basics.Int
-- expect-type: v8 : { a : elm/core:Basics.Int, b : elm/core:String.String } -> app:Main.U
-- expect-resolved: v14 = ;
-- expect-resolved: v17 = app:Main.A,app:Main.v14,app:Main.v6,app:Main.v8,elm/core:List.cons,elm/core:List.length,elm/core:List.map,elm/core:String.length ; elm/core:List.cons(_,_) elm/core:List.cons(_,_)
-- expect-resolved: v24 = ;
-- expect-resolved: v3 = elm/core:Maybe.Just,elm/core:String.fromInt ;
-- expect-resolved: v6 = elm/core:Basics.add,elm/core:List.cons ; elm/core:List.cons(elm/core:Basics.add(_,_),_)
-- expect-resolved: v8 = app:Main.B,app:Main.C,app:Main.v3,elm/core:Basics.add,elm/core:Basics.append,elm/core:Basics.lt,elm/core:Maybe.Just,elm/core:String.length ; elm/core:Basics.add(_,_) elm/core:Basics.append(_,_) elm/core:Basics.append(_,_) elm/core:Basics.lt(_,elm/core:Basics.add(_,_))
module Main exposing (..)


type U
    = A Int
    | B String
    | C


type alias R =
    { a : Int
    , b : String
    }


v3 : Int -> U -> Maybe String
v3 p1 p2 =
    (Just (String.fromInt 30))


v6 : List Int -> List Int -> List Int
v6 p4 p5 =
    ((92 + 78) :: [])


v8 : R -> U
v8 p7 =
    case C of
        A n9 ->
            case (Just "s1") of
                Just x11 ->
                    C

                Nothing ->
                    C

        B s10 ->
            let
                l12 =
                    C
            in
            case (v3 (78 + 64) l12) of
                Just x13 ->
                    C

                Nothing ->
                    l12

        C ->
            if ((String.length "s94") < (47 + 87)) then
                (B ("s97" ++ "s50"))

            else
                (B ("s12" ++ "s61"))


v14 =
    False


v17 : String -> Maybe String -> List Int
v17 p15 p16 =
    case (A ({ a = 23, b = "s75" }).a) of
        A n18 ->
            (v6 (v6 [] []) (v6 [] []))

        B s19 ->
            case (v8 { a = 52, b = p15 }) of
                A n20 ->
                    ((String.length p15) :: (List.map (\e22 -> 73) []))

                B s21 ->
                    []

                C ->
                    (v6 [] [ 49, 3 ])

        C ->
            if v14 then
                [ (List.length []), 76 ]

            else
                (v6 (17 :: []) [ 19, 97 ])


v24 : Bool -> String
v24 p23 =
    "s62"
