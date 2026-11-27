-- nuni-test: types.lambda
-- expect: accept
module Main exposing (..)


apply =
    \f x -> f x


y =
    apply (\n -> n + 1) 2
