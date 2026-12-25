-- expect: accept
-- expect-type: v11 : elm/core:String.String -> elm/core:List.List elm/core:Basics.Int -> elm/core:Maybe.Maybe elm/core:String.String
-- expect-type: v12 : app:Main.U
-- expect-type: v3 : elm/core:List.List elm/core:Basics.Int -> app:Main.U -> { a : elm/core:Basics.Int, b : elm/core:String.String }
-- expect-type: v5 : app:Main.U -> { a : elm/core:Basics.Int, b : elm/core:String.String }
-- expect-type: v8 : t0 -> t1 -> elm/core:Basics.Int
-- expect-resolved: v11 = elm/core:Maybe.Just ;
-- expect-resolved: v12 = app:Main.A,app:Main.C,elm/core:Basics.append,elm/core:List.length,elm/core:List.map,elm/core:Maybe.Just ; elm/core:Basics.append(_,_)
-- expect-resolved: v3 = elm/core:Basics.append,elm/core:Basics.eq,elm/core:List.length,elm/core:String.length ; elm/core:Basics.append(_,_) elm/core:Basics.eq(_,_)
-- expect-resolved: v5 = ;
-- expect-resolved: v8 = elm/core:List.length ;
module Main exposing (..)


type U
    = A Int
    | B String
    | C


type alias R =
    { a : Int
    , b : String
    }


v3 : List Int -> U -> R
v3 p1 p2 =
    if (({ a = 65, b = "s7" }).a == 3) then
        { a = (List.length []), b = "s36" }

    else
        { a = (String.length "s6"), b = ("s25" ++ "s44") }


v5 : U -> R
v5 p4 =
    { a = 18, b = "s90" }


v8 p6 p7 =
    (List.length [])


v11 : String -> List Int -> Maybe String
v11 p9 p10 =
    (Just p9)


v12 =
    let
        l13 =
            (List.map (\e14 -> e14) [ 45, 28 ])
    in
    case (Just ("s31" ++ "s26")) of
        Just x15 ->
            case (A 89) of
                A n16 ->
                    (A ({ a = n16, b = x15 }).a)

                B s17 ->
                    C

                C ->
                    (A (List.length []))

        Nothing ->
            let
                l18 =
                    True
            in
            C
