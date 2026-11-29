-- expect: accept
-- expect-type: v1 : elm/core:List.List elm/core:Basics.Int
-- expect-type: v5 : { t0 | a : number1 } -> t2 -> number1
-- expect-type: v7 : elm/core:Basics.Int -> elm/core:List.List elm/core:Basics.Int
-- expect-resolved: v1 = elm/core:List.cons,elm/core:Maybe.Just,elm/core:String.length ; elm/core:List.cons(_,elm/core:List.cons(_,_))
-- expect-resolved: v5 = elm/core:Basics.add ; elm/core:Basics.add(_,_)
-- expect-resolved: v7 = app:Main.v1 ;
module Main exposing (..)


type U
    = A Int
    | B String
    | C


type alias R =
    { a : Int
    , b : String
    }


v1 : List Int
v1 =
    case (Just ({ a = 15, b = "s9" }).b) of
        Just x2 ->
            [ (String.length "s75"), ({ a = 33, b = "s63" }).a ]

        Nothing ->
            (45 :: (66 :: []))


v5 p3 p4 =
    (({ p3 | a = 15 }).a + 42)


v7 : Int -> List Int
v7 p6 =
    v1
