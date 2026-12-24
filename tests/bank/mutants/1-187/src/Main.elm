-- expect: reject patterns
-- expect-region: 40:9-40:11
module Main exposing (..)

import A exposing (a1, a2, a3, a4, a5, T(..))
import B as Bee


m0 : Int -> Int
m0 x1 =
    let
        y2 =
            A.a4 + a2 + Bee.b1
    in
    y2 + x1


m1 : Int -> Int
m1 x3 =
    let
        y4 =
            a3
    in
    case T1 of
        T1 ->
            y4

        T2 ->
            x3


m2 : Int -> Int
m2 x5 =
    let
        y6 =
            (m1 1) + a5 + a2
    in
    case T1 of
        T1 ->
            y6

        T1 ->
            x5

        T2 ->
            x5


m3 x7 =
    (\y8 -> y8 + A.common + A.a5 + A.a2) x7


m4 : Int -> Int
m4 x9 =
    let
        y10 =
            (m0 1) + (m1 1) + a1
    in
    case T1 of
        T1 ->
            y10

        T2 ->
            x9


m5 : Int -> Int
m5 x11 =
    (\y12 -> y12 + A.a3 + Bee.b1) x11
