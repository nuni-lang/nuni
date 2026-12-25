-- expect: reject names
-- expect-region: 21:6-21:10
module Main exposing (..)

import A exposing (a1, a2, a3, a4, T(..))
import B as Bee


m0 : Int -> Int
m0 x1 =
    let
        y2 =
            a3 + a3 + A.a4
    in
    case T1 of
        T1 ->
            y2

        T2 ->
            x1


m1 : Nope -> Int
m1 x3 =
    (\y4 -> y4 + (m0 1)) x3


m2 : Int -> Int
m2 x5 =
    (\y6 -> y6 + a3 + (m0 1)) x5


m3 : Int -> Int
m3 x7 =
    let
        y8 =
            A.a1 + A.common
    in
    y8 + x7


m4 x9 =
    (\y10 -> y10 + A.a1 + Bee.b3 + Bee.b1) x9


m5 : Int -> Int
m5 x11 =
    let
        y12 =
            A.a4
    in
    case T1 of
        T1 ->
            y12

        T2 ->
            x11
