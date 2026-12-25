-- elmx-test: names.class
-- expect: reject names
-- expect-region: 5:5-5:10
module Main exposing (..)


class Default a where
    empty : Int
