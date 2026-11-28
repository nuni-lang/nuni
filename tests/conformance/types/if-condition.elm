-- nuni-test: types.if
-- expect: reject types
-- expect-region: 5:8-5:9
module Main exposing (..)


f =
    if 1 then
        2

    else
        3
