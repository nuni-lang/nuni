-- expect: accept
-- expect-type: v18 : elm/core:Basics.Bool -> { a : elm/core:Basics.Int, b : elm/core:String.String } -> elm/core:String.String
-- expect-type: v19 : app:Main.U
-- expect-type: v2 : t0 -> { a : elm/core:Basics.Int, b : elm/core:String.String }
-- expect-type: v23 : t0 -> t1 -> { a : number2, b : elm/core:String.String }
-- expect-type: v24 : elm/core:List.List elm/core:Basics.Int
-- expect-type: v7 : { t0 | a : elm/core:Basics.Int } -> elm/core:Basics.Int
-- expect-type: v9 : elm/core:Basics.Int
-- expect-resolved: v18 = ;
-- expect-resolved: v19 = app:Main.B,app:Main.v18,app:Main.v9,elm/core:String.fromInt ;
-- expect-resolved: v2 = app:Main.B,elm/core:Basics.and,elm/core:Basics.append,elm/core:Basics.lt,elm/core:List.length,elm/core:Maybe.Just,elm/core:String.fromInt,elm/core:String.length ; elm/core:Basics.and(_,elm/core:Basics.lt(_,_)) elm/core:Basics.append(_,_)
-- expect-resolved: v23 = ;
-- expect-resolved: v24 = app:Main.v18,app:Main.v9,elm/core:Maybe.Just,elm/core:String.length ;
-- expect-resolved: v7 = elm/core:List.length,elm/core:List.map ;
-- expect-resolved: v9 = app:Main.A,app:Main.v7,elm/core:Basics.eq,elm/core:Basics.lt,elm/core:List.cons,elm/core:List.length,elm/core:List.map ; elm/core:Basics.eq(_,_) elm/core:Basics.lt(_,_) elm/core:List.cons(_,_)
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
    case (B (String.fromInt 5)) of
        A n3 ->
            if (True && (n3 < n3)) then
                { a = (String.length "s7"), b = "s3" }

            else
                { a = (List.length []), b = "s36" }

        B s4 ->
            { a = (String.length "s73"), b = "s44" }

        C ->
            case (Just (String.fromInt 47)) of
                Just x5 ->
                    { a = ({ a = 18, b = x5 }).a, b = ("s61" ++ "s13") }

                Nothing ->
                    { a = 38, b = (String.fromInt 25) }


v7 p6 =
    if False then
        (p6).a

    else
        (List.length (List.map (\e8 -> e8) []))


v9 =
    let
        l10 =
            ({ a = 88, b = "s82" }).b
    in
    case (A (List.length [])) of
        A n11 ->
            let
                l13 =
                    (n11 == (List.length []))
            in
            if ((v7 { a = 23, b = l10 }) < n11) then
                15

            else
                (v7 { a = 64, b = "s89" })

        B s12 ->
            let
                l14 =
                    (List.map (\e15 -> e15) [])
            in
            (List.length (65 :: []))

        C ->
            26


v18 : Bool -> R -> String
v18 p16 p17 =
    "s66"


v19 : U
v19 =
    if False then
        (B (v18 False { a = 38, b = "s55" }))

    else
        let
            l20 =
                46
        in
        (B (String.fromInt v9))


v23 p21 p22 =
    { a = 86, b = "s20" }


v24 =
    case (Just (v18 True { a = 67, b = "s72" })) of
        Just x25 ->
            []

        Nothing ->
            [ v9, (String.length "s91") ]
