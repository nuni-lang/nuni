-- expect: accept
-- expect-type: v10 : elm/core:String.String
-- expect-type: v13 : t0 -> t1 -> elm/core:Basics.Bool
-- expect-type: v2 : t0 -> elm/core:Basics.Bool
-- expect-type: v4 : elm/core:Basics.Int
-- expect-type: v9 : { a : elm/core:Basics.Int, b : elm/core:String.String }
-- expect-resolved: v10 = ;
-- expect-resolved: v13 = app:Main.v10,app:Main.v2,app:Main.v4,app:Main.v9,elm/core:Basics.and,elm/core:Basics.eq,elm/core:Maybe.Just,elm/core:Maybe.Nothing ; elm/core:Basics.and(_,elm/core:Basics.eq(_,_)) elm/core:Basics.eq(_,_)
-- expect-resolved: v2 = elm/core:Basics.lt,elm/core:Basics.not,elm/core:List.length,elm/core:String.length ; elm/core:Basics.lt(_,_)
-- expect-resolved: v4 = app:Main.B,elm/core:Basics.and,elm/core:Basics.append,elm/core:List.cons,elm/core:List.length,elm/core:String.length ; elm/core:Basics.and(elm/core:Basics.and(_,_),_) elm/core:Basics.append(_,_) elm/core:List.cons(_,_)
-- expect-resolved: v9 = elm/core:String.length ;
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
            (not True)
    in
    ((String.length "s6") < (List.length []))


v4 : Int
v4 =
    if ((True && False) && False) then
        if True then
            case (B ("s38" ++ "s87")) of
                A n5 ->
                    n5

                B s6 ->
                    (String.length s6)

                C ->
                    (List.length (80 :: []))

        else
            ({ a = 14, b = "s18" }).a

    else
        let
            l7 =
                []
        in
        if False then
            let
                l8 =
                    "s31"
            in
            ({ a = 82, b = l8 }).a

        else
            ({ a = 99, b = "s84" }).a


v9 =
    { a = (String.length "s86"), b = ({ a = 93, b = "s48" }).b }


v10 : String
v10 =
    "s45"


v13 p11 p12 =
    if (False && (v4 == 83)) then
        (89 == 49)

    else
        case (Just [({ v9 | a = 40 }).b]) of
            Just x14 ->
                (v2 Nothing)

            Nothing ->
                (v2 (Just v10))
