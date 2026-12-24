-- elmx-test: types.literal
-- expect: reject types
-- expect-region: 5:5-5:8
module Main exposing (..)


x =
    'c' + 1
