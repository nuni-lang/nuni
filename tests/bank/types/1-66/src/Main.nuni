-- expect: accept
-- expect-type: v10 : elm/core:String.String -> app:Main.U
-- expect-type: v3 : t0 -> t1 -> { a : elm/core:Basics.Int, b : t1 }
-- expect-type: v6 : elm/core:String.String -> app:Main.U -> app:Main.U
-- expect-resolved: v10 = app:Main.B ;
-- expect-resolved: v3 = elm/core:String.length ;
-- expect-resolved: v6 = app:Main.A,app:Main.B,app:Main.C,elm/core:Basics.append,elm/core:Basics.not ; elm/core:Basics.append(_,_)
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
    { a = (String.length "s89"), b = p2 }


v6 : String -> U -> U
v6 p4 p5 =
    if (not False) then
        (A 53)

    else
        case (A ({ a = 59, b = "s60" }).a) of
            A n7 ->
                (A n7)

            B s8 ->
                C

            C ->
                (B ("s8" ++ "s41"))


v10 p9 =
    (B p9)
