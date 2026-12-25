-- elmx-test: types.let.annotation
-- expect: reject types
-- expect-region: 8:13-8:14
module Main exposing (..)


x =
    let
        f : a -> a
        f y =
            1
    in
    f
