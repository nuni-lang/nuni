-- expect: accept
-- expect-type: v1 : elm/core:Basics.Bool
-- expect-type: v15 : { a : number0, b : elm/core:String.String }
-- expect-type: v19 : elm/core:String.String -> app:Main.U -> elm/core:List.List elm/core:Basics.Int
-- expect-type: v9 : elm/core:String.String -> { a : elm/core:Basics.Int, b : elm/core:String.String } -> elm/core:String.String
-- expect-resolved: v1 = app:Main.A,elm/core:Basics.add,elm/core:Basics.and,elm/core:Basics.eq,elm/core:Basics.lt,elm/core:Basics.not,elm/core:List.length,elm/core:List.map,elm/core:String.length ; elm/core:Basics.and(_,_) elm/core:Basics.and(elm/core:Basics.eq(_,_),elm/core:Basics.and(_,_)) elm/core:Basics.eq(_,_) elm/core:Basics.eq(_,_) elm/core:Basics.eq(_,elm/core:Basics.add(_,_)) elm/core:Basics.lt(_,_) elm/core:Basics.lt(elm/core:Basics.add(_,_),_)
-- expect-resolved: v15 = ;
-- expect-resolved: v19 = ;
-- expect-resolved: v9 = app:Main.B,app:Main.C,elm/core:Basics.append,elm/core:Maybe.Just ; elm/core:Basics.append(_,_) elm/core:Basics.append(_,_) elm/core:Basics.append(_,_)
module Main exposing (..)


type U
    = A Int
    | B String
    | C


type alias R =
    { a : Int
    , b : String
    }


v1 =
    if ((22 + 16) < ({ a = 41, b = "s14" }).a) then
        if (76 == 59) then
            ((22 == 93) && (True && False))

        else
            case (A ({ a = 55, b = "s18" }).a) of
                A n2 ->
                    (19 == n2)

                B s3 ->
                    (({ a = 23, b = "s98" }).a == (19 + 20))

                C ->
                    (not (False && False))

    else
        let
            l4 =
                False
        in
        let
            l5 =
                (List.map (\e6 -> (String.length "s89")) [])
        in
        ((List.length l5) < (List.length l5))


v9 : String -> R -> String
v9 p7 p8 =
    case C of
        A n10 ->
            let
                l12 =
                    (B p7)
            in
            (p8).b

        B s11 ->
            case (Just ("s50" ++ p7)) of
                Just x13 ->
                    (({ p8 | a = 92 }).b ++ "s22")

                Nothing ->
                    p7

        C ->
            case (Just "s73") of
                Just x14 ->
                    (p8).b

                Nothing ->
                    (({ p8 | a = 84 }).b ++ p7)


v15 =
    let
        l16 =
            64
    in
    { a = l16, b = "s94" }


v19 : String -> U -> List Int
v19 p17 p18 =
    []
