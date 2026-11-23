-- nuni-test: grammar.expr.negation
-- expect: accept
module Main exposing (..)


f a =
    a


x =
    f -1


y a b =
    ( a - b, a-b, -a + (-b) )
