-- elmx-test: types.record.access
-- expect: reject types
-- expect-region: 5:5-5:14
module Main exposing (..)


x =
    { a = 1 }.b
