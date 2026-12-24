-- expect: accept
-- expect-type: v10 : elm/core:List.List elm/core:Basics.Int
-- expect-type: v12 : elm/core:List.List elm/core:Basics.Int -> elm/core:String.String
-- expect-type: v13 : number0
-- expect-type: v16 : elm/core:String.String -> elm/core:String.String -> elm/core:String.String
-- expect-type: v3 : elm/core:String.String -> elm/core:List.List elm/core:Basics.Int -> { a : elm/core:Basics.Int, b : elm/core:String.String }
-- expect-type: v7 : elm/core:Maybe.Maybe elm/core:String.String -> elm/core:String.String
-- expect-resolved: v10 = elm/core:Basics.add,elm/core:String.length ; elm/core:Basics.add(_,_)
-- expect-resolved: v12 = ;
-- expect-resolved: v13 = ;
-- expect-resolved: v16 = ;
-- expect-resolved: v3 = app:Main.C,elm/core:Basics.add ; elm/core:Basics.add(_,_)
-- expect-resolved: v7 = elm/core:Basics.add,elm/core:Basics.append,elm/core:Basics.lt,elm/core:Maybe.Nothing,elm/core:String.fromInt ; elm/core:Basics.append(_,_) elm/core:Basics.append(_,elm/core:Basics.append(_,_)) elm/core:Basics.append(elm/core:Basics.append(_,_),elm/core:Basics.append(_,_)) elm/core:Basics.lt(elm/core:Basics.add(_,_),_)
module Main exposing (..)


type U
    = A Int
    | B String
    | C


type alias R =
    { a : Int
    , b : String
    }


v3 : String -> List Int -> R
v3 p1 p2 =
    case C of
        A n4 ->
            { a = n4, b = ({ a = n4, b = "s72" }).b }

        B s5 ->
            { a = ({ a = 42, b = "s4" }).a, b = "s47" }

        C ->
            { a = (87 + 37), b = ({ a = 92, b = "s18" }).b }


v7 : Maybe String -> String
v7 p6 =
    case p6 of
        Just x8 ->
            if ((4 + 83) < 81) then
                (({ a = 78, b = "s93" }).b ++ x8)

            else
                ((String.fromInt 73) ++ ("s20" ++ "s87"))

        Nothing ->
            case Nothing of
                Just x9 ->
                    "s50"

                Nothing ->
                    (("s12" ++ "s61") ++ ("s27" ++ "s62"))


v10 =
    [ (String.length "s19"), (58 + 15) ]


v12 : List Int -> String
v12 p11 =
    "s48"


v13 =
    45


v16 : String -> String -> String
v16 p14 p15 =
    "s84"
