-- expect: reject types
-- expect-region: 39:17-39:20
module Main exposing (..)

import A exposing (..)
import B as Bee


m0 : Int -> Int
m0 x1 =
    let
        y2 =
            a1 + A.a2
    in
    y2 + x1


m1 : Int -> Int
m1 x3 =
    (\y4 -> y4 + A.a1) x3


m2 : Int -> Int
m2 x5 =
    let
        y6 =
            Bee.b3 + Bee.b1 + A.common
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
            (m0 "0")
    in
    y8 + x7


m4 : Int -> Int
m4 x9 =
    let
        y10 =
            (m1 1) + a3
    in
    y10 + x9


m5 x11 =
    let
        y12 =
            (m0 1) + (m4 1)
    in
    case T1 of
        T1 ->
            y12

        T2 ->
            x11
