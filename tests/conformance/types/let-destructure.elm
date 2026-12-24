-- elmx-test: types.let.destructure
-- expect: accept
-- expect-type: x : (number0, elm/core:String.String)
-- expect-resolved: x = ;
module Main exposing (..)


x =
    let
        ( f, _ ) =
            ( \a -> a, 0 )
    in
    ( f 1, f "a" )
