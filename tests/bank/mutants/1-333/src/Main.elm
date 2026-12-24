-- expect: reject types
-- expect-region: 47:17-47:20
module Main exposing (..)

import A exposing (a1, T(..))
import B as Bee


m0 x1 =
    let
        y2 =
            A.common + A.a1 + Bee.b4
    in
    y2 + x1


m1 : Int -> Int
m1 x3 =
    (\y4 -> y4 + Bee.b3 + A.a2 + A.common) x3


m2 : Int -> Int
m2 x5 =
    let
        y6 =
            A.common + Bee.b1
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
            (m2 1) + (m0 1) + (m0 1)
    in
    y8 + x7


m4 : Int -> Int
m4 x9 =
    let
        y10 =
            (m1 "0") + A.common
    in
    y10 + x9
