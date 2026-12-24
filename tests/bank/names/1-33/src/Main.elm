-- expect: reject names
-- expect-region: 33:40-33:42
module Main exposing (..)

import A exposing (T(..))
import B as Bee


m0 x1 =
    let
        y2 =
            A.common + A.a2
    in
    y2 + x1


m1 : Int -> Int
m1 x3 =
    let
        y4 =
            (m0 1) + (m0 1)
    in
    y4 + x3


m2 : Int -> Int
m2 x5 =
    (\y6 -> y6 + Bee.b3) x5


m3 : Int -> Int
m3 x7 =
    let
        y8 =
            (m0 1) + (m1 1) + (m1 1) + zz
    in
    case T1 of
        T1 ->
            y8

        T2 ->
            x7


m4 x9 =
    (\y10 -> y10 + (m2 1) + (m0 1) + (m3 1)) x9


m5 x11 =
    let
        y12 =
            A.a2
    in
    case T1 of
        T1 ->
            y12

        T2 ->
            x11
