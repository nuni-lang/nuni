-- expect: accept
-- expect-type: v1 : elm/core:Basics.Bool
-- expect-type: v3 : elm/core:Basics.Int -> { a : elm/core:Basics.Int, b : elm/core:String.String }
-- expect-type: v4 : app:Main.U
-- expect-resolved: v1 = ;
-- expect-resolved: v3 = elm/core:String.fromInt ;
-- expect-resolved: v4 = app:Main.A,app:Main.C,elm/core:Maybe.Just,elm/core:Maybe.Nothing ;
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
    False


v3 : Int -> R
v3 p2 =
    { a = ({ a = p2, b = "s25" }).a, b = (String.fromInt 92) }


v4 : U
v4 =
    case Nothing of
        Just x5 ->
            C

        Nothing ->
            case (Just "s17") of
                Just x6 ->
                    (A ({ a = 96, b = x6 }).a)

                Nothing ->
                    (A 24)
