-- elmx-test: types.deriving
-- expect: reject types
-- expect-region: 8:21-8:29
module Main exposing (..)


class Describe a


type Color
    = Red deriving (Describe)


main =
    "s"
