-- expect: reject patterns
-- expect-region: 48:9-48:11
module Main exposing (..)

import A exposing (a2, T(..))
import B as Bee


m0 : Int -> Int
m0 x1 =
    let
        y2 =
            Bee.b1
    in
    case T1 of
        T1 ->
            y2

        T2 ->
            x1


m1 x3 =
    (\y4 -> y4 + (m0 1) + A.a2) x3


m2 x5 =
    let
        y6 =
            Bee.b1 + Bee.b1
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
            Bee.b2 + (m2 1)
    in
    case T1 of
        T1 ->
            y8

        T1 ->
            x7

        T2 ->
            x7


m4 x9 =
    (\y10 -> y10 + Bee.b3) x9


m5 : Int -> Int
m5 x11 =
    let
        y12 =
            Bee.b2 + Bee.b4
    in
    y12 + x11
