-- expect: accept
-- expect-type: v14 : elm/core:List.List elm/core:Basics.Int
-- expect-type: v2 : t0 -> elm/core:String.String
-- expect-type: v20 : elm/core:Basics.Bool -> elm/core:Maybe.Maybe elm/core:String.String
-- expect-type: v4 : { t0 | a : number1, b : elm/core:String.String } -> elm/core:Maybe.Maybe elm/core:String.String
-- expect-resolved: v14 = app:Main.B,elm/core:Basics.add,elm/core:Basics.eq,elm/core:Basics.lt,elm/core:List.cons,elm/core:List.length,elm/core:List.map,elm/core:String.length ; elm/core:Basics.eq(_,_) elm/core:Basics.lt(_,elm/core:Basics.add(_,_)) elm/core:List.cons(_,_)
-- expect-resolved: v2 = elm/core:String.fromInt ;
-- expect-resolved: v20 = app:Main.v2,elm/core:Maybe.Just ;
-- expect-resolved: v4 = app:Main.A,app:Main.B,app:Main.C,elm/core:Basics.append,elm/core:Maybe.Just,elm/core:Maybe.Nothing ; elm/core:Basics.append(_,_)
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
    (String.fromInt 87)


v4 p3 =
    case C of
        A n5 ->
            case (A 84) of
                A n7 ->
                    (Just "s60")

                B s8 ->
                    (Just "s16")

                C ->
                    (Just "s79")

        B s6 ->
            let
                l9 =
                    { p3 | a = ({ p3 | a = 95 }).a }
            in
            case (A 20) of
                A n10 ->
                    (Just (l9).b)

                B s11 ->
                    (Just "s22")

                C ->
                    (Just s6)

        C ->
            case (B "s10") of
                A n12 ->
                    Nothing

                B s13 ->
                    Nothing

                C ->
                    (Just ("s38" ++ "s48"))


v14 : List Int
v14 =
    let
        l15 =
            if ((String.length "s48") < (26 + 5)) then
                []

            else
                (18 :: (List.map (\e16 -> e16) []))
    in
    if (({ a = 65, b = "s7" }).a == 3) then
        [ (List.length []), (String.length "s70") ]

    else
        case (B "s25") of
            A n17 ->
                l15

            B s18 ->
                [ ({ a = 59, b = "s17" }).a, 39 ]

            C ->
                l15


v20 : Bool -> Maybe String
v20 p19 =
    (Just (v2 "s24"))
