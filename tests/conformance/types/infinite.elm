-- elmx-test: types.infinite
-- expect: reject types
module Main exposing (..)


f x =
    x x
