-- expect: accept
-- expect-type: v12 : elm/core:Basics.Int -> { a : elm/core:Basics.Int, b : elm/core:String.String }
-- expect-type: v3 : elm/core:String.String -> elm/core:Basics.Bool -> elm/core:Basics.Int
-- expect-type: v6 : elm/core:List.List elm/core:Basics.Int -> app:Main.U
-- expect-type: v7 : app:Main.U
-- expect-resolved: v12 = elm/core:Basics.append,elm/core:Maybe.Just,elm/core:String.length ; elm/core:Basics.append(_,_) elm/core:Basics.append(_,_)
-- expect-resolved: v3 = elm/core:Basics.add,elm/core:Basics.append,elm/core:Basics.lt,elm/core:String.length ; elm/core:Basics.append(_,_) elm/core:Basics.lt(_,elm/core:Basics.add(_,_))
-- expect-resolved: v6 = app:Main.C ;
-- expect-resolved: v7 = app:Main.A,app:Main.C,elm/core:Basics.and,elm/core:Basics.eq,elm/core:Maybe.Nothing ; elm/core:Basics.and(_,elm/core:Basics.eq(_,_))
module Main exposing (..)


type U
    = A Int
    | B String
    | C


type alias R =
    { a : Int
    , b : String
    }


v3 : String -> Bool -> Int
v3 p1 p2 =
    if (97 < (19 + 37)) then
        let
            l4 =
                { a = 24, b = p1 }
        in
        (String.length ("s49" ++ "s73"))

    else
        ({ a = 61, b = "s43" }).a


v6 : List Int -> U
v6 p5 =
    C


v7 : U
v7 =
    case Nothing of
        Just x8 ->
            if (False && (38 == 58)) then
                C

            else
                C

        Nothing ->
            case C of
                A n9 ->
                    (A n9)

                B s10 ->
                    C

                C ->
                    C


v12 p11 =
    case (Just "s25") of
        Just x13 ->
            { a = (String.length x13), b = (x13 ++ x13) }

        Nothing ->
            { a = p11, b = ("s8" ++ "s20") }
