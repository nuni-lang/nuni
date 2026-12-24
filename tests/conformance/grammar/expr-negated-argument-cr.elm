-- elmx-test: grammar.expr.negation
-- expect: accept
-- expect-type: f : number0 -> number0
-- expect-type: x : number0
-- expect-resolved: f = elm/core:Basics.add ; elm/core:Basics.add(_,_)
-- expect-resolved: x = app:Main.f,elm/core:Basics.negate ; elm/core:Basics.negate(_)
module Main exposing (..)


f a =
    a + 1


x =
    f -1
