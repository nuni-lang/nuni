-- expect: accept
-- expect-type: v11 : elm/core:Basics.Int
-- expect-type: v14 : elm/core:List.List elm/core:Basics.Int
-- expect-type: v15 : elm/core:Basics.Bool
-- expect-type: v2 : app:Main.U -> { a : elm/core:Basics.Int, b : elm/core:String.String }
-- expect-type: v3 : elm/core:Basics.Int
-- expect-type: v6 : app:Main.U
-- expect-type: v7 : elm/core:List.List elm/core:Basics.Int
-- expect-resolved: v11 = app:Main.v6,elm/core:String.fromInt,elm/core:String.length ;
-- expect-resolved: v14 = app:Main.v3 ;
-- expect-resolved: v15 = app:Main.v3,elm/core:Basics.and,elm/core:Basics.eq,elm/core:Basics.not,elm/core:String.length ; elm/core:Basics.and(_,elm/core:Basics.eq(_,_)) elm/core:Basics.eq(_,_)
-- expect-resolved: v2 = elm/core:String.fromInt ;
-- expect-resolved: v3 = app:Main.C,elm/core:Basics.lt,elm/core:List.length,elm/core:String.length ; elm/core:Basics.lt(_,_)
-- expect-resolved: v6 = app:Main.A ;
-- expect-resolved: v7 = app:Main.v3,elm/core:Basics.add,elm/core:Basics.lt,elm/core:List.length,elm/core:List.map,elm/core:Maybe.Just ; elm/core:Basics.lt(elm/core:Basics.add(_,_),_)
module Main exposing (..)


type U
    = A Int
    | B String
    | C


type alias R =
    { a : Int
    , b : String
    }


v2 : U -> R
v2 p1 =
    { a = 79, b = (String.fromInt 38) }


v3 =
    case C of
        A n4 ->
            ({ a = 24, b = "s38" }).a

        B s5 ->
            if ((List.length []) < (List.length [])) then
                (String.length "s22")

            else
                (String.length "s85")

        C ->
            83


v6 : U
v6 =
    (A 48)


v7 : List Int
v7 =
    let
        l8 =
            if ((4 + 5) < 11) then
                []

            else
                (List.map (\e9 -> v3) [])
    in
    if True then
        let
            l10 =
                (Just "s3")
        in
        [ v3, (List.length []) ]

    else
        l8


v11 : Int
v11 =
    case v6 of
        A n12 ->
            17

        B s13 ->
            ({ a = 13, b = "s17" }).a

        C ->
            (String.length (String.fromInt 27))


v14 =
    [ 35, v3 ]


v15 =
    if False then
        let
            l16 =
                "s31"
        in
        ((not False) && (7 == 99))

    else
        (v3 == (String.length "s86"))
