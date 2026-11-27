-- nuni-test: types.record.access
-- expect: accept
module Main exposing (..)


f r =
    r.x


y =
    f { x = 1, z = "a" }
