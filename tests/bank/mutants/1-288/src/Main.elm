-- expect: reject patterns
-- expect-region: 22:9-22:11
module Main exposing (..)

import A exposing (T(..))
import B as Bee


m0 : Int -> Int
m0 x1 =
    (\y2 -> y2 + A.a1 + A.a4) x1


m1 : Int -> Int
m1 x3 =
    let
        y4 =
            Bee.b3 + A.common + A.a3
    in
    case T1 of
        T1 ->
            y4

        T1 ->
            x3

        T2 ->
            x3


m2 x5 =
    let
        y6 =
            Bee.b1
    in
    y6 + x5
