-- expect: reject names
-- expect-region: 14:9-14:11
module Main exposing (..)

import A exposing (a1, a2, T(..))
import B as Bee


m0 x1 =
    (\y2 -> y2 + Bee.common + A.a2 + A.common) x1


m1 : Int -> Int
m1 x3 =
    let
        x3 =
            A.a1
    in
    x3 + x3


m2 x5 =
    let
        y6 =
            Bee.common
    in
    case T1 of
        T1 ->
            y6

        T2 ->
            x5


m3 : Int -> Int
m3 x7 =
    let
        y8 =
            Bee.b1
    in
    case T1 of
        T1 ->
            y8

        T2 ->
            x7


m4 : Int -> Int
m4 x9 =
    let
        y10 =
            A.common + Bee.b1
    in
    y10 + x9


m5 x11 =
    (\y12 -> y12 + a2 + Bee.b1 + a2) x11
