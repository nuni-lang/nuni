-- nuni-test: types.record.pattern
-- expect: reject types
module Main exposing (..)


f { x, y } =
    ( x, y )


z =
    f { x = 1 }
