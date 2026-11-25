-- nuni-test: types.pattern.alias
-- expect: accept
module Main exposing (..)


f (( a, b ) as p) =
    ( p, a )
