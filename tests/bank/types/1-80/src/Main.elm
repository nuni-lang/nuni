-- expect: accept
-- expect-type: v11 : { a : elm/core:Basics.Int, b : elm/core:String.String } -> elm/core:Maybe.Maybe elm/core:String.String -> elm/core:Maybe.Maybe elm/core:String.String
-- expect-type: v13 : t0 -> elm/core:Maybe.Maybe t1
-- expect-type: v16 : elm/core:Basics.Int -> elm/core:Basics.Bool -> elm/core:Basics.Int
-- expect-type: v19 : t0 -> elm/core:String.String -> elm/core:Maybe.Maybe elm/core:String.String
-- expect-type: v3 : elm/core:Maybe.Maybe elm/core:String.String -> elm/core:String.String -> app:Main.U
-- expect-type: v4 : elm/core:Basics.Bool
-- expect-type: v8 : elm/core:Basics.Int
-- expect-resolved: v11 = elm/core:Basics.append,elm/core:Maybe.Just ; elm/core:Basics.append(_,_)
-- expect-resolved: v13 = elm/core:Maybe.Nothing ;
-- expect-resolved: v16 = ;
-- expect-resolved: v19 = app:Main.A,app:Main.C,app:Main.v13,elm/core:List.length,elm/core:Maybe.Just,elm/core:Maybe.Nothing ;
-- expect-resolved: v3 = app:Main.C ;
-- expect-resolved: v4 = elm/core:Basics.and,elm/core:Basics.append,elm/core:Basics.eq,elm/core:Maybe.Just,elm/core:String.fromInt ; elm/core:Basics.and(_,elm/core:Basics.eq(_,_)) elm/core:Basics.append(_,_) elm/core:Basics.eq(_,_) elm/core:Basics.eq(_,_)
-- expect-resolved: v8 = elm/core:String.fromInt,elm/core:String.length ;
module Main exposing (..)


type U
    = A Int
    | B String
    | C


type alias R =
    { a : Int
    , b : String
    }


v3 : Maybe String -> String -> U
v3 p1 p2 =
    C


v4 : Bool
v4 =
    let
        l5 =
            if (53 == 19) then
                (String.fromInt ({ a = 59, b = "s66" }).a)

            else
                "s71"
    in
    case (Just l5) of
        Just x6 ->
            case (Just ("s50" ++ l5)) of
                Just x7 ->
                    (True && (25 == 54))

                Nothing ->
                    (78 == 3)

        Nothing ->
            True


v8 =
    (String.length (String.fromInt 70))


v11 : R -> Maybe String -> Maybe String
v11 p9 p10 =
    (Just ("s84" ++ "s32"))


v13 p12 =
    Nothing


v16 : Int -> Bool -> Int
v16 p14 p15 =
    p14


v19 p17 p18 =
    case C of
        A n20 ->
            Nothing

        B s21 ->
            case (A (List.length [])) of
                A n22 ->
                    (Just s21)

                B s23 ->
                    (Just ({ a = 95, b = s21 }).b)

                C ->
                    (v13 { a = 65, b = "s83" })

        C ->
            (Just p18)
