-- nuni-test: types.class
-- expect: reject types
module Main exposing (..)


h : appendable -> appendable
h x =
    x


k =
    h ( 1, 2 )
