-- elmx-test: types.let.destructure
-- expect: reject types
-- expect-region: 7:13-7:14
module Main exposing (..)


x =
    let
        ( a, b ) =
            1
    in
    a
