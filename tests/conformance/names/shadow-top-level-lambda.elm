-- elmx-test: names.shadowing
-- expect: reject names
-- expect-region: 9:6-9:7
module Main exposing (..)


x =
    1


f =
    \x -> x
