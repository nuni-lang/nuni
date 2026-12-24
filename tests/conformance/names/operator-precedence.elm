-- elmx-test: names.operator.chain
-- expect: accept
-- expect-resolved: x = elm/core:Basics.add,elm/core:Basics.mul,elm/core:Basics.sub ; elm/core:Basics.sub(elm/core:Basics.add(_,elm/core:Basics.mul(_,_)),_)
-- expect-type: x : number0 -> number0 -> number0 -> number0
module Main exposing (..)


x a b c =
    a + b * c - a
