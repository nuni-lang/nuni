-- expect: accept
-- expect-type: v11 : app:Main.U -> { a : elm/core:Basics.Int, b : elm/core:String.String } -> elm/core:String.String
-- expect-type: v14 : elm/core:String.String
-- expect-type: v15 : { a : elm/core:Basics.Int, b : elm/core:String.String }
-- expect-type: v18 : elm/core:String.String -> elm/core:Maybe.Maybe elm/core:String.String -> elm/core:List.List elm/core:Basics.Int
-- expect-type: v2 : t0 -> elm/core:List.List t1
-- expect-type: v4 : elm/core:Basics.Int -> elm/core:List.List elm/core:Basics.Int
-- expect-resolved: v11 = elm/core:Basics.and,elm/core:Basics.append ; elm/core:Basics.and(elm/core:Basics.and(_,_),elm/core:Basics.and(_,_)) elm/core:Basics.append(_,elm/core:Basics.append(_,_))
-- expect-resolved: v14 = app:Main.C,app:Main.v11,elm/core:Basics.append ; elm/core:Basics.append(_,_)
-- expect-resolved: v15 = app:Main.v14,elm/core:Basics.append,elm/core:Basics.lt,elm/core:List.length,elm/core:String.length ; elm/core:Basics.append(_,_) elm/core:Basics.lt(_,_)
-- expect-resolved: v18 = app:Main.A,app:Main.v14,app:Main.v4,elm/core:Basics.add,elm/core:List.cons,elm/core:List.length,elm/core:String.length ; elm/core:Basics.add(_,_) elm/core:Basics.add(_,_) elm/core:List.cons(elm/core:Basics.add(_,_),_)
-- expect-resolved: v2 = ;
-- expect-resolved: v4 = app:Main.A,app:Main.C,app:Main.v2,elm/core:Basics.and,elm/core:Basics.not,elm/core:List.length,elm/core:List.map,elm/core:String.length ; elm/core:Basics.and(_,elm/core:Basics.and(_,_))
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
    []


v4 : Int -> List Int
v4 p3 =
    if ((not True) && (False && True)) then
        (v2 C)

    else
        case (A (String.length "s68")) of
            A n5 ->
                (v2 C)

            B s6 ->
                (List.map (\e7 -> (List.length [])) (List.map (\e8 -> 91) []))

            C ->
                []


v11 : U -> R -> String
v11 p9 p10 =
    let
        l12 =
            let
                l13 =
                    [ 91, 23 ]
            in
            if ((True && True) && (True && False)) then
                (({ a = 76, b = "s92" }).b ++ ("s53" ++ "s24"))

            else
                ({ a = 30, b = "s4" }).b
    in
    "s48"


v14 : String
v14 =
    (({ a = 78, b = "s64" }).b ++ (v11 C { a = 81, b = "s49" }))


v15 : R
v15 =
    if ((String.length v14) < 47) then
        { a = 53, b = "s50" }

    else
        { a = (List.length []), b = ("s62" ++ v14) }


v18 : String -> Maybe String -> List Int
v18 p16 p17 =
    case (A (List.length [])) of
        A n19 ->
            let
                l21 =
                    v14
            in
            []

        B s20 ->
            (v4 (String.length "s21"))

        C ->
            if False then
                [ (35 + 17), (29 + 20) ]

            else
                ((73 + 37) :: (v4 44))
