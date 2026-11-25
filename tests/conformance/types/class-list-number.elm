-- nuni-test: types.class
-- expect: reject types
module Main exposing (..)


n : number -> number
n x =
    x


k =
    n [ 1 ]
