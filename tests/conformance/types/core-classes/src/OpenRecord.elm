-- elmx-test: types.structural.row
-- expect: accept
module OpenRecord exposing (..)


sameX r s =
    if r.x == 1 then
        r == s

    else
        False


annotated : Eq r => { r | x : Int } -> { r | x : Int } -> Bool
annotated r s =
    r == s


used =
    sameX { x = 1, y = 2.5 } { x = 2, y = 3.5 }


usedAnnotated =
    annotated { x = 1, y = "a" } { x = 2, y = "b" }
