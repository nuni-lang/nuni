-- nuni-test: types.if
-- expect: reject types
module Main exposing (..)


f b =
    if b then
        1

    else
        "a"
