-- nuni-test: grammar.expr.operator, grammar.expr.negation
-- expect: accept
-- expect-type: f : number0 -> number0
-- expect-type: g : { t0 | name : t1 } -> t1
-- expect-type: x : number0
-- expect-resolved: f = elm/core:Basics.negate ; elm/core:Basics.negate(_)
-- expect-resolved: g = ;
-- expect-resolved: x = elm/core:Basics.negate ; elm/core:Basics.negate(_)
module Main exposing (..)


x=-1


f =
    \y->-y


g=.name
