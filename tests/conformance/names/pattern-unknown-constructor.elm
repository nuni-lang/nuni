-- elmx-test: names.pattern
-- expect: reject names
-- expect-region: 4:4-4:8
module Main exposing (..)


f (Nope x) =
    x
