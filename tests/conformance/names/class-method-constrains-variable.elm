-- elmx-test: names.class
-- expect: reject names
-- expect-region: 8:12-8:16
module Main exposing (..)


class Eq a


class Show a where
    show : Eq a => a -> String
