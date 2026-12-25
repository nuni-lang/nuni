-- expect: reject names
-- expect-region: 8:13-8:15
module Main exposing (..)

import A exposing (a1, a3, T(..))
import B exposing (b3)


m0 x1 =
    (\y2 -> Y2 + a3 + B.b3) x1


m1 x3 =
    let
        y4 =
            (m0 1) + A.a4 + (m0 1)
    in
    y4 + x3


m2 : Int -> Int
m2 x5 =
    let
        y6 =
            A.a3
    in
    y6 + x5


m3 : Int -> Int
m3 x7 =
    (\y8 -> y8 + B.b3 + A.a3) x7


m4 : Int -> Int
m4 x9 =
    (\y10 -> y10 + (m3 1) + A.a3) x9
