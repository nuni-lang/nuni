-- nuni-test: grammar.expr.access
-- expect: reject syntax
module Main exposing (..)


r =
    { a = 1 }


x =
    r. a
