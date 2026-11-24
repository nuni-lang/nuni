-- nuni-test: names.operator.chain
-- expect: reject names
module Main exposing (..)


x f g =
    f <| 1 |> g
