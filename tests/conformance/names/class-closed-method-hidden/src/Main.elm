-- elmx-test: names.method
-- expect: reject names
-- expect-region: 7:5-7:11
module Main exposing (..)

import A exposing (Show)


f x =
    A.show x
