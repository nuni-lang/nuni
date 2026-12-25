-- expect: reject names
-- expect-region: 3:31-3:38
module Main exposing (..)

import A exposing (a3, T(..), nothere)
import B as Bee


m0 x1 =
    (\y2 -> y2 + Bee.b5) x1


m1 : Int -> Int
m1 x3 =
    let
        y4 =
            A.a3 + A.a3 + Bee.b1
    in
    y4 + x3


m2 : Int -> Int
m2 x5 =
    let
        y6 =
            A.a1 + A.a1 + (m0 1)
    in
    y6 + x5


m3 x7 =
    let
        y8 =
            Bee.b2 + A.a2 + A.a2
    in
    case T1 of
        T1 ->
            y8

        T2 ->
            x7


m4 x9 =
    (\y10 -> y10 + Bee.b5 + (m0 1)) x9
