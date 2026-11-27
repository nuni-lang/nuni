-- nuni-test: types.record.access
-- expect: accept
module Main exposing (..)


h r =
    ( r.x, r.y )


k =
    h { x = 1, y = "a", z = 'c' }
