-- expect: reject names
module Main exposing (..)

import A exposing (a1, a2)
import B as Bee


m0 : Int -> Int
m0 x1 =
    let
        y2 =
            Bee.common + Bee.b3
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
            (m0 1) + a1
    in
    case T1 of
        T1 ->
            y4

        T2 ->
            x3


m2 : Int -> Int
m2 x5 =
    (\y6 -> y6 + Bee.b1 + (m0 1) + Bee.common) x5


m3 : Int -> Int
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
