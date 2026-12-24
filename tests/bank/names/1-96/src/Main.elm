-- expect: reject names
-- expect-region: 11:25-11:33
module Main exposing (..)

import A exposing (a2, T(..))
import B exposing (b1)


m0 : Int -> Int
m0 x1 =
    let
        y2 =
            a2 + A.a1 + A.hidden
    in
    y2 + x1


m1 : Int -> Int
m1 x3 =
    let
        y4 =
            (m0 1) + A.common
    in
    y4 + x3


m2 : Int -> Int
m2 x5 =
    (\y6 -> y6 + (m0 1) + b1 + (m0 1)) x5


m3 : Int -> Int
m3 x7 =
    (\y8 -> y8 + A.a1 + B.b3) x7


m4 x9 =
    (\y10 -> y10 + (m2 1)) x9
