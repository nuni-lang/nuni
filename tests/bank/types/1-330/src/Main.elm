-- expect: accept
-- expect-type: v3 : t0 -> t1 -> number2
-- expect-type: v4 : elm/core:String.String
-- expect-type: v5 : elm/core:Basics.Int
-- expect-resolved: v3 = ;
-- expect-resolved: v4 = ;
-- expect-resolved: v5 = app:Main.B,app:Main.C,app:Main.v3,app:Main.v4,elm/core:Basics.add,elm/core:Basics.append,elm/core:Basics.lt,elm/core:String.length ; elm/core:Basics.add(_,_) elm/core:Basics.append(_,_) elm/core:Basics.lt(_,_)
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
    77


v4 =
    "s18"


v5 =
    if True then
        case (B v4) of
            A n6 ->
                (v3 (n6 < n6) 63)

            B s7 ->
                18

            C ->
                (String.length "s95")

    else
        case C of
            A n8 ->
                n8

            B s9 ->
                ((String.length "s88") + 89)

            C ->
                (String.length (v4 ++ v4))
