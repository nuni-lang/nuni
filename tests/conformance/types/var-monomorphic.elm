-- nuni-test: types.var, types.lambda
-- expect: reject types
-- expect-region: 5:14-5:17
module Main exposing (..)


f g =
    ( g 1, g "s" )
