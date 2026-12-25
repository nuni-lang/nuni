-- expect: accept
-- expect-type: v10 : elm/core:Basics.Bool
-- expect-type: v2 : elm/core:Basics.Bool -> elm/core:Basics.Int
-- expect-type: v5 : elm/core:Basics.Bool
-- expect-type: v6 : elm/core:Maybe.Maybe elm/core:String.String
-- expect-type: v7 : elm/core:Basics.Bool
-- expect-resolved: v10 = app:Main.A,app:Main.v7,elm/core:Basics.and,elm/core:Basics.eq ; elm/core:Basics.and(_,elm/core:Basics.and(_,_)) elm/core:Basics.and(elm/core:Basics.eq(_,_),_)
-- expect-resolved: v2 = elm/core:Basics.append,elm/core:Maybe.Nothing ; elm/core:Basics.append(_,_)
-- expect-resolved: v5 = elm/core:Basics.eq,elm/core:List.length,elm/core:String.length ; elm/core:Basics.eq(_,_)
-- expect-resolved: v6 = elm/core:Maybe.Just ;
-- expect-resolved: v7 = app:Main.v5,elm/core:Basics.add,elm/core:Basics.eq,elm/core:Basics.not,elm/core:Maybe.Just ; elm/core:Basics.eq(elm/core:Basics.add(_,_),_)
module Main exposing (..)


type U
    = A Int
    | B String
    | C


type alias R =
    { a : Int
    , b : String
    }


v2 : Bool -> Int
v2 p1 =
    let
        l3 =
            case Nothing of
                Just x4 ->
                    ({ b = "s0" }).b

                Nothing ->
                    ("s80" ++ "s16")
    in
    68


v5 : Bool
v5 =
    ((List.length []) == (String.length "s55"))


v6 : Maybe String
v6 =
    (Just "s55")


v7 : Bool
v7 =
    let
        l8 =
            [ 91, 23 ]
    in
    if (not (not False)) then
        ((5 + 76) == 78)

    else
        case (Just ({ a = 58, b = "s73" }).b) of
            Just x9 ->
                True

            Nothing ->
                v5


v10 =
    if True then
        let
            l11 =
                (A 64)
        in
        case l11 of
            A n12 ->
                ((n12 == 94) && v7)

            B s13 ->
                (v7 && (True && False))

            C ->
                v7

    else
        v7
