-- elmx-test: grammar.expr.negation
-- expect: reject syntax
-- regress: 649ffa6
module Main exposing (..)


f a =
    a


x =
    f -if True then 1 else 2
