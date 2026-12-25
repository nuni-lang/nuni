-- elmx-test: names.instance.duplicate
-- expect: reject names
-- expect-region: 11:10-11:24
module Main exposing (..)


class Describe a


type Color
    = Red deriving (Describe)


instance Describe Color


main =
    "s"
