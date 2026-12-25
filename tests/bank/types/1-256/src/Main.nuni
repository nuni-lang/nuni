-- expect: accept
-- expect-type: v1 : { a : elm/core:Basics.Int, b : elm/core:String.String }
-- expect-type: v10 : elm/core:List.List elm/core:Basics.Int -> elm/core:List.List elm/core:Basics.Int
-- expect-type: v15 : t0 -> { a : elm/core:Basics.Int, b : elm/core:String.String }
-- expect-type: v23 : { a : elm/core:Basics.Int, b : elm/core:String.String } -> app:Main.U -> app:Main.U
-- expect-type: v27 : t0 -> elm/core:String.String -> elm/core:List.List elm/core:Basics.Int
-- expect-type: v31 : elm/core:Basics.Bool
-- expect-type: v6 : app:Main.U
-- expect-resolved: v1 = app:Main.B,elm/core:Basics.add,elm/core:Basics.and,elm/core:Basics.append,elm/core:Basics.lt,elm/core:List.length,elm/core:Maybe.Just,elm/core:String.fromInt,elm/core:String.length ; elm/core:Basics.add(_,_) elm/core:Basics.and(elm/core:Basics.lt(_,_),elm/core:Basics.lt(_,_)) elm/core:Basics.append(_,_) elm/core:Basics.append(_,_) elm/core:Basics.append(_,_)
-- expect-resolved: v10 = elm/core:Basics.lt,elm/core:List.cons,elm/core:List.map,elm/core:String.length ; elm/core:Basics.lt(_,_) elm/core:List.cons(_,_)
-- expect-resolved: v15 = app:Main.A,app:Main.B,app:Main.v1,app:Main.v10,elm/core:Basics.add,elm/core:Basics.append,elm/core:List.cons,elm/core:String.fromInt,elm/core:String.length ; elm/core:Basics.add(_,_) elm/core:Basics.append(_,_) elm/core:List.cons(_,_)
-- expect-resolved: v23 = app:Main.B,app:Main.v6,elm/core:Maybe.Nothing ;
-- expect-resolved: v27 = app:Main.v1,app:Main.v10,elm/core:Basics.and,elm/core:Basics.eq,elm/core:List.cons,elm/core:List.length,elm/core:List.map ; elm/core:Basics.and(_,_) elm/core:Basics.eq(_,_) elm/core:List.cons(_,_)
-- expect-resolved: v31 = elm/core:Basics.lt,elm/core:Basics.not ; elm/core:Basics.lt(_,_)
-- expect-resolved: v6 = app:Main.B,app:Main.C,elm/core:Basics.append ; elm/core:Basics.append(_,_)
module Main exposing (..)


type U
    = A Int
    | B String
    | C


type alias R =
    { a : Int
    , b : String
    }


v1 : R
v1 =
    if ((66 < 25) && (33 < 22)) then
        if False then
            case (Just ("s83" ++ "s10")) of
                Just x2 ->
                    { a = 30, b = ("s48" ++ x2) }

                Nothing ->
                    { a = (String.length "s8"), b = (String.fromInt 7) }

        else
            case (B (String.fromInt 5)) of
                A n3 ->
                    { a = ({ a = 7, b = "s53" }).a, b = "s66" }

                B s4 ->
                    { a = (2 + 67), b = (s4 ++ "s54") }

                C ->
                    { a = (List.length []), b = (String.fromInt 41) }

    else
        case (Just (String.fromInt 34)) of
            Just x5 ->
                { a = 6, b = (String.fromInt 47) }

            Nothing ->
                { a = ({ a = 18, b = "s17" }).a, b = "s39" }


v6 : U
v6 =
    case (B ("s38" ++ "s87")) of
        A n7 ->
            C

        B s8 ->
            (B s8)

        C ->
            C


v10 : List Int -> List Int
v10 p9 =
    if (18 < (String.length "s45")) then
        if False then
            let
                l11 =
                    "s31"
            in
            (List.map (\e12 -> e12) (14 :: p9))

        else
            []

    else
        (List.map (\e13 -> e13) [ 48, 66 ])


v15 p14 =
    case (A (String.length "s16")) of
        A n16 ->
            let
                l18 =
                    (v10 (n16 :: []))
            in
            { a = n16, b = ("s78" ++ "s98") }

        B s17 ->
            case (B (String.fromInt 50)) of
                A n19 ->
                    { v1 | a = n19 }

                B s20 ->
                    v1

                C ->
                    v1

        C ->
            if False then
                { a = 56, b = "s82" }

            else
                { a = (29 + 46), b = "s11" }


v23 : R -> U -> U
v23 p21 p22 =
    case Nothing of
        Just x24 ->
            (B (p21).b)

        Nothing ->
            v6


v27 p25 p26 =
    let
        l28 =
            if (True && False) then
                v1

            else
                { a = (v1).a, b = p26 }
    in
    if (83 == (List.length [])) then
        (({ a = 94, b = p26 }).a :: (v10 []))

    else
        (List.map (\e29 -> (List.length [])) (List.map (\e30 -> 53) []))


v31 =
    (not (2 < 71))
