-- expect: accept
-- expect-type: v2 : elm/core:String.String -> elm/core:List.List elm/core:Basics.Int
-- expect-type: v5 : elm/core:String.String -> elm/core:List.List elm/core:Basics.Int
-- expect-type: v8 : elm/core:String.String
-- expect-resolved: v2 = elm/core:List.map ;
-- expect-resolved: v5 = app:Main.v2,elm/core:List.cons,elm/core:List.length,elm/core:Maybe.Just,elm/core:String.length ; elm/core:List.cons(_,_) elm/core:List.cons(_,elm/core:List.cons(_,_))
-- expect-resolved: v8 = ;
module Main exposing (..)


type U
    = A Int
    | B String
    | C


type alias R =
    { a : Int
    , b : String
    }


v2 : String -> List Int
v2 p1 =
    (List.map (\e3 -> 68) [])


v5 : String -> List Int
v5 p4 =
    case (Just "s20") of
        Just x6 ->
            let
                l7 =
                    (v2 ({ a = 31, b = "s95" }).b)
            in
            ((String.length x6) :: (98 :: l7))

        Nothing ->
            if True then
                []

            else
                ((List.length []) :: (v2 "s26"))


v8 =
    "s71"
