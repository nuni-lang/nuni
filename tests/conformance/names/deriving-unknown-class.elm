-- elmx-test: names.deriving
-- expect: reject names
-- expect-region: 6:15-6:19
module Main exposing (..)


type Color
    = Red
    deriving (Show)
