-- expect: reject names
-- expect-region: 8:29-8:31
module Main exposing (..)

import A exposing (..)
import B as Bee


m0 x1 =
    (\y2 -> y2 + A.common + zz) x1


m1 : Int -> Int
m1 x3 =
    (\y4 -> y4 + Bee.b1 + Bee.b2) x3


m2 x5 =
    let
        y6 =
            A.a1 + (m0 1)
    in
    case T1 of
        T1 ->
            y6

        T2 ->
            x5


m3 x7 =
    let
        y8 =
            A.a2 + Bee.b3 + (m1 1)
    in
    case T1 of
        T1 ->
            y8

        T2 ->
            x7


m4 x9 =
    let
        y10 =
            (m1 1)
    in
    case T1 of
        T1 ->
            y10

        T2 ->
            x9


m5 x11 =
    let
        y12 =
            (m3 1) + (m0 1)
    in
    case T1 of
        T1 ->
            y12

        T2 ->
            x11
