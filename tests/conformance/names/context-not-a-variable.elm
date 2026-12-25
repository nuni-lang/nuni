-- elmx-test: names.context
-- expect: reject names
-- expect-region: 7:13-7:21
module Main exposing (..)


class Eq a


member : Eq (List a) => a -> List a -> Bool
member x xs =
    False
