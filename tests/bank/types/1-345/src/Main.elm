-- expect: accept
-- expect-type: v1 : elm/core:Basics.Bool
-- expect-type: v12 : t0 -> t1 -> elm/core:Basics.Int
-- expect-type: v15 : t0 -> elm/core:Basics.Int
-- expect-type: v2 : elm/core:Maybe.Maybe elm/core:String.String
-- expect-type: v3 : elm/core:Basics.Bool
-- expect-type: v6 : elm/core:Basics.Bool
-- expect-resolved: v1 = elm/core:Basics.add,elm/core:Basics.eq,elm/core:String.length ; elm/core:Basics.eq(elm/core:Basics.add(_,_),_)
-- expect-resolved: v12 = elm/core:List.cons,elm/core:List.length ; elm/core:List.cons(_,_)
-- expect-resolved: v15 = app:Main.B,app:Main.v12,app:Main.v2,elm/core:Basics.add,elm/core:Maybe.Just,elm/core:String.fromInt ; elm/core:Basics.add(_,_)
-- expect-resolved: v2 = elm/core:Maybe.Just ;
-- expect-resolved: v3 = app:Main.v1,elm/core:Basics.add,elm/core:Basics.eq,elm/core:Basics.not,elm/core:Maybe.Just,elm/core:String.length ; elm/core:Basics.eq(_,elm/core:Basics.add(_,_))
-- expect-resolved: v6 = app:Main.A,app:Main.v3,elm/core:Basics.and,elm/core:Basics.eq ; elm/core:Basics.and(_,elm/core:Basics.and(_,_)) elm/core:Basics.and(elm/core:Basics.eq(_,_),_)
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
    ((38 + 90) == (String.length "s55"))


v2 : Maybe String
v2 =
    (Just "s55")


v3 : Bool
v3 =
    let
        l4 =
            [ 91, 23 ]
    in
    if (not (not False)) then
        ((String.length "s68") == (92 + 78))

    else
        case (Just ({ a = 58, b = "s73" }).b) of
            Just x5 ->
                True

            Nothing ->
                v1


v6 =
    if True then
        let
            l7 =
                (A 64)
        in
        case l7 of
            A n8 ->
                ((n8 == 94) && v3)

            B s9 ->
                (v3 && (True && False))

            C ->
                v3

    else
        v3


v12 p10 p11 =
    let
        l13 =
            ({ a = 90, b = "s75" }).b
    in
    (List.length (24 :: []))


v15 p14 =
    case (B (String.fromInt 52)) of
        A n16 ->
            case (Just (String.fromInt 52)) of
                Just x18 ->
                    n16

                Nothing ->
                    (n16 + n16)

        B s17 ->
            (v12 (Just "s54") False)

        C ->
            let
                l19 =
                    v2
            in
            41
