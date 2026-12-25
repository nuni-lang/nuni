-- elmx-test: types.kind.annotation
-- expect: reject types
-- expect-region: 4:12-4:15
module Main exposing (..)


bad : f -> f a
bad x =
    bad x
