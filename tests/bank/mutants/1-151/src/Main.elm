-- expect: reject types
-- expect-region: 26:29-26:32
module Main exposing (..)

import A exposing (a2, T(..))
import B exposing (b3)


m0 x1 =
    let
        y2 =
            B.b4
    in
    y2 + x1


m1 : Int -> Int
m1 x3 =
    let
        y4 =
            b3
    in
    y4 + x3


m2 : Int -> Int
m2 x5 =
    (\y6 -> y6 + B.b4 + (m0 [1]) + B.common) x5
