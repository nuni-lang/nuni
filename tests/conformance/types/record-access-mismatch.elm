-- nuni-test: types.record.access
-- expect: reject types
module Main exposing (..)


x =
    { a = 1 }.b
