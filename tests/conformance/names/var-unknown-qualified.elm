-- elmx-test: names.var
-- expect: reject names
-- expect-region: 5:5-5:15
module Main exposing (..)


x =
    Maybe.nope
