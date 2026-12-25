-- expect: reject imports
-- expect-region: 5:8-5:15
module Main exposing (..)

import A exposing (..)
import B as Bee
import Missing


m0 : Int -> Int
m0 x1 =
    let
        y2 =
            a1 + A.a4 + A.a3
    in
    y2 + x1


m1 : Int -> Int
m1 x3 =
    let
        y4 =
            A.a1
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
            (m1 1) + a1 + A.a2
    in
    case T1 of
        T1 ->
            y6

        T2 ->
            x5


m3 x7 =
    (\y8 -> y8 + Bee.b3 + Bee.b4 + a1) x7


m4 : Int -> Int
m4 x9 =
    let
        y10 =
            (m0 1) + (m1 1) + Bee.b3
    in
    case T1 of
        T1 ->
            y10

        T2 ->
            x9


m5 : Int -> Int
m5 x11 =
    (\y12 -> y12 + A.a4 + Bee.b1) x11
