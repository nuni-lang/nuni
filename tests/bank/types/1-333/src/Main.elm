-- expect: accept
-- expect-type: v12 : elm/core:Maybe.Maybe elm/core:String.String -> elm/core:List.List elm/core:Basics.Int -> elm/core:Maybe.Maybe elm/core:String.String
-- expect-type: v3 : { t0 | a : number1, b : elm/core:String.String } -> t2 -> elm/core:String.String
-- expect-type: v6 : elm/core:Basics.Bool
-- expect-type: v9 : { t0 | b : t1 } -> t1
-- expect-resolved: v12 = app:Main.B,app:Main.v6,elm/core:Maybe.Just,elm/core:Maybe.Nothing,elm/core:String.fromInt ;
-- expect-resolved: v3 = app:Main.A,elm/core:Basics.add,elm/core:Basics.append ; elm/core:Basics.add(_,_) elm/core:Basics.append(_,elm/core:Basics.append(_,_))
-- expect-resolved: v6 = app:Main.v3,elm/core:Basics.add,elm/core:Basics.and,elm/core:Basics.lt,elm/core:Basics.not,elm/core:Maybe.Just,elm/core:Maybe.Nothing,elm/core:String.length ; elm/core:Basics.and(_,_) elm/core:Basics.lt(elm/core:Basics.add(_,_),_)
-- expect-resolved: v9 = ;
module Main exposing (..)


type U
    = A Int
    | B String
    | C


type alias R =
    { a : Int
    , b : String
    }


v3 p1 p2 =
    case (A (57 + 68)) of
        A n4 ->
            "s26"

        B s5 ->
            ({ p1 | a = 13 }).b

        C ->
            ("s90" ++ ("s55" ++ "s14"))


v6 =
    case (Just (v3 { a = 91, b = "s72" } Nothing)) of
        Just x7 ->
            ((not False) && (not True))

        Nothing ->
            ((87 + 37) < (String.length "s76"))


v9 p8 =
    (p8).b


v12 : Maybe String -> List Int -> Maybe String
v12 p10 p11 =
    if v6 then
        case p10 of
            Just x13 ->
                (Just "s93")

            Nothing ->
                p10

    else
        case (B (String.fromInt 73)) of
            A n14 ->
                (Just "s8")

            B s15 ->
                Nothing

            C ->
                (Just "s53")
