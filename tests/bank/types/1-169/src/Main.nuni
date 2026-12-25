-- expect: accept
-- expect-type: v12 : t0 -> t1 -> elm/core:Basics.Bool
-- expect-type: v18 : t0 -> elm/core:Maybe.Maybe elm/core:String.String
-- expect-type: v2 : elm/core:String.String -> elm/core:Basics.Int
-- expect-type: v21 : elm/core:Basics.Bool
-- expect-type: v6 : t0 -> elm/core:Maybe.Maybe elm/core:String.String
-- expect-resolved: v12 = app:Main.B,app:Main.v2,elm/core:Basics.eq,elm/core:Basics.lt,elm/core:Basics.not,elm/core:Maybe.Nothing,elm/core:String.fromInt,elm/core:String.length ; elm/core:Basics.eq(_,_) elm/core:Basics.lt(_,_) elm/core:Basics.lt(_,_)
-- expect-resolved: v18 = app:Main.v12,app:Main.v2,elm/core:Basics.and,elm/core:Basics.append,elm/core:Basics.not,elm/core:List.length,elm/core:Maybe.Just,elm/core:String.fromInt,elm/core:String.length ; elm/core:Basics.and(_,_) elm/core:Basics.append(_,_) elm/core:Basics.append(_,_)
-- expect-resolved: v2 = elm/core:Basics.add,elm/core:Basics.append,elm/core:Basics.not,elm/core:List.length,elm/core:Maybe.Nothing,elm/core:String.length ; elm/core:Basics.add(_,_) elm/core:Basics.append(_,_)
-- expect-resolved: v21 = app:Main.v12,elm/core:Maybe.Nothing ;
-- expect-resolved: v6 = app:Main.B,elm/core:Maybe.Just ;
module Main exposing (..)


type U
    = A Int
    | B String
    | C


type alias R =
    { a : Int
    , b : String
    }


v2 : String -> Int
v2 p1 =
    if (not (not False)) then
        (List.length [ 0, 31 ])

    else
        let
            l3 =
                (p1 ++ ({ a = 14, b = "s1" }).b)
        in
        case Nothing of
            Just x4 ->
                (String.length ({ a = 32, b = "s35" }).b)

            Nothing ->
                ((String.length "s63") + ({ a = 70, b = "s19" }).a)


v6 p5 =
    case (B "s19") of
        A n7 ->
            (Just "s21")

        B s8 ->
            case (Just ({ a = p5, b = s8 }).b) of
                Just x9 ->
                    (Just x9)

                Nothing ->
                    (Just "s21")

        C ->
            (Just "s75")


v12 p10 p11 =
    let
        l13 =
            case (B (String.fromInt 44)) of
                A n14 ->
                    (50 < (v2 "s53"))

                B s15 ->
                    ((v2 "s94") == (String.length "s91"))

                C ->
                    True
    in
    case Nothing of
        Just x16 ->
            ((v2 "s64") < 35)

        Nothing ->
            (not l13)


v18 p17 =
    let
        l19 =
            let
                l20 =
                    [ (List.length []), (List.length []) ]
            in
            if ((not True) && (v12 [] p17)) then
                (v2 ("s26" ++ "s41"))

            else
                (String.length (String.fromInt 90))
    in
    (Just ("s86" ++ "s90"))


v21 =
    case Nothing of
        Just x22 ->
            True

        Nothing ->
            (v12 [ 23, 0 ] { a = 95, b = "s42" })
