-- expect: reject types
-- expect-region: 32:17-32:20
module Main exposing (..)

import A exposing (a3, T(..))
import B as Bee


m0 : Int -> Int
m0 x1 =
    let
        y2 =
            Bee.common
    in
    y2 + x1


m1 x3 =
    let
        y4 =
            A.a2 + Bee.common + Bee.b2
    in
    case T1 of
        T1 ->
            y4

        T2 ->
            x3


m2 x5 =
    let
        y6 =
            (m0 "0") + A.a3 + Bee.common
    in
    case T1 of
        T1 ->
            y6

        T2 ->
            x5


m3 x7 =
    let
        y8 =
            (m0 1) + Bee.b2
    in
    case T1 of
        T1 ->
            y8

        T2 ->
            x7


m4 x9 =
    (\y10 -> y10 + Bee.b5 + (m0 1) + Bee.b5) x9


m5 x11 =
    (\y12 -> y12 + Bee.b3 + Bee.b4) x11
