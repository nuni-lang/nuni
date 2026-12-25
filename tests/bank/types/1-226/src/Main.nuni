-- expect: accept
-- expect-type: v11 : { a : elm/core:Basics.Int, b : elm/core:String.String }
-- expect-type: v13 : t0 -> elm/core:Basics.Bool
-- expect-type: v15 : elm/core:Basics.Int
-- expect-type: v2 : elm/core:List.List elm/core:Basics.Int -> app:Main.U
-- expect-type: v3 : app:Main.U
-- expect-type: v8 : elm/core:Basics.Int -> { a : elm/core:Basics.Int, b : elm/core:String.String }
-- expect-resolved: v11 = elm/core:Basics.append ; elm/core:Basics.append(_,_)
-- expect-resolved: v13 = elm/core:Basics.lt,elm/core:Basics.not,elm/core:List.length,elm/core:String.length ; elm/core:Basics.lt(_,_)
-- expect-resolved: v15 = app:Main.B,app:Main.v11,elm/core:Basics.and,elm/core:Basics.lt,elm/core:Basics.not,elm/core:List.length,elm/core:List.map ; elm/core:Basics.and(elm/core:Basics.and(_,_),_) elm/core:Basics.lt(_,_)
-- expect-resolved: v2 = app:Main.C ;
-- expect-resolved: v3 = app:Main.A,app:Main.C,elm/core:Basics.and,elm/core:Basics.eq,elm/core:Maybe.Nothing ; elm/core:Basics.and(_,elm/core:Basics.eq(_,_))
-- expect-resolved: v8 = elm/core:Basics.add,elm/core:Maybe.Just,elm/core:Maybe.Nothing,elm/core:String.length ; elm/core:Basics.add(_,_) elm/core:Basics.add(_,_)
module Main exposing (..)


type U
    = A Int
    | B String
    | C


type alias R =
    { a : Int
    , b : String
    }


v2 : List Int -> U
v2 p1 =
    C


v3 : U
v3 =
    case Nothing of
        Just x4 ->
            if (False && (38 == 58)) then
                C

            else
                C

        Nothing ->
            case C of
                A n5 ->
                    (A n5)

                B s6 ->
                    C

                C ->
                    C


v8 p7 =
    case (Just "s25") of
        Just x9 ->
            { a = (p7 + 85), b = x9 }

        Nothing ->
            case Nothing of
                Just x10 ->
                    { a = (p7 + 34), b = "s55" }

                Nothing ->
                    { a = (String.length "s7"), b = ({ a = 4, b = "s26" }).b }


v11 : R
v11 =
    { a = ({ a = 53, b = "s63" }).a, b = ("s36" ++ "s92") }


v13 p12 =
    let
        l14 =
            (not True)
    in
    ((String.length "s6") < (List.length []))


v15 : Int
v15 =
    if ((True && False) && False) then
        if True then
            case (B ({ a = 40, b = "s24" }).b) of
                A n16 ->
                    n16

                B s17 ->
                    45

                C ->
                    79

        else
            let
                l18 =
                    []
            in
            if (not (45 < 28)) then
                65

            else
                ({ v11 | a = 91 }).a

    else
        if False then
            let
                l19 =
                    { a = 4, b = "s13" }
            in
            (List.length (List.map (\e20 -> e20) []))

        else
            let
                l21 =
                    True
            in
            2
