-- elmx-test: types.kind.annotation
-- expect: reject types
-- expect-region: 8:17-8:23
module Main exposing (..)


type Holder f
    = Holder (f Int)


nested : Holder Holder -> Int
nested _ =
    0
