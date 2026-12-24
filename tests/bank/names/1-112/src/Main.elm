-- expect: reject names
-- expect-region: 29:6-29:10
module Main exposing (..)

import A exposing (..)
import B as Bee


m0 x1 =
    let
        y2 =
            Bee.b2 + a3 + Bee.b1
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
            Bee.b4 + Bee.common + a3
    in
    y4 + x3


m2 : Nope -> Int
m2 x5 =
    let
        y6 =
            (m0 1)
    in
    y6 + x5


m3 x7 =
    (\y8 -> y8 + Bee.b5 + Bee.b1) x7


m4 : Int -> Int
m4 x9 =
    let
        y10 =
            a1 + A.a2 + A.a3
    in
    case T1 of
        T1 ->
            y10

        T2 ->
            x9


m5 : Int -> Int
m5 x11 =
    (\y12 -> y12 + A.a4 + (m4 1) + (m0 1)) x11
