-- expect: reject names
-- expect-region: 61:9-61:12
module Main exposing (..)

import A exposing (a2, a3, T(..))
import B as Bee


m0 x1 =
    let
        y2 =
            a2
    in
    case T1 of
        T1 ->
            y2

        T2 ->
            x1


m1 x3 =
    (\y4 -> y4 + A.a2) x3


m2 : Int -> Int
m2 x5 =
    let
        y6 =
            (m1 1) + Bee.common
    in
    case T1 of
        T1 ->
            y6

        T2 ->
            x5


m3 x7 =
    let
        y8 =
            (m2 1)
    in
    case T1 of
        T1 ->
            y8

        T2 ->
            x7


m4 x9 =
    let
        y10 =
            Bee.common + (m0 1)
    in
    y10 + x9


m5 x11 =
    let
        x11 =
            Bee.b4
    in
    case T1 of
        T1 ->
            x11

        T2 ->
            x11
