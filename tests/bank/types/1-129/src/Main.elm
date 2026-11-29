-- expect: accept
-- expect-type: v1 : elm/core:Basics.Bool
-- expect-type: v12 : { a : elm/core:Basics.Int, b : elm/core:String.String } -> elm/core:Maybe.Maybe elm/core:String.String -> elm/core:Maybe.Maybe elm/core:String.String
-- expect-type: v13 : elm/core:Basics.Int
-- expect-resolved: v1 = app:Main.B,app:Main.C,elm/core:Basics.and,elm/core:Basics.append,elm/core:Basics.not,elm/core:Maybe.Just,elm/core:String.length ; elm/core:Basics.and(_,_) elm/core:Basics.append(_,_)
-- expect-resolved: v12 = elm/core:Maybe.Just ;
-- expect-resolved: v13 = app:Main.v12,elm/core:List.cons,elm/core:List.length,elm/core:Maybe.Just ; elm/core:List.cons(_,_)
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
    let
        l2 =
            let
                l3 =
                    { a = (String.length "s54"), b = ({ a = 31, b = "s73" }).b }
            in
            let
                l4 =
                    57
            in
            case (B (l3).b) of
                A n5 ->
                    l4

                B s6 ->
                    l4

                C ->
                    l4
    in
    case (Just ("s72" ++ "s28")) of
        Just x7 ->
            case C of
                A n8 ->
                    True

                B s9 ->
                    (not (not False))

                C ->
                    True

        Nothing ->
            (not (False && True))


v12 : R -> Maybe String -> Maybe String
v12 p10 p11 =
    (Just ({ a = 10, b = "s18" }).b)


v13 =
    case (v12 { a = 37, b = "s36" } (Just "s49")) of
        Just x14 ->
            let
                l15 =
                    (List.length (49 :: []))
            in
            case (Just "s65") of
                Just x16 ->
                    l15

                Nothing ->
                    l15

        Nothing ->
            case (Just ({ a = 6, b = "s81" }).b) of
                Just x17 ->
                    47

                Nothing ->
                    ({ a = 97, b = "s46" }).a
