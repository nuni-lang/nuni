-- expect: accept
-- expect-type: v11 : elm/core:String.String -> elm/core:Maybe.Maybe elm/core:String.String
-- expect-type: v2 : elm/core:List.List elm/core:Basics.Int -> elm/core:List.List elm/core:Basics.Int
-- expect-type: v7 : t0 -> { a : elm/core:Basics.Int, b : elm/core:String.String }
-- expect-resolved: v11 = app:Main.C,elm/core:Basics.lt,elm/core:Basics.not,elm/core:Maybe.Just,elm/core:Maybe.Nothing,elm/core:String.fromInt,elm/core:String.length ; elm/core:Basics.lt(_,_)
-- expect-resolved: v2 = elm/core:Basics.lt,elm/core:List.cons,elm/core:List.map,elm/core:String.length ; elm/core:Basics.lt(_,_) elm/core:List.cons(_,_)
-- expect-resolved: v7 = app:Main.A,elm/core:String.fromInt,elm/core:String.length ;
module Main exposing (..)


type U
    = A Int
    | B String
    | C


type alias R =
    { a : Int
    , b : String
    }


v2 : List Int -> List Int
v2 p1 =
    if (18 < (String.length "s45")) then
        if False then
            let
                l3 =
                    "s31"
            in
            (List.map (\e4 -> e4) (14 :: p1))

        else
            []

    else
        (List.map (\e5 -> e5) [ 48, 66 ])


v7 p6 =
    case (A 3) of
        A n8 ->
            { a = ({ a = n8, b = "s90" }).a, b = (String.fromInt n8) }

        B s9 ->
            { a = ({ a = 33, b = s9 }).a, b = s9 }

        C ->
            { a = (String.length "s37"), b = ({ a = 75, b = "s50" }).b }


v11 p10 =
    case C of
        A n12 ->
            if (({ a = 56, b = p10 }).a < (String.length "s71")) then
                Nothing

            else
                Nothing

        B s13 ->
            (Just p10)

        C ->
            if (not False) then
                (Just (String.fromInt 48))

            else
                (Just "s28")
