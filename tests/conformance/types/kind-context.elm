-- elmx-test: types.kind.class, types.kind.annotation
-- expect: reject types
-- expect-region: 8:9-8:19
module Main exposing (..)


class Describe a where
    describe : a -> String


label : Describe f => f Int -> String
label x =
    "x"
