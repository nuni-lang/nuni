-- elmx-test: grammar.type.context, names.context
-- expect: accept
module Main exposing (..)


class Eq a where
    eq : a -> a -> Bool


member : Eq a => a -> List a -> Bool
member x xs =
    List.any (\y -> eq y x) xs
