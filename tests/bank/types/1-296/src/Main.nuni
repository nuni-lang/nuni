-- expect: accept
-- expect-type: v10 : elm/core:List.List elm/core:Basics.Int
-- expect-type: v12 : elm/core:List.List elm/core:Basics.Int
-- expect-type: v13 : elm/core:Basics.Bool
-- expect-type: v3 : elm/core:Maybe.Maybe elm/core:String.String -> elm/core:List.List elm/core:Basics.Int -> elm/core:List.List elm/core:Basics.Int
-- expect-type: v9 : t0 -> app:Main.U
-- expect-resolved: v10 = app:Main.B,app:Main.v3,elm/core:Maybe.Just ;
-- expect-resolved: v12 = app:Main.v10,app:Main.v3,elm/core:Maybe.Just ;
-- expect-resolved: v13 = elm/core:Basics.and,elm/core:Basics.eq,elm/core:Basics.not,elm/core:Maybe.Nothing ; elm/core:Basics.and(_,elm/core:Basics.eq(_,_))
-- expect-resolved: v3 = app:Main.C,elm/core:List.length,elm/core:List.map ;
-- expect-resolved: v9 = app:Main.C ;
module Main exposing (..)


type U
    = A Int
    | B String
    | C


type alias R =
    { a : Int
    , b : String
    }


v3 : Maybe String -> List Int -> List Int
v3 p1 p2 =
    case C of
        A n4 ->
            case p1 of
                Just x6 ->
                    [ n4, 67 ]

                Nothing ->
                    [ n4, n4 ]

        B s5 ->
            (List.map (\e7 -> (List.length [])) [])

        C ->
            []


v9 p8 =
    C


v10 : List Int
v10 =
    let
        l11 =
            (B ({ a = 17, b = "s38" }).b)
    in
    (v3 (Just "s61") [])


v12 =
    (v3 (Just "s35") v10)


v13 =
    if False then
        let
            l14 =
                "s31"
        in
        ((not False) && (89 == 7))

    else
        case Nothing of
            Just x15 ->
                True

            Nothing ->
                False
