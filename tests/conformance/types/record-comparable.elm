-- nuni-test: types.class
-- expect: reject types
-- expect-region: 10:7-10:16
module Main exposing (..)


f : comparable -> comparable
f c =
    c


x =
    f { a = 1 }
