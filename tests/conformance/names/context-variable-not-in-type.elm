-- elmx-test: names.context
-- expect: reject names
-- expect-region: 7:20-7:21
module Main exposing (..)


class Eq a


member : (Eq a, Eq b) => a -> List a -> Bool
member x xs =
    False
