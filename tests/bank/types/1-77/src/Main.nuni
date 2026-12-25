-- expect: accept
-- expect-type: v3 : elm/core:Basics.Bool -> elm/core:String.String -> elm/core:Basics.Bool
-- expect-type: v5 : app:Main.U -> elm/core:List.List elm/core:Basics.Int
-- expect-type: v6 : elm/core:Basics.Bool
-- expect-resolved: v3 = elm/core:Basics.add,elm/core:Basics.lt,elm/core:String.length ; elm/core:Basics.lt(_,elm/core:Basics.add(_,_))
-- expect-resolved: v5 = elm/core:String.length ;
-- expect-resolved: v6 = ;
module Main exposing (..)


type U
    = A Int
    | B String
    | C


type alias R =
    { a : Int
    , b : String
    }


v3 : Bool -> String -> Bool
v3 p1 p2 =
    ((String.length "s63") < (13 + 12))


v5 : U -> List Int
v5 p4 =
    [ ({ a = 68, b = "s39" }).a, (String.length "s83") ]


v6 : Bool
v6 =
    True
