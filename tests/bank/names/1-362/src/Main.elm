-- expect: reject names
-- expect-region: 11:30-11:36
module Main exposing (..)

import A exposing (..)
import B exposing (..)


m0 : Int -> Int
m0 x1 =
    let
        y2 =
            B.b2 + b5 + a2 + common
    in
    y2 + x1


m1 : Int -> Int
m1 x3 =
    let
        y4 =
            b3 + (m0 1) + A.a2
    in
    y4 + x3


m2 : Int -> Int
m2 x5 =
    (\y6 -> y6 + B.common) x5
