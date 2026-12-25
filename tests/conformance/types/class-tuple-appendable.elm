-- elmx-test: types.class
-- expect: reject types
-- expect-region: 10:5-10:6
module Main exposing (..)


h : Append a => a -> a
h x =
    x


k =
    h ( 1, 2 )
