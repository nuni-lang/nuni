-- elmx-test: names.context
-- expect: reject names
-- expect-region: 4:10-4:12
module Main exposing (..)


member : Zz a => a -> List a -> Bool
member x xs =
    False
