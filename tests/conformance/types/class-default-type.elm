-- elmx-test: types.method
-- expect: reject types
-- expect-region: 9:9-9:17
module Main exposing (..)


class Describe a where
    describe : a -> String

    twice : a -> String
    twice x =
        describe [ x ]


main =
    "s"
