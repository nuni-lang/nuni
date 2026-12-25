-- elmx-test: types.def
-- expect: reject types
-- expect-region: 9:12-9:15
module Main exposing (..)


f x =
    g x + 1


g x =
    f x ++ "s"
