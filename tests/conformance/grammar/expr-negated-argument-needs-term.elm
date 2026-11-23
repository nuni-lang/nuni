-- nuni-test: grammar.expr.negation
-- expect: reject syntax
module Main exposing (..)


f a =
    a


x =
    f -if True then 1 else 2
