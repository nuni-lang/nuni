-- nuni-test: types.record.pattern
-- expect: reject types
-- expect-region: 9:7-9:16
module Main exposing (..)


f { x, y } =
    ( x, y )


z =
    f { x = 1 }
