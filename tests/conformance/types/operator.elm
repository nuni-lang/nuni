-- nuni-test: types.operator, types.import
-- expect: accept
module Main exposing (..)


x =
    1 + 2 * 3


y =
    "a" ++ "b"


z =
    1 :: [ 2 ]


w =
    (+) 1
