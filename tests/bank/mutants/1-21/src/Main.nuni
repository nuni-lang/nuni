-- expect: reject syntax
module Main exposing (..)

import A exposing (..)
import B as Bee


m0 x1 =
    let
        y2 =
            a3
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
            A.common + (m0 1) + (m0 1)
    in
    case T1 of
        T1 ->
            y4

        T2 ->
            x3


m2 x5 =
    (\y6 -> y6 + (m0 1) + Bee.b1 + (m1 1)) x5


m3 : Int -> Int
m3 x7 =
    let
        y8 =
            (m2 1) + (m0 1) + (m2 1)
    in
    case T1 of
        T1 ->
            y8

        T2 ->
            x7


m4 : Int -> Int
m4 x9 =
    (\y10 -> y10 + A.a4 + (m2 1) + Bee.b2) x9


m5 x11 =
    let
        y12 =
            Bee.b2 + (m3 1) Bee.b1 +
    in
    case T1 of
        T1 ->
            y12

        T2 ->
            x11
