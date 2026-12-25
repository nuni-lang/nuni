-- nuni-test: types.record.alias
-- expect: accept
-- expect-type: greet : { t0 | name : elm/core:String.String } -> elm/core:String.String
-- expect-type: p : { x : elm/core:Basics.Int, y : elm/core:Basics.Int }
-- expect-type: q : elm/core:Basics.Int
-- expect-type: x : elm/core:String.String
-- expect-resolved: greet = ;
-- expect-resolved: p = app:Main.P ;
-- expect-resolved: q = app:Main.p ;
-- expect-resolved: x = app:Main.greet ;
module Main exposing (..)


type alias P =
    { x : Int, y : Int }


p : P
p =
    P 1 2


q =
    p.x


type alias Named r =
    { r | name : String }


greet : Named a -> String
greet n =
    n.name


x =
    greet { name = "a", age = 1 }
