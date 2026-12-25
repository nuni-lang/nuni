-- elmx-test: names.method, names.shadowing
-- expect: reject names
-- expect-region: 8:3-8:7
module Main exposing (..)


class Show a where
    show : a -> String


f show =
    show
