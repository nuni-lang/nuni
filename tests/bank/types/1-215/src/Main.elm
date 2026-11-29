-- expect: accept
-- expect-type: v11 : t0 -> t1 -> elm/core:Basics.Int
-- expect-type: v13 : t0 -> elm/core:String.String
-- expect-type: v14 : elm/core:String.String
-- expect-type: v17 : elm/core:String.String -> elm/core:List.List elm/core:Basics.Int -> { a : elm/core:Basics.Int, b : elm/core:String.String }
-- expect-type: v2 : elm/core:Basics.Bool -> elm/core:Basics.Int
-- expect-type: v3 : elm/core:Maybe.Maybe elm/core:String.String
-- expect-type: v4 : elm/core:Basics.Int
-- expect-resolved: v11 = app:Main.v4 ;
-- expect-resolved: v13 = elm/core:Basics.append,elm/core:String.fromInt ; elm/core:Basics.append(_,_)
-- expect-resolved: v14 = app:Main.v13,app:Main.v4,elm/core:Basics.and,elm/core:Basics.not ; elm/core:Basics.and(_,elm/core:Basics.and(_,_)) elm/core:Basics.and(elm/core:Basics.and(_,_),_)
-- expect-resolved: v17 = app:Main.C,elm/core:Basics.and,elm/core:Basics.append,elm/core:String.length ; elm/core:Basics.and(elm/core:Basics.and(_,_),elm/core:Basics.and(_,_)) elm/core:Basics.append(_,_) elm/core:Basics.append(_,_)
-- expect-resolved: v2 = elm/core:String.length ;
-- expect-resolved: v3 = elm/core:Maybe.Nothing ;
-- expect-resolved: v4 = app:Main.B,app:Main.v2,elm/core:Basics.add,elm/core:Basics.lt,elm/core:Maybe.Just,elm/core:String.fromInt,elm/core:String.length ; elm/core:Basics.add(_,_) elm/core:Basics.lt(_,_)
module Main exposing (..)


type U
    = A Int
    | B String
    | C


type alias R =
    { a : Int
    , b : String
    }


v2 : Bool -> Int
v2 p1 =
    (String.length ({ a = 5, b = "s73" }).b)


v3 : Maybe String
v3 =
    Nothing


v4 =
    case (Just ({ a = 6, b = "s81" }).b) of
        Just x5 ->
            case (Just x5) of
                Just x6 ->
                    (v2 (80 < 97))

                Nothing ->
                    87

        Nothing ->
            case (B ({ a = 92, b = "s73" }).b) of
                A n7 ->
                    (String.length (String.fromInt 38))

                B s8 ->
                    ((v2 False) + (v2 True))

                C ->
                    78


v11 p9 p10 =
    v4


v13 p12 =
    ((String.fromInt 31) ++ ({ a = 82, b = "s4" }).b)


v14 =
    if ((True && False) && True) then
        if ((not True) && (False && True)) then
            (v13 { a = v4, b = "s48" })

        else
            (v13 { a = v4, b = "s41" })

    else
        ({ a = 15, b = "s13" }).b


v17 : String -> List Int -> R
v17 p15 p16 =
    case C of
        A n18 ->
            { a = n18, b = (p15 ++ p15) }

        B s19 ->
            if ((True && True) && (True && False)) then
                { a = 37, b = ("s18" ++ "s24") }

            else
                { a = (String.length "s4"), b = s19 }

        C ->
            if False then
                { a = 76, b = "s99" }

            else
                { a = 93, b = p15 }
