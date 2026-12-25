-- expect: accept
-- expect-type: v11 : t0 -> t1 -> elm/core:String.String
-- expect-type: v15 : elm/core:Basics.Bool -> app:Main.U
-- expect-type: v16 : elm/core:Basics.Int
-- expect-type: v2 : t0 -> elm/core:String.String
-- expect-type: v4 : elm/core:Maybe.Maybe elm/core:String.String
-- expect-type: v6 : elm/core:Maybe.Maybe elm/core:String.String -> app:Main.U
-- expect-resolved: v11 = app:Main.v2,app:Main.v4,elm/core:Basics.append,elm/core:Basics.eq,elm/core:Maybe.Just,elm/core:String.fromInt,elm/core:String.length ; elm/core:Basics.append(_,_) elm/core:Basics.eq(_,_)
-- expect-resolved: v15 = app:Main.B ;
-- expect-resolved: v16 = app:Main.C,elm/core:Basics.append,elm/core:Basics.not,elm/core:String.length ; elm/core:Basics.append(_,_)
-- expect-resolved: v2 = app:Main.B ;
-- expect-resolved: v4 = app:Main.v2,elm/core:Maybe.Just,elm/core:Maybe.Nothing ;
-- expect-resolved: v6 = app:Main.C,elm/core:Basics.append ; elm/core:Basics.append(_,_)
module Main exposing (..)


type U
    = A Int
    | B String
    | C


type alias R =
    { a : Int
    , b : String
    }


v2 p1 =
    let
        l3 =
            (B "s37")
    in
    "s16"


v4 =
    (Just (v2 Nothing))


v6 p5 =
    let
        l7 =
            case p5 of
                Just x8 ->
                    { a = 53, b = ("s24" ++ x8) }

                Nothing ->
                    { a = ({ a = 82, b = "s65" }).a, b = "s25" }
    in
    C


v11 p9 p10 =
    case (Just "s83") of
        Just x12 ->
            case v4 of
                Just x13 ->
                    (v2 v4)

                Nothing ->
                    ({ a = 77, b = "s21" }).b

        Nothing ->
            if ((String.length "s40") == ({ a = 67, b = "s18" }).a) then
                ((v2 v4) ++ (String.fromInt 35))

            else
                "s21"


v15 : Bool -> U
v15 p14 =
    (B ({ a = 73, b = "s34" }).b)


v16 : Int
v16 =
    if (not False) then
        18

    else
        case C of
            A n17 ->
                ({ a = 5, b = "s13" }).a

            B s18 ->
                (String.length ("s24" ++ "s27"))

            C ->
                1
