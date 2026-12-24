-- elmx-test: names.record
-- expect: reject names
-- expect-region: 5:14-5:15
module Main exposing (..)


x =
    { a = 1, a = 2 }
