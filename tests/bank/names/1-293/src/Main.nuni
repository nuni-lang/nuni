-- expect: reject names
-- expect-region: 44:29-44:37
module Main exposing (..)

import A exposing (..)
import B exposing (b3)


m0 : Int -> Int
m0 x1 =
    (\y2 -> y2 + A.common + B.b4 + a4) x1


m1 x3 =
    let
        y4 =
            A.a2 + b3
    in
    y4 + x3


m2 : Int -> Int
m2 x5 =
    let
        y6 =
            B.common + A.a3
    in
    y6 + x5


m3 : Int -> Int
m3 x7 =
    let
        y8 =
            (m1 1) + B.b2
    in
    case T1 of
        T1 ->
            y8

        T2 ->
            x7


m4 x9 =
    (\y10 -> y10 + (m2 1) + A.hidden) x9
