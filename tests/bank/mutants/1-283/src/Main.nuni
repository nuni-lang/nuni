-- expect: reject names
-- expect-region: 17:9-17:14
module Main exposing (..)

import A exposing (..)
import B as Bee


m0 x1 =
    (\y2 -> y2 + A.a1 + a1 + Bee.b2) x1


m1 x3 =
    let
        y4 =
            (m0 1)
    in
    case T1 of
        T1 T1 ->
            y4

        T2 ->
            x3


m2 : Int -> Int
m2 x5 =
    let
        y6 =
            A.common + (m1 1)
    in
    case T1 of
        T1 ->
            y6

        T2 ->
            x5


m3 x7 =
    let
        y8 =
            (m1 1) + A.a1 + (m2 1)
    in
    y8 + x7


m4 x9 =
    let
        y10 =
            A.a2 + A.a2 + a2
    in
    case T1 of
        T1 ->
            y10

        T2 ->
            x9


m5 : Int -> Int
m5 x11 =
    let
        y12 =
            (m2 1) + (m0 1) + A.a1
    in
    y12 + x11
