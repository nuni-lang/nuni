-- expect: reject syntax
module Main exposing (..)

import A exposing (a4, T(..))
import B as Bee


m0 x1 =
    let
        y2 =
            Bee.b4 + A.a3 + A.a4
    in
    case T1 of
        T1 ->
            y2

        T2 ->
            x1


m1 : Int >- Int
m1 x3 =
    let
        y4 =
            Bee.b4 + (m0 1) + (m0 1)
    in
    case T1 of
        T1 ->
            y4

        T2 ->
            x3


m2 x5 =
    (\y6 -> y6 + (m0 1) + A.a2 + (m1 1)) x5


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
    (\y10 -> y10 + Bee.b5 + (m2 1) + Bee.b5) x9
