-- expect: accept
-- expect-type: v3 : elm/core:Basics.Int -> elm/core:Basics.Bool -> app:Main.U
-- expect-type: v5 : app:Main.U -> elm/core:List.List elm/core:Basics.Int
-- expect-type: v6 : elm/core:Basics.Bool
-- expect-type: v8 : elm/core:Basics.Int -> elm/core:List.List elm/core:Basics.Int
-- expect-type: v9 : elm/core:Basics.Bool
-- expect-resolved: v3 = app:Main.C ;
-- expect-resolved: v5 = elm/core:String.length ;
-- expect-resolved: v6 = ;
-- expect-resolved: v8 = ;
-- expect-resolved: v9 = ;
module Main exposing (..)


type U
    = A Int
    | B String
    | C


type alias R =
    { a : Int
    , b : String
    }


v3 : Int -> Bool -> U
v3 p1 p2 =
    C


v5 : U -> List Int
v5 p4 =
    [ ({ a = 68, b = "s39" }).a, (String.length "s83") ]


v6 : Bool
v6 =
    True


v8 : Int -> List Int
v8 p7 =
    []


v9 =
    True
