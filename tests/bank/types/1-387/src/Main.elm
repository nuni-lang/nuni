-- expect: accept
-- expect-type: v12 : elm/core:Maybe.Maybe elm/core:String.String -> { a : elm/core:Basics.Int, b : elm/core:String.String } -> elm/core:Basics.Int
-- expect-type: v14 : elm/core:Basics.Int -> elm/core:Basics.Int
-- expect-type: v16 : elm/core:List.List elm/core:Basics.Int
-- expect-type: v3 : t0 -> t1 -> elm/core:List.List number2
-- expect-type: v6 : elm/core:List.List elm/core:Basics.Int -> elm/core:Basics.Int
-- expect-type: v9 : { a : elm/core:Basics.Int, b : elm/core:String.String } -> { a : elm/core:Basics.Int, b : elm/core:String.String }
-- expect-resolved: v12 = ;
-- expect-resolved: v14 = elm/core:List.length,elm/core:List.map ;
-- expect-resolved: v16 = ;
-- expect-resolved: v3 = elm/core:List.cons,elm/core:List.map ; elm/core:List.cons(_,_)
-- expect-resolved: v6 = elm/core:Basics.add,elm/core:Basics.lt,elm/core:Maybe.Just,elm/core:String.length ; elm/core:Basics.add(_,_) elm/core:Basics.lt(elm/core:Basics.add(_,_),_)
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
    (List.map (\e4 -> 18) (82 :: []))


v6 : List Int -> Int
v6 p5 =
    if ((4 + 83) < 81) then
        case (Just "s37") of
            Just x7 ->
                (64 + ({ a = 90, b = x7 }).a)

            Nothing ->
                ({ a = 40, b = "s80" }).a

    else
        (String.length "s8")


v9 : R -> R
v9 p8 =
    p8


v12 : Maybe String -> R -> Int
v12 p10 p11 =
    (p11).a


v14 : Int -> Int
v14 p13 =
    (List.length (List.map (\e15 -> p13) []))


v16 : List Int
v16 =
    [ 66, 45 ]
