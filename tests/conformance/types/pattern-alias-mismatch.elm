-- elmx-test: types.pattern.alias
-- expect: reject types
module Main exposing (..)


f (( a, b ) as p) =
    [ p, a ]
