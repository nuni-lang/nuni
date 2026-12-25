-- expect: reject names
-- expect-region: 11:30-11:38
module Main exposing (..)

import A exposing (..)
import B exposing (b1)


m0 : Int -> Int
m0 x1 =
    let
        y2 =
            a4 + B.b1 + a1 + A.hidden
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
            b1 + a3
    in
    y4 + x3


m2 : Int -> Int
m2 x5 =
    (\y6 -> y6 + A.a4 + A.a4) x5


m3 x7 =
    let
        y8 =
            (m1 1) + A.common + (m2 1)
    in
    y8 + x7


m4 x9 =
    (\y10 -> y10 + B.b2 + A.a1) x9
