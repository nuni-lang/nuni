-- expect: accept
-- expect-type: v1 : { a : elm/core:Basics.Int, b : elm/core:String.String }
-- expect-type: v16 : t0 -> t1 -> { a : elm/core:Basics.Int, b : elm/core:String.String }
-- expect-type: v20 : elm/core:String.String -> elm/core:String.String -> elm/core:String.String
-- expect-type: v23 : elm/core:String.String -> elm/core:Basics.Int
-- expect-type: v25 : t0 -> { a : elm/core:Basics.Int, b : elm/core:String.String }
-- expect-type: v6 : elm/core:Maybe.Maybe elm/core:String.String -> elm/core:String.String -> elm/core:Maybe.Maybe elm/core:String.String
-- expect-type: v7 : elm/core:Basics.Bool
-- expect-resolved: v1 = elm/core:Basics.append,elm/core:Maybe.Just ; elm/core:Basics.append(_,_)
-- expect-resolved: v16 = app:Main.v1 ;
-- expect-resolved: v20 = app:Main.v1,elm/core:Basics.append ; elm/core:Basics.append(_,_)
-- expect-resolved: v23 = app:Main.v20,elm/core:String.length ;
-- expect-resolved: v25 = app:Main.v1 ;
-- expect-resolved: v6 = ;
-- expect-resolved: v7 = app:Main.B,app:Main.C,elm/core:Basics.add,elm/core:Basics.and,elm/core:Basics.append,elm/core:Basics.eq,elm/core:Basics.lt,elm/core:Basics.not,elm/core:List.length,elm/core:Maybe.Nothing ; elm/core:Basics.and(elm/core:Basics.and(_,_),elm/core:Basics.and(_,_)) elm/core:Basics.append(_,_) elm/core:Basics.eq(_,_) elm/core:Basics.eq(_,_) elm/core:Basics.eq(_,elm/core:Basics.add(_,_)) elm/core:Basics.lt(_,elm/core:Basics.add(_,_)) elm/core:Basics.lt(elm/core:Basics.add(_,_),_)
module Main exposing (..)


type U
    = A Int
    | B String
    | C


type alias R =
    { a : Int
    , b : String
    }


v1 : R
v1 =
    let
        l2 =
            case (Just ("s70" ++ "s41")) of
                Just x3 ->
                    "s48"

                Nothing ->
                    ({ a = 68, b = "s14" }).b
    in
    { a = 32, b = ({ a = 38, b = "s15" }).b }


v6 : Maybe String -> String -> Maybe String
v6 p4 p5 =
    p4


v7 : Bool
v7 =
    let
        l8 =
            [ 91, 23 ]
    in
    if ((True && True) && (True && False)) then
        if False then
            case (B ("s78" ++ "s18")) of
                A n9 ->
                    ((List.length []) == 4)

                B s10 ->
                    ((4 + 83) < 81)

                C ->
                    (37 == (78 + 64))

        else
            case C of
                A n11 ->
                    False

                B s12 ->
                    (82 < (73 + 47))

                C ->
                    (not (47 == 87))

    else
        case Nothing of
            Just x13 ->
                (not (not True))

            Nothing ->
                False


v16 p14 p15 =
    let
        l17 =
            5
    in
    v1


v20 : String -> String -> String
v20 p18 p19 =
    let
        l21 =
            p18
    in
    ("s21" ++ (v1).b)


v23 : String -> Int
v23 p22 =
    (String.length (v20 "s90" "s0"))


v25 p24 =
    v1
