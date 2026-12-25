-- expect: reject syntax
module Main exposing (..)

import A exposing (..)
import B exposing (b1)


m0 : Int -> Int
m0 x1 =
    let
        y2 =
            A.a3 + a1 + b1
    in
    y2 + x1


m1 : Int -> Int
m1 x3 =
    > let
        y4 =
            (m0 1)
    in
    y4 + x3


m2 x5 =
    (\y6 -> y6 + A.a1) x5


m3 : Int -> Int
m3 x7 =
    (\y8 -> y8 + B.b2 + a1 + A.a2) x7


m4 : Int -> Int
m4 x9 =
    let
        y10 =
            b1 + b1
    in
    y10 + x9
