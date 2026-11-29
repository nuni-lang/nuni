-- expect: accept
-- expect-type: v1 : { a : elm/core:Basics.Int, b : elm/core:String.String }
-- expect-type: v10 : number0
-- expect-type: v14 : t0 -> t0
-- expect-type: v4 : elm/core:String.String
-- expect-type: v6 : elm/core:String.String -> elm/core:Basics.Int
-- expect-type: v9 : elm/core:Maybe.Maybe elm/core:String.String
-- expect-resolved: v1 = app:Main.A,elm/core:Basics.add,elm/core:Basics.and,elm/core:Basics.append,elm/core:Basics.eq,elm/core:Basics.lt,elm/core:List.length,elm/core:String.fromInt ; elm/core:Basics.add(_,_) elm/core:Basics.and(elm/core:Basics.eq(_,_),_) elm/core:Basics.append(_,_) elm/core:Basics.append(_,_) elm/core:Basics.lt(elm/core:Basics.add(_,_),_)
-- expect-resolved: v10 = elm/core:Basics.append,elm/core:Basics.not,elm/core:Maybe.Just ; elm/core:Basics.append(_,_)
-- expect-resolved: v14 = app:Main.B,app:Main.v10,app:Main.v6,elm/core:Basics.eq,elm/core:Basics.not,elm/core:String.fromInt ; elm/core:Basics.eq(_,_) elm/core:Basics.eq(_,_)
-- expect-resolved: v4 = elm/core:Basics.append ; elm/core:Basics.append(elm/core:Basics.append(_,_),_)
-- expect-resolved: v6 = app:Main.v1,app:Main.v4,elm/core:Basics.add,elm/core:Basics.append,elm/core:Basics.not,elm/core:List.cons,elm/core:List.length,elm/core:Maybe.Just ; elm/core:Basics.add(_,_) elm/core:Basics.append(_,_) elm/core:List.cons(_,_)
-- expect-resolved: v9 = elm/core:Maybe.Nothing ;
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
    if ((96 + 51) < 39) then
        if ((56 == 15) && True) then
            { a = (List.length []), b = ("s57" ++ "s2") }

        else
            case (A (37 + 5)) of
                A n2 ->
                    { a = n2, b = ("s43" ++ "s78") }

                B s3 ->
                    { a = (List.length []), b = (String.fromInt 73) }

                C ->
                    { a = 81, b = "s61" }

    else
        { a = ({ a = 67, b = "s70" }).a, b = "s97" }


v4 =
    (("s4" ++ "s70") ++ "s72")


v6 : String -> Int
v6 p5 =
    if (not (not False)) then
        (List.length [ 0, 31 ])

    else
        let
            l7 =
                (v4 ++ ({ v1 | a = 10 }).b)
        in
        case (Just "s54") of
            Just x8 ->
                (({ v1 | a = 41 }).a + ({ a = 70, b = "s19" }).a)

            Nothing -> (List.length (73 :: []))


v9 : Maybe String
v9 =
    Nothing


v10 =
    case (Just ("s58" ++ "s49")) of
        Just x11 ->
            let
                l12 =
                    (not False)
            in
            80

        Nothing ->
            87


v14 p13 =
    let
        l15 =
            case (B (String.fromInt 61)) of
                A n16 ->
                    True

                B s17 ->
                    (v10 == (v6 s17))

                C ->
                    (not (v10 == v10))
    in
    p13
