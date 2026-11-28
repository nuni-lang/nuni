-- nuni-test: types.let
-- expect: accept
-- expect-type: x : (number0, elm/core:String.String)
-- expect-resolved: x = ;
module Main exposing (..)


x =
    let
        id a =
            a

        pair =
            ( id 1, id "s" )
    in
    pair
