-- expect: accept
-- expect-type: v1 : elm/core:Basics.Int
-- expect-type: v11 : { a : elm/core:Basics.Int, b : elm/core:String.String }
-- expect-type: v13 : t0 -> elm/core:Basics.Bool
-- expect-type: v2 : app:Main.U
-- expect-type: v5 : elm/core:Maybe.Maybe elm/core:String.String -> elm/core:List.List elm/core:Basics.Int
-- expect-type: v8 : elm/core:Basics.Int -> { a : elm/core:Basics.Int, b : elm/core:String.String }
-- expect-resolved: v1 = ;
-- expect-resolved: v11 = elm/core:Basics.append,elm/core:String.length ; elm/core:Basics.append(_,_)
-- expect-resolved: v13 = app:Main.v1,elm/core:Basics.lt,elm/core:Basics.not,elm/core:List.length ; elm/core:Basics.lt(_,_)
-- expect-resolved: v2 = app:Main.B ;
-- expect-resolved: v5 = app:Main.v1,elm/core:Basics.add,elm/core:List.cons,elm/core:Maybe.Nothing ; elm/core:Basics.add(_,_) elm/core:List.cons(_,_)
-- expect-resolved: v8 = app:Main.v1,elm/core:Basics.add,elm/core:Maybe.Just,elm/core:Maybe.Nothing,elm/core:String.length ; elm/core:Basics.add(_,_) elm/core:Basics.add(_,_)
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
    ({ a = 53, b = "s49" }).a


v2 =
    let
        l3 =
            (B "s37")
    in
    l3


v5 : Maybe String -> List Int
v5 p4 =
    case Nothing of
        Just x6 ->
            [ (v1 + v1), v1 ]

        Nothing ->
            (24 :: [])


v8 p7 =
    case (Just "s25") of
        Just x9 ->
            { a = (p7 + 85), b = x9 }

        Nothing ->
            case Nothing of
                Just x10 ->
                    { a = (v1 + 34), b = "s55" }

                Nothing ->
                    { a = (String.length "s7"), b = ({ a = 4, b = "s26" }).b }


v11 : R
v11 =
    { a = (String.length "s63"), b = ("s36" ++ "s92") }


v13 p12 =
    let
        l14 =
            (not True)
    in
    ((List.length []) < v1)
