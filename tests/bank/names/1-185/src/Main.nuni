-- expect: reject names
-- expect-region: 37:34-37:40
module Main exposing (..)

import A exposing (..)
import B exposing (..)


m0 : Int -> Int
m0 x1 =
    let
        y2 =
            a3 + B.b4 + A.a3
    in
    y2 + x1


m1 : Int -> Int
m1 x3 =
    (\y4 -> y4 + A.common + a4) x3


m2 x5 =
    let
        y6 =
            (m1 1) + B.b5 + (m0 1)
    in
    y6 + x5


m3 x7 =
    (\y8 -> y8 + b3 + a4) x7


m4 : Int -> Int
m4 x9 =
    let
        y10 =
            B.common + a1 + b1 + common
    in
    y10 + x9
