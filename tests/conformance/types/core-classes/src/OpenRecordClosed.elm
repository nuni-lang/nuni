-- elmx-test: types.structural.row
-- expect: reject types
-- expect-region: 13:5-13:10
module OpenRecordClosed exposing (..)


sameX r s =
    if r.x == 1 then
        r == s

    else
        False


used =
    sameX { x = 1, f = \y -> y } { x = 2, f = \y -> y }
