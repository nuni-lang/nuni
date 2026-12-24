-- elmx-test: types.def
-- expect: reject types
-- expect-region: 9:5-9:8
module Main exposing (..)


f x =
    g x + 1


g x =
    f x ++ "s"
