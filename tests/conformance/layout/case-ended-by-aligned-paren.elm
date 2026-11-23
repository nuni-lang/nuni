-- nuni-test: layout.case
-- expect: accept
module Main exposing (..)


f x =
    identity
        (\v -> case v of
                    0 -> 1
                    _ -> 2
                    ) x
