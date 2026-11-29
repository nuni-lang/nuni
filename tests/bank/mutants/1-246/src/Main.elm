-- expect: accept
-- expect-type: v1 : elm/core:Maybe.Maybe elm/core:String.String
-- expect-type: v12 : elm/core:String.String
-- expect-type: v15 : elm/core:Basics.Bool
-- expect-type: v2 : app:Main.U
-- expect-type: v6_ : t0 -> elm/core:String.String
-- expect-type: v9 : app:Main.U
-- expect-resolved: v1 = elm/core:Maybe.Just ;
-- expect-resolved: v12 = elm/core:Basics.append,elm/core:Basics.lt,elm/core:String.length ; elm/core:Basics.append(_,elm/core:Basics.append(_,_)) elm/core:Basics.lt(_,_)
-- expect-resolved: v15 = app:Main.v12,elm/core:Basics.eq,elm/core:String.length ; elm/core:Basics.eq(_,_)
-- expect-resolved: v2 = app:Main.A,app:Main.B,app:Main.C,elm/core:Basics.add,elm/core:Basics.eq,elm/core:Basics.lt,elm/core:Basics.not,elm/core:List.length,elm/core:String.fromInt ; elm/core:Basics.add(_,_) elm/core:Basics.eq(_,_) elm/core:Basics.lt(_,_)
-- expect-resolved: v6_ = elm/core:Basics.append,elm/core:Basics.eq,elm/core:Maybe.Just ; elm/core:Basics.append(_,_) elm/core:Basics.append(_,_) elm/core:Basics.eq(_,_)
-- expect-resolved: v9 = app:Main.A,app:Main.v2 ;
module Main exposing (..)


type U
    = A Int
    | B String
    | C


type alias R =
    { a : Int
    , b : String
    }


v1 =
    (Just ({ a = 95, b = "s25" }).b)


v2 : U
v2 =
    if ((List.length []) < (List.length [])) then
        case (B ({ a = 32, b = "s29" }).b) of
            A n3 ->
                C

            B s4 ->
                (B s4)

            C ->
                (A 30)

    else
        if (not (34 == 8)) then
            (B (String.fromInt 77))

        else
            (A (26 + 5))


v6_ p5 =
    case (Just "s66") of
        Just x7 ->
            if (({ a = 65, b = "s35" }).a == 21) then
                (x7 ++ ({ a = 5, b = "s73" }).b)

            else
                "s44"

        Nothing ->
            case (Just ("s85" ++ "s75")) of
                Just x8 ->
                    "s17"

                Nothing ->
                    "s39"


v9 : U
v9 =
    case (A 38) of
        A n10 ->
            v2

        B s11 ->
            v2

        C ->
            v2


v12 : String
v12 =
    if (18 < (String.length "s45")) then
        if False then
            let
                l13 =
                    "s31"
            in
            ("s16" ++ (l13 ++ l13))

        else
            ({ a = 86, b = "s60" }).b

    else
        let
            l14 =
                True
        in
        "s2"


v15 =
    ((String.length "s15") == ({ a = 31, b = v12 }).a)
