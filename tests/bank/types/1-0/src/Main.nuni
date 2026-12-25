-- expect: accept
-- expect-type: v1 : elm/core:Basics.Int
-- expect-type: v2 : elm/core:Maybe.Maybe elm/core:String.String
-- expect-type: v4 : elm/core:Basics.Int -> elm/core:Basics.Int
-- expect-resolved: v1 = ;
-- expect-resolved: v2 = app:Main.v1,elm/core:Basics.eq,elm/core:Maybe.Nothing ; elm/core:Basics.eq(_,_)
-- expect-resolved: v4 = app:Main.A,app:Main.v1,app:Main.v2,elm/core:Basics.add ; elm/core:Basics.add(_,_)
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
    20


v2 : Maybe String
v2 =
    if (v1 == v1) then
        Nothing

    else
        Nothing


v4 p3 =
    case v2 of
        Just x5 ->
            53

        Nothing ->
            case (A p3) of
                A n6 ->
                    (19 + n6)

                B s7 ->
                    p3

                C ->
                    v1
