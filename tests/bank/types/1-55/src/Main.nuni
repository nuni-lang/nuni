-- expect: accept
-- expect-type: v10 : elm/core:List.List elm/core:Basics.Int
-- expect-type: v2 : elm/core:String.String -> elm/core:Maybe.Maybe elm/core:String.String
-- expect-type: v4 : t0 -> elm/core:Basics.Int
-- expect-type: v7 : { a : elm/core:Basics.Int, b : elm/core:String.String }
-- expect-resolved: v10 = app:Main.C,app:Main.v2,app:Main.v4,app:Main.v7,elm/core:Basics.and,elm/core:Basics.append,elm/core:Basics.lt,elm/core:Basics.not,elm/core:List.cons,elm/core:List.map ; elm/core:Basics.and(_,_) elm/core:Basics.append(_,_) elm/core:Basics.append(_,_) elm/core:Basics.lt(_,_) elm/core:List.cons(_,_)
-- expect-resolved: v2 = elm/core:Maybe.Nothing ;
-- expect-resolved: v4 = elm/core:Basics.lt,elm/core:List.cons,elm/core:List.length,elm/core:Maybe.Just,elm/core:String.length ; elm/core:Basics.lt(_,_) elm/core:List.cons(_,_)
-- expect-resolved: v7 = app:Main.v4,elm/core:Basics.and,elm/core:Basics.eq,elm/core:Basics.lt,elm/core:List.length,elm/core:Maybe.Nothing ; elm/core:Basics.and(_,_) elm/core:Basics.and(elm/core:Basics.eq(_,_),_) elm/core:Basics.lt(_,_)
module Main exposing (..)


type U
    = A Int
    | B String
    | C


type alias R =
    { a : Int
    , b : String
    }


v2 : String -> Maybe String
v2 p1 =
    Nothing


v4 p3 =
    case (Just "s74") of
        Just x5 ->
            (List.length (9 :: []))

        Nothing ->
            let
                l6 =
                    ((String.length "s76") < (String.length "s87"))
            in
            ({ a = 56, b = "s13" }).a


v7 : R
v7 =
    if ((v4 False) < 39) then
        if ((56 == 15) && True) then
            { a = (List.length []), b = "s57" }

        else
            case Nothing of
                Just x8 ->
                    { a = 19, b = ({ a = 14, b = x8 }).b }

                Nothing ->
                    { a = (v4 True), b = ({ a = 54, b = "s89" }).b }

    else
        let
            l9 =
                (False && False)
        in
        { a = ({ a = 70, b = "s63" }).a, b = "s34" }


v10 : List Int
v10 =
    case C of
        A n11 ->
            let
                l13 =
                    (v4 (n11 < 90))
            in
            [ n11, (v4 False) ]

        B s12 ->
            let
                l14 =
                    (s12 ++ ({ v7 | a = 10 }).b)
            in
            case (v2 ("s35" ++ "s36")) of
                Just x15 ->
                    (List.map (\e16 -> ({ v7 | a = 62 }).a) (73 :: []))

                Nothing ->
                    [ 19, 68 ]

        C ->
            if (not (False && False)) then
                []

            else
                [ (v7).a, (v4 False) ]
