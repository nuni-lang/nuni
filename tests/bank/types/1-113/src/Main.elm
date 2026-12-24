-- expect: accept
-- expect-type: v1 : elm/core:Maybe.Maybe elm/core:String.String
-- expect-type: v18 : elm/core:Basics.Bool -> elm/core:Basics.Int
-- expect-type: v19 : elm/core:Maybe.Maybe elm/core:String.String
-- expect-type: v9 : elm/core:List.List elm/core:Basics.Int
-- expect-resolved: v1 = app:Main.A,app:Main.C,elm/core:Maybe.Just,elm/core:Maybe.Nothing,elm/core:String.fromInt,elm/core:String.length ;
-- expect-resolved: v18 = elm/core:String.length ;
-- expect-resolved: v19 = elm/core:Maybe.Nothing ;
-- expect-resolved: v9 = app:Main.C,app:Main.v1,elm/core:Basics.not,elm/core:List.cons,elm/core:List.length,elm/core:List.map,elm/core:String.length ; elm/core:List.cons(_,_)
module Main exposing (..)


type U
    = A Int
    | B String
    | C


type alias R =
    { a : Int
    , b : String
    }


v1 : Maybe String
v1 =
    let
        l2 =
            Nothing
    in
    case C of
        A n3 ->
            case (A (String.length "s5")) of
                A n5 ->
                    l2

                B s6 ->
                    (Just "s78")

                C ->
                    (Just (String.fromInt 31))

        B s4 ->
            case C of
                A n7 ->
                    l2

                B s8 ->
                    Nothing

                C ->
                    (Just s4)

        C ->
            Nothing


v9 : List Int
v9 =
    case C of
        A n10 ->
            let
                l12 =
                    ({ a = 17, b = "s89" }).a
            in
            if (not True) then
                []

            else
                []

        B s11 ->
            ((List.length []) :: (List.map (\e13 -> 18) []))

        C ->
            let
                l14 =
                    C
            in
            case v1 of
                Just x15 ->
                    (List.map (\e16 -> (String.length "s18")) [ 17, 54 ])

                Nothing ->
                    [ ({ a = 37, b = "s36" }).a, (String.length "s49") ]


v18 : Bool -> Int
v18 p17 =
    (String.length ({ a = 5, b = "s73" }).b)


v19 : Maybe String
v19 =
    Nothing
