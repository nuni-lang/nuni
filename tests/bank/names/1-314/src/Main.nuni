-- expect: reject names
-- expect-region: 33:34-33:40
module Main exposing (..)

import A exposing (..)
import B exposing (..)


m0 : Int -> Int
m0 x1 =
    let
        y2 =
            a4
    in
    y2 + x1


m1 x3 =
    (\y4 -> y4 + (m0 1) + (m0 1)) x3


m2 : Int -> Int
m2 x5 =
    let
        y6 =
            b3 + B.b2 + b1
    in
    y6 + x5


m3 : Int -> Int
m3 x7 =
    let
        y8 =
            b4 + B.b3 + (m2 1) + common
    in
    y8 + x7
