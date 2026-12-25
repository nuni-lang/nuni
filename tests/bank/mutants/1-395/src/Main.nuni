-- expect: reject syntax
module Main exposing (..)

import A exposing (..)
import B as Bee


m0 x1 =
    (\y2 -> y2 + A.common + A.a1) x1


m1 : Int -> Int
m1 x3 =
    let
        y4 =
            Bee.b1 + (m0 1) + (m0 1)
    in
    y4 + x3


m2 x5 =
    let
        y6 =
            Bee.b1
    in
    y6 + x5


m3 x7 =
    let
        y8 =
            A.common + a2 + (m0 
     1)
    in
    y8 + x7
