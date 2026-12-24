-- elmx-test: grammar.expr.negation
-- expect: accept
-- expect-type: f : t0 -> t0
-- expect-type: x : number0
-- expect-type: y : number0 -> number0 -> (number0, number0, number0)
-- expect-resolved: f = ;
-- expect-resolved: x = app:Main.f,elm/core:Basics.negate ; elm/core:Basics.negate(_)
-- expect-resolved: y = elm/core:Basics.add,elm/core:Basics.negate,elm/core:Basics.sub ; elm/core:Basics.add(elm/core:Basics.negate(_),elm/core:Basics.negate(_)) elm/core:Basics.sub(_,_) elm/core:Basics.sub(_,_)
module Main exposing (..)


f a =
    a


x =
    f -1


y a b =
    ( a - b, a-b, -a + (-b) )
