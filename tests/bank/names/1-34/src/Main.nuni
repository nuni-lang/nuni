-- expect: reject names
-- expect-region: 23:9-23:11
module Main exposing (..)

import A exposing (..)
import B as Bee


m0 x1 =
    let
        y2 =
            a2 + a3 + A.common
    in
    case T1 of
        T1 ->
            y2

        T2 ->
            x1


m1 : Int -> Int
m1 x3 =
    let
        x3 =
            (m0 1) + A.common + Bee.common
    in
    x3 + x3


m2 : Int -> Int
m2 x5 =
    let
        y6 =
            a1 + a1
    in
    case T1 of
        T1 ->
            y6

        T2 ->
            x5


m3 x7 =
    let
        y8 =
            (m2 1) + Bee.b2
    in
    case T1 of
        T1 ->
            y8

        T2 ->
            x7


m4 x9 =
    (\y10 -> y10 + (m2 1) + Bee.b2) x9


m5 : Int -> Int
m5 x11 =
    (\y12 -> y12 + (m2 1) + (m4 1) + a2) x11
