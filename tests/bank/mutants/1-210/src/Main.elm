-- expect: reject names
-- expect-region: 8:13-8:15
module Main exposing (..)

import A exposing (a1, T(..))
import B exposing (b2)


m0 x1 =
    (\y2 -> Y2 + A.a1 + A.a3) x1


m1 x3 =
    let
        y4 =
            (m0 1) + B.b2 + (m0 1)
    in
    y4 + x3


m2 : Int -> Int
m2 x5 =
    let
        y6 =
            A.common
    in
    y6 + x5


m3 : Int -> Int
m3 x7 =
    (\y8 -> y8 + B.b2 + A.common) x7


m4 : Int -> Int
m4 x9 =
    (\y10 -> y10 + (m3 1) + B.b2) x9
