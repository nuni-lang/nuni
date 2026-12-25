-- elmx-test: grammar.type.context
-- expect: reject syntax
-- expect-region: 4:10-4:11
module Main exposing (..)


member : (Eq a) => a -> List a -> Bool
member x xs =
    List.any (\y -> y == x) xs
