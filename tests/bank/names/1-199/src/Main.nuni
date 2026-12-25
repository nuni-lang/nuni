-- expect: reject names
-- expect-region: 24:27-24:29
module Main exposing (..)

import A exposing (..)
import B as Bee


m0 x1 =
    let
        y2 =
            Bee.common + a1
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
            A.a2 + A.a3 + zz
    in
    case T1 of
        T1 ->
            y4

        T2 ->
            x3


m2 x5 =
    (\y6 -> y6 + a3 + A.a3 + a3) x5


m3 : Int -> Int
m3 x7 =
    let
        y8 =
            (m0 1) + (m0 1) + a1
    in
    case T1 of
        T1 ->
            y8

        T2 ->
            x7
