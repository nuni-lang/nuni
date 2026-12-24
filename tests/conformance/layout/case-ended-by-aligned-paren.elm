-- elmx-test: layout.case
-- expect: accept
-- expect-type: f : elm/core:Basics.Int -> number0
-- expect-resolved: f = elm/core:Basics.identity ;
module Main exposing (..)


f x =
    identity
        (\v -> case v of
                    0 -> 1
                    _ -> 2
                    ) x
