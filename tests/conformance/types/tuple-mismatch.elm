-- nuni-test: types.tuple
-- expect: reject types
-- expect-region: 6:5-6:15
module Main exposing (..)


t : ( Int, String )
t =
    ( "a", 1 )
