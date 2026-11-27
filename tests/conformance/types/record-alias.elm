-- nuni-test: types.record.alias
-- expect: accept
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
