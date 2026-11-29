-- expect: reject names
-- expect-region: 16:6-16:10
module Main exposing (..)

import A exposing (a2, T(..))
import B exposing (b1)


m0 : Int -> Int
m0 x1 =
    (\y2 -> y2 + a2 + B.b2) x1


m1 x3 =
    (\y4 -> y4 + (m0 1)) x3


m2 : Nope -> Int
m2 x5 =
    (\y6 -> y6 + B.b2) x5


m3 : Int -> Int
m3 x7 =
    let
        y8 =
            B.b1 + (m1 1) + A.common
    in
    y8 + x7
