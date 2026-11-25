-- nuni-test: types.if
-- expect: accept
module Main exposing (..)


f : Bool -> Int
f b =
    if b then
        1

    else
        2
