-- expect: accept
-- expect-type: v1 : elm/core:Basics.Bool
-- expect-type: v4 : elm/core:Basics.Int -> elm/core:Basics.Bool -> app:Main.U
-- expect-type: v6 : app:Main.U -> elm/core:List.List elm/core:Basics.Int
-- expect-type: v7 : elm/core:Basics.Bool
-- expect-type: v9 : elm/core:Maybe.Maybe elm/core:String.String -> elm/core:Basics.Bool
-- expect-resolved: v1 = elm/core:Basics.lt,elm/core:String.length ; elm/core:Basics.lt(_,_)
-- expect-resolved: v4 = app:Main.C ;
-- expect-resolved: v6 = elm/core:String.length ;
-- expect-resolved: v7 = ;
-- expect-resolved: v9 = app:Main.v7 ;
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
    ((String.length "s76") < (String.length "s87"))


v4 : Int -> Bool -> U
v4 p2 p3 =
    C


v6 : U -> List Int
v6 p5 =
    [ ({ a = 68, b = "s39" }).a, (String.length "s83") ]


v7 : Bool
v7 =
    False


v9 : Maybe String -> Bool
v9 p8 =
    v7
