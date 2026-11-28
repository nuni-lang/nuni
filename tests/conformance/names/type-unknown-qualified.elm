-- nuni-test: names.type
-- expect: reject names
-- expect-region: 4:5-4:15
module Main exposing (..)


x : Maybe.Nope -> ()
x n =
    ()
