-- elmx-test: names.instance.duplicate
-- expect: reject names
-- expect-region: 8:31-8:39
module Main exposing (..)


class Describe a


type Color
    = Red deriving (Describe, Describe)


main =
    "s"
