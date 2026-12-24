-- expect: accept
-- expect-type: v1 : { a : number0, b : elm/core:String.String }
-- expect-type: v11 : t0 -> t1 -> elm/core:String.String
-- expect-type: v14 : elm/core:String.String
-- expect-type: v17 : t0 -> t1 -> elm/core:Basics.Bool
-- expect-type: v4 : elm/core:List.List elm/core:Basics.Int -> elm/core:Basics.Int -> app:Main.U
-- expect-resolved: v1 = ;
-- expect-resolved: v11 = elm/core:Basics.add,elm/core:Basics.append,elm/core:Basics.lt,elm/core:Maybe.Nothing,elm/core:String.fromInt ; elm/core:Basics.append(_,elm/core:Basics.append(_,_)) elm/core:Basics.lt(elm/core:Basics.add(_,_),elm/core:Basics.add(_,_))
-- expect-resolved: v14 = ;
-- expect-resolved: v17 = app:Main.B,app:Main.v1,app:Main.v11,app:Main.v14,elm/core:Basics.add,elm/core:Basics.eq,elm/core:Basics.lt,elm/core:String.length ; elm/core:Basics.eq(_,_) elm/core:Basics.lt(_,elm/core:Basics.add(_,_))
-- expect-resolved: v4 = app:Main.A,app:Main.B,app:Main.C,elm/core:Basics.add,elm/core:Basics.append ; elm/core:Basics.add(_,_) elm/core:Basics.append(_,_) elm/core:Basics.append(_,_)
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
    { a = 54, b = "s36" }


v4 : List Int -> Int -> U
v4 p2 p3 =
    case C of
        A n5 ->
            case C of
                A n7 ->
                    C

                B s8 ->
                    (B s8)

                C ->
                    (B ("s90" ++ "s39"))

        B s6 ->
            if True then
                (B ("s87" ++ "s25"))

            else
                (A p3)

        C ->
            (A (p3 + 9))


v11 p9 p10 =
    if False then
        let
            l12 =
                ((82 + 89) < (89 + 7))
        in
        case Nothing of
            Just x13 ->
                "s80"

            Nothing ->
                ((String.fromInt 93) ++ ("s60" ++ "s67"))

    else
        "s48"


v14 : String
v14 =
    "s45"


v17 p15 p16 =
    if ((v1).a < (64 + 77)) then
        ((String.length v14) == (String.length v14))

    else
        case (B (v11 True p16)) of
            A n18 ->
                False

            B s19 ->
                True

            C ->
                True
