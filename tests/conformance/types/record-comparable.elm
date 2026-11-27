-- nuni-test: types.class
-- expect: reject types
module Main exposing (..)


f : comparable -> comparable
f c =
    c


x =
    f { a = 1 }
