-- elmx-test: types.kind.class
-- expect: reject types
-- expect-region: 7:13-7:14
module Main exposing (..)


class Sized f where
    size : f a -> Int

    count : f -> Int
