-- elmx-test: names.method, names.decl.clash
-- expect: reject names
-- expect-region: 5:5-5:9
module Main exposing (..)


class Show a where
    show : a -> String


show x =
    "x"
