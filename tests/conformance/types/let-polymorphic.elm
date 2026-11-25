-- nuni-test: types.let
-- expect: accept
module Main exposing (..)


x =
    let
        id a =
            a
    in
    ( id 1, id "s" )
