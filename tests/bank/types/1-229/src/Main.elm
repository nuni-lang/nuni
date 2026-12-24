-- expect: accept
-- expect-type: v1 : elm/core:Basics.Bool
-- expect-type: v11 : elm/core:List.List elm/core:Basics.Int -> elm/core:Basics.Bool -> elm/core:Basics.Int
-- expect-type: v16 : elm/core:Basics.Int
-- expect-type: v18 : app:Main.U
-- expect-type: v4 : { t0 | a : t1 } -> { a : t1, b : elm/core:String.String }
-- expect-type: v8 : app:Main.U
-- expect-resolved: v1 = elm/core:Basics.and,elm/core:Basics.lt,elm/core:Basics.not,elm/core:Maybe.Just ; elm/core:Basics.and(_,_) elm/core:Basics.and(_,elm/core:Basics.lt(_,_))
-- expect-resolved: v11 = app:Main.A,elm/core:Basics.add,elm/core:Basics.eq,elm/core:List.length,elm/core:Maybe.Just,elm/core:String.fromInt,elm/core:String.length ; elm/core:Basics.add(_,_) elm/core:Basics.add(_,_) elm/core:Basics.add(_,elm/core:Basics.add(_,_)) elm/core:Basics.eq(_,_)
-- expect-resolved: v16 = elm/core:Basics.add,elm/core:Basics.not,elm/core:Maybe.Just,elm/core:String.fromInt,elm/core:String.length ; elm/core:Basics.add(elm/core:Basics.add(_,_),_)
-- expect-resolved: v18 = app:Main.C ;
-- expect-resolved: v4 = app:Main.B,app:Main.v1,elm/core:Basics.append,elm/core:Basics.eq,elm/core:Basics.not,elm/core:String.fromInt ; elm/core:Basics.append(_,_) elm/core:Basics.eq(_,_)
-- expect-resolved: v8 = app:Main.A ;
module Main exposing (..)


type U
    = A Int
    | B String
    | C


type alias R =
    { a : Int
    , b : String
    }


v1 : Bool
v1 =
    if (not (False && False)) then
        case (Just "s47") of
            Just x2 ->
                (False && (21 < 21))

            Nothing ->
                True

    else
        False


v4 p3 =
    let
        l5 =
            case (B (String.fromInt 44)) of
                A n6 ->
                    (not (48 == 53))

                B s7 ->
                    v1

                C ->
                    v1
    in
    { a = (p3).a, b = ("s27" ++ "s42") }


v8 : U
v8 =
    (A ({ a = 35, b = "s96" }).a)


v11 : List Int -> Bool -> Int
v11 p9 p10 =
    let
        l12 =
            (Just (String.fromInt 75))
    in
    let
        l13 =
            []
    in
    if (96 == ({ a = 79, b = "s86" }).a) then
        ((String.length "s37") + (16 + 60))

    else
        case (A (String.length "s32")) of
            A n14 ->
                (({ a = 55, b = "s11" }).a + n14)

            B s15 ->
                ((List.length p9) + 58)

            C ->
                (String.length "s26")


v16 =
    if (not (not False)) then
        ((5 + 76) + 78)

    else
        case (Just (String.fromInt 82)) of
            Just x17 ->
                (String.length ({ a = 89, b = "s48" }).b)

            Nothing ->
                83


v18 : U
v18 =
    C
