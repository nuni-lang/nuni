-- nuni-test: types.record.update
-- expect: reject types
module Main exposing (..)


f =
    let
        r =
            { a = 1 }
    in
    { r | b = 1 }
