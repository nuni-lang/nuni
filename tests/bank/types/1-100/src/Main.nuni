-- expect: accept
-- expect-type: v14 : elm/core:Basics.Int -> elm/core:Basics.Int -> elm/core:Basics.Bool
-- expect-type: v2 : t0 -> { a : elm/core:Basics.Int, b : elm/core:String.String }
-- expect-type: v5 : t0 -> elm/core:Basics.Int -> elm/core:List.List elm/core:Basics.Int
-- expect-resolved: v14 = elm/core:Basics.not ;
-- expect-resolved: v2 = elm/core:Basics.append,elm/core:List.length ; elm/core:Basics.append(_,_)
-- expect-resolved: v5 = elm/core:Basics.add,elm/core:Basics.append,elm/core:Basics.lt,elm/core:List.length,elm/core:List.map,elm/core:Maybe.Just ; elm/core:Basics.add(_,_) elm/core:Basics.append(_,_) elm/core:Basics.lt(elm/core:Basics.add(_,_),_)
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
    { a = (List.length []), b = ("s98" ++ "s19") }


v5 p3 p4 =
    case (Just "s32") of
        Just x6 ->
            if ((54 + 92) < 22) then
                []

            else
                []

        Nothing ->
            case (Just ("s17" ++ "s73")) of
                Just x7 ->
                    (List.map (\e8 -> (List.length [])) (List.map (\e9 -> 76) []))

                Nothing ->
                    (List.map (\e10 -> (p4 + e10)) (List.map (\e11 -> e11) []))


v14 : Int -> Int -> Bool
v14 p12 p13 =
    (not False)
