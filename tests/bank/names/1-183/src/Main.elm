-- expect: reject names
-- expect-region: 17:6-17:10
module Main exposing (..)

import A exposing (a2, a4, T(..))
import B as Bee


m0 : Int -> Int
m0 x1 =
    (\y2 -> y2 + A.common) x1


m1 : Int -> Int
m1 x3 =
    (\y4 -> y4 + a4 + A.common + a4) x3


m2 : Nope -> Int
m2 x5 =
    let
        y6 =
            (m0 1) + (m1 1) + A.a1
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
            A.a1 + a2 + Bee.common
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
            A.a2 + A.a4 + (m3 1)
    in
    y10 + x9
