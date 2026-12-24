-- expect: reject syntax
module Main exposing (..)

import A exposing (a1, T..))
import B exposing (b5)


m0 : Int -> Int
m0 x1 =
    let
        y2 =
            B.b4 + B.b5 + B.b4
    in
    y2 + x1


m1 : Int -> Int
m1 x3 =
    (\y4 -> y4 + (m0 1)) x3


m2 x5 =
    (\y6 -> y6 + B.b4 + B.b1) x5


m3 x7 =
    let
        y8 =
            B.b5 + (m1 1)
    in
    y8 + x7


m4 : Int -> Int
m4 x9 =
    let
        y10 =
            A.common + (m3 1) + (m3 1)
    in
    case T1 of
        T1 ->
            y10

        T2 ->
            x9
