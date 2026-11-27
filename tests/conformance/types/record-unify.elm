-- nuni-test: types.record.unify
-- expect: accept
module Main exposing (..)


same : a -> a -> a
same x _ =
    x


r =
    same { a = 1, b = "s" } { b = "t", a = 2 }
