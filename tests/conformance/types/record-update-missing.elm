-- elmx-test: types.record.update
-- expect: reject types
-- expect-region: 9:7-9:8
module Main exposing (..)


f =
    let
        r =
            { a = 1 }
    in
    { r | b = 1 }
