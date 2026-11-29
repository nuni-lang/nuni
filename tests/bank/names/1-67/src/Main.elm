-- expect: reject names
-- expect-region: 10:34-10:42
module Main exposing (..)

import A exposing (..)
import B as Bee


m0 x1 =
    let
        y2 =
            Bee.b5 + a3 + A.a3 + A.hidden
    in
    case T1 of
        T1 ->
            y2

        T2 ->
            x1


m1 x3 =
    let
        y4 =
            (m0 1) + A.a1 + a2
    in
    case T1 of
        T1 ->
            y4

        T2 ->
            x3


m2 : Int -> Int
m2 x5 =
    (\y6 -> y6 + (m0 1) + Bee.b4 + (m1 1)) x5
