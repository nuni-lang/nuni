-- expect: accept
-- expect-type: v12 : { t0 | a : number1 } -> t2 -> number1
-- expect-type: v2 : t0 -> { a : elm/core:Basics.Int, b : elm/core:String.String }
-- expect-type: v6 : app:Main.U
-- expect-type: v8 : elm/core:List.List elm/core:Basics.Int
-- expect-resolved: v12 = elm/core:Basics.add ; elm/core:Basics.add(_,_)
-- expect-resolved: v2 = app:Main.B,elm/core:Basics.append,elm/core:List.length ; elm/core:Basics.append(_,_) elm/core:Basics.append(_,_)
-- expect-resolved: v6 = app:Main.A,elm/core:Basics.eq,elm/core:String.length ; elm/core:Basics.eq(_,_)
-- expect-resolved: v8 = elm/core:List.cons,elm/core:Maybe.Just,elm/core:String.length ; elm/core:List.cons(_,elm/core:List.cons(_,_))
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
            case (B "s71") of
                A n4 ->
                    { a = n4, b = ("s42" ++ "s96") }

                B s5 ->
                    { a = ({ a = 92, b = "s67" }).a, b = ({ a = 64, b = "s91" }).b }

                C ->
                    { a = (List.length []), b = ("s50" ++ "s46") }
    in
    { l3 | a = (List.length []) }


v6 : U
v6 =
    let
        l7 =
            ((String.length "s89") == 6)
    in
    (A (String.length "s95"))


v8 : List Int
v8 =
    case (Just ({ a = 15, b = "s9" }).b) of
        Just x9 ->
            [ (String.length "s75"), ({ a = 33, b = "s63" }).a ]

        Nothing ->
            (45 :: (66 :: []))


v12 p10 p11 =
    (({ p10 | a = 15 }).a + 42)
