-- nuni-test: types.record.access
-- expect: accept
module Main exposing (..)


f =
    .x


g =
    .x { x = 1 }
