-- elmx-test: types.if
-- expect: accept
-- expect-type: f : elm/core:Basics.Bool -> elm/core:Basics.Int
-- expect-resolved: f = ;
module Main exposing (..)


f : Bool -> Int
f b =
    if b then
        1

    else
        2
