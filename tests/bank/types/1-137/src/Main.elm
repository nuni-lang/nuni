-- expect: accept
-- expect-type: v14 : elm/core:Basics.Int
-- expect-type: v19 : t0 -> elm/core:Maybe.Maybe t1
-- expect-type: v20 : { a : number0, b : elm/core:String.String }
-- expect-type: v21 : elm/core:List.List elm/core:Basics.Int
-- expect-type: v3 : t0 -> t1 -> app:Main.U
-- expect-type: v6 : elm/core:List.List elm/core:Basics.Int
-- expect-resolved: v14 = app:Main.B,elm/core:Basics.add,elm/core:Maybe.Just,elm/core:String.length ; elm/core:Basics.add(_,_)
-- expect-resolved: v19 = elm/core:Maybe.Nothing ;
-- expect-resolved: v20 = ;
-- expect-resolved: v21 = ;
-- expect-resolved: v3 = app:Main.B,app:Main.C ;
-- expect-resolved: v6 = app:Main.C,elm/core:Basics.not,elm/core:List.cons,elm/core:List.length,elm/core:List.map,elm/core:Maybe.Nothing ; elm/core:List.cons(_,_) elm/core:List.cons(_,_)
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
    let
        l4 =
            let
                l5 =
                    p1
            in
            (B "s70")
    in
    C


v6 : List Int
v6 =
    case C of
        A n7 ->
            let
                l9 =
                    ({ a = 17, b = "s89" }).a
            in
            if (not True) then
                []

            else
                []

        B s8 ->
            ((List.length []) :: (List.map (\e10 -> 18) []))

        C ->
            let
                l11 =
                    C
            in
            case Nothing of
                Just x12 ->
                    []

                Nothing ->
                    ((List.length []) :: (List.map (\e13 -> 18) []))


v14 =
    case (Just "s24") of
        Just x15 ->
            ((String.length "s63") + ({ a = 70, b = "s19" }).a)

        Nothing ->
            case (B "s58") of
                A n16 ->
                    n16

                B s17 ->
                    68

                C ->
                    21


v19 p18 =
    Nothing


v20 =
    { a = 46, b = "s21" }


v21 : List Int
v21 =
    []
