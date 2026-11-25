-- nuni-test: types.let.destructure
-- expect: accept
module Main exposing (..)


x =
    let
        ( f, _ ) =
            ( \a -> a, 0 )
    in
    ( f 1, f "a" )
