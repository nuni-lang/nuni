-- expect: accept
-- expect-type: v15 : elm/core:Basics.Bool
-- expect-type: v16 : elm/core:Basics.Bool
-- expect-type: v2 : elm/core:Basics.Int -> { a : elm/core:Basics.Int, b : elm/core:String.String }
-- expect-type: v5 : { a : elm/core:Basics.Int, b : elm/core:String.String }
-- expect-type: v7 : t0 -> elm/core:Basics.Bool
-- expect-type: v9 : elm/core:Basics.Int
-- expect-resolved: v15 = ;
-- expect-resolved: v16 = app:Main.v15 ;
-- expect-resolved: v2 = elm/core:Basics.add,elm/core:Maybe.Just,elm/core:Maybe.Nothing,elm/core:String.length ; elm/core:Basics.add(_,_) elm/core:Basics.add(_,_)
-- expect-resolved: v5 = elm/core:Basics.append ; elm/core:Basics.append(_,_)
-- expect-resolved: v7 = elm/core:Basics.lt,elm/core:Basics.not,elm/core:List.length,elm/core:String.length ; elm/core:Basics.lt(_,_)
-- expect-resolved: v9 = app:Main.B,app:Main.v5,elm/core:Basics.and,elm/core:Basics.append,elm/core:List.cons,elm/core:List.length,elm/core:String.length ; elm/core:Basics.and(elm/core:Basics.and(_,_),_) elm/core:Basics.append(_,_) elm/core:List.cons(_,_)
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
    case (Just "s25") of
        Just x3 ->
            { a = (p1 + 85), b = x3 }

        Nothing ->
            case Nothing of
                Just x4 ->
                    { a = (p1 + 34), b = "s55" }

                Nothing ->
                    { a = (String.length "s7"), b = ({ a = 4, b = "s26" }).b }


v5 : R
v5 =
    { a = ({ a = 53, b = "s63" }).a, b = ("s36" ++ "s92") }


v7 p6 =
    let
        l8 =
            (not True)
    in
    ((String.length "s6") < (List.length []))


v9 : Int
v9 =
    if ((True && False) && False) then
        if True then
            case (B ("s38" ++ "s87")) of
                A n10 ->
                    n10

                B s11 ->
                    (String.length s11)

                C ->
                    (List.length (80 :: []))

        else
            (v5).a

    else
        let
            b l12 =
                []
        in
        if False then
            let
                l13 =
                    "s31"
            in
            (v5).a

        else
            let
                l14 =
                    { a = 4, b = "s13" }
            in
            (List.length [ 60, 67 ])


v15 : Bool
v15 =
    True


v16 =
    v15
