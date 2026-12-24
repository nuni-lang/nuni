-- expect: reject types
-- expect-region: 19:24-19:27
module Main exposing (..)

import A exposing (..)
import B as Bee


m0 x1 =
    let
        y2 =
            Bee.b2 + Bee.b1 + A.common
    in
    y2 + x1


m1 : Int -> Int
m1 x3 =
    let
        y4 =
            A.a5 + (m0 [1])
    in
    y4 + x3


m2 x5 =
    let
        y6 =
            a1 + A.a5
    in
    y6 + x5
