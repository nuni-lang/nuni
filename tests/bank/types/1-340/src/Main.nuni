-- expect: accept
-- expect-type: v2 : t0 -> elm/core:String.String
-- expect-type: v5 : app:Main.U -> elm/core:Maybe.Maybe elm/core:String.String
-- expect-type: v6 : elm/core:String.String
-- expect-type: v9 : elm/core:Basics.Bool
-- expect-resolved: v2 = elm/core:Basics.append,elm/core:Maybe.Nothing,elm/core:String.fromInt ; elm/core:Basics.append(_,_)
-- expect-resolved: v5 = elm/core:Maybe.Just ;
-- expect-resolved: v6 = elm/core:Basics.append,elm/core:Basics.lt,elm/core:String.length ; elm/core:Basics.append(_,elm/core:Basics.append(_,_)) elm/core:Basics.lt(_,_)
-- expect-resolved: v9 = app:Main.v6,elm/core:Basics.eq,elm/core:String.length ; elm/core:Basics.eq(_,_)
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
    case Nothing of
        Just x3 ->
            ((String.fromInt 74) ++ "s87")

        Nothing ->
            "s40"


v5 : U -> Maybe String
v5 p4 =
    (Just "s79")


v6 : String
v6 =
    if (18 < (String.length "s45")) then
        if False then
            let
                l7 =
                    "s31"
            in
            ("s16" ++ (l7 ++ l7))

        else
            ({ a = 86, b = "s60" }).b

    else
        let
            l8 =
                True
        in
        "s2"


v9 =
    ((String.length "s15") == ({ a = 31, b = v6 }).a)
