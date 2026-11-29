-- expect: accept
-- expect-type: v1 : elm/core:String.String
-- expect-type: v11 : t0 -> t1 -> { a : number2, b : elm/core:String.String }
-- expect-type: v13 : app:Main.U
-- expect-type: v6 : elm/core:Maybe.Maybe elm/core:String.String -> elm/core:String.String
-- expect-resolved: v1 = app:Main.C,elm/core:Basics.append,elm/core:Maybe.Just,elm/core:String.fromInt ; elm/core:Basics.append(_,_)
-- expect-resolved: v11 = elm/core:String.fromInt ;
-- expect-resolved: v13 = app:Main.C ;
-- expect-resolved: v6 = app:Main.v1,elm/core:Basics.add,elm/core:Basics.append,elm/core:Basics.lt,elm/core:Maybe.Nothing,elm/core:String.fromInt ; elm/core:Basics.append(_,_) elm/core:Basics.append(_,elm/core:Basics.append(_,_)) elm/core:Basics.lt(elm/core:Basics.add(_,_),_)
module Main exposing (..)


type U
    = A Int
    | B String
    | C


type alias R =
    { a : Int
    , b : String
    }


v1 : String
v1 =
    case C of
        A n2 ->
            ("s67" ++ (String.fromInt 53))

        B s3 ->
            case (Just "s0") of
                Just x4 ->
                    ({ a = 4, b = s3 }).b

                Nothing ->
                    ({ a = 44, b = "s37" }).b

        C ->
            ({ a = 78, b = "s18" }).b


v6 : Maybe String -> String
v6 p5 =
    case p5 of
        Just x7 ->
            if ((4 + 83) < 81) then
                (({ a = 78, b = "s93" }).b ++ x7)

            else
                ((String.fromInt 73) ++ ("s20" ++ "s87"))

        Nothing ->
            case Nothing of
                Just x8 ->
                    "s50"

                Nothing ->
                    v1


v11 p9 p10 =
    let
        l12 =
            5
    in
    { a = 77, b = (String.fromInt 23) }


v13 : U
v13 =
    C
