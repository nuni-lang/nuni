-- expect: reject names
-- expect-region: 22:45-22:47
module Main exposing (..)

import A exposing (a1, a2, T(..))
import B as Bee


m0 : Int -> Int
m0 x1 =
    let
        y2 =
            Bee.b1 + a2
    in
    case T1 of
        T1 ->
            y2

        T2 ->
            x1


m1 x3 =
    (\y4 -> y4 + a2 + Bee.common + (m0 1) + zz) x3


m2 : Int -> Int
m2 x5 =
    let
        y6 =
            A.a1
    in
    y6 + x5


m3 x7 =
    let
        y8 =
            Bee.common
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
            Bee.b1
    in
    case T1 of
        T1 ->
            y10

        T2 ->
            x9
