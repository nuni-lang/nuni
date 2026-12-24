-- expect: accept
-- expect-type: v1 : elm/core:Basics.Bool
-- expect-type: v10 : elm/core:List.List elm/core:Basics.Int -> elm/core:Basics.Int
-- expect-type: v15 : t0 -> t1 -> app:Main.U
-- expect-type: v17 : t0 -> elm/core:Maybe.Maybe elm/core:String.String
-- expect-type: v4 : elm/core:Basics.Bool -> elm/core:String.String -> elm/core:Basics.Bool
-- expect-resolved: v1 = elm/core:Basics.eq ; elm/core:Basics.eq(_,_)
-- expect-resolved: v10 = app:Main.C,app:Main.v1,elm/core:Basics.add,elm/core:String.length ; elm/core:Basics.add(_,elm/core:Basics.add(_,_))
-- expect-resolved: v15 = app:Main.C ;
-- expect-resolved: v17 = elm/core:Maybe.Just ;
-- expect-resolved: v4 = app:Main.C,app:Main.v1,elm/core:Basics.add,elm/core:Basics.and,elm/core:Basics.eq,elm/core:Basics.lt,elm/core:Basics.not,elm/core:List.length,elm/core:List.map ; elm/core:Basics.and(_,_) elm/core:Basics.and(elm/core:Basics.and(_,_),elm/core:Basics.eq(_,_)) elm/core:Basics.lt(_,_) elm/core:Basics.lt(_,_) elm/core:Basics.lt(elm/core:Basics.add(_,_),elm/core:Basics.add(_,_))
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
    (({ a = 75, b = "s19" }).a == ({ a = 48, b = "s70" }).a)


v4 : Bool -> String -> Bool
v4 p2 p3 =
    if ((not v1) && v1) then
        if ((List.length []) < 26) then
            ((List.length []) < ({ a = 13, b = "s11" }).a)

        else
            let
                l5 =
                    (List.map (\e6 -> 14) [])
            in
            False

    else
        case C of
            A n7 ->
                True

            B s8 ->
                ((True && False) && (44 == 87))

            C ->
                ((78 + 18) < (55 + 82))


v10 : List Int -> Int
v10 p9 =
    if v1 then
        if v1 then
            (37 + (78 + 64))

        else
            case C of
                A n11 ->
                    n11

                B s12 ->
                    ({ a = 40, b = "s73" }).a

                C ->
                    (String.length "s8")

    else
        ({ a = 75, b = "s53" }).a


v15 p13 p14 =
    C


v17 p16 =
    let
        l18 =
            5
    in
    (Just "s52")
