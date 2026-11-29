-- expect: accept
-- expect-type: v11 : elm/core:List.List elm/core:Basics.Int
-- expect-type: v2 : { a : elm/core:Basics.Int, b : elm/core:String.String } -> elm/core:List.List elm/core:Basics.Int
-- expect-type: v3 : elm/core:Maybe.Maybe elm/core:String.String
-- expect-resolved: v11 = app:Main.C,app:Main.v2,elm/core:Basics.not,elm/core:List.cons,elm/core:List.map ; elm/core:List.cons(_,_)
-- expect-resolved: v2 = ;
-- expect-resolved: v3 = app:Main.A,app:Main.C,elm/core:Maybe.Just,elm/core:Maybe.Nothing,elm/core:String.fromInt,elm/core:String.length ;
module Main exposing (..)


type U
    = A Int
    | B String
    | C


type alias R =
    { a : Int
    , b : String
    }


v2 : R -> List Int
v2 p1 =
    []


v3 : Maybe String
v3 =
    let
        l4 =
            Nothing
    in
    case C of
        A n5 ->
            case (A (String.length "s5")) of
                A n7 ->
                    l4

                B s8 ->
                    (Just "s78")

                C ->
                    (Just (String.fromInt 31))

        B s6 ->
            case C of
                A n9 ->
                    l4

                B s10 ->
                    Nothing

                C ->
                    (Just s6)

        C ->
            Nothing


v11 : List Int
v11 =
    case C of
        A n12 ->
            let
                l14 =
                    ({ a = 17 }).a
            in
            if (not True) then
                []

            else
                []

        B s13 ->
            (List.map (\e15 -> 31) (38 :: []))

        C ->
            (v2 { a = 79, b = "s72" })
