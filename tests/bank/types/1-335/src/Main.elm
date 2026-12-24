-- expect: accept
-- expect-type: v13 : t0 -> t1 -> { a : elm/core:Basics.Int, b : elm/core:String.String }
-- expect-type: v18 : t0 -> t1 -> elm/core:Basics.Bool
-- expect-type: v19 : number0
-- expect-type: v2 : elm/core:List.List t0 -> { a : elm/core:Basics.Int, b : elm/core:String.String }
-- expect-type: v22 : elm/core:String.String -> elm/core:String.String -> elm/core:String.String
-- expect-type: v3 : elm/core:Maybe.Maybe elm/core:String.String
-- expect-type: v4 : elm/core:Basics.Bool
-- expect-resolved: v13 = app:Main.v2,elm/core:List.map ;
-- expect-resolved: v18 = app:Main.v4 ;
-- expect-resolved: v19 = ;
-- expect-resolved: v2 = elm/core:List.length,elm/core:String.fromInt ;
-- expect-resolved: v22 = ;
-- expect-resolved: v3 = elm/core:Maybe.Just ;
-- expect-resolved: v4 = app:Main.B,app:Main.C,elm/core:Basics.add,elm/core:Basics.and,elm/core:Basics.append,elm/core:Basics.eq,elm/core:Basics.lt,elm/core:Basics.not,elm/core:List.length,elm/core:Maybe.Nothing ; elm/core:Basics.and(elm/core:Basics.and(_,_),elm/core:Basics.and(_,_)) elm/core:Basics.append(_,_) elm/core:Basics.eq(_,_) elm/core:Basics.eq(_,_) elm/core:Basics.eq(_,elm/core:Basics.add(_,_)) elm/core:Basics.lt(_,elm/core:Basics.add(_,_)) elm/core:Basics.lt(elm/core:Basics.add(_,_),_)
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
    if True then
        { a = (List.length p1), b = "s32" }

    else
        { a = (List.length []), b = (String.fromInt 55) }


v3 : Maybe String
v3 =
    (Just "s55")


v4 : Bool
v4 =
    let
        l5 =
            [ 91, 23 ]
    in
    if ((True && True) && (True && False)) then
        if False then
            case (B ("s78" ++ "s18")) of
                A n6 ->
                    ((List.length []) == 4)

                B s7 ->
                    ((4 + 83) < 81)

                C ->
                    (37 == (78 + 64))

        else
            case C of
                A n8 ->
                    False

                B s9 ->
                    (82 < (73 + 47))

                C ->
                    (not (47 == 87))

    else
        case Nothing of
            Just x10 ->
                False

            Nothing ->
                (not False)


v13 p11 p12 =
    let
        l14 =
            5
    in
    (v2 (List.map (\e15 -> 0) []))


v18 p16 p17 =
    v4


v19 =
    45


v22 : String -> String -> String
v22 p20 p21 =
    "s84"
