-- nuni-test: types.record.update
-- expect: accept
module Main exposing (..)


f r =
    { r | x = 1 }


y =
    f { x = 2, z = "a" }
