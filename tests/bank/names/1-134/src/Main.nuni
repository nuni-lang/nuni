-- expect: reject names
-- expect-region: 39:43-39:51
module Main exposing (..)

import A exposing (..)
import B as Bee


m0 x1 =
    let
        y2 =
            Bee.common + A.a4
    in
    case T1 of
        T1 ->
            y2

        T2 ->
            x1


m1 : Int -> Int
m1 x3 =
    let
        y4 =
            (m0 1) + A.common
    in
    y4 + x3


m2 x5 =
    let
        y6 =
            Bee.common + a1 + A.a4
    in
    y6 + x5


m3 : Int -> Int
m3 x7 =
    (\y8 -> y8 + (m0 1) + (m2 1) + A.a3 + A.hidden) x7


m4 : Int -> Int
m4 x9 =
    let
        y10 =
            (m3 1) + Bee.b2
    in
    case T1 of
        T1 ->
            y10

        T2 ->
            x9


m5 x11 =
    (\y12 -> y12 + Bee.common + (m2 1) + (m2 1)) x11
