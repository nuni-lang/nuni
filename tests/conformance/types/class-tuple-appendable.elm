-- elmx-test: types.class
-- expect: reject types
-- expect-region: 10:7-10:15
module Main exposing (..)


h : appendable -> appendable
h x =
    x


k =
    h ( 1, 2 )
