-- expect: accept
-- expect-type: v1 : elm/core:List.List t0
-- expect-type: v13 : elm/core:String.String -> elm/core:List.List number0
-- expect-type: v4 : elm/core:List.List elm/core:Basics.Int -> app:Main.U -> elm/core:List.List elm/core:Basics.Int
-- expect-type: v9 : t0 -> t1 -> elm/core:List.List number2
-- expect-resolved: v1 = ;
-- expect-resolved: v13 = app:Main.v1,elm/core:Basics.eq,elm/core:List.cons,elm/core:String.length ; elm/core:Basics.eq(_,_) elm/core:List.cons(_,_)
-- expect-resolved: v4 = app:Main.v1,elm/core:Basics.eq,elm/core:Basics.not,elm/core:List.map ; elm/core:Basics.eq(_,_)
-- expect-resolved: v9 = app:Main.v1,elm/core:Basics.add,elm/core:Maybe.Just ; elm/core:Basics.add(_,_)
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
    []


v4 : List Int -> U -> List Int
v4 p2 p3 =
    if (not (95 == 37)) then
        let
            l5 =
                v1
        in
        []

    else
        (List.map (\e6 -> e6) v1)


v9 p7 p8 =
    case (Just "s33") of
        Just x10 ->
            v1

        Nothing ->
            case (Just "s83") of
                Just x11 ->
                    v1

                Nothing ->
                    [ (34 + 8), ({ a = 49, b = "s8" }).a ]


v13 p12 =
    if ((String.length p12) == ({ a = 18, b = "s53" }).a) then
        v1

    else
        (3 :: [])
