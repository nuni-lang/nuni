-- elmx-test: names.method, names.export
-- expect: reject names
-- expect-region: 1:29-1:33
module Main exposing (Show, show)


class Show a where
    show : a -> String
