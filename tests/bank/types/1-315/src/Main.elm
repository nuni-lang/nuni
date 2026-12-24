-- expect: accept
-- expect-type: v11 : elm/core:List.List elm/core:Basics.Int -> elm/core:Basics.Int
-- expect-type: v2 : elm/core:Basics.Int -> app:Main.U
-- expect-type: v5 : t0 -> t1 -> elm/core:Basics.Int
-- expect-type: v8 : t0 -> t1 -> elm/core:List.List number2
-- expect-resolved: v11 = app:Main.C,app:Main.v5,elm/core:Basics.and,elm/core:Basics.lt,elm/core:Basics.not ; elm/core:Basics.and(_,_) elm/core:Basics.lt(_,_)
-- expect-resolved: v2 = app:Main.A,app:Main.B,elm/core:Basics.and,elm/core:Basics.eq,elm/core:Basics.not,elm/core:List.length ; elm/core:Basics.and(_,elm/core:Basics.eq(_,_)) elm/core:Basics.eq(_,_) elm/core:Basics.eq(_,_)
-- expect-resolved: v5 = elm/core:Basics.add,elm/core:List.length ; elm/core:Basics.add(_,_)
-- expect-resolved: v8 = elm/core:List.cons,elm/core:List.map ; elm/core:List.cons(_,_)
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
    if ((List.length []) == (List.length [])) then
        if ((not False) && (41 == p1)) then
            if (14 == 41) then
                (A (List.length []))

            else
                (B ({ a = 91, b = "s86" }).b)

        else
            (A ({ a = p1, b = "s58" }).a)

    else
        (B "s91")


v5 p3 p4 =
    (66 + (List.length []))


v8 p6 p7 =
    (List.map (\e9 -> 18) (82 :: []))


v11 : List Int -> Int
v11 p10 =
    if ((v5 { a = 83, b = "s36" } False) < ({ a = 37, b = "s99" }).a) then
        if True then
            case C of
                A n12 ->
                    n12

                B s13 ->
                    (v5 { a = 80, b = s13 } (not True))

                C ->
                    47

        else
            (v5 { a = 97, b = "s50" } (False && True))

    else
        ({ a = 62, b = "s17" }).a
