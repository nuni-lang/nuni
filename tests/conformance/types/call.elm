-- nuni-test: types.call
-- expect: accept
module Main exposing (..)


add a b =
    a + b


x =
    add 1 2


inc =
    add 1


z =
    inc 3
