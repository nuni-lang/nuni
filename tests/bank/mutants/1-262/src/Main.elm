-- expect: reject types
-- expect-region: 27:5-27:12
module Main exposing (..)

import A exposing (a1, T(..))
import B as Bee


m0 : Int -> Int
m0 x1 =
    (\y2 -> y2 + A.common) x1


m1 : Int -> Int
m1 x3 =
    let
        y4 =
            (m0 1)
    in
    y4 + x3


m2 : Int -> int
m2 x5 =
    let
        y6 =
            A.a4 + (m0 1) + Bee.b1
    in
    y6 + x5
