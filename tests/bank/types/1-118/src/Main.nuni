-- expect: accept
-- expect-type: v1 : elm/core:String.String
-- expect-type: v11 : elm/core:Maybe.Maybe elm/core:String.String -> elm/core:List.List elm/core:Basics.Int
-- expect-type: v16 : elm/core:Maybe.Maybe elm/core:String.String
-- expect-type: v21 : elm/core:Maybe.Maybe elm/core:String.String -> elm/core:List.List elm/core:Basics.Int -> elm/core:List.List elm/core:Basics.Int
-- expect-type: v28 : t0 -> app:Main.U
-- expect-type: v6 : { a : elm/core:Basics.Int, b : elm/core:String.String } -> elm/core:String.String
-- expect-resolved: v1 = elm/core:Basics.append,elm/core:Basics.lt,elm/core:List.length,elm/core:Maybe.Just,elm/core:String.fromInt,elm/core:String.length ; elm/core:Basics.append(_,_) elm/core:Basics.append(_,_) elm/core:Basics.append(_,_) elm/core:Basics.append(_,elm/core:Basics.append(_,_)) elm/core:Basics.lt(_,_) elm/core:Basics.lt(_,_)
-- expect-resolved: v11 = app:Main.C,app:Main.v1,elm/core:List.cons,elm/core:List.map,elm/core:Maybe.Nothing,elm/core:String.length ; elm/core:List.cons(_,_)
-- expect-resolved: v16 = app:Main.v1,app:Main.v6,elm/core:Maybe.Just,elm/core:Maybe.Nothing,elm/core:String.fromInt ;
-- expect-resolved: v21 = app:Main.C,app:Main.v11,app:Main.v16,elm/core:List.map,elm/core:Maybe.Nothing ;
-- expect-resolved: v28 = app:Main.C ;
-- expect-resolved: v6 = app:Main.C,app:Main.v1,elm/core:Basics.add,elm/core:Basics.lt,elm/core:String.fromInt,elm/core:String.length ; elm/core:Basics.lt(_,elm/core:Basics.add(_,_))
module Main exposing (..)


type U
    = A Int
    | B String
    | C


type alias R =
    { a : Int
    , b : String
    }


v1 : String
v1 =
    if ((String.length "s56") < (List.length [])) then
        if ((List.length []) < 24) then
            case (Just ("s17" ++ "s73")) of
                Just x2 ->
                    ({ a = 70, b = "s65" }).b

                Nothing ->
                    (({ a = 49, b = "s73" }).b ++ ("s84" ++ "s32"))

        else
            let
                l3 =
                    ("s79" ++ ({ a = 97, b = "s64" }).b)
            in
            l3

    else
        let
            l4 =
                (Just ({ a = 21, b = "s13" }).b)
        in
        ((String.fromInt 81) ++ "s90")


v6 : R -> String
v6 p5 =
    if (97 < (19 + 37)) then
        let
            l7 =
                p5
        in
        case C of
            A n8 ->
                v1

            B s9 ->
                ({ a = 42, b = s9 }).b

            C ->
                (String.fromInt (String.length v1))

    else
        v1


v11 : Maybe String -> List Int
v11 p10 =
    case Nothing of
        Just x12 ->
            [ ({ a = 68, b = v1 }).a, 39 ]

        Nothing ->
            case C of
                A n13 ->
                    ((String.length "s24") :: [])

                B s14 ->
                    []

                C ->
                    (List.map (\e15 -> (String.length v1)) [ 33, 22 ])


v16 =
    case (Just v1) of
        Just x17 ->
            case Nothing of
                Just x18 ->
                    Nothing

                Nothing ->
                    (Just (v6 { a = 48, b = v1 }))

        Nothing ->
            (Just (String.fromInt 7))


v21 : Maybe String -> List Int -> List Int
v21 p19 p20 =
    case C of
        A n22 ->
            case v16 of
                Just x24 ->
                    (v11 Nothing)

                Nothing ->
                    []

        B s23 ->
            let
                l25 =
                    p19
            in
            (v11 Nothing)

        C ->
            (List.map (\e26 -> e26) p20)


v28 p27 =
    C
