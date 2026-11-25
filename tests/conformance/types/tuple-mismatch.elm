-- nuni-test: types.tuple
-- expect: reject types
module Main exposing (..)


t : ( Int, String )
t =
    ( "a", 1 )
