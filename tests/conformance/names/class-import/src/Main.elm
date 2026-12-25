-- elmx-test: names.method, names.import.exposing
-- expect: accept
module Main exposing (..)

import A exposing (Eq(..), Show)


same : (Eq a, Show a) => a -> a -> Bool
same x y =
    eq x y && A.eq y x
