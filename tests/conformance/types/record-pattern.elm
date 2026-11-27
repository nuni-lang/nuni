-- nuni-test: types.record.pattern
-- expect: accept
module Main exposing (..)


f { x, y } =
    ( x, y )


z =
    f { x = 1, y = "a", w = () }
