-- elmx-test: names.type
-- expect: reject names
-- expect-region: 4:5-4:9
module Main exposing (..)


x : Nope -> ()
x n =
    ()
