-- nuni-test: types.record.update
-- expect: reject types
module Main exposing (..)


f =
    let
        r =
            { a = "s" }
    in
    { r | a = 1 }
