-- expect: accept
-- expect-type: v15 : elm/core:List.List elm/core:Basics.Int -> elm/core:List.List elm/core:Basics.Int
-- expect-type: v23 : t0 -> app:Main.U
-- expect-type: v24 : elm/core:List.List elm/core:Basics.Int
-- expect-type: v3 : elm/core:Maybe.Maybe elm/core:String.String -> { a : elm/core:Basics.Int, b : elm/core:String.String } -> elm/core:Basics.Bool
-- expect-type: v8 : app:Main.U -> app:Main.U
-- expect-resolved: v15 = app:Main.v3,elm/core:Basics.append,elm/core:List.cons,elm/core:List.length,elm/core:List.map,elm/core:Maybe.Just,elm/core:String.fromInt,elm/core:String.length ; elm/core:Basics.append(_,_) elm/core:List.cons(_,_)
-- expect-resolved: v23 = app:Main.C ;
-- expect-resolved: v24 = app:Main.B,app:Main.v15 ;
-- expect-resolved: v3 = app:Main.C,elm/core:Basics.append,elm/core:Basics.lt,elm/core:String.fromInt,elm/core:String.length ; elm/core:Basics.append(_,_) elm/core:Basics.lt(_,_)
-- expect-resolved: v8 = app:Main.B,app:Main.C,elm/core:Maybe.Nothing ;
module Main exposing (..)


type U
    = A Int
    | B String
    | C


type alias R =
    { a : Int
    , b : String
    }


v3 : Maybe String -> R -> Bool
v3 p1 p2 =
    let
        l4 =
            case C of
                A n5 ->
                    ((String.fromInt 40) ++ ({ p2 | a = 1 }).b)

                B s6 ->
                    s6

                C ->
                    (String.fromInt (String.length "s75"))
    in
    ((String.length l4) < 60)


v8 p7 =
    case (B ({ a = 3, b = "s29" }).b) of
        A n9 ->
            case p7 of
                A n11 ->
                    p7

                B s12 ->
                    p7

                C ->
                    C

        B s10 ->
            case Nothing of
                Just x13 ->
                    (B "s71")

                Nothing ->
                    p7

        C ->
            C


v15 : List Int -> List Int
v15 p14 =
    let
        l16 =
            let
                l17 =
                    { a = 28, b = ({ a = 82, b = "s65" }).b }
            in
            case (Just ("s33" ++ "s22")) of
                Just x18 ->
                    x18

                Nothing ->
                    (String.fromInt (l17).a)
    in
    if True then
        if (v3 (Just l16) { a = 55, b = "s8" }) then
            let
                l19 =
                    (List.map (\e20 -> (List.length [])) [])
            in
            []

        else
            let
                l21 =
                    []
            in
            if (v3 (Just "s7") { a = 3, b = l16 }) then
                p14

            else
                []

    else
        ((String.length l16) :: p14)


v23 p22 =
    C


v24 : List Int
v24 =
    let
        l25 =
            (B ({ a = 17, b = "s38" }).b)
    in
    (v15 [ 52, 1 ])
