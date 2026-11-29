-- expect: accept
-- expect-type: v1 : elm/core:List.List elm/core:Basics.Int
-- expect-type: v10 : elm/core:Basics.Bool
-- expect-type: v6 : { t0 | a : number1, b : t2 } -> t3 -> t2
-- expect-type: v8 : elm/core:List.List elm/core:Basics.Int -> elm/core:Maybe.Maybe elm/core:String.String
-- expect-resolved: v1 = app:Main.C,elm/core:Basics.and,elm/core:Basics.eq,elm/core:Basics.lt,elm/core:Basics.not,elm/core:List.cons,elm/core:String.length ; elm/core:Basics.and(_,elm/core:Basics.eq(_,_)) elm/core:Basics.and(elm/core:Basics.lt(_,_),elm/core:Basics.lt(_,_)) elm/core:List.cons(_,_) elm/core:List.cons(_,_) elm/core:List.cons(_,_)
-- expect-resolved: v10 = ;
-- expect-resolved: v6 = ;
-- expect-resolved: v8 = app:Main.v1,elm/core:Maybe.Just,elm/core:String.fromInt ;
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
    if (not (not True)) then
        if (False && (38 == 58)) then
            []

        else
            case C of
                A n2 ->
                    ((String.length "s19") :: [])

                B s3 ->
                    []

                C ->
                    []

    else
        if ((66 < 25) && (33 < 22)) then
            if False then
                (({ a = 83, b = "s10" }).a :: [])

            else
                []

        else
            (38 :: [ 8, 20 ])


v6 p4 p5 =
    ({ p4 | a = 40 }).b


v8 : List Int -> Maybe String
v8 p7 =
    let
        l9 =
            v1
    in
    (Just (String.fromInt 35))


v10 : Bool
v10 =
    True
