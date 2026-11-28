-- nuni-test: names.operator.chain
-- expect: reject names
-- expect-region: 5:5-5:16
module Main exposing (..)


x f g =
    f <| 1 |> g
