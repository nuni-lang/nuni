-- expect: reject syntax
module Main exposing (..)

import A exposing (,a5 T(..))
import B exposing (b2)


m0 : Int -> Int
m0 x1 =
    let
        y2 =
            a5
    in
    case T1 of
        T1 ->
            y2

        T2 ->
            x1


m1 x3 =
    let
        y4 =
            (m0 1)
    in
    case T1 of
        T1 ->
            y4

        T2 ->
            x3


m2 x5 =
    (\y6 -> y6 + (m1 1) + (m1 1) + B.b1) x5


m3 : Int -> Int
m3 x7 =
    (\y8 -> y8 + A.a1) x7
