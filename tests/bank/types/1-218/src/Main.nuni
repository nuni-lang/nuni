-- expect: accept
-- expect-type: v11 : t0 -> elm/core:List.List elm/core:Basics.Int
-- expect-type: v2 : t0 -> elm/core:Maybe.Maybe elm/core:String.String
-- expect-type: v3 : elm/core:Basics.Bool
-- expect-type: v6 : { a : elm/core:Basics.Int, b : elm/core:String.String } -> app:Main.U -> elm/core:Maybe.Maybe elm/core:String.String
-- expect-type: v7 : elm/core:Basics.Int
-- expect-resolved: v11 = app:Main.v7,elm/core:Basics.and,elm/core:Basics.lt,elm/core:List.cons,elm/core:String.length ; elm/core:Basics.and(elm/core:Basics.lt(_,_),elm/core:Basics.and(_,_)) elm/core:List.cons(_,_)
-- expect-resolved: v2 = elm/core:Maybe.Just ;
-- expect-resolved: v3 = ;
-- expect-resolved: v6 = app:Main.v2,elm/core:Maybe.Just ;
-- expect-resolved: v7 = app:Main.C,elm/core:Basics.add,elm/core:Basics.and,elm/core:Basics.not,elm/core:List.length,elm/core:String.length ; elm/core:Basics.add(_,_) elm/core:Basics.and(_,_)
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
    (Just "s37")


v3 : Bool
v3 =
    False


v6 : R -> U -> Maybe String
v6 p4 p5 =
    (v2 (Just "s38"))


v7 =
    case C of
        A n8 ->
            ({ a = 24, b = "s38" }).a

        B s9 ->
            if ((not False) && True) then
                (String.length "s85")

            else
                ({ a = 10, b = s9 }).a

        C ->
            (38 + (List.length []))


v11 p10 =
    if ((26 < 40) && (False && False)) then
        []

    else
        if False then
            [ v7, v7 ]

        else
            ((String.length "s73") :: [])
