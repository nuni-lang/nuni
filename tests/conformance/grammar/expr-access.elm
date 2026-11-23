-- nuni-test: grammar.expr.access
-- expect: accept
module Main exposing (..)


r =
    { a = { b = 1 } }


x =
    r.a.b


y =
    List.map .a [ r ]
