-- nuni-test: types.def
-- expect: reject types
module Main exposing (..)


f x =
    g x + 1


g x =
    f x ++ "s"
