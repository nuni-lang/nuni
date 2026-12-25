-- expect: accept
-- expect-type: v10 : { a : elm/core:Basics.Int, b : elm/core:String.String } -> app:Main.U
-- expect-type: v16 : elm/core:Basics.Int -> app:Main.U -> elm/core:Maybe.Maybe elm/core:String.String
-- expect-type: v2 : t0 -> app:Main.U
-- expect-type: v8 : elm/core:List.List elm/core:Basics.Int -> elm/core:List.List elm/core:Basics.Int -> elm/core:List.List elm/core:Basics.Int
-- expect-resolved: v10 = app:Main.C,app:Main.v2,elm/core:Basics.append,elm/core:Maybe.Just ; elm/core:Basics.append(_,_)
-- expect-resolved: v16 = elm/core:Maybe.Nothing ;
-- expect-resolved: v2 = app:Main.A,app:Main.C,elm/core:Basics.append,elm/core:Basics.lt,elm/core:Basics.not,elm/core:List.map,elm/core:Maybe.Just ; elm/core:Basics.append(_,_) elm/core:Basics.lt(_,_)
-- expect-resolved: v8 = elm/core:Basics.add,elm/core:List.cons ; elm/core:List.cons(elm/core:Basics.add(_,_),_)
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
    if (not (55 < 11)) then
        let
            l3 =
             (List.map (\e4 -> 14) [])
        in
        C

    else
        case (Just ("s26" ++ "s91")) of
            Just x5 ->
                C

            Nothing ->
                (A ({ a = 4, b = "s30" }).a)


v8 : List Int -> List Int -> List Int
v8 p6 p7 =
    ((92 + 78) :: [])


v10 : R -> U
v10 p9 =
    case C of
        A n11 ->
            case (Just ("s1" ++ "s48")) of
                Just x13 ->
                    C

                Nothing ->
                    C

        B s12 ->
            if True then
                (v2 { p9 | a = 93 })

            else
                C

        C ->
            C


v16 : Int -> U -> Maybe String
v16 p14 p15 =
    if False then
        Nothing

    else
        Nothing
