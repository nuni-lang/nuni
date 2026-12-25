-- expect: accept
-- expect-type: v13 : elm/core:Maybe.Maybe elm/core:String.String -> elm/core:String.String -> elm/core:Maybe.Maybe elm/core:String.String
-- expect-type: v14 : elm/core:Basics.Bool
-- expect-type: v2 : { t0 | b : elm/core:String.String } -> elm/core:Basics.Bool
-- expect-type: v22 : t0 -> t1 -> elm/core:Maybe.Maybe t2
-- expect-type: v23 : elm/core:Basics.Int
-- expect-type: v32 : t0 -> elm/core:Basics.Int
-- expect-type: v7 : elm/core:String.String
-- expect-resolved: v13 = ;
-- expect-resolved: v14 = app:Main.C,app:Main.v2,app:Main.v7,elm/core:Basics.add,elm/core:Basics.and,elm/core:Basics.eq,elm/core:Basics.not ; elm/core:Basics.and(elm/core:Basics.eq(_,_),_) elm/core:Basics.eq(_,_) elm/core:Basics.eq(_,elm/core:Basics.add(_,_))
-- expect-resolved: v2 = app:Main.B,elm/core:Basics.add,elm/core:Basics.and,elm/core:Basics.eq,elm/core:Basics.lt,elm/core:Basics.not,elm/core:Maybe.Nothing ; elm/core:Basics.and(elm/core:Basics.eq(_,_),_) elm/core:Basics.lt(_,_) elm/core:Basics.lt(_,elm/core:Basics.add(_,_))
-- expect-resolved: v22 = elm/core:Maybe.Nothing ;
-- expect-resolved: v23 = app:Main.A,app:Main.B,app:Main.v7,elm/core:List.length,elm/core:List.map,elm/core:String.fromInt ;
-- expect-resolved: v32 = elm/core:List.length ;
-- expect-resolved: v7 = app:Main.C,app:Main.v2,elm/core:Basics.and,elm/core:Basics.append ; elm/core:Basics.and(_,_) elm/core:Basics.append(_,_)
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
    let
        l3 =
            if (82 < (33 + 48)) then
                (p1).b

            else
                "s59"
    in
    case Nothing of
        Just x4 ->
            case (B l3) of
                A n5 ->
                    True

                B s6 ->
                    False

                C ->
                    (86 < 36)

        Nothing ->
            ((25 == 27) && (not True))


v7 =
    if (True && (v2 { a = 76, b = "s90" })) then
        let
            l8 =
                "s96"
        in
        ({ a = 14, b = l8 }).b

    else
        case C of
            A n9 ->
                (({ a = n9, b = "s14" }).b ++ "s26")

            B s10 ->
                "s48"

            C ->
                ({ a = 90, b = "s15" }).b


v13 : Maybe String -> String -> Maybe String
v13 p11 p12 =
    p11


v14 : Bool
v14 =
    let
        l15 =
            [ 91, 23 ]
    in
    if (not (not True)) then
        (87 == (5 + 76))

    else
        if (v2 { a = 55, b = "s58" }) then
            case C of
                A n16 ->
                    (48 == n16)

                B s17 ->
                    True

                C ->
                    (v2 { a = 88, b = v7 })

        else
            case C of
                A n18 ->
                    False

                B s19 ->
                    ((73 == 47) && (v2 { a = 20, b = "s87" }))

                C ->
                    (v2 { a = 97, b = "s70" })


v22 p20 p21 =
    Nothing


v23 =
    case (A 52) of
        A n24 ->
            case (A ({ a = n24, b = v7 }).a) of
                A n26 ->
                    n24

                B s27 ->
                    n24

                C ->
                    n24

        B s25 ->
            case (B (String.fromInt 82)) of
                A n28 ->
                    ({ a = 52, b = v7 }).a

                B s29 ->
                    (List.length (List.map (\e30 -> 73) []))

                C ->
                    21

        C ->
            44


v32 p31 =
    (List.length [])
