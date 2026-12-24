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
            Bee.b2 + Bee.b4 + Bee.b4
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
            Bee.b3 + a1 + a2
    in
    y4 + x3


m2 x5 =
    (\y6 -> y6 + A.a2 + Bee.b1 + A.a1) x5


m3 : Int -> Int
m3 x7 =
    let
        y8 =
            Bee.b2 + (m0 1)
    in
    case T1 of
        T1 ->
            y8

        T2 ->
            x7


m4 : Int -> Int
m4 x9 =
    let
        y10 =
            Bee.b3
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
            Bee.b2 + A.a2 + (m0 1)
    in
    y12 + x11
