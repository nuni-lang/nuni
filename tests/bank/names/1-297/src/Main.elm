-- expect: reject names
-- expect-region: 41:36-41:42
module Main exposing (..)

import A exposing (..)
import B as Bee


m0 x1 =
    let
        y2 =
            Bee.b2
    in
    case T1 of
        T1 ->
            y2

        T2 ->
            x1


m1 x3 =
    (\y4 -> y4 + a3 + (m0 1) + (m0 1)) x3


m2 : Int -> Int
m2 x5 =
    let
        y6 =
            A.a1 + Bee.b2
    in
    y6 + x5


m3 x7 =
    (\y8 -> y8 + Bee.common + Bee.b1 + (m2 1)) x7


m4 : Int -> Int
m4 x9 =
    let
        y10 =
            a3 + (m2 1) + (m1 1) + A.nope
    in
    case T1 of
        T1 ->
            y10

        T2 ->
            x9
