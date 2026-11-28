-- nuni-test: names.operator.chain
-- expect: accept
-- expect-resolved: x = elm/core:Basics.mul,elm/core:Basics.negate ; elm/core:Basics.mul(elm/core:Basics.negate(_),_)
-- expect-type: x : number0 -> number0
module Main exposing (..)


x a =
    -a * 2
