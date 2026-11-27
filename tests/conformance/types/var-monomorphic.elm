-- nuni-test: types.var, types.lambda
-- expect: reject types
module Main exposing (..)


f g =
    ( g 1, g "s" )
