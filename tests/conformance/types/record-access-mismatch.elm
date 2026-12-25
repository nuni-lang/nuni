-- elmx-test: types.record.access
-- expect: reject types
-- expect-region: 5:15-5:16
module Main exposing (..)


x =
    { a = 1 }.b
