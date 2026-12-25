-- expect: accept
-- expect-type: v1 : elm/core:Basics.Int
-- expect-type: v10 : elm/core:Basics.Int
-- expect-type: v16 : elm/core:Basics.Int -> { a : elm/core:Basics.Int, b : elm/core:String.String } -> elm/core:List.List elm/core:Basics.Int
-- expect-type: v21 : elm/core:Basics.Bool
-- expect-type: v24 : t0 -> elm/core:String.String
-- expect-type: v4 : elm/core:Basics.Bool -> elm/core:String.String -> elm/core:Basics.Bool
-- expect-type: v8 : elm/core:Maybe.Maybe elm/core:String.String -> elm/core:String.String
-- expect-resolved: v1 = ;
-- expect-resolved: v10 = app:Main.A,app:Main.v1 ;
-- expect-resolved: v16 = app:Main.C,app:Main.v1,app:Main.v10,app:Main.v4,app:Main.v8,elm/core:Basics.eq,elm/core:List.cons,elm/core:List.map,elm/core:Maybe.Just,elm/core:Maybe.Nothing,elm/core:String.fromInt ; elm/core:Basics.eq(_,_) elm/core:List.cons(_,_) elm/core:List.cons(_,_)
-- expect-resolved: v21 = elm/core:Basics.lt,elm/core:List.length,elm/core:Maybe.Just ; elm/core:Basics.lt(_,_) elm/core:Basics.lt(_,_)
-- expect-resolved: v24 = app:Main.v1,app:Main.v10,app:Main.v16,elm/core:Basics.append,elm/core:Maybe.Just,elm/core:String.fromInt ; elm/core:Basics.append(_,_)
-- expect-resolved: v4 = app:Main.v1,elm/core:Basics.add,elm/core:Basics.and,elm/core:Basics.eq,elm/core:Basics.lt,elm/core:Basics.not,elm/core:List.length,elm/core:Maybe.Just ; elm/core:Basics.and(_,_) elm/core:Basics.and(elm/core:Basics.eq(_,_),elm/core:Basics.eq(_,_)) elm/core:Basics.lt(elm/core:Basics.add(_,_),_)
-- expect-resolved: v8 = app:Main.v1,app:Main.v4,elm/core:Basics.append,elm/core:String.fromInt ; elm/core:Basics.append(_,_)
module Main exposing (..)


type U
    = A Int
    | B String
    | C


type alias R =
    { a : Int
    , b : String
    }


v1 : Int
v1 =
    70


v4 : Bool -> String -> Bool
v4 p2 p3 =
    if ((not p2) && p2) then
        if ((41 + 48) < (List.length [])) then
            case (Just ({ a = v1, b = "s93" }).b) of
                Just x5 ->
                    True

                Nothing ->
                    p2

        else
            case (Just p3) of
                Just x6 ->
                    p2

                Nothing ->
                    ((v1 == 38) && (37 == 5))

    else
        True


v8 : Maybe String -> String
v8 p7 =
    case p7 of
        Just x9 ->
            if (v4 True x9) then
                (({ a = v1, b = "s55" }).b ++ x9)

            else
                x9

        Nothing ->
            if (v4 (v4 True "s47") ({ a = v1, b = "s6" }).b) then
                ({ a = v1, b = "s98" }).b

            else
                (String.fromInt v1)


v10 =
    case (A 77) of
        A n11 ->
            let
                l13 =
                    ({ a = 75, b = "s38" }).b
            in
            58

        B s12 ->
            if True then
                21

            else
                v1

        C ->
            v1


v16 : Int -> R -> List Int
v16 p14 p15 =
    case C of
        A n17 ->
            case (Just (String.fromInt 37)) of
                Just x19 ->
                    [ n17, v10 ]

                Nothing ->
                    (List.map (\e20 -> n17) (v1 :: []))

        B s18 ->
            []

        C ->
            if (v4 (20 == 44) (v8 Nothing)) then
                [ v1, v1 ]

            else
                (v1 :: [])


v21 : Bool
v21 =
    if True then
        let
            l22 =
                (Just "s68")
        in
        ((List.length []) < ({ a = 9, b = "s51" }).a)

    else
        (75 < 40)


v24 p23 =
    case (Just ({ a = v1, b = "s6" }).b) of
        Just x25 ->
            x25

        Nothing ->
            let
                l26 =
                    (v16 v1 { a = 97, b = "s34" })
            in
            ((String.fromInt v10) ++ (String.fromInt 44))
