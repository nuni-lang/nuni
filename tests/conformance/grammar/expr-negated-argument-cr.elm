-- nuni-test: grammar.expr.negation
-- expect: accept
module Main exposing (..)


f a =
    a + 1


x =
    f -1
