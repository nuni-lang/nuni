-- expect: accept
-- expect-type: v13 : { a : elm/core:Basics.Int, b : elm/core:String.String } -> { a : elm/core:Basics.Int, b : elm/core:String.String }
-- expect-type: v3 : elm/core:Basics.Bool -> elm/core:String.String -> elm/core:Basics.Bool
-- expect-type: v9 : elm/core:List.List elm/core:Basics.Int -> elm/core:Basics.Int
-- expect-resolved: v13 = ;
-- expect-resolved: v3 = app:Main.C,elm/core:Basics.add,elm/core:Basics.and,elm/core:Basics.eq,elm/core:Basics.lt,elm/core:Basics.not,elm/core:List.length,elm/core:List.map ; elm/core:Basics.and(_,_) elm/core:Basics.and(elm/core:Basics.and(_,_),elm/core:Basics.eq(_,_)) elm/core:Basics.lt(_,_) elm/core:Basics.lt(_,_) elm/core:Basics.lt(elm/core:Basics.add(_,_),elm/core:Basics.add(_,_))
-- expect-resolved: v9 = app:Main.C,app:Main.v3,elm/core:Basics.add,elm/core:String.length ; elm/core:Basics.add(_,elm/core:Basics.add(_,_))
module Main exposing (..)


type U
    = A Int
    | B String
    | C


type alias R =
    { a : Int
    , b : String
    }


v3 : Bool -> String -> Bool
v3 p1 p2 =
    if ((not p1) && p1) then
        if ((List.length []) < 26) then
            ((List.length []) < ({ a = 13 }).a)

        else
            let
                l4 =
                    (List.map (\e5 -> 14) [])
            in
            False

    else
        case C of
            A n6 ->
                True

            B s7 ->
                ((True && False) && (44 == 87))

            C ->
                ((78 + 18) < (55 + 82))


v9 : List Int -> Int
v9 p8 =
    if (v3 True "s36") then
        (37 + (78 + 64))

    else
        case C of
            A n10 ->
                n10

            B s11 ->
                ({ a = 40, b = "s73" }).a

            C ->
                (String.length "s8")


v13 : R -> R
v13 p12 =
    p12
