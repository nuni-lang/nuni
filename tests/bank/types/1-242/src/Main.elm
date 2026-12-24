-- expect: accept
-- expect-type: v11 : { a : elm/core:Basics.Int, b : elm/core:String.String }
-- expect-type: v13 : app:Main.U -> elm/core:Maybe.Maybe elm/core:String.String
-- expect-type: v14 : elm/core:String.String
-- expect-type: v17 : { a : elm/core:Basics.Int, b : elm/core:String.String }
-- expect-type: v2 : elm/core:String.String -> elm/core:List.List elm/core:Basics.Int
-- expect-type: v3 : elm/core:Maybe.Maybe elm/core:String.String
-- expect-type: v4 : { a : elm/core:Basics.Int, b : elm/core:String.String }
-- expect-resolved: v11 = app:Main.v4 ;
-- expect-resolved: v13 = app:Main.v3 ;
-- expect-resolved: v14 = app:Main.v11,app:Main.v4,elm/core:Basics.append,elm/core:Basics.eq,elm/core:Basics.lt,elm/core:List.length,elm/core:String.fromInt,elm/core:String.length ; elm/core:Basics.append(_,elm/core:Basics.append(_,_)) elm/core:Basics.eq(_,_) elm/core:Basics.eq(_,_) elm/core:Basics.lt(_,_)
-- expect-resolved: v17 = app:Main.v14 ;
-- expect-resolved: v2 = ;
-- expect-resolved: v3 = elm/core:Basics.append,elm/core:Maybe.Just ; elm/core:Basics.append(_,_)
-- expect-resolved: v4 = app:Main.A,app:Main.B,app:Main.C,elm/core:Basics.add,elm/core:Basics.and,elm/core:Basics.append,elm/core:Basics.lt,elm/core:List.length,elm/core:String.fromInt ; elm/core:Basics.add(_,_) elm/core:Basics.add(_,_) elm/core:Basics.and(_,elm/core:Basics.lt(_,_)) elm/core:Basics.append(_,_)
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
    []


v3 =
    (Just ("s19" ++ "s24"))


v4 : R
v4 =
    case (A (List.length [])) of
        A n5 ->
            case (B ({ a = 29, b = "s9" }).b) of
                A n7 ->
                    { a = ({ a = n5, b = "s8" }).a, b = "s30" }

                B s8 ->
                    { a = n5, b = s8 }

                C ->
                    { a = (77 + 21), b = ({ a = 26, b = "s5" }).b }

        B s6 ->
            if (True && (63 < 66)) then
                { a = (2 + 67), b = (s6 ++ "s54") }

            else
                { a = (List.length []), b = ({ a = 70, b = "s6" }).b }

        C ->
            case C of
                A n9 ->
                    { a = n9, b = (String.fromInt n9) }

                B s10 ->
                    { a = 18, b = s10 }

                C ->
                    { a = 72, b = (String.fromInt 13) }


v11 : R
v11 =
    v4


v13 : U -> Maybe String
v13 p12 =
    v3


v14 : String
v14 =
    if (18 < (String.length "s45")) then
        if False then
            let
                l15 =
                    "s31"
            in
            (v11).b

        else
            (String.fromInt (v4).a)

    else
        if ((List.length []) == (String.length "s86")) then
            if (48 == (String.length "s2")) then
                ("s82" ++ ("s3" ++ "s17"))

            else
                ({ a = 39, b = "s90" }).b

        else
            let
                l16 =
                    []
            in
            ({ a = 20, b = "s80" }).b


v17 : R
v17 =
    { a = ({ a = 50, b = v14 }).a, b = "s81" }
