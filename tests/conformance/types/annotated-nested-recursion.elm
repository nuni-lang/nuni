-- elmx-test: types.let.annotation
-- expect: reject types
-- regress: M4-ACC-F1
-- expect-region: 16:23-16:24
module Main exposing (..)


type Nested a
    = Flat a
    | Nest (Nested (List a))


depth : Nested a -> Int
depth n =
    case n of
        Flat _ ->
            0

        Nest m ->
            1 + depth m
