-- expect: reject syntax
module Main exposing (..)

import A exposing (a1, a2, T(..))
import B as Bee


m0 : Int -> Int
m0 x1 =
(\y2 -> y2 + a1 + Bee.b2) x1


m1 : Int -> Int
m1 x3 =
    let
        y4 =
            Bee.b1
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
            Bee.b1 + a1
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
            a1 + a1
    in
    y8 + x7


m4 x9 =
    (\y10 -> y10 + a2 + A.common + A.a2) x9
